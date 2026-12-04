//! Laboratory world scenarios, semantic action requests, and bounded
//! entity/terrain projections for the process-local MCP laboratory.
//!
//! Everything here is deterministic and process-local. It lets an agent
//! exercise the full plan → commit → wait → prove loop for excavation,
//! construction, labor, logistics, military and production actions against
//! the reference action semantics in `dfmcp_intent::effects`. Nothing here is
//! evidence about Dwarf Fortress or DFHack behaviour.

use std::collections::{BTreeMap, BTreeSet};

use dfmcp_core::{
    DfmcpError, Digest32, EdgeId, EntityId, ErrorCode, FortressId, GameTick, MapCoord, MapCuboid,
    ObservationCursor, Result, SessionId,
};
use dfmcp_intent::effects;
use dfmcp_intent::{
    Action, BuildingKind, DigMode, FurnitureKind, HarvestResource, MaterialSelector, PreparedPlan,
    RequestedAction, WorkOrderCondition,
};
use dfmcp_world::terrain::{region_tiles, uniform_chunk, validate_region};
use dfmcp_world::{
    ChunkCoord, CompareOp, EdgeKind, EntityKind, EntityRecord, Fact, FactSource, Predicate, Value,
    WorldGraph, WorldSnapshot, laboratory_fact_value, tile_codes,
};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value as Json, json};

#[path = "production_workload.rs"]
mod production_workload;
use production_workload::ProductionWorkload;
pub(crate) use production_workload::active_output_producer;

#[path = "production_consumption.rs"]
mod production_consumption;

#[path = "production_resources.rs"]
mod production_resources;
pub(crate) use production_resources::ProductionGoalLedger;

#[path = "production_staffing.rs"]
mod production_staffing;

#[path = "laboratory_workforce_view.rs"]
mod laboratory_workforce_view;
pub(crate) use laboratory_workforce_view::{workforce_action_json, workforce_json};

#[path = "laboratory_material_view.rs"]
mod laboratory_material_view;
pub(crate) use laboratory_material_view::{
    construction_material_action_json, construction_material_json,
};

#[path = "laboratory_provisions_view.rs"]
mod laboratory_provisions_view;
pub(crate) use laboratory_provisions_view::{provisions_action_json, provisions_json};

#[path = "laboratory_harvest.rs"]
mod laboratory_harvest;
pub(crate) use laboratory_harvest::{harvest_action_json, harvest_json};

#[cfg(test)]
#[path = "laboratory_harvest_tests.rs"]
mod laboratory_harvest_tests;

#[path = "lab_world_alerts.rs"]
mod laboratory_alerts;
pub(crate) use laboratory_alerts::world_alerts;

#[cfg(test)]
#[path = "laboratory_provisions_tests.rs"]
pub(crate) mod laboratory_provisions_tests;

#[cfg(test)]
#[path = "laboratory_material_tests.rs"]
mod laboratory_material_tests;

#[cfg(test)]
#[path = "laboratory_workforce_scenario_tests.rs"]
mod laboratory_workforce_scenario_tests;

#[cfg(test)]
#[path = "production_workload_tests.rs"]
mod production_workload_tests;

#[cfg(test)]
#[path = "production_consumption_tests.rs"]
mod production_consumption_tests;

#[cfg(test)]
#[path = "production_carpentry_tests.rs"]
mod production_carpentry_tests;

/// Largest semantic action request accepted by `fortress.plan`.
pub(crate) const MAX_ACTIONS_JSON_BYTES: usize = 16 * 1024;
/// Most steps one laboratory plan may request.
pub(crate) const MAX_LAB_STEPS: usize = 16;
/// Largest query specification accepted by `fortress.query`.
pub(crate) const MAX_QUERY_JSON_BYTES: usize = 1024;
const MAX_ENTITY_PAGE: usize = 100;
const MAX_TERRAIN_QUERY_TILES: u64 = 4_096;
const MAX_NAME_BYTES: usize = 128;
const MAX_LIST_ITEMS: usize = 64;

/// Built-in laboratory scenarios.
pub(crate) const SCENARIOS: [&str; 10] = [
    "empty",
    "starter_fortress",
    "besieged_fortress",
    "starter_fortress_workforce",
    "starter_fortress_economy",
    "starter_fortress_provisions",
    "starter_fortress_multilevel",
    "starter_fortress_history",
    "starter_fortress_resources",
    "starter_fortress_multilevel_resources",
];

/// Starter-fortress entity identities.
pub(crate) mod starter {
    use dfmcp_core::EntityId;
    pub const FIRST_DWARF: u64 = 1_001;
    pub const FOOD_STOCKPILE: EntityId = EntityId::new(2_001);
    pub const INNER_BURROW: EntityId = EntityId::new(3_001);
    pub const MILITIA_SQUAD: EntityId = EntityId::new(4_001);
    pub const STOCK_LEDGER: EntityId = EntityId::new(5_001);
    /// The fortress's working still and kitchen, built at the hall's far end.
    pub const STILL: EntityId = EntityId::new(7_001);
    pub const KITCHEN: EntityId = EntityId::new(7_002);
    pub const CARPENTERS: EntityId = EntityId::new(7_003);
    /// The raider of `besieged_fortress`.
    pub const RAIDER: EntityId = EntityId::new(6_001);
    pub const RAIDER_ARRIVES_AT: u64 = 1_500;
    pub const RAIDER_HEALTH: u64 = 120;
    /// Opening drink and food: a few days for seven dwarves.
    pub const OPENING_DRINK: u64 = 40;
    pub const OPENING_FOOD: u64 = 60;
    /// Source-qualified logs shared by every wooden furniture order.
    pub const OPENING_WOOD: u64 = 20;
    /// Shared raw ingredients for explicitly modeled brewing and cooking.
    pub const OPENING_PLANTS: u64 = 20;
    /// Excavation level of the starter fortress.
    pub const LEVEL_Z: i32 = 10;
}

fn invalid(message: impl Into<String>) -> DfmcpError {
    DfmcpError::new(ErrorCode::InvalidRequest, message)
}

fn lab_fact(value: Value) -> Fact {
    Fact::known(
        value,
        GameTick(1),
        FactSource::Derived("dfmcp.lab-scenario/1".to_owned()),
        dfmcp_core::Digest32::ZERO,
    )
}

fn record(id: EntityId, kind: EntityKind, label: &str, fields: Vec<(&str, Value)>) -> EntityRecord {
    EntityRecord {
        id,
        generation: 1,
        revision: 1,
        kind,
        label: label.to_owned(),
        fields: fields
            .into_iter()
            .map(|(name, value)| (name.to_owned(), lab_fact(value)))
            .collect(),
    }
}

/// Build the opening snapshot for a named scenario.
pub(crate) fn scenario_snapshot(
    scenario: &str,
    fortress_id: FortressId,
    paused: bool,
) -> Result<WorldSnapshot> {
    let graph = match scenario {
        "empty" => WorldGraph::default(),
        "starter_fortress" => starter_graph()?,
        "starter_fortress_workforce" => workforce_starter_graph(fortress_id)?,
        "starter_fortress_economy" => economy_starter_graph(fortress_id)?,
        "starter_fortress_provisions" | "starter_fortress_history" => {
            provisions_starter_graph(fortress_id)?
        }
        "starter_fortress_multilevel" => multilevel_starter_graph(fortress_id)?,
        "starter_fortress_resources" => laboratory_harvest::starter_graph(fortress_id)?,
        "starter_fortress_multilevel_resources" => multilevel_resources_starter_graph(fortress_id)?,
        "besieged_fortress" => {
            let mut graph = starter_graph()?;
            graph.entities.insert(
                starter::RAIDER,
                record(
                    starter::RAIDER,
                    EntityKind::Creature,
                    "Goblin raider",
                    vec![
                        (effects::HOSTILE_FIELD, Value::Bool(true)),
                        (effects::HEALTH_FIELD, Value::U64(starter::RAIDER_HEALTH)),
                        (
                            effects::ARRIVES_AT_FIELD,
                            Value::U64(starter::RAIDER_ARRIVES_AT),
                        ),
                        (
                            effects::THREAT_STATUS_FIELD,
                            Value::Text(effects::THREAT_APPROACHING.to_owned()),
                        ),
                        (effects::COMBAT_ROUNDS_FIELD, Value::U64(0)),
                    ],
                ),
            );
            graph
        }
        other => {
            return Err(invalid(format!(
                "unknown laboratory scenario {other:?}; expected one of {SCENARIOS:?}"
            )));
        }
    };
    let mut snapshot = WorldSnapshot::new(
        fortress_id,
        GameTick(1),
        ObservationCursor::ORIGIN,
        paused,
        graph,
    );
    if scenario == "starter_fortress_history" {
        dfmcp_lab::event_history::enable(&mut snapshot)?;
    }
    Ok(snapshot)
}

/// The finite workforce is an explicit new scenario. The original starter
/// graph and its sealed snapshots retain their established interpretation.
fn workforce_starter_graph(fortress_id: FortressId) -> Result<WorldGraph> {
    let mut graph = starter_graph()?;
    for index in 0..7 {
        let id = EntityId::new(starter::FIRST_DWARF + index);
        let unit = graph
            .entities
            .get_mut(&id)
            .ok_or_else(|| invalid("starter workforce unit is missing"))?;
        for labor in ["MINING", "CONSTRUCTION", "BREW", "COOK", "CARPENTRY"] {
            let enabled = matches!(
                (index, labor),
                (0 | 6, "MINING")
                    | (1, "CONSTRUCTION")
                    | (2, "BREW")
                    | (3, "CARPENTRY")
                    | (5, "COOK")
            );
            unit.fields.insert(
                format!("{}{labor}", effects::LABOR_FIELD_PREFIX),
                lab_fact(Value::Bool(enabled)),
            );
        }
    }
    let settings = effects::fortress_settings_entity_id(fortress_id);
    graph.entities.insert(
        settings,
        record(
            settings,
            EntityKind::Other(effects::FORTRESS_SETTINGS_KIND.to_owned()),
            "Laboratory workforce settings",
            vec![(
                effects::LABORATORY_WORKFORCE_MODEL_FIELD,
                Value::Text(effects::LABORATORY_WORKFORCE_MODEL.to_owned()),
            )],
        ),
    );
    Ok(graph)
}

/// Material consumption is a separate opt-in generation over the finite
/// workforce. Earlier scenarios retain their exact model declarations.
fn economy_starter_graph(fortress_id: FortressId) -> Result<WorldGraph> {
    let mut graph = workforce_starter_graph(fortress_id)?;
    let settings = graph
        .entities
        .get_mut(&effects::fortress_settings_entity_id(fortress_id))
        .ok_or_else(|| invalid("starter economy settings are missing"))?;
    settings.fields.insert(
        effects::LABORATORY_CONSTRUCTION_MATERIAL_MODEL_FIELD.to_owned(),
        lab_fact(Value::Text(
            effects::LABORATORY_CONSTRUCTION_MATERIAL_MODEL.to_owned(),
        )),
    );
    Ok(graph)
}

/// Finite brewing and cooking ingredients are opt-in. Removing exactly this
/// declaration and plant inventory reproduces the prior economy scenario.
fn provisions_starter_graph(fortress_id: FortressId) -> Result<WorldGraph> {
    let mut graph = economy_starter_graph(fortress_id)?;
    let settings = graph
        .entities
        .get_mut(&effects::fortress_settings_entity_id(fortress_id))
        .ok_or_else(|| invalid("starter provisions settings are missing"))?;
    settings.fields.insert(
        effects::LABORATORY_PROVISIONS_MODEL_FIELD.to_owned(),
        lab_fact(Value::Text(effects::LABORATORY_PROVISIONS_MODEL.to_owned())),
    );
    let ledger = graph
        .entities
        .get_mut(&starter::STOCK_LEDGER)
        .ok_or_else(|| invalid("starter provisions ledger is missing"))?;
    ledger.fields.insert(
        effects::STOCK_PLANT_FIELD.to_owned(),
        lab_fact(Value::U64(starter::OPENING_PLANTS)),
    );
    Ok(graph)
}

/// Separate source generation with complete hazard coverage for rooms one
/// level above or below the entrance. Earlier scenarios keep their exact bytes.
fn multilevel_starter_graph(fortress_id: FortressId) -> Result<WorldGraph> {
    let mut graph = provisions_starter_graph(fortress_id)?;
    add_multilevel_terrain(&mut graph);
    Ok(graph)
}

/// Finite observed harvesting and the existing cross-level hazard coverage in
/// one public scenario. Both earlier opening worlds retain their exact bytes.
fn multilevel_resources_starter_graph(fortress_id: FortressId) -> Result<WorldGraph> {
    let mut graph = laboratory_harvest::starter_graph(fortress_id)?;
    add_multilevel_terrain(&mut graph);
    Ok(graph)
}

fn add_multilevel_terrain(graph: &mut WorldGraph) {
    for z in [starter::LEVEL_Z - 2, starter::LEVEL_Z + 2] {
        for x in -1..=1 {
            for y in -1..=1 {
                let coord = ChunkCoord { x, y, z };
                graph
                    .chunks
                    .insert(coord, uniform_chunk(coord, tile_codes::SOLID_WALL));
            }
        }
    }
}

/// Three 48x48 rock levels (z 9..11) with a carved 10x3 entrance hall on
/// z=10, seven dwarves, a stockpile, a burrow and a squad.
fn starter_graph() -> Result<WorldGraph> {
    let mut graph = WorldGraph::default();
    // Solid rock one level above and below too, so blueprint hazard checks
    // can see the complete one-tile halo around work on the main level.
    for z in starter::LEVEL_Z - 1..=starter::LEVEL_Z + 1 {
        for x in -1..=1 {
            for y in -1..=1 {
                let coord = ChunkCoord { x, y, z };
                graph
                    .chunks
                    .insert(coord, uniform_chunk(coord, tile_codes::SOLID_WALL));
            }
        }
    }
    let mut snapshot = WorldSnapshot::new(
        FortressId::new(1),
        GameTick(1),
        ObservationCursor::ORIGIN,
        true,
        graph,
    );
    let hall = MapCuboid::new(
        MapCoord::new(0, 0, starter::LEVEL_Z),
        MapCoord::new(9, 2, starter::LEVEL_Z),
    )?;
    for coord in region_tiles(hall) {
        snapshot.set_tile_code(coord, tile_codes::FLOOR)?;
    }
    let mut graph = snapshot.graph;
    let dwarves = [
        ("Urist McMiner", "miner"),
        ("Kogan Hammerstone", "mason"),
        ("Ast Brewmaster", "brewer"),
        ("Domas Woodcutter", "carpenter"),
        ("Litast Shieldarm", "axedwarf"),
        ("Rigoth Seedsower", "farmer"),
        ("Momuz Quarrier", "miner"),
    ];
    for (index, (name, profession)) in (0u64..).zip(dwarves) {
        let id = EntityId::new(starter::FIRST_DWARF + index);
        let x = i32::try_from(index).map_err(|_| invalid("scenario index overflow"))?;
        let mut fields = vec![
            ("profession", Value::Text(profession.to_owned())),
            ("alive", Value::Bool(true)),
            (
                "position",
                Value::Coord(MapCoord::new(x, 1, starter::LEVEL_Z)),
            ),
        ];
        // The brewer brews and the farmer cooks: production needs both.
        match profession {
            "brewer" => fields.push(("labor.BREW", Value::Bool(true))),
            "farmer" => fields.push(("labor.COOK", Value::Bool(true))),
            "carpenter" => fields.push(("labor.CARPENTRY", Value::Bool(true))),
            _ => {}
        }
        graph
            .entities
            .insert(id, record(id, EntityKind::Unit, name, fields));
    }
    for (id, kind, x) in [
        (starter::STILL, "workshop:Still", 8),
        (starter::KITCHEN, "workshop:Kitchen", 9),
        (starter::CARPENTERS, "workshop:Carpenters", 7),
    ] {
        let at = MapCoord::new(x, 0, starter::LEVEL_Z);
        graph.entities.insert(
            id,
            record(
                id,
                EntityKind::Building,
                kind,
                vec![
                    ("building_kind", Value::Text(kind.to_owned())),
                    ("position", Value::Coord(at)),
                    ("footprint_min", Value::Coord(at)),
                    ("footprint_max", Value::Coord(at)),
                    ("material_tokens", Value::List(Vec::new())),
                    (
                        effects::CONSTRUCTION_STAGE_FIELD,
                        Value::Text(effects::STAGE_COMPLETE.to_owned()),
                    ),
                    ("progress_ticks", Value::U64(effects::BUILD_TICKS)),
                    ("required_ticks", Value::U64(effects::BUILD_TICKS)),
                ],
            ),
        );
    }
    for (id, kind, label) in [
        (
            starter::FOOD_STOCKPILE,
            EntityKind::Stockpile,
            "Food stockpile",
        ),
        (starter::INNER_BURROW, EntityKind::Burrow, "Inner fortress"),
        (
            starter::MILITIA_SQUAD,
            EntityKind::Squad,
            "The Axes of Dawn",
        ),
    ] {
        graph
            .entities
            .insert(id, record(id, kind, label, Vec::new()));
    }
    graph.entities.insert(
        starter::STOCK_LEDGER,
        record(
            starter::STOCK_LEDGER,
            EntityKind::Other(effects::STOCK_LEDGER_KIND.to_owned()),
            "Fortress stocks",
            vec![
                (
                    effects::STOCK_DRINK_FIELD,
                    Value::U64(starter::OPENING_DRINK),
                ),
                (effects::STOCK_FOOD_FIELD, Value::U64(starter::OPENING_FOOD)),
                (effects::STOCK_WOOD_FIELD, Value::U64(starter::OPENING_WOOD)),
                (effects::STOCK_BED_FIELD, Value::U64(0)),
                (effects::STOCK_DOOR_FIELD, Value::U64(0)),
                (effects::STOCK_TABLE_FIELD, Value::U64(0)),
                (effects::STOCK_CHAIR_FIELD, Value::U64(0)),
                (effects::METABOLISM_TICKS_FIELD, Value::U64(0)),
            ],
        ),
    );
    Ok(graph)
}

// ---------------------------------------------------------------------------
// Semantic action requests
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StepSpec {
    action: ActionSpec,
    #[serde(default)]
    depends_on: Vec<u32>,
    #[serde(default)]
    preconditions: Vec<ActionGuardSpec>,
    #[serde(default, deserialize_with = "present_stockpile_proof")]
    proof: Option<StockpileProof>,
}

#[derive(Deserialize)]
enum StockpileProof {
    #[serde(rename = "stockpile_settings_v1")]
    Complete,
}

fn present_stockpile_proof<'de, D>(
    deserializer: D,
) -> std::result::Result<Option<StockpileProof>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    StockpileProof::deserialize(deserializer).map(Some)
}

const MAX_ACTION_GUARD_NODES: usize = 256;
const MAX_ACTION_GUARD_DEPTH: usize = 16;

/// Closed caller guards for the two setter families. These lower into the
/// existing evidence-qualified predicates; they grant no effects or authority.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum ActionGuardSpec {
    EdgeExists {
        edge_id: String,
        edge_kind: Option<String>,
    },
    EntityQuantity {
        entity_kind: String,
        filter_field: String,
        filter_value: ActionGuardValue,
        quantity_field: Option<String>,
        comparison: ActionGuardComparison,
        value: u64,
    },
    All {
        args: Vec<ActionGuardSpec>,
    },
    Any {
        args: Vec<ActionGuardSpec>,
    },
    Not {
        arg: Box<ActionGuardSpec>,
    },
}

#[derive(Deserialize)]
#[serde(
    tag = "type",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
enum ActionGuardValue {
    Null,
    Bool(bool),
    I64(i64),
    U64(u64),
    Text(String),
    Fixed { units: i64, scale: u32 },
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum ActionGuardComparison {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

fn guard_entity_kind(value: String) -> Result<EntityKind> {
    Ok(match name(value, "guard entity kind")?.as_str() {
        "fortress" => EntityKind::Fortress,
        "unit" => EntityKind::Unit,
        "item" => EntityKind::Item,
        "building" => EntityKind::Building,
        "job" => EntityKind::Job,
        "work_order" => EntityKind::WorkOrder,
        "stockpile" => EntityKind::Stockpile,
        "zone" => EntityKind::Zone,
        "burrow" => EntityKind::Burrow,
        "squad" => EntityKind::Squad,
        "military_order" => EntityKind::MilitaryOrder,
        "tile_feature" => EntityKind::TileFeature,
        "plant" => EntityKind::Plant,
        "creature" => EntityKind::Creature,
        "historical_figure" => EntityKind::HistoricalFigure,
        "civilization" => EntityKind::Civilization,
        "announcement" => EntityKind::Announcement,
        "syndrome" => EntityKind::Syndrome,
        other => EntityKind::Other(other.to_owned()),
    })
}

fn guard_edge_kind(value: String) -> Result<EdgeKind> {
    Ok(match name(value, "guard edge kind")?.as_str() {
        "located_at" => EdgeKind::LocatedAt,
        "contained_in" => EdgeKind::ContainedIn,
        "assigned_to" => EdgeKind::AssignedTo,
        "member_of" => EdgeKind::MemberOf,
        "performs" => EdgeKind::Performs,
        "requires" => EdgeKind::Requires,
        "produces" => EdgeKind::Produces,
        "uses" => EdgeKind::Uses,
        "supports" => EdgeKind::Supports,
        "threatens" => EdgeKind::Threatens,
        "ordered_by" => EdgeKind::OrderedBy,
        "parent_of" => EdgeKind::ParentOf,
        other => EdgeKind::Custom(other.to_owned()),
    })
}

fn action_guard(spec: ActionGuardSpec, depth: usize, nodes: &mut usize) -> Result<Predicate> {
    *nodes = nodes.saturating_add(1);
    if depth > MAX_ACTION_GUARD_DEPTH || *nodes > MAX_ACTION_GUARD_NODES {
        return Err(invalid(
            "action preconditions exceed their depth or total node bound",
        ));
    }
    Ok(match spec {
        ActionGuardSpec::EdgeExists { edge_id, edge_kind } => {
            if edge_id.len() != 32
                || !edge_id
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
            {
                return Err(invalid(
                    "guard edge IDs are 32 lowercase hexadecimal digits",
                ));
            }
            let edge_id = u128::from_str_radix(&edge_id, 16)
                .map(EdgeId::new)
                .map_err(|_| invalid("invalid guard edge identity"))?;
            if edge_id == EdgeId::NIL {
                return Err(invalid("guard edge identity must be nonzero"));
            }
            Predicate::EdgeExists {
                edge_id,
                kind: edge_kind.map(guard_edge_kind).transpose()?,
            }
        }
        ActionGuardSpec::EntityQuantity {
            entity_kind,
            filter_field,
            filter_value,
            quantity_field,
            comparison,
            value,
        } => {
            let filter_value = match filter_value {
                ActionGuardValue::Null => Value::Null,
                ActionGuardValue::Bool(value) => Value::Bool(value),
                ActionGuardValue::I64(value) => Value::I64(value),
                ActionGuardValue::U64(value) => Value::U64(value),
                ActionGuardValue::Fixed { units, scale } => Value::Fixed { units, scale },
                ActionGuardValue::Text(value) => {
                    if value.len() > 4_096 {
                        return Err(invalid("guard text literal exceeds 4096 bytes"));
                    }
                    Value::Text(value)
                }
            };
            Predicate::EntityQuantity {
                kind: guard_entity_kind(entity_kind)?,
                filter_field: name(filter_field, "guard selector field")?,
                filter_value,
                quantity_field: quantity_field
                    .map(|field| name(field, "guard quantity field"))
                    .transpose()?,
                op: match comparison {
                    ActionGuardComparison::Eq => CompareOp::Eq,
                    ActionGuardComparison::Ne => CompareOp::Ne,
                    ActionGuardComparison::Lt => CompareOp::Lt,
                    ActionGuardComparison::Le => CompareOp::Le,
                    ActionGuardComparison::Gt => CompareOp::Gt,
                    ActionGuardComparison::Ge => CompareOp::Ge,
                },
                value,
            }
        }
        ActionGuardSpec::All { args } | ActionGuardSpec::Any { args } if args.is_empty() => {
            return Err(invalid(
                "compound action guards require at least one argument",
            ));
        }
        ActionGuardSpec::All { args } => Predicate::All(action_guard_children(args, depth, nodes)?),
        ActionGuardSpec::Any { args } => Predicate::Any(action_guard_children(args, depth, nodes)?),
        ActionGuardSpec::Not { arg } => {
            Predicate::Not(Box::new(action_guard(*arg, depth + 1, nodes)?))
        }
    })
}

fn action_guard_children(
    args: Vec<ActionGuardSpec>,
    depth: usize,
    nodes: &mut usize,
) -> Result<Vec<Predicate>> {
    if args.len() > MAX_LIST_ITEMS {
        return Err(invalid("compound action guards exceed 64 arguments"));
    }
    args.into_iter()
        .map(|arg| action_guard(arg, depth + 1, nodes))
        .collect()
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum WorkOrderConditionSpec {
    ItemCountBelow {
        item_token: String,
        threshold: u32,
    },
    MaterialAvailable {
        material_token: String,
        minimum: u32,
    },
    CompletedOrder {
        order_name: String,
    },
}

fn work_order_conditions(specs: Vec<WorkOrderConditionSpec>) -> Result<Vec<WorkOrderCondition>> {
    if specs.len() > effects::MAX_WORK_ORDER_CONDITIONS {
        return Err(invalid("work order exceeds the 64-condition bound"));
    }
    specs
        .into_iter()
        .map(|spec| {
            Ok(match spec {
                WorkOrderConditionSpec::ItemCountBelow {
                    item_token,
                    threshold,
                } => WorkOrderCondition::ItemCountBelow {
                    item_token: name(item_token, "item token")?,
                    threshold,
                },
                WorkOrderConditionSpec::MaterialAvailable {
                    material_token,
                    minimum,
                } => WorkOrderCondition::MaterialAvailable {
                    material_token: name(material_token, "material token")?,
                    minimum,
                },
                WorkOrderConditionSpec::CompletedOrder { order_name } => {
                    WorkOrderCondition::CompletedOrder {
                        order_name: name(order_name, "work order dependency")?,
                    }
                }
            })
        })
        .collect()
}

fn work_order_condition_json(condition: &WorkOrderCondition) -> Json {
    match condition {
        WorkOrderCondition::ItemCountBelow {
            item_token,
            threshold,
        } => json!({
            "kind": "item_count_below", "item_token": item_token, "threshold": threshold,
        }),
        WorkOrderCondition::MaterialAvailable {
            material_token,
            minimum,
        } => json!({
            "kind": "material_available", "material_token": material_token, "minimum": minimum,
        }),
        WorkOrderCondition::CompletedOrder { order_name } => json!({
            "kind": "completed_order", "order_name": order_name,
        }),
    }
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum ActionSpec {
    Pause {
        paused: bool,
    },
    DesignateDig {
        min: [i32; 3],
        max: [i32; 3],
        mode: String,
    },
    Build {
        building: String,
        location: [i32; 3],
        min: [i32; 3],
        max: [i32; 3],
        #[serde(default)]
        materials: Vec<String>,
    },
    PlaceFurniture {
        furniture: String,
        item: String,
        location: [i32; 3],
    },
    HarvestResource {
        source: String,
        source_generation: u64,
        resource: String,
        amount: u32,
    },
    SetLabor {
        units: Vec<String>,
        labor: String,
        enabled: bool,
    },
    CreateWorkOrder {
        name: String,
        job_token: String,
        amount: u32,
        #[serde(default)]
        conditions: Vec<WorkOrderConditionSpec>,
    },
    ConfigureStockpile {
        stockpile: String,
        accepts: Vec<String>,
        max_bins: Option<u32>,
        max_barrels: Option<u32>,
        max_wheelbarrows: Option<u32>,
    },
    AssignSquad {
        units: Vec<String>,
        squad: String,
    },
    SetBurrowMembership {
        units: Vec<String>,
        burrow: String,
        assigned: bool,
    },
    SetStandingOrder {
        key: String,
        value: String,
    },
}

fn name(value: String, what: &str) -> Result<String> {
    if value.is_empty() || value.len() > MAX_NAME_BYTES || value.chars().any(char::is_control) {
        return Err(invalid(format!(
            "{what} must contain 1..={MAX_NAME_BYTES} non-control bytes"
        )));
    }
    Ok(value)
}

fn entity(value: &str) -> Result<EntityId> {
    if value.is_empty()
        || value.len() > 20
        || value.starts_with('+')
        || (value.len() > 1 && value.starts_with('0'))
    {
        return Err(invalid("entity IDs are canonical decimal u64 strings"));
    }
    value
        .parse::<u64>()
        .map(EntityId::new)
        .map_err(|_| invalid("entity IDs are canonical decimal u64 strings"))
}

fn entities(values: Vec<String>) -> Result<Vec<EntityId>> {
    if values.is_empty() || values.len() > MAX_LIST_ITEMS {
        return Err(invalid(format!(
            "unit lists must name 1..={MAX_LIST_ITEMS} entities"
        )));
    }
    values.iter().map(|value| entity(value)).collect()
}

fn coord(value: [i32; 3]) -> MapCoord {
    MapCoord::new(value[0], value[1], value[2])
}

fn cuboid(min: [i32; 3], max: [i32; 3]) -> Result<MapCuboid> {
    let area = MapCuboid::new(coord(min), coord(max))?;
    validate_region(area)?;
    Ok(area)
}

fn dig_mode(value: &str) -> Result<DigMode> {
    Ok(match value {
        "mine" => DigMode::Mine,
        "channel" => DigMode::Channel,
        "up_stair" => DigMode::UpStair,
        "down_stair" => DigMode::DownStair,
        "up_down_stair" => DigMode::UpDownStair,
        "ramp" => DigMode::Ramp,
        "remove_construction" => DigMode::RemoveConstruction,
        other => return Err(invalid(format!("unknown dig mode {other:?}"))),
    })
}

fn building_kind(value: &str) -> Result<BuildingKind> {
    let (family, detail) = value.split_once(':').unwrap_or((value, ""));
    let subtype = || name(detail.to_owned(), "building subtype");
    Ok(match family {
        "workshop" => BuildingKind::Workshop(subtype()?),
        "furnace" => BuildingKind::Furnace(subtype()?),
        "furniture" => BuildingKind::Furniture(subtype()?),
        "construction" => BuildingKind::Construction(subtype()?),
        "trap" => BuildingKind::Trap(subtype()?),
        "custom" => BuildingKind::Custom(subtype()?),
        "farm_plot" if detail.is_empty() => BuildingKind::FarmPlot,
        "bridge" if detail.is_empty() => BuildingKind::Bridge,
        "well" if detail.is_empty() => BuildingKind::Well,
        _ => {
            return Err(invalid(format!(
                "unknown building {value:?}; use e.g. workshop:Still, furniture:Bed, farm_plot"
            )));
        }
    })
}

fn action(spec: ActionSpec) -> Result<Action> {
    Ok(match spec {
        ActionSpec::Pause { paused } => Action::Pause { paused },
        ActionSpec::DesignateDig { min, max, mode } => Action::DesignateDig {
            area: cuboid(min, max)?,
            mode: dig_mode(&mode)?,
        },
        ActionSpec::Build {
            building,
            location,
            min,
            max,
            materials,
        } => {
            if materials.len() > MAX_LIST_ITEMS {
                return Err(invalid("too many material tokens"));
            }
            Action::Build {
                kind: building_kind(&building)?,
                location: coord(location),
                footprint: cuboid(min, max)?,
                material: MaterialSelector {
                    required_tokens: materials
                        .into_iter()
                        .map(|token| name(token, "material token"))
                        .collect::<Result<BTreeSet<_>>>()?,
                    ..MaterialSelector::default()
                },
            }
        }
        ActionSpec::PlaceFurniture {
            furniture,
            item,
            location,
        } => Action::PlaceFurniture {
            kind: match furniture.as_str() {
                "bed" => FurnitureKind::Bed,
                "door" => FurnitureKind::Door,
                "table" => FurnitureKind::Table,
                "chair" => FurnitureKind::Chair,
                _ => return Err(invalid("furniture must be bed, door, table or chair")),
            },
            item: entity(&item)?,
            location: coord(location),
        },
        ActionSpec::HarvestResource {
            source,
            source_generation,
            resource,
            amount,
        } => {
            let source = entity(&source)?;
            if source_generation == 0
                || source_generation > u64::from(u32::MAX)
                || source == EntityId::NIL
                || amount == 0
                || amount > effects::MAX_HARVEST_AMOUNT
            {
                return Err(invalid(format!(
                    "harvesting requires a positive source generation and amount 1..={}",
                    effects::MAX_HARVEST_AMOUNT,
                )));
            }
            Action::HarvestResource {
                source,
                source_generation,
                resource: match resource.as_str() {
                    "WOOD" => HarvestResource::Wood,
                    "PLANT" => HarvestResource::Plant,
                    _ => return Err(invalid("harvest resource must be WOOD or PLANT")),
                },
                amount,
            }
        }
        ActionSpec::SetLabor {
            units,
            labor,
            enabled,
        } => Action::SetLabor {
            units: entities(units)?,
            labor: name(labor, "labor")?,
            enabled,
        },
        ActionSpec::CreateWorkOrder {
            name: order,
            job_token,
            amount,
            conditions,
        } => Action::CreateWorkOrder {
            name: name(order, "work order name")?,
            job_token: name(job_token, "job token")?,
            amount,
            conditions: work_order_conditions(conditions)?,
        },
        ActionSpec::ConfigureStockpile {
            stockpile,
            accepts,
            max_bins,
            max_barrels,
            max_wheelbarrows,
        } => {
            if accepts.len() > MAX_LIST_ITEMS {
                return Err(invalid("too many accepted stockpile categories"));
            }
            Action::ConfigureStockpile {
                stockpile: entity(&stockpile)?,
                accepts: accepts
                    .into_iter()
                    .map(|token| name(token, "stockpile category"))
                    .collect::<Result<BTreeSet<_>>>()?,
                max_bins,
                max_barrels,
                max_wheelbarrows,
            }
        }
        ActionSpec::AssignSquad { units, squad } => Action::AssignSquad {
            units: entities(units)?,
            squad: entity(&squad)?,
        },
        ActionSpec::SetBurrowMembership {
            units,
            burrow,
            assigned,
        } => Action::SetBurrowMembership {
            units: entities(units)?,
            burrow: entity(&burrow)?,
            assigned,
        },
        ActionSpec::SetStandingOrder { key, value } => Action::SetStandingOrder {
            key: name(key, "standing order key")?,
            value: name(value, "standing order value")?,
        },
    })
}

/// Parse a closed action array with optional dependencies and bounded setter
/// preconditions. Postconditions, obligations and compensations come from the reference
/// action model when the planner seals the plan.
pub(crate) fn parse_steps(raw: &str) -> Result<Vec<RequestedAction>> {
    if raw.len() > MAX_ACTIONS_JSON_BYTES {
        return Err(DfmcpError::new(
            ErrorCode::BudgetExceeded,
            format!("actions exceed {MAX_ACTIONS_JSON_BYTES} bytes"),
        ));
    }
    let steps: Vec<StepSpec> = serde_json::from_str(raw).map_err(|error| {
        invalid(format!(
            "actions must be a JSON array of {{\"action\":{{\"kind\":...}},\"depends_on\":[...]}}: {error}"
        ))
    })?;
    if steps.is_empty() || steps.len() > MAX_LAB_STEPS {
        return Err(invalid(format!(
            "a laboratory plan has 1..={MAX_LAB_STEPS} steps"
        )));
    }
    let mut guard_nodes = 0;
    steps
        .into_iter()
        .map(|step| {
            let action = action(step.action)?;
            let postconditions = match step.proof {
                Some(StockpileProof::Complete) => {
                    effects::complete_stockpile_postconditions(&action).ok_or_else(|| {
                        invalid("stockpile_settings_v1 proof requires configure_stockpile")
                    })?
                }
                None => Vec::new(),
            };
            if step.preconditions.len() > MAX_LIST_ITEMS {
                return Err(invalid("a step accepts at most 64 action preconditions"));
            }
            if !step.preconditions.is_empty()
                && !matches!(
                    &action,
                    Action::SetLabor { .. } | Action::SetBurrowMembership { .. }
                )
            {
                return Err(invalid(
                    "caller preconditions currently support labor and burrow setters",
                ));
            }
            Ok(RequestedAction {
                action,
                preconditions: step
                    .preconditions
                    .into_iter()
                    .map(|guard| action_guard(guard, 0, &mut guard_nodes))
                    .collect::<Result<Vec<_>>>()?,
                postconditions,
                compensation: None,
                obligation: None,
                depends_on: step.depends_on,
            })
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Blueprints
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(tag = "template", rename_all = "snake_case", deny_unknown_fields)]
enum BlueprintSpec {
    BedroomCluster {
        origin: [i32; 3],
        rooms: u32,
        room_size: [u8; 2],
    },
    DiningHall {
        origin: [i32; 3],
        width: u8,
        height: u8,
    },
    WorkshopHub {
        origin: [i32; 3],
        bays: u32,
    },
    StockpileVault {
        origin: [i32; 3],
        width: u8,
        height: u8,
        category: String,
    },
}

/// Parse `{"template": "bedroom_cluster"|"dining_hall"|"workshop_hub"|
/// "stockpile_vault", "origin": [x,y,z], ...}` into a blueprint template.
pub(crate) fn parse_blueprint(raw: &str) -> Result<(MapCoord, dfmcp_intent::BlueprintTemplate)> {
    if raw.len() > MAX_QUERY_JSON_BYTES {
        return Err(DfmcpError::new(
            ErrorCode::BudgetExceeded,
            "blueprint request exceeds its byte bound",
        ));
    }
    let spec: BlueprintSpec = serde_json::from_str(raw).map_err(|error| {
        invalid(format!(
            "blueprint must be {{\"template\":\"bedroom_cluster|dining_hall|workshop_hub|stockpile_vault\",\"origin\":[x,y,z],...}}: {error}"
        ))
    })?;
    use dfmcp_intent::BlueprintTemplate as T;
    Ok(match spec {
        BlueprintSpec::BedroomCluster {
            origin,
            rooms,
            room_size,
        } => (
            coord(origin),
            T::BedroomCluster {
                rooms_count: rooms,
                room_size: (room_size[0], room_size[1]),
            },
        ),
        BlueprintSpec::DiningHall {
            origin,
            width,
            height,
        } => (coord(origin), T::DiningHall { width, height }),
        BlueprintSpec::WorkshopHub { origin, bays } => {
            (coord(origin), T::WorkshopHub { bays_count: bays })
        }
        BlueprintSpec::StockpileVault {
            origin,
            width,
            height,
            category,
        } => (
            coord(origin),
            T::StockpileVault {
                width,
                height,
                category: name(category, "stockpile category")?,
            },
        ),
    })
}

/// The spatial index the blueprint hazard preflight reads, built from every
/// canonical chunk of the observed world.
pub(crate) fn spatial_index(
    snapshot: &WorldSnapshot,
) -> Result<dfmcp_world::spatial_index::ChunkSpatialIndex> {
    let mut index = dfmcp_world::spatial_index::ChunkSpatialIndex::new();
    for chunk in snapshot.graph.chunks.values() {
        index.insert_or_update_chunk(chunk)?;
    }
    Ok(index)
}

// ---------------------------------------------------------------------------
// JSON projections
// ---------------------------------------------------------------------------

pub(crate) use crate::observation_projection::value_json;

const fn op_name(op: CompareOp) -> &'static str {
    match op {
        CompareOp::Eq => "eq",
        CompareOp::Ne => "ne",
        CompareOp::Lt => "lt",
        CompareOp::Le => "le",
        CompareOp::Gt => "gt",
        CompareOp::Ge => "ge",
    }
}

pub(crate) fn predicate_json(predicate: &Predicate) -> Json {
    match predicate {
        Predicate::True => json!(true),
        Predicate::False => json!(false),
        Predicate::EntityExists(id) => json!({"entity_exists": id.get().to_string()}),
        Predicate::EntityKind { entity_id, kind } => {
            json!({"entity_kind": {"entity_id": entity_id.get().to_string(), "kind": kind.as_str()}})
        }
        Predicate::FieldCompare {
            entity_id,
            field,
            op,
            value,
        } => json!({"field": {
            "entity_id": entity_id.get().to_string(),
            "field": field,
            "op": op_name(*op),
            "value": value_json(value),
        }}),
        Predicate::FieldPresence {
            entity_id,
            field,
            state,
        } => json!({"query_field_presence": {
            "entity_id": entity_id.to_string(), "field": field,
            "state": state.as_str(), "eligible_as_mutation_evidence": false,
        }}),
        Predicate::FieldProvenance {
            entity_id,
            field,
            source,
        } => json!({"query_field_provenance": {
            "entity_id": entity_id.to_string(), "field": field, "source_kind": source.kind.as_str(),
            "source_name": source.name, "source_digest": source.digest.map(|value| value.to_string()),
            "eligible_as_mutation_evidence": false,
        }}),
        Predicate::FieldFreshness {
            entity_id,
            field,
            max_age_ticks,
        } => json!({"query_field_freshness": {
            "entity_id": entity_id.to_string(), "field": field,
            "max_age_ticks": max_age_ticks, "eligible_as_mutation_evidence": false,
        }}),
        Predicate::EntityQuantity {
            kind,
            filter_field,
            filter_value,
            quantity_field,
            op,
            value,
        } => json!({"entity_quantity": {
            "kind":kind.as_str(), "filter_field":filter_field,
            "filter_value":value_json(filter_value), "quantity_field":quantity_field,
            "op":op_name(*op), "value":value,
        }}),
        Predicate::EntityQuantityIncrease {
            kind,
            filter_field,
            filter_value,
            quantity_field,
            baseline,
            increase,
            baseline_anchor,
            baseline_source_digest,
            source_generation,
            baseline_source_counters,
        } => json!({"entity_quantity_increase": {
            "kind":kind.as_str(), "filter_field":filter_field,
            "filter_value":value_json(filter_value), "quantity_field":quantity_field,
            "baseline":baseline, "increase":increase,
            "target":baseline.checked_add(*increase),
            "baseline_anchor":crate::observation_projection::anchor_json(baseline_anchor),
            "baseline_source_digest":baseline_source_digest.to_hex(),
            "source_generation":source_generation,
            "baseline_source_counters":baseline_source_counters,
            "meaning":"net observed quantity growth; causal production unknown",
        }}),
        Predicate::EdgeExists { edge_id, kind } => json!({"edge_exists": {
            "edge_id": edge_id.to_string(),
            "kind": kind.as_ref().map(EdgeKind::as_str),
        }}),
        Predicate::Paused(paused) => json!({"paused": paused}),
        Predicate::RegionTerrain { area, tile_code } => json!({"region_terrain": {
            "min": [area.min.x, area.min.y, area.min.z],
            "max": [area.max.x, area.max.y, area.max.z],
            "tile": tile_name(*tile_code),
        }}),
        Predicate::LaboratoryRoomAccess {
            area,
            entry,
            targets,
        } => json!({"laboratory_room_access": {
            "policy":dfmcp_world::laboratory_access::LABORATORY_ACCESS_POLICY,
            "region":{"min":[area.min.x,area.min.y,area.min.z],"max":[area.max.x,area.max.y,area.max.z]},
            "entry":[entry.x,entry.y,entry.z],
            "targets":targets.iter().map(|at| [at.x,at.y,at.z]).collect::<Vec<_>>(),
        }}),
        Predicate::LaboratoryRoomAccessPairedStairs {
            area,
            entry,
            targets,
        } => json!({"laboratory_room_access_paired_stairs": {
            "policy":dfmcp_world::laboratory_access::LABORATORY_ACCESS_PAIRED_STAIRS_POLICY,
            "region":{"min":[area.min.x,area.min.y,area.min.z],"max":[area.max.x,area.max.y,area.max.z]},
            "entry":[entry.x,entry.y,entry.z],
            "targets":targets.iter().map(|at| [at.x,at.y,at.z]).collect::<Vec<_>>(),
        }}),
        Predicate::LaboratoryCivilianReleaseSafety { burrow, civilians } => json!({
            "laboratory_civilian_release_safety": {
                "policy":dfmcp_world::laboratory_civilian::LABORATORY_CIVILIAN_RELEASE_POLICY,
                "burrow":{"id":burrow.id.to_string(),"generation":burrow.generation},
                "civilians":civilians.iter().map(|identity| json!({"id":identity.id.to_string(),"generation":identity.generation})).collect::<Vec<_>>(),
            }
        }),
        Predicate::All(children) => {
            json!({"all": children.iter().map(predicate_json).collect::<Vec<_>>()})
        }
        Predicate::Any(children) => {
            json!({"any": children.iter().map(predicate_json).collect::<Vec<_>>()})
        }
        Predicate::Not(child) => json!({"not": predicate_json(child)}),
    }
}

pub(crate) const fn tile_name(code: u32) -> &'static str {
    match code {
        tile_codes::OPEN_SPACE => "open_space",
        tile_codes::FLOOR => "floor",
        tile_codes::SOLID_WALL => "wall",
        tile_codes::STAIR => "stair",
        tile_codes::RAMP => "ramp",
        tile_codes::FORTIFICATION => "fortification",
        tile_codes::TREE => "tree",
        tile_codes::MAGMA_WALL => "magma",
        tile_codes::CHASM => "chasm",
        _ => "other",
    }
}

const fn tile_glyph(code: Option<u32>) -> char {
    match code {
        None => '?',
        Some(tile_codes::OPEN_SPACE) => ' ',
        Some(tile_codes::FLOOR) => '.',
        Some(tile_codes::SOLID_WALL) => '#',
        Some(tile_codes::STAIR) => 'X',
        Some(tile_codes::RAMP) => '^',
        Some(tile_codes::FORTIFICATION) => '%',
        Some(tile_codes::TREE) => 'T',
        Some(tile_codes::MAGMA_WALL) => '~',
        Some(tile_codes::CHASM) => '_',
        Some(_) => '*',
    }
}

pub(crate) const fn action_kind(action: &Action) -> &'static str {
    match action {
        Action::Pause { .. } => "pause",
        Action::DesignateDig { .. } => "designate_dig",
        Action::Build { .. } => "build",
        Action::PlaceFurniture { .. } => "place_furniture",
        Action::HarvestResource { .. } => "harvest_resource",
        Action::SetLabor { .. } => "set_labor",
        Action::CreateWorkOrder { .. } => "create_work_order",
        Action::ConfigureStockpile { .. } => "configure_stockpile",
        Action::AssignSquad { .. } => "assign_squad",
        Action::SetBurrowMembership { .. } => "set_burrow_membership",
        Action::SetStandingOrder { .. } => "set_standing_order",
        Action::Extension { .. } => "extension",
    }
}

/// Whether a blueprint request is the production objective template.
pub(crate) fn is_production_objective(raw: &str) -> bool {
    raw.len() <= MAX_ACTIONS_JSON_BYTES
        && serde_json::from_str::<Json>(raw).is_ok_and(|v| v["template"] == "production")
}

/// Closed reference recipe catalog. These quantities describe the simulator,
/// never inferred native DF recipes or bridge execution authority.
fn lab_recipes(provisions: bool) -> dfmcp_intent::ProductionLogisticsCompiler {
    let mut compiler = dfmcp_intent::ProductionLogisticsCompiler::without_recipes();
    for (output, job, workshop, yield_units) in [
        ("DRINK", "BREW_DRINK", "Still", 5),
        ("FOOD", "PREPARE_MEAL", "Kitchen", 5),
        ("BED", "CONSTRUCT_BED", "Carpenters", 1),
        ("DOOR", "CONSTRUCT_DOOR", "Carpenters", 1),
        ("TABLE", "CONSTRUCT_TABLE", "Carpenters", 1),
        ("CHAIR", "CONSTRUCT_THRONE", "Carpenters", 1),
    ] {
        compiler.register_recipe(dfmcp_intent::ProductionRecipe {
            output_token: output.to_owned(),
            output_batch_size: yield_units,
            input_tokens: if is_carpentry_output(output) {
                vec![("WOOD".to_owned(), 1)]
            } else if provisions {
                vec![("PLANT".to_owned(), 1)]
            } else {
                Vec::new()
            },
            workshop: BuildingKind::Workshop(workshop.to_owned()),
            job_token: job.to_owned(),
        });
    }
    compiler
}

fn is_carpentry_output(item: &str) -> bool {
    matches!(item, "BED" | "DOOR" | "TABLE" | "CHAIR")
}

fn production_stock_field(item: &str) -> Option<&'static str> {
    match item {
        "DRINK" => Some(effects::STOCK_DRINK_FIELD),
        "FOOD" => Some(effects::STOCK_FOOD_FIELD),
        "BED" => Some(effects::STOCK_BED_FIELD),
        "DOOR" => Some(effects::STOCK_DOOR_FIELD),
        "TABLE" => Some(effects::STOCK_TABLE_FIELD),
        "CHAIR" => Some(effects::STOCK_CHAIR_FIELD),
        _ => None,
    }
}

/// The complete original production request, before stock-dependent lowering.
/// Duplicate quotas mean the largest minimum; their canonical order and JSON
/// are independent of the order in which equivalent goals were submitted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ProductionRequest {
    quotas: BTreeMap<String, u32>,
    prerequisites: Option<ProductionPrerequisites>,
    planner: Option<ProductionPlanner>,
    reserve_until_tick: Option<u64>,
    orders: Option<ProductionOrders>,
    acquire_resources: Option<ProductionResourcePolicy>,
}

/// Independent opt-in lowering generation. Unmarked original sources retain
/// their established names, conditions and action bytes on exact replay.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ProductionOrders {
    DependencyPreservingV1,
}

const PRODUCTION_ORDER_POLICY: &str = "dependency_preserving_v1";

/// A fixed compiler generation retained in the original request. Missing
/// generation means the historical stock-only compiler, including on replay.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ProductionPlanner {
    ConsumptionAwareV1,
    ConsumptionReserveV1,
    ResourceAwareV1,
    ResourceReserveV1,
}

impl ProductionPlanner {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::ConsumptionAwareV1 => "consumption_aware_v1",
            Self::ConsumptionReserveV1 => "consumption_reserve_v1",
            Self::ResourceAwareV1 => "resource_aware_v1",
            Self::ResourceReserveV1 => "resource_reserve_v1",
        }
    }
}

/// Original permission to synthesize setup, independent of the current stock.
/// Retain unused sites so replay never invents a new construction location.
#[derive(Clone, Debug, PartialEq, Eq)]
struct ProductionPrerequisites {
    assign_labor: bool,
    workforce: Option<ProductionWorkforce>,
    workshops: BTreeMap<String, ProductionWorkshopSite>,
}

/// Explicit policy generation: old sources keep their recipe-only staffing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum ProductionWorkforce {
    CompleteProjectV1,
}

pub(crate) const PROJECT_WORKFORCE_POLICY: &str = "complete_project_v1";

#[derive(Clone, Debug, PartialEq, Eq)]
struct ProductionWorkshopSite {
    preparation: Option<WorkshopSitePreparation>,
    location: MapCoord,
    footprint: MapCuboid,
}

const MAX_PRODUCTION_WORKSHOP_SITES: usize = 3;
const MAX_PRODUCTION_JOBS: usize = 6;
const MAX_PRODUCTION_WORKSHOP_TILES: u64 = 64;
const MAX_PRODUCTION_SETUP_ENTITIES: usize = 65_536;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProductionQuotaInput {
    item: String,
    minimum: u32,
}
/// Explicit permission to mine observed ordinary rock inside this exact site.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum WorkshopSitePreparation {
    MineRockV1,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ProductionWorkshopInput {
    #[serde(
        default,
        deserialize_with = "present_site_preparation",
        skip_serializing_if = "Option::is_none"
    )]
    preparation: Option<WorkshopSitePreparation>,
    building: String,
    location: [i32; 3],
    min: Option<[i32; 3]>,
    max: Option<[i32; 3]>,
}
fn present_site_preparation<'de, D>(
    deserializer: D,
) -> std::result::Result<Option<WorkshopSitePreparation>, D::Error>
where
    D: Deserializer<'de>,
{
    WorkshopSitePreparation::deserialize(deserializer).map(Some)
}

/// Shared typed grammar keeps nested room setup permissions strict before any
/// JSON normalization can erase duplicate authorization or site keys.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProductionPrerequisitesInput {
    #[serde(default)]
    assign_labor: bool,
    workforce: Option<ProductionWorkforce>,
    #[serde(default)]
    workshops: Vec<ProductionWorkshopInput>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProductionRequestInput {
    template: String,
    quotas: Vec<ProductionQuotaInput>,
    prerequisites: Option<ProductionPrerequisitesInput>,
    planner: Option<ProductionPlanner>,
    reserve_until_tick: Option<u64>,
    orders: Option<ProductionOrders>,
    #[serde(default, deserialize_with = "present_resource_policy")]
    acquire_resources: Option<ProductionResourcePolicy>,
}

/// Independent permission for the acquisition stage. Production setup retains
/// its own original permissions and is never widened by this policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProductionResourcePolicy {
    #[serde(default)]
    assign_labor: bool,
    #[serde(default)]
    cover_queued_inputs: bool,
}

fn present_resource_policy<'de, D>(
    deserializer: D,
) -> std::result::Result<Option<ProductionResourcePolicy>, D::Error>
where
    D: Deserializer<'de>,
{
    ProductionResourcePolicy::deserialize(deserializer).map(Some)
}

/// Retained continuation sources consume the typed request directly, retaining
/// duplicate-key rejection before any JSON Value normalization.
impl<'de> Deserialize<'de> for ProductionRequest {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Self::from_input(ProductionRequestInput::deserialize(deserializer)?, false)
            .map_err(serde::de::Error::custom)
    }
}

impl ProductionRequest {
    pub(crate) fn parse(raw: &str) -> Result<Self> {
        Self::parse_generation(raw, false)
    }

    fn parse_generation(raw: &str, current: bool) -> Result<Self> {
        if raw.len() > MAX_ACTIONS_JSON_BYTES {
            return Err(invalid("production objective exceeds its byte bound"));
        }
        let objective: ProductionRequestInput = serde_json::from_str(raw).map_err(|error| {
            invalid(format!(
                "production objective must be {{\"template\":\"production\",\"quotas\":[{{\"item\":\"DRINK|FOOD|BED|DOOR|TABLE|CHAIR\",\"minimum\":n}}]}}: {error}"
            ))
        })?;
        Self::from_input(objective, current)
    }

    fn from_input(objective: ProductionRequestInput, current: bool) -> Result<Self> {
        if objective.template != "production" {
            return Err(invalid("production objective requires template=production"));
        }
        let resource_aware = objective.acquire_resources.is_some()
            || matches!(
                objective.planner,
                Some(ProductionPlanner::ResourceAwareV1 | ProductionPlanner::ResourceReserveV1)
            );
        let planner = if resource_aware {
            match (
                objective.acquire_resources,
                objective.reserve_until_tick,
                objective.planner,
                current,
            ) {
                (Some(_), None, Some(ProductionPlanner::ResourceAwareV1), _)
                | (Some(_), None, None, true) => Some(ProductionPlanner::ResourceAwareV1),
                (Some(_), Some(_), Some(ProductionPlanner::ResourceReserveV1), _)
                | (Some(_), Some(_), None, true) => Some(ProductionPlanner::ResourceReserveV1),
                _ => {
                    return Err(invalid(
                        "acquire_resources requires resource_aware_v1 without a reserve horizon or resource_reserve_v1 with reserve_until_tick; archived sources must retain the exact compiler and policy",
                    ));
                }
            }
        } else {
            match (objective.reserve_until_tick, objective.planner, current) {
                (Some(_), Some(ProductionPlanner::ConsumptionReserveV1), _)
                | (Some(_), None, true) => Some(ProductionPlanner::ConsumptionReserveV1),
                (Some(_), _, _) => {
                    return Err(invalid(
                        "reserve_until_tick requires the fixed consumption_reserve_v1 compiler",
                    ));
                }
                (None, Some(ProductionPlanner::ConsumptionReserveV1), _) => {
                    return Err(invalid(
                        "consumption_reserve_v1 requires an explicit reserve_until_tick",
                    ));
                }
                (None, _, true) => Some(ProductionPlanner::ConsumptionAwareV1),
                (None, generation, false) => generation,
            }
        };
        // Bound submitted records before normalization: duplicates must not
        // bypass the same input allowance as distinct requested goals.
        if objective.quotas.is_empty() || objective.quotas.len() > MAX_LIST_ITEMS {
            return Err(invalid(
                "production objective requires 1..64 submitted quotas",
            ));
        }
        let mut quotas = BTreeMap::<String, u32>::new();
        for quota in objective.quotas {
            if production_stock_field(&quota.item).is_none() {
                return Err(invalid(format!(
                    "production quota token {:?} is outside the closed laboratory production model",
                    quota.item
                )));
            }
            let minimum = quotas.entry(quota.item).or_default();
            *minimum = (*minimum).max(quota.minimum);
        }
        let prerequisites = objective
            .prerequisites
            .map(|setup| -> Result<ProductionPrerequisites> {
                // Bound submitted sites before canonical ordering or duplicate checks.
                if setup.workshops.len() > MAX_PRODUCTION_WORKSHOP_SITES {
                    return Err(invalid("production accepts at most three workshop sites"));
                }
                let mut workshops = BTreeMap::<String, ProductionWorkshopSite>::new();
                for site in setup.workshops {
                    let serves_quota = match site.building.as_str() {
                        "workshop:Still" => quotas.contains_key("DRINK"),
                        "workshop:Kitchen" => quotas.contains_key("FOOD"),
                        "workshop:Carpenters" => quotas.keys().any(|item| is_carpentry_output(item)),
                        _ => {
                            return Err(invalid(
                                "production workshop sites require workshop:Still, workshop:Kitchen or workshop:Carpenters",
                            ));
                        }
                    };
                    if !serves_quota {
                        return Err(invalid(
                            "a workshop site must serve a quota in the original request",
                        ));
                    }
                    if workshops.contains_key(&site.building) {
                        return Err(invalid("production repeats a workshop site kind"));
                    }
                    let location = coord(site.location);
                    let footprint = match (site.min, site.max) {
                        (None, None) => MapCuboid::new(location, location)?,
                        (Some(min), Some(max)) => cuboid(min, max)?,
                        _ => {
                            return Err(invalid(
                                "production workshop min and max must be supplied together",
                            ));
                        }
                    };
                    if footprint.min.z != footprint.max.z
                        || !footprint.contains(location)
                        || validate_region(footprint)? > MAX_PRODUCTION_WORKSHOP_TILES
                    {
                        return Err(invalid(
                            "production workshop footprint must contain its location on one level and have at most 64 tiles",
                        ));
                    }
                    // Check halo arithmetic before retaining an otherwise valid site.
                    production_site_halo(footprint)?;
                    if workshops
                        .values()
                        .any(|other| production_regions_overlap(other.footprint, footprint))
                    {
                        return Err(invalid("production workshop sites overlap"));
                    }
                    if site.preparation.is_some() && planner.is_none() {
                        return Err(invalid("workshop site preparation requires a retained production planner generation"));
                    }
                    workshops.insert(
                        site.building,
                        ProductionWorkshopSite {
                            preparation: site.preparation,
                            location,
                            footprint,
                        },
                    );
                }
                Ok(ProductionPrerequisites {
                    assign_labor: setup.assign_labor,
                    workforce: setup.workforce,
                    workshops,
                })
            })
            .transpose()?;
        if prerequisites
            .as_ref()
            .is_some_and(|setup| setup.workforce.is_some())
            && planner.is_none()
        {
            return Err(invalid(
                "complete_project_v1 staffing requires a retained production compiler generation",
            ));
        }
        if objective.orders.is_some() && planner.is_none() {
            return Err(invalid(
                "dependency_preserving_v1 orders require a retained production compiler generation",
            ));
        }
        Ok(Self {
            quotas,
            prerequisites,
            planner,
            reserve_until_tick: objective.reserve_until_tick,
            orders: objective.orders,
            acquire_resources: objective.acquire_resources,
        })
    }

    /// New intake selects a named, immutable generation. Archived source uses
    /// `parse` so upgrading the server cannot silently change an old seal.
    pub(crate) fn parse_current(raw: &str) -> Result<Self> {
        Self::parse_generation(raw, true)
    }

    pub(crate) fn with_planner(mut self, planner: ProductionPlanner) -> Self {
        self.planner = Some(planner);
        self
    }

    pub(crate) fn planner(&self) -> Option<ProductionPlanner> {
        self.planner
    }

    /// The complete original stock goals, including already satisfied outputs.
    pub(crate) fn quotas(&self) -> &BTreeMap<String, u32> {
        &self.quotas
    }

    pub(crate) fn is_resource_aware(&self) -> bool {
        matches!(
            self.planner,
            Some(ProductionPlanner::ResourceAwareV1 | ProductionPlanner::ResourceReserveV1)
        ) && self.acquire_resources.is_some()
    }

    /// Only the additive reserve generation may pursue a still-satisfied
    /// original quota when qualified stock cannot fund its remaining horizon.
    /// This motivates a new review; it supplies neither future stock nor authority.
    pub(crate) fn resource_reserve_work_required(&self, snapshot: &WorldSnapshot) -> Result<bool> {
        if self.planner != Some(ProductionPlanner::ResourceReserveV1) {
            return Ok(false);
        }
        production_resources::reserve_work_required(self, snapshot)
    }

    /// Read remaining demand for a new, separately reviewed pursuit of an
    /// ordinary absolute reserve. The compiler and original quotas stay fixed;
    /// current stock truth remains independent of this conditional prediction.
    pub(crate) fn consumption_reserve_work_required(
        &self,
        snapshot: &WorldSnapshot,
    ) -> Result<bool> {
        production_resources::consumption_reserve_work_required(self, snapshot)
    }

    /// Original output stock truth is independent of any earlier acquisition's
    /// mandatory exact-task proof. It never treats missing inventory as zero.
    pub(crate) fn semantic_goal_truth(
        &self,
        snapshot: &WorldSnapshot,
    ) -> Result<dfmcp_world::PredicateTruth> {
        production_resources::semantic_goal_truth(self, snapshot)
    }

    /// A retained goal keeps the ledger identity qualified at its exact sealed
    /// source, even when canceled action proof is no longer a completion route.
    pub(crate) fn semantic_goal_truth_in_ledger(
        &self,
        snapshot: &WorldSnapshot,
        original: ProductionGoalLedger,
    ) -> Result<dfmcp_world::PredicateTruth> {
        production_resources::semantic_goal_truth_in_ledger(self, snapshot, original)
    }

    pub(crate) const fn reserve_until_tick(&self) -> Option<u64> {
        self.reserve_until_tick
    }

    pub(crate) fn setup_workforce(&self) -> Option<bool> {
        self.prerequisites
            .as_ref()
            .and_then(|setup| setup.workforce.map(|_| setup.assign_labor))
    }

    pub(crate) fn canonical_json(&self) -> String {
        let mut request = json!({
            "template": "production",
            "quotas": self.quotas.iter().map(|(item, minimum)| {
                json!({"item": item, "minimum": minimum})
            }).collect::<Vec<_>>(),
        });
        // Keep the established source bytes for requests without new options.
        if let Some(setup) = &self.prerequisites {
            request["prerequisites"] = json!({
                "assign_labor": setup.assign_labor,
                "workshops": setup.workshops.iter().map(|(building, site)| {
                    let mut row = json!({
                    "building": building,
                    "location": [site.location.x, site.location.y, site.location.z],
                    "min": [site.footprint.min.x, site.footprint.min.y, site.footprint.min.z],
                    "max": [site.footprint.max.x, site.footprint.max.y, site.footprint.max.z],
                    });
                    if let Some(preparation) = site.preparation {
                        row["preparation"] = json!(preparation);
                    }
                    row
                }).collect::<Vec<_>>(),
            });
            if setup.workforce.is_some() {
                request["prerequisites"]["workforce"] = json!(PROJECT_WORKFORCE_POLICY);
            }
        }
        if let Some(planner) = self.planner {
            request["planner"] = json!(planner.as_str());
        }
        if let Some(tick) = self.reserve_until_tick {
            request["reserve_until_tick"] = json!(tick);
        }
        if self.orders.is_some() {
            request["orders"] = json!(PRODUCTION_ORDER_POLICY);
        }
        if let Some(policy) = self.acquire_resources {
            request["acquire_resources"] = json!({"assign_labor": policy.assign_labor});
            if policy.cover_queued_inputs {
                request["acquire_resources"]["cover_queued_inputs"] = json!(true);
            }
        }
        request.to_string()
    }

    /// Recompile from the original quotas at this one observed snapshot.
    /// Work-order completion and the original stock goal remain separate.
    pub(crate) fn compile(&self, snapshot: &WorldSnapshot) -> Result<ProductionCompilation> {
        if self.acquire_resources.is_some()
            != matches!(
                self.planner,
                Some(ProductionPlanner::ResourceAwareV1 | ProductionPlanner::ResourceReserveV1)
            )
        {
            return Err(invalid(
                "resource acquisition policy and compiler generation must agree",
            ));
        }
        if self.reserve_until_tick.is_some()
            != matches!(
                self.planner,
                Some(
                    ProductionPlanner::ConsumptionReserveV1 | ProductionPlanner::ResourceReserveV1
                )
            )
        {
            return Err(invalid(
                "production reserve horizon and compiler generation must agree",
            ));
        }
        match self.planner {
            None => self.compile_targets(
                snapshot,
                &self.quotas,
                self.quotas.keys().any(|item| is_carpentry_output(item)),
            ),
            Some(ProductionPlanner::ConsumptionAwareV1) => {
                production_consumption::compile(self, snapshot)
            }
            Some(ProductionPlanner::ConsumptionReserveV1) => {
                production_consumption::compile_reserve(self, snapshot)
            }
            Some(ProductionPlanner::ResourceAwareV1) => {
                production_resources::compile(self, snapshot)
            }
            Some(ProductionPlanner::ResourceReserveV1) => {
                production_resources::compile_reserve(self, snapshot)
            }
        }
    }

    /// Lower one bounded candidate while preserving every original terminal
    /// quota. Planning stock targets may include predicted consumption; they
    /// never replace the user's original objective or count as observed stock.
    fn compile_targets(
        &self,
        snapshot: &WorldSnapshot,
        targets: &BTreeMap<String, u32>,
        joint_staffing: bool,
    ) -> Result<ProductionCompilation> {
        let candidate = self.compile_candidate(snapshot, targets, joint_staffing, false)?;
        self.finish_candidate(snapshot, candidate)
    }

    /// Inspect the complete proposed material balance without inventing stock.
    /// An infeasible candidate is private diagnostic state and cannot be sealed
    /// or dispatched; only `finish_candidate` creates a production compilation.
    fn compile_candidate(
        &self,
        snapshot: &WorldSnapshot,
        targets: &BTreeMap<String, u32>,
        joint_staffing: bool,
        inspect_shortages: bool,
    ) -> Result<ProductionCandidate> {
        let evidence = dfmcp_world::PredicateEvidence::laboratory(snapshot)?;
        let snapshot = evidence.snapshot();
        let construction_model = effects::construction_material_model(snapshot)?;
        let provisions = effects::provisions_report(snapshot)?;
        let recipes = lab_recipes(provisions.is_some());
        let mut inventory = dfmcp_intent::InventoryStockpile::new();
        let ledger =
            effects::stock_ledger(snapshot).and_then(|id| snapshot.graph.entities.get(&id));
        let mut terminal = Vec::with_capacity(self.quotas.len());
        for (token, minimum) in &self.quotas {
            let field = production_stock_field(token)
                .ok_or_else(|| invalid("production quota escaped its closed model"))?;
            let held = ledger
                .and_then(|ledger| ledger.fields.get(field))
                .and_then(|fact| laboratory_fact_value(fact, snapshot.tick));
            let Some(Value::U64(held)) = held else {
                return Err(DfmcpError::new(
                    ErrorCode::PreconditionsFailed,
                    format!(
                        "production quota for {token} requires an established laboratory stock count in {field}"
                    ),
                ));
            };
            let count = u32::try_from(*held).map_err(|_| {
                DfmcpError::new(
                    ErrorCode::BudgetExceeded,
                    "observed production stock exceeds the compiler's exact u32 count bound",
                )
            })?;
            inventory.set_stock(token, count);
            let ledger = ledger.ok_or_else(|| {
                DfmcpError::new(
                    ErrorCode::PreconditionsFailed,
                    "production stock ledger is not established",
                )
            })?;
            terminal.push(Predicate::FieldCompare {
                entity_id: ledger.id,
                field: field.to_owned(),
                op: CompareOp::Ge,
                value: Value::U64(u64::from(*minimum)),
            });
        }
        let needs_wood = targets
            .iter()
            .any(|(item, target)| is_carpentry_output(item) && *target > inventory.get_stock(item));
        if needs_wood {
            let held = ledger.and_then(|record| {
                production_fact(record, effects::STOCK_WOOD_FIELD, snapshot.tick)
            });
            let Some(Value::U64(held)) = held else {
                return Err(production_setup_refusal(
                    "wooden furniture production requires a source-qualified stock.material.WOOD count; missing material is unknown, not zero",
                ));
            };
            inventory.set_stock(
                "WOOD",
                u32::try_from(*held).map_err(|_| {
                    DfmcpError::new(
                        ErrorCode::BudgetExceeded,
                        "observed wood exceeds the exact u32 production bound",
                    )
                })?,
            );
        }
        let needs_plants = provisions.is_some()
            && targets.iter().any(|(item, target)| {
                matches!(item.as_str(), "FOOD" | "DRINK") && *target > inventory.get_stock(item)
            });
        if needs_plants && let Some(report) = &provisions {
            inventory.set_stock(
                "PLANT",
                u32::try_from(report.available_plants).map_err(|_| {
                    DfmcpError::new(
                        ErrorCode::BudgetExceeded,
                        "observed plant ingredients exceed the exact u32 production bound",
                    )
                })?,
            );
        }
        let quotas: Vec<dfmcp_intent::ProductionQuota> = targets
            .iter()
            .map(|(item, minimum)| dfmcp_intent::ProductionQuota {
                item_token: item.clone(),
                minimum_stock: *minimum,
            })
            .collect();
        let mut plan = recipes.plan_quotas(
            &quotas,
            &inventory,
            dfmcp_intent::ProductionPlanningLimits::default(),
        )?;
        if plan.steps().is_empty() {
            return Err(DfmcpError::new(
                ErrorCode::InvalidIntent,
                "observed stock already meets every quota; nothing to produce",
            ));
        }
        // Existing physical work consumes service and raw inputs even when its
        // original request/action handle has retired.
        let workload = {
            let jobs: Vec<(&str, &str)> = plan
                .steps()
                .iter()
                .map(|step| (step.output_token.as_str(), step.job_token.as_str()))
                .collect();
            ProductionWorkload::capture(snapshot, &jobs)?
        };
        let mut observed_wood = inventory.get_stock("WOOD");
        if needs_wood && workload.reserved_wood_units() > 0 {
            let available = u64::from(observed_wood).saturating_sub(workload.reserved_wood_units());
            inventory.set_stock(
                "WOOD",
                u32::try_from(available).map_err(|_| {
                    invalid("conservative wood availability escaped its observed bound")
                })?,
            );
        }
        if needs_plants {
            let available = u64::from(inventory.get_stock("PLANT"))
                .saturating_sub(workload.reserved_plant_units());
            inventory.set_stock(
                "PLANT",
                u32::try_from(available).map_err(|_| {
                    invalid("conservative plant availability escaped its observed bound")
                })?,
            );
        }
        if (needs_wood && workload.reserved_wood_units() > 0)
            || (needs_plants && workload.reserved_plant_units() > 0)
        {
            plan = recipes.plan_quotas(
                &quotas,
                &inventory,
                dfmcp_intent::ProductionPlanningLimits::default(),
            )?;
        }
        let mut analysis = production_plan_analysis(&plan);
        if needs_wood {
            analysis["materials"] = json!({
                "WOOD": {
                    "observed_stock": observed_wood,
                    "reserved_for_existing_orders": workload.reserved_wood_units(),
                    "available_for_new_plan": inventory.get_stock("WOOD"),
                    "reservation_is_model_only": true,
                },
            });
        }
        annotate_production_provisions(
            &mut analysis,
            provisions.as_ref(),
            needs_plants,
            inventory.get_stock("PLANT"),
            workload.reserved_plant_units(),
        );
        if !plan.model_feasible() && construction_model.is_none() && !inspect_shortages {
            return Err(DfmcpError::new(
                ErrorCode::PreconditionsFailed,
                format!("production quotas are infeasible in the laboratory model: {analysis}"),
            ));
        }
        let jobs: Vec<(&str, &str)> = plan
            .steps()
            .iter()
            .map(|step| (step.output_token.as_str(), step.job_token.as_str()))
            .collect();
        let setup = match &self.prerequisites {
            Some(options) => compile_production_prerequisites(snapshot, &jobs, options)?,
            None => {
                // Preserve the existing no-setup contract and sealed actions.
                let blockers: Vec<String> = jobs
                    .iter()
                    .filter_map(|(output, job)| {
                        effects::work_order_blocker(snapshot, job)
                            .map(|why| format!("{output} ({job}): {why}"))
                    })
                    .collect();
                if !blockers.is_empty() {
                    return Err(DfmcpError::new(
                        ErrorCode::PreconditionsFailed,
                        format!(
                            "production cannot progress in the observed fortress: {}; supply explicit prerequisites to plan staffing or a workshop site",
                            blockers.join("; ")
                        ),
                    ));
                }
                if joint_staffing {
                    // Observed capacity is relevant even when the caller did
                    // not authorize changing it. This can add dependencies,
                    // but no labor or construction action is permitted.
                    compile_production_prerequisites(
                        snapshot,
                        &jobs,
                        &ProductionPrerequisites {
                            assign_labor: false,
                            workforce: None,
                            workshops: BTreeMap::new(),
                        },
                    )?
                } else {
                    ProductionSetup::default()
                }
            }
        };
        let mut setup_wood = 0u64;
        let mut material_feasible = plan.model_feasible();
        if let Some(model) = construction_model {
            // Determine the actual deduplicated setup before admitting any
            // material feasibility. Existing complete workshops cost nothing;
            // every new workshop and furniture item shares the same wood pool.
            let construction_wood = construction_setup_wood(snapshot, &setup)?;
            setup_wood = construction_wood;
            let needs_material = needs_wood || construction_wood > 0;
            if construction_wood > 0 && !needs_wood {
                let held = ledger.and_then(|record| {
                    production_fact(record, effects::STOCK_WOOD_FIELD, snapshot.tick)
                });
                let Some(Value::U64(held)) = held else {
                    return Err(production_setup_refusal(
                        "workshop construction requires a source-qualified stock.material.WOOD count; missing material is unknown, not zero",
                    ));
                };
                observed_wood = u32::try_from(*held).map_err(|_| {
                    DfmcpError::new(
                        ErrorCode::BudgetExceeded,
                        "observed workshop material exceeds the exact u32 production bound",
                    )
                })?;
            }
            let after_existing =
                u64::from(observed_wood).saturating_sub(workload.reserved_wood_units());
            let construction_fits = construction_wood <= after_existing;
            if needs_material {
                let for_production = after_existing.saturating_sub(construction_wood);
                inventory.set_stock(
                    "WOOD",
                    u32::try_from(for_production).map_err(|_| {
                        invalid("construction wood availability escaped its observed bound")
                    })?,
                );
                plan = recipes.plan_quotas(
                    &quotas,
                    &inventory,
                    dfmcp_intent::ProductionPlanningLimits::default(),
                )?;
            }
            analysis = production_plan_analysis(&plan);
            material_feasible = plan.model_feasible() && construction_fits;
            analysis["feasible"] = json!(material_feasible);
            analysis["construction_materials"] = json!({
                "model": model,
                "new_workshop_wood": construction_wood,
                "missing_workshop_wood": construction_wood.saturating_sub(after_existing),
                "existing_workshops_are_reused": true,
                "reservation_is_model_only": true,
            });
            if needs_material {
                analysis["materials"] = json!({
                    "WOOD": {
                        "observed_stock": observed_wood,
                        "reserved_for_existing_orders": workload.reserved_wood_units(),
                        "reserved_for_new_workshops": construction_wood,
                        "available_for_new_plan": inventory.get_stock("WOOD"),
                        "reservation_is_model_only": true,
                    },
                });
            }
            annotate_production_provisions(
                &mut analysis,
                provisions.as_ref(),
                needs_plants,
                inventory.get_stock("PLANT"),
                workload.reserved_plant_units(),
            );
            if !material_feasible && !inspect_shortages {
                return Err(production_setup_refusal(format!(
                    "production and workshop setup exceed the shared laboratory material supply: {analysis}"
                )));
            }
        }
        let resource_requirements = if inspect_shortages {
            production_resources::requirements(snapshot, &plan, &workload, setup_wood)?
        } else {
            Vec::new()
        };
        Ok(ProductionCandidate {
            plan,
            setup,
            workload,
            analysis,
            terminal: Predicate::All(terminal).normalized(),
            joint_staffing,
            material_feasible,
            provisions_model: provisions.is_some(),
            resource_requirements,
        })
    }

    /// Workshop/setup projection for original-room geometry and access checks.
    /// This validates the complete production candidate with its actual input
    /// shortage, but exposes only the already authorized setup actions for
    /// diagnostic inspection. The room compiler never dispatches this projection.
    pub(crate) fn room_resource_preflight_actions(
        &self,
        snapshot: &WorldSnapshot,
    ) -> Result<RoomProductionPreflight> {
        if !self.is_resource_aware() {
            return Err(invalid(
                "room resource preflight requires the resource-aware production generation",
            ));
        }
        let candidate = self.compile_candidate(snapshot, &self.quotas, true, true)?;
        let setup_actions = if candidate.setup.actions.is_empty() {
            Vec::new()
        } else {
            parse_steps(&Json::Array(candidate.setup.actions).to_string())?
        };
        Ok(RoomProductionPreflight {
            setup_actions,
            production_steps: candidate.plan.steps().len(),
        })
    }

    fn finish_candidate(
        &self,
        snapshot: &WorldSnapshot,
        candidate: ProductionCandidate,
    ) -> Result<ProductionCompilation> {
        let ProductionCandidate {
            plan,
            setup,
            workload,
            mut analysis,
            terminal,
            joint_staffing,
            material_feasible,
            provisions_model,
            ..
        } = candidate;
        if !material_feasible || !plan.model_feasible() {
            return Err(production_setup_refusal(
                "unfunded production demand is diagnostic only and cannot become an executable production stage",
            ));
        }
        let setup_count = setup.actions.len();
        let offset = u32::try_from(setup_count)
            .map_err(|_| invalid("production setup step index overflow"))?;
        let typed_orders = if self.orders.is_some() {
            let namespace = production_order_namespace(self, snapshot);
            // This is the complete closed laboratory input catalog. Generic
            // model inputs never silently acquire a material-field meaning.
            let bindings = BTreeMap::from([
                ("WOOD".to_owned(), "WOOD".to_owned()),
                ("PLANT".to_owned(), "PLANT".to_owned()),
            ]);
            let orders = plan.clone().into_requested_actions(namespace, &bindings)?;
            analysis["order_compiler"] = json!({
                "policy": PRODUCTION_ORDER_POLICY,
                "source_namespace": namespace.to_hex(),
                "source_anchor": {
                    "fortress_id": snapshot.fortress_id.get().to_string(),
                    "epoch": snapshot.cursor.epoch,
                    "sequence": snapshot.cursor.sequence,
                    "tick": snapshot.tick.0,
                    "state_hash": snapshot.state_hash.to_hex(),
                },
                "input_binding": "closed laboratory WOOD and PLANT material fields",
                "material_threshold": "per completed recipe batch",
                "dependencies": "verified action predecessors and exact named-order completion gates",
                "reserves_materials": false,
                "native_authority": false,
            });
            Some(orders)
        } else {
            None
        };
        let mut steps = setup.actions;
        let mut order_indices = BTreeMap::<String, u32>::new();
        let mut order_names = BTreeMap::<String, String>::new();
        for (index, step) in plan.steps().iter().enumerate() {
            let mut dependencies = setup
                .dependencies
                .get(&step.job_token)
                .cloned()
                .unwrap_or_default();
            let mut predecessor_names = Vec::new();
            if let Some(previous_jobs) = setup.serial_after.get(&step.job_token) {
                for previous_job in previous_jobs {
                    let previous = order_indices.get(previous_job).ok_or_else(|| {
                        invalid("production resource dependency does not precede its consumer")
                    })?;
                    dependencies.insert(*previous);
                    if typed_orders.is_some() {
                        predecessor_names.push(
                            order_names
                                .get(previous_job)
                                .ok_or_else(|| invalid("production predecessor name is missing"))?
                                .clone(),
                        );
                    }
                }
            }
            for dependency in &step.depends_on {
                let dependency = u32::try_from(*dependency)
                    .map_err(|_| invalid("production dependency step index overflow"))?;
                dependencies.insert(
                    dependency
                        .checked_add(offset)
                        .ok_or_else(|| invalid("production dependency step index overflow"))?,
                );
            }
            order_indices.insert(
                step.job_token.clone(),
                u32::try_from(steps.len())
                    .map_err(|_| invalid("production order step index overflow"))?,
            );
            let (order_name, conditions) = match &typed_orders {
                Some(orders) => {
                    let requested = orders
                        .get(index)
                        .ok_or_else(|| invalid("production order proposal is missing"))?;
                    let Action::CreateWorkOrder {
                        name,
                        job_token,
                        amount,
                        conditions,
                    } = &requested.action
                    else {
                        return Err(invalid("production proposal is not a work order"));
                    };
                    if job_token != &step.job_token
                        || *amount != step.batches
                        || requested
                            .depends_on
                            .iter()
                            .map(|n| *n as usize)
                            .collect::<Vec<_>>()
                            != step.depends_on
                    {
                        return Err(invalid(
                            "production proposal diverged from its analyzed model",
                        ));
                    }
                    let mut conditions = conditions.clone();
                    conditions.extend(
                        predecessor_names
                            .into_iter()
                            .map(|order_name| WorkOrderCondition::CompletedOrder { order_name }),
                    );
                    let Action::CreateWorkOrder { conditions, .. } = (Action::CreateWorkOrder {
                        name: name.clone(),
                        job_token: job_token.clone(),
                        amount: *amount,
                        conditions,
                    })
                    .normalized() else {
                        return Err(invalid(
                            "production condition normalization changed the action",
                        ));
                    };
                    effects::work_order_conditions_value(&conditions)?;
                    (
                        name.clone(),
                        conditions
                            .iter()
                            .map(work_order_condition_json)
                            .collect::<Vec<_>>(),
                    )
                }
                None => {
                    let mut conditions = vec![json!({
                        "kind": "item_count_below",
                        "item_token": step.output_token,
                        "threshold": step.inventory_threshold,
                    })];
                    if is_carpentry_output(&step.output_token) {
                        conditions.push(json!({
                            "kind": "material_available", "material_token": "WOOD", "minimum": 1,
                        }));
                    } else if provisions_model {
                        conditions.push(json!({
                            "kind": "material_available", "material_token": "PLANT", "minimum": 1,
                        }));
                    }
                    (
                        format!("{} for quota", step.output_token.to_lowercase()),
                        conditions,
                    )
                }
            };
            order_names.insert(step.job_token.clone(), order_name.clone());
            steps.push(json!({
                "action": {
                    "kind": "create_work_order",
                    "name": order_name,
                    "job_token": step.job_token,
                    "amount": step.batches,
                    "conditions": conditions,
                },
                "depends_on": dependencies,
            }));
        }
        let actions = Json::Array(steps).to_string();
        // The expanded program obeys the ordinary action parser's byte/step bounds.
        let parsed = parse_steps(&actions)?;
        if let Some(capacity) = workload.analysis() {
            analysis["capacity"] = capacity;
        }
        if self.prerequisites.is_some() {
            analysis["prerequisites"] = json!({
                "steps_added": setup_count,
                "workshops": setup.workshops,
                "staffing": setup.staffing,
                "selection_policy": "reuse eligible complete workshops; maximize distinct eligible living workers across workshop/labor families, minimize labor enables, then prefer known non-military, unknown, assigned workers and canonical per-family entity IDs",
                "scope": "reference laboratory only; generated setup requires its own action capabilities; jobs sharing a selected worker or workshop are serialized through completion dependencies",
            });
            analysis["required_action_capabilities"] = json!(
                parsed
                    .iter()
                    .map(|step| step.action.capability().as_str())
                    .collect::<BTreeSet<_>>()
            );
            if let Some(staffing) = &setup.setup_workforce {
                analysis["prerequisites"]["setup_workforce"] =
                    crate::project_staffing::report(staffing);
            }
        } else if joint_staffing {
            analysis["staffing"] = json!({
                "workers": setup.staffing,
                "workshops": setup.workshops,
                "selection_policy": "maximize distinct observed eligible workers across workshop/labor families, then military preference and canonical per-family entity IDs; serialize jobs sharing a worker or workshop",
                "setup_actions_authorized": false,
            });
        }
        Ok(ProductionCompilation {
            actions,
            analysis,
            terminal,
            workload,
            consumption_horizon: None,
            satisfied_goal_reserve_until: None,
            setup_workforce: setup.setup_workforce,
            acquisition: None,
        })
    }
}

/// Bind names to one exact canonical request and immutable source frontier.
/// Reconstructing an archived attempt uses the original source; continuation or
/// reviewed replan at another frontier gets new names without rewriting history.
fn production_order_namespace(request: &ProductionRequest, snapshot: &WorldSnapshot) -> Digest32 {
    let canonical = request.canonical_json();
    let mut bytes = b"dfmcp-laboratory-production-orders/1\0".to_vec();
    for value in [
        snapshot.fortress_id.get(),
        snapshot.cursor.epoch,
        snapshot.cursor.sequence,
        snapshot.tick.0,
    ] {
        bytes.extend_from_slice(&value.to_be_bytes());
    }
    bytes.extend_from_slice(snapshot.state_hash.as_bytes());
    bytes.extend_from_slice(&(canonical.len() as u64).to_be_bytes());
    bytes.extend_from_slice(canonical.as_bytes());
    Digest32::of_bytes(&bytes)
}

fn annotate_production_provisions(
    analysis: &mut Json,
    report: Option<&effects::ProvisionsReport>,
    needs_plants: bool,
    available_for_new_plan: u32,
    pending_plants: u64,
) {
    let Some(report) = report else { return };
    analysis["model"] = json!(
        "closed laboratory recipes: DRINK/FOOD yield 5 per PLANT ingredient; BED/DOOR/TABLE/CHAIR yield one item per WOOD log; each job shares finite completed workshops and living labor-enabled workers"
    );
    analysis["provisions_model"] = json!(report.model);
    if needs_plants {
        if analysis["materials"].is_null() {
            analysis["materials"] = json!({});
        }
        analysis["materials"]["PLANT"] = json!({
            "observed_stock": report.available_plants,
            "reserved_for_existing_orders": pending_plants,
            "available_for_new_plan": available_for_new_plan,
            "reservation_is_model_only": true,
            "input_rule": "one shared PLANT ingredient per completed brewing or cooking batch; pending physical orders are budgeted before all new FOOD and DRINK quotas jointly",
        });
    }
}

fn production_plan_analysis(plan: &dfmcp_intent::ProductionPlan) -> Json {
    json!({
        "model": "closed laboratory recipes: DRINK/FOOD yield 5 without modeled inputs; BED/DOOR/TABLE/CHAIR yield one item per WOOD log; each job shares finite completed workshops and living labor-enabled workers",
        "feasible": plan.model_feasible(),
        "requirements": plan.requirements().iter().map(|r| json!({
            "item": r.item_token, "minimum_stock": r.minimum_stock, "stock": r.stock_units,
            "planned": r.planned_units, "missing": r.missing_units,
            "consumed_units": r.consumed_units,
        })).collect::<Vec<_>>(),
        "shortages": plan.shortages().iter().map(|s| json!({
            "item": s.item_token, "required": s.required_units, "stock": s.stock_units, "missing": s.missing_units,
        })).collect::<Vec<_>>(),
    })
}

#[derive(Default)]
struct ProductionSetup {
    actions: Vec<Json>,
    dependencies: BTreeMap<String, BTreeSet<u32>>,
    serial_after: BTreeMap<String, BTreeSet<String>>,
    workshops: Vec<Json>,
    staffing: Vec<Json>,
    setup_workforce: Option<dfmcp_intent::workforce_planning::ProjectSetupStaffing>,
}

fn construction_setup_wood(snapshot: &WorldSnapshot, setup: &ProductionSetup) -> Result<u64> {
    if setup.actions.is_empty() {
        return Ok(0);
    }
    let actions = parse_steps(&Json::Array(setup.actions.clone()).to_string())?;
    let mut total = 0u64;
    for requested in &actions {
        if let Some(cost) = effects::construction_wood_cost(snapshot, &requested.action)? {
            total = total.checked_add(cost).ok_or_else(|| {
                DfmcpError::new(
                    ErrorCode::BudgetExceeded,
                    "workshop construction material budget overflow",
                )
            })?;
        }
    }
    Ok(total)
}

fn production_fact<'a>(entity: &'a EntityRecord, field: &str, tick: GameTick) -> Option<&'a Value> {
    entity
        .fields
        .get(field)
        .and_then(|fact| laboratory_fact_value(fact, tick))
}

fn production_regions_overlap(left: MapCuboid, right: MapCuboid) -> bool {
    left.min.x <= right.max.x
        && left.max.x >= right.min.x
        && left.min.y <= right.max.y
        && left.max.y >= right.min.y
        && left.min.z <= right.max.z
        && left.max.z >= right.min.z
}

fn production_site_halo(area: MapCuboid) -> Result<MapCuboid> {
    let lower = |value: i32| {
        value
            .checked_sub(1)
            .ok_or_else(|| invalid("production site cannot represent its safety halo"))
    };
    let upper = |value: i32| {
        value
            .checked_add(1)
            .ok_or_else(|| invalid("production site cannot represent its safety halo"))
    };
    MapCuboid::new(
        MapCoord::new(lower(area.min.x)?, lower(area.min.y)?, lower(area.min.z)?),
        MapCoord::new(upper(area.max.x)?, upper(area.max.y)?, upper(area.max.z)?),
    )
}

fn production_setup_refusal(message: impl Into<String>) -> DfmcpError {
    DfmcpError::new(ErrorCode::PreconditionsFailed, message)
}

/// Return whether the qualified site needs excavation before construction.
fn production_site_requires_mining(
    snapshot: &WorldSnapshot,
    site: &ProductionWorkshopSite,
) -> Result<bool> {
    let mut needs_mining = false;
    let released: BTreeSet<EntityId> = effects::construction_material_report(snapshot)?
        .into_iter()
        .flat_map(|report| report.allocations)
        .filter(|allocation| allocation.state == "released")
        .map(|allocation| allocation.building)
        .collect();
    for at in region_tiles(site.footprint) {
        match (snapshot.tile_code_at(at), site.preparation) {
            (Some(tile_codes::FLOOR), _) => {}
            (Some(tile_codes::SOLID_WALL), Some(WorkshopSitePreparation::MineRockV1)) => {
                needs_mining = true;
            }
            _ => {
                return Err(production_setup_refusal(format!(
                    "workshop site requires established floor, or ordinary rock with preparation=mine_rock_v1, at {at:?}"
                )));
            }
        }
        let below_z =
            at.z.checked_sub(1)
                .ok_or_else(|| invalid("production site cannot represent its support level"))?;
        let below = MapCoord::new(at.x, at.y, below_z);
        if !matches!(
            snapshot.tile_code_at(below),
            Some(
                tile_codes::SOLID_WALL
                    | tile_codes::FLOOR
                    | tile_codes::STAIR
                    | tile_codes::RAMP
                    | tile_codes::FORTIFICATION
            )
        ) {
            return Err(production_setup_refusal(format!(
                "production workshop requires established support below {at:?}"
            )));
        }
    }
    // A caller-provided site is a constraint, not evidence of safety.
    for at in region_tiles(production_site_halo(site.footprint)?) {
        match snapshot.tile_code_at(at) {
            Some(
                tile_codes::OPEN_SPACE
                | tile_codes::FLOOR
                | tile_codes::SOLID_WALL
                | tile_codes::STAIR
                | tile_codes::RAMP
                | tile_codes::FORTIFICATION
                | tile_codes::TREE,
            ) => {}
            _ => {
                return Err(production_setup_refusal(format!(
                    "production workshop safety halo is unobserved, hazardous or unsupported at {at:?}"
                )));
            }
        }
    }
    for building in snapshot
        .graph
        .entities
        .values()
        .filter(|entity| entity.kind == EntityKind::Building)
    {
        // Only a validated released material receipt establishes that a
        // cancelled economy workshop no longer occupies this original site.
        if released.contains(&building.id) {
            continue;
        }
        let (Some(Value::Coord(min)), Some(Value::Coord(max))) = (
            production_fact(building, "footprint_min", snapshot.tick),
            production_fact(building, "footprint_max", snapshot.tick),
        ) else {
            return Err(production_setup_refusal(format!(
                "building {} has unknown footprint; production cannot establish an unoccupied site",
                building.id.get()
            )));
        };
        let footprint = MapCuboid::new(*min, *max).map_err(|_| {
            production_setup_refusal("an existing building has noncanonical footprint bounds")
        })?;
        if production_regions_overlap(footprint, site.footprint) {
            return Err(production_setup_refusal(format!(
                "production workshop site overlaps existing building {}",
                building.id.get()
            )));
        }
    }
    if needs_mining
        && i64::from(site.footprint.max.x) - i64::from(site.footprint.min.x) >= 7
        && i64::from(site.footprint.max.y) - i64::from(site.footprint.min.y) >= 7
    {
        return Err(production_setup_refusal(
            "workshop excavation exceeds the supported clear span",
        ));
    }
    Ok(needs_mining)
}

/// Prefer explicit non-membership to unavailable membership, and unavailable
/// membership to a known assignment. Absence is never reported as non-membership.
fn production_military_rank(unit: &EntityRecord, tick: GameTick) -> u8 {
    match production_fact(unit, effects::SQUAD_FIELD, tick) {
        Some(Value::Null) => 0,
        Some(Value::Entity(_) | Value::U64(_)) => 2,
        _ => 1,
    }
}

/// Bounded shared staffing, preserving the established one/two-job tie-breaks.
fn select_production_workers<'a>(
    tick: GameTick,
    living: &[&'a EntityRecord],
    fields: &[&str],
    assign_labor: bool,
) -> Result<Vec<&'a EntityRecord>> {
    production_staffing::select(tick, living, fields, assign_labor)
}

fn ready_production_workshop<'a>(
    snapshot: &'a WorldSnapshot,
    workshop: &str,
) -> Option<&'a EntityRecord> {
    snapshot.graph.entities.values().find(|building| {
        building.kind == EntityKind::Building
            && production_fact(building, "building_kind", snapshot.tick)
                == Some(&Value::Text(workshop.to_owned()))
            && production_fact(building, effects::CONSTRUCTION_STAGE_FIELD, snapshot.tick)
                == Some(&Value::Text(effects::STAGE_COMPLETE.to_owned()))
    })
}

fn compile_production_prerequisites(
    snapshot: &WorldSnapshot,
    jobs: &[(&str, &str)],
    options: &ProductionPrerequisites,
) -> Result<ProductionSetup> {
    if snapshot.graph.entities.len() > MAX_PRODUCTION_SETUP_ENTITIES
        || jobs.len() > MAX_PRODUCTION_JOBS
    {
        return Err(DfmcpError::new(
            ErrorCode::BudgetExceeded,
            "production setup exceeds its complete entity or job bound",
        ));
    }
    let mut requirements = Vec::with_capacity(jobs.len());
    for (output, job) in jobs {
        let (workshop, labor) = effects::work_order_requirements(job)
            .ok_or_else(|| invalid("production setup escaped the closed recipe model"))?;
        requirements.push((*output, *job, workshop, format!("labor.{labor}"), labor));
    }
    let living: Vec<&EntityRecord> = snapshot
        .graph
        .entities
        .values()
        .filter(|unit| {
            unit.kind == EntityKind::Unit
                && production_fact(unit, "alive", snapshot.tick) == Some(&Value::Bool(true))
        })
        .collect();
    // One selected workshop can service only one output of its family at a
    // time. Select labor jointly for those actual concurrent capacity slots,
    // not separately for every output that will be serialized on one slot.
    // First-appearance ordering preserves historical FOOD/DRINK tie-breaks.
    let mut families = Vec::new();
    let mut fields = Vec::new();
    let mut family_for_job = Vec::with_capacity(requirements.len());
    for (_, _, workshop, field, labor) in &requirements {
        let family = (*workshop, *labor);
        let index = match families.iter().position(|candidate| *candidate == family) {
            Some(index) => index,
            None => {
                let index = families.len();
                families.push(family);
                fields.push(field.as_str());
                index
            }
        };
        family_for_job.push(index);
    }
    let workers = select_production_workers(snapshot.tick, &living, &fields, options.assign_labor)?;
    let mut worker_jobs = BTreeMap::<EntityId, String>::new();
    let mut workshop_jobs = BTreeMap::<String, String>::new();
    let mut labor_actions = BTreeMap::<(EntityId, String), u32>::new();
    let mut workshop_actions = BTreeMap::<String, u32>::new();
    let mut setup = ProductionSetup::default();
    // Bind the site and its terrain once for every missing facility, including
    // sites shared by multiple recipes. Existing complete workshops take priority.
    let mut missing_sites = BTreeMap::new();
    for (output, _, workshop, _, _) in &requirements {
        if !missing_sites.contains_key(*workshop)
            && ready_production_workshop(snapshot, workshop).is_none()
        {
            let site = options.workshops.get(*workshop).ok_or_else(|| {
                production_setup_refusal(format!(
                    "{output} requires {workshop}; supply its explicit prerequisites.workshops site"
                ))
            })?;
            missing_sites.insert(
                *workshop,
                (site, production_site_requires_mining(snapshot, site)?),
            );
        }
    }
    let mut mining_dependency = None;
    let mut construction_dependency = None;
    if options.workforce.is_some() {
        use dfmcp_intent::workforce_planning::{ProjectSetupLabor, ProjectSetupStaffing};
        let mut required = Vec::new();
        if missing_sites.values().any(|(_, mine)| *mine) {
            required.push(ProjectSetupLabor::Mining);
        }
        if !missing_sites.is_empty() {
            required.push(ProjectSetupLabor::Construction);
        }
        let staffing = ProjectSetupStaffing::plan(snapshot, &required, options.assign_labor)?;
        for requested in &staffing.actions {
            setup
                .actions
                .push(crate::project_staffing::action_json(requested)?);
        }
        mining_dependency =
            crate::project_staffing::dependency(&staffing, ProjectSetupLabor::Mining);
        construction_dependency =
            crate::project_staffing::dependency(&staffing, ProjectSetupLabor::Construction);
        setup.setup_workforce = Some(staffing);
    }
    for ((_, job, workshop, field, labor), family) in requirements.iter().zip(family_for_job) {
        let worker = workers
            .get(family)
            .copied()
            .ok_or_else(|| invalid("production staffing lost a selected capacity family"))?;
        let mut dependencies = BTreeSet::new();
        let already_enabled =
            production_fact(worker, field, snapshot.tick) == Some(&Value::Bool(true));
        let labor_action = if already_enabled {
            None
        } else if let Some(index) = labor_actions.get(&(worker.id, (*labor).to_owned())) {
            dependencies.insert(*index);
            Some(*index)
        } else {
            // The default inverse disables this same labor. It is an exact
            // restoration only because the eligible prior value is false.
            if production_fact(worker, field, snapshot.tick) != Some(&Value::Bool(false)) {
                return Err(production_setup_refusal(
                    "production staffing requires an established disabled labor for compensation",
                ));
            }
            let index = u32::try_from(setup.actions.len())
                .map_err(|_| invalid("production setup step index overflow"))?;
            setup.actions.push(json!({
                "action": {
                    "kind": "set_labor",
                    "units": [worker.id.get().to_string()],
                    "labor": labor,
                    "enabled": true,
                },
                "depends_on": [],
            }));
            dependencies.insert(index);
            labor_actions.insert((worker.id, (*labor).to_owned()), index);
            Some(index)
        };
        let previous_job = worker_jobs.insert(worker.id, (*job).to_owned());
        if let Some(previous_job) = &previous_job {
            // Completion proof for the earlier order releases this worker.
            // The ordinary planner also offsets the later obligation by the
            // predecessor's horizon, so queue time cannot consume its own.
            setup
                .serial_after
                .entry((*job).to_owned())
                .or_default()
                .insert(previous_job.clone());
        }
        // This plan selects one canonical existing or newly built workshop
        // for each recipe family. Its finite slot is shared across outputs,
        // independently of how many eligible workers the roster contains.
        let previous_workshop_job = workshop_jobs.insert((*workshop).to_owned(), (*job).to_owned());
        if let Some(previous) = &previous_workshop_job {
            setup
                .serial_after
                .entry((*job).to_owned())
                .or_default()
                .insert(previous.clone());
        }
        setup.staffing.push(json!({
            "job_token": job,
            "labor": labor,
            "unit": worker.id.get().to_string(),
            "evidence": if already_enabled { "observed" } else { "planned" },
            "action_index": labor_action,
            "reused_across_jobs": previous_job.is_some(),
            "serial_after_job": previous_job,
            "serial_after_workshop_job": previous_workshop_job,
            "prior_labor": match production_fact(worker, field, snapshot.tick) {
                Some(Value::Bool(true)) => "enabled",
                Some(Value::Bool(false)) => "disabled",
                _ => "unknown",
            },
            "military_assignment": match production_military_rank(worker, snapshot.tick) {
                0 => "unassigned",
                2 => "assigned",
                _ => "unknown",
            },
        }));
        let ready = ready_production_workshop(snapshot, workshop);
        if let Some(building) = ready {
            setup.workshops.push(json!({
                "job_token": job,
                "building": workshop,
                "evidence": "observed",
                "entity_id": building.id.get().to_string(),
                "action_index": null,
            }));
        } else {
            let (site, needs_mining) = missing_sites
                .get(*workshop)
                .ok_or_else(|| invalid("production setup lost its qualified workshop site"))?;
            let index = if let Some(index) = workshop_actions.get(*workshop) {
                *index
            } else {
                let mut build_dependencies: Vec<_> = construction_dependency.into_iter().collect();
                if *needs_mining {
                    let dig = u32::try_from(setup.actions.len())
                        .map_err(|_| invalid("production mining step index overflow"))?;
                    setup.actions.push(json!({
                        "action":{"kind":"designate_dig","mode":"mine",
                            "min":[site.footprint.min.x,site.footprint.min.y,site.footprint.min.z],
                            "max":[site.footprint.max.x,site.footprint.max.y,site.footprint.max.z]},
                        "depends_on":mining_dependency.into_iter().collect::<Vec<_>>(),
                    }));
                    build_dependencies.push(dig);
                }
                let index = u32::try_from(setup.actions.len())
                    .map_err(|_| invalid("production setup step index overflow"))?;
                setup.actions.push(json!({
                    "action": {
                        "kind": "build",
                        "building": workshop,
                        "location": [site.location.x, site.location.y, site.location.z],
                        "min": [site.footprint.min.x, site.footprint.min.y, site.footprint.min.z],
                        "max": [site.footprint.max.x, site.footprint.max.y, site.footprint.max.z],
                    },
                    "depends_on": build_dependencies,
                }));
                workshop_actions.insert((*workshop).to_owned(), index);
                index
            };
            dependencies.insert(index);
            setup.workshops.push(json!({
                "job_token": job,
                "building": workshop,
                "evidence": "planned",
                "entity_id": null,
                "action_index": index,
                "location": [site.location.x, site.location.y, site.location.z],
                "min": [site.footprint.min.x, site.footprint.min.y, site.footprint.min.z],
                "max": [site.footprint.max.x, site.footprint.max.y, site.footprint.max.z],
            }));
        }
        setup.dependencies.insert((*job).to_owned(), dependencies);
    }
    Ok(setup)
}

/// The complete bounded production model before material admission. Its
/// diagnostic demand and schedule may motivate acquisition, never authorize it.
struct ProductionCandidate {
    plan: dfmcp_intent::ProductionPlan,
    setup: ProductionSetup,
    workload: ProductionWorkload,
    analysis: Json,
    terminal: Predicate,
    joint_staffing: bool,
    material_feasible: bool,
    provisions_model: bool,
    resource_requirements: Vec<production_resources::ResourceRequirement>,
}

/// Diagnostic downstream shape only; no unfunded order or item identity is
/// created. The room uses this count to bound its complete deferred program.
pub(crate) struct RoomProductionPreflight {
    pub(crate) setup_actions: Vec<RequestedAction>,
    pub(crate) production_steps: usize,
}

pub(crate) struct ProductionCompilation {
    pub(crate) actions: String,
    pub(crate) analysis: Json,
    pub(crate) terminal: Predicate,
    workload: ProductionWorkload,
    consumption_horizon: Option<u64>,
    // Only newly executable reserve requests whose exact original goal is
    // already true need the typed admission rule. Earlier valid plans retain
    // their original summary and prepared seal.
    satisfied_goal_reserve_until: Option<GameTick>,
    setup_workforce: Option<dfmcp_intent::workforce_planning::ProjectSetupStaffing>,
    // Only the resource-aware compiler can install this exact harvest stage.
    // Its guards and compensation are not representable in the public action
    // string and must survive binding before ordinary StaticPlanner sealing.
    acquisition: Option<dfmcp_intent::ResourceAcquisitionPlan>,
}

impl ProductionCompilation {
    /// The core's exact finite-resource stage, including qualified guards and
    /// compensation. A composing room uses its actual material-stock terminal;
    /// downstream production identities cannot exist before the next review.
    pub(crate) fn acquisition_stage(&self) -> Option<&dfmcp_intent::ResourceAcquisitionPlan> {
        self.acquisition.as_ref()
    }

    /// Bind the queued-service allowance to actual sealed step identities.
    /// Call before preparing the intent; changing a deadline changes its seal.
    /// This only describes a reference-model allowance, never future proof or
    /// permission to dispatch existing or new work.
    pub(crate) fn apply_capacity_horizon(&self, intent: &mut dfmcp_intent::Intent) -> Result<()> {
        let mut proposed = intent.clone();
        if let Some(acquisition) = &self.acquisition {
            if proposed.anchor != acquisition.source_anchor
                || proposed.terminal_condition != self.terminal
                || proposed.requested_actions != parse_steps(&self.actions)?
                || self.consumption_horizon.is_some()
                || self.setup_workforce.is_some()
                || proposed.constraints.iter().any(|constraint| {
                    matches!(
                        constraint,
                        dfmcp_intent::Constraint::LaboratoryProductionReserveUntil(_)
                            | dfmcp_intent::Constraint::LaboratoryResourceProductionReserveUntil(_)
                    )
                })
            {
                return Err(invalid(
                    "resource acquisition stage belongs to a different source, goal or action program",
                ));
            }
            // Preserve each original per-action guard, compensation and any
            // explicit obligation. Ordinary preparation adds mandatory harvest
            // identity/conservation proof and the shared-workforce deadline.
            proposed.requested_actions = acquisition.requested_actions.clone();
            if let Some(until) = self.satisfied_goal_reserve_until {
                proposed.constraints.push(
                    dfmcp_intent::Constraint::LaboratoryResourceProductionReserveUntil(until),
                );
            }
            *intent = proposed;
            return Ok(());
        }
        if self.satisfied_goal_reserve_until.is_some()
            && proposed.terminal_condition != self.terminal
        {
            return Err(invalid(
                "reserve admission belongs to a different original terminal goal",
            ));
        }
        if proposed.constraints.iter().any(|constraint| {
            matches!(
                constraint,
                dfmcp_intent::Constraint::LaboratoryProductionReserveUntil(_)
                    | dfmcp_intent::Constraint::LaboratoryResourceProductionReserveUntil(_)
            )
        }) {
            return Err(invalid(
                "production horizon binding already carries a reserve admission marker",
            ));
        }
        let has_site_mining = proposed
            .requested_actions
            .iter()
            .any(|step| matches!(step.action, Action::DesignateDig { .. }));
        if has_site_mining && proposed.requested_actions != parse_steps(&self.actions)? {
            return Err(invalid(
                "workshop excavation must belong to the reviewed production program",
            ));
        }
        match self.consumption_horizon {
            Some(horizon) => {
                self.workload
                    .apply_complete_horizon(&self.actions, &mut proposed, horizon)?
            }
            None => self.workload.apply_horizon(&self.actions, &mut proposed)?,
        }
        if let Some(until) = self.satisfied_goal_reserve_until {
            proposed
                .constraints
                .push(dfmcp_intent::Constraint::LaboratoryProductionReserveUntil(
                    until,
                ));
        }
        if let Some(staffing) = &self.setup_workforce {
            crate::project_staffing::bind_actions(staffing, &mut proposed)?;
        }
        // A deferred designation runs only on the same eligible terrain classes
        // reviewed for mine_rock_v1. Generic Mine also supports stairs and ramps.
        if has_site_mining {
            for step in &mut proposed.requested_actions {
                let Action::DesignateDig {
                    area,
                    mode: DigMode::Mine,
                } = step.action
                else {
                    continue;
                };
                if validate_region(area)? > MAX_PRODUCTION_WORKSHOP_TILES {
                    return Err(invalid(
                        "workshop excavation guard exceeds its bounded site",
                    ));
                }
                let cells = region_tiles(area)
                    .map(|at| {
                        let cell = MapCuboid { min: at, max: at };
                        Predicate::Any(vec![
                            Predicate::RegionTerrain {
                                area: cell,
                                tile_code: tile_codes::SOLID_WALL,
                            },
                            Predicate::RegionTerrain {
                                area: cell,
                                tile_code: tile_codes::FLOOR,
                            },
                        ])
                    })
                    .collect();
                step.preconditions.push(Predicate::All(cells).normalized());
            }
        }
        *intent = proposed;
        Ok(())
    }
}

/// A pure snapshot can recommend protection, but never establish a stable
/// clear interval. The server replaces these diagnostics with its owned monitor.
fn civilian_alert(snapshot: &WorldSnapshot, _units: &[&EntityRecord]) -> Vec<Json> {
    let Some(burrow) = snapshot
        .graph
        .entities
        .values()
        .find(|record| record.kind.as_str() == EntityKind::Burrow.as_str())
        .map(|record| record.id)
    else {
        return Vec::new();
    };
    let Ok(census) = dfmcp_world::laboratory_civilian_census(snapshot, burrow) else {
        return Vec::new();
    };
    if census.civilians.is_empty() {
        return Vec::new();
    }
    if census.threat == dfmcp_world::LaboratoryThreatAssessment::Clear {
        if census.protected != dfmcp_world::PredicateTruth::True {
            return Vec::new();
        }
        return vec![json!({
            "domain":"civilian_safety", "alert":"civilian_recovery", "severity":"medium",
            "finding":"this snapshot is clear, but a stable owned observation interval is required before reviewing civilian release",
            "release_ready":false,
        })];
    }
    if census.protection_complete == dfmcp_world::PredicateTruth::True {
        return Vec::new();
    }
    let mut alert = json!({
        "domain":"civilian_safety", "alert":"civilian_lockdown", "severity":"high",
        "finding":"a threat is present or its absence is unproven; retain or establish civilian protection",
        "release_ready":false,
    });
    if census.complete_civilian_roster && census.civilians.len() <= 64 && census.burrow.is_some() {
        alert["remedy"] = if snapshot.paused {
            json!({"tool":"fortress.plan", "arguments":{"actions":json!({
                "workflow":"civilian_protection_v1", "burrow":burrow.to_string(),
                "civilians":census.civilians.iter().map(|identity| identity.id.to_string()).collect::<Vec<_>>()
            }).to_string()}, "requires":"configure_logistics"})
        } else {
            json!({"tool":"fortress.plan", "arguments":{"paused_target":true}, "requires":"control_clock"})
        };
    }
    vec![alert]
}

/// Original goal truth with the exact reference identities required for proof.
///
/// Field predicates cannot express canonical entity generations. Exact-item
/// goals additionally establish original identity and reciprocal custody before
/// publishing True; historical matching fields alone are not that proof.
pub(crate) fn plan_goal_truth(
    snapshot: &WorldSnapshot,
    plan: &PreparedPlan,
) -> Result<dfmcp_world::PredicateTruth> {
    let evidence = dfmcp_world::PredicateEvidence::laboratory(snapshot)?;
    let truth = evidence.evaluate(&plan.terminal_condition)?;
    if truth == dfmcp_world::PredicateTruth::True {
        let provisions = effects::provisions_report(snapshot)?;
        for step in &plan.steps {
            let original_order = effects::created_entity_id(&step.idempotency_key, 0);
            if provisions.is_some() && snapshot.graph.entities.contains_key(&original_order) {
                // Current stock can satisfy the goal before the original
                // reserve order finishes, or before a deferred order starts.
                // Validate retained identity without conflating stock truth
                // with the independent action proof and quiescence checks.
                effects::validate_provisions_identity(snapshot, original_order, &step.action)?;
            }
            if matches!(step.action, Action::HarvestResource { .. }) {
                // The planner adds the original ledger identity to the step's
                // mandatory proof after the raw-action goal is constructed.
                let bound_truth =
                    evidence.evaluate(&Predicate::All(step.postconditions.clone()).normalized())?;
                if bound_truth != dfmcp_world::PredicateTruth::True {
                    return Ok(bound_truth);
                }
                effects::validate_harvest_completion(snapshot, original_order, &step.action)?;
            }
            if matches!(step.action, Action::Build { .. }) {
                effects::validate_construction_material_completion(
                    snapshot,
                    effects::created_entity_id(&step.idempotency_key, 0),
                    &step.action,
                )?;
            }
            if let Action::PlaceFurniture {
                kind,
                item,
                location,
            } = &step.action
            {
                effects::validate_furniture_completion(
                    snapshot,
                    effects::created_entity_id(&step.idempotency_key, 0),
                    *kind,
                    *item,
                    *location,
                )?;
            }
        }
        // A continuation can retain an installed furnishing without dispatching
        // another placement action. Its mandatory terminal bindings still need
        // exact generation and reciprocal custody evidence.
        effects::validate_furniture_goal(snapshot, &plan.terminal_condition)?;
    }
    Ok(truth)
}

/// Sealed actions and the exact predicates required to prove their effects.
pub(crate) fn plan_steps_json(plan: &PreparedPlan) -> Json {
    Json::Array(
        plan.steps
            .iter()
            .map(|step| {
                let creates = matches!(
                    step.action,
                    Action::DesignateDig { .. }
                        | Action::Build { .. }
                        | Action::PlaceFurniture { .. }
                        | Action::CreateWorkOrder { .. }
                        | Action::HarvestResource { .. }
                )
                .then(|| effects::created_entity_id(&step.idempotency_key, 0).get().to_string());
                let mut row = json!({
                    "step": step.id.get(),
                    "kind": action_kind(&step.action),
                    "capability": step.required_capability.as_str(),
                    "risk": step.risk.as_str(),
                    "depends_on": step.depends_on.iter().map(|id| id.get()).collect::<Vec<_>>(),
                    "creates_entity_id": creates,
                    "postconditions": step.postconditions.iter().map(predicate_json).collect::<Vec<_>>(),
                    "obligation": step.obligation.as_ref().map(|obligation| json!({
                        "terminal": predicate_json(&obligation.terminal),
                        "deadline_tick": obligation.deadline_tick.0,
                        "poll_interval_ticks": obligation.poll_interval_ticks,
                        "stable_observations": obligation.stable_for_observations,
                    })),
                    "compensable": step.compensation.is_some(),
                });
                if !step.preconditions.is_empty() {
                    row["preconditions"] =
                        Json::Array(step.preconditions.iter().map(predicate_json).collect());
                }
                if let Action::CreateWorkOrder { conditions, .. } = &step.action {
                    row["conditions"] = Json::Array(conditions.iter().map(work_order_condition_json).collect());
                }
                if let Action::PlaceFurniture { kind, item, location } = &step.action {
                    row["furniture"] = json!(kind.item_token());
                    row["source_item"] = json!(item.get().to_string());
                    row["location"] = json!([location.x, location.y, location.z]);
                }
                if let Action::HarvestResource { source, source_generation, resource, amount } = &step.action {
                    row["source_entity_id"] = json!(source.to_string());
                    row["source_generation"] = json!(source_generation);
                    row["resource"] = json!(resource.as_str());
                    row["amount"] = json!(amount);
                    row["required_labor"] = json!(resource.labor());
                }
                row
            })
            .collect(),
    )
}

/// Most active-work entries and units a briefing lists explicitly.
const MAX_BRIEFING_ITEMS: usize = 16;

fn text_field<'a>(entity: &'a EntityRecord, name: &str, source_tick: GameTick) -> Option<&'a str> {
    match entity
        .fields
        .get(name)
        .filter(|fact| fact.observed_at <= source_tick)
        .and_then(Fact::known_value)
    {
        Some(Value::Text(value)) => Some(value),
        _ => None,
    }
}

/// A bounded situational briefing of the whole laboratory world: entity counts
/// by kind (complete), active work with progress, and the dwarves. Lists are
/// capped and say how many were omitted; counts are always complete.
pub(crate) fn briefing(snapshot: &WorldSnapshot) -> Json {
    let workforce = workforce_json(snapshot);
    let finite_workforce = matches!(&workforce, Ok(Some(_)));
    let mut counts: BTreeMap<&str, u64> = BTreeMap::new();
    for entity in snapshot.graph.entities.values() {
        *counts.entry(entity.kind.as_str()).or_insert(0) += 1;
    }
    let active: Vec<&EntityRecord> = snapshot
        .graph
        .entities
        .values()
        .filter(|entity| {
            matches!(
                text_field(entity, effects::STATUS_FIELD, snapshot.tick),
                Some(effects::STATUS_ACTIVE)
            ) || matches!(
                text_field(entity, effects::CONSTRUCTION_STAGE_FIELD, snapshot.tick),
                Some(effects::STAGE_PLANNED | effects::STAGE_UNDER_CONSTRUCTION)
            )
        })
        .collect();
    let active_work: Vec<Json> = active
        .iter()
        .take(MAX_BRIEFING_ITEMS)
        .map(|entity| {
            let progress: BTreeMap<String, Json> = [
                effects::TILES_REMAINING_FIELD,
                effects::AMOUNT_REMAINING_FIELD,
                effects::CONSTRUCTION_STAGE_FIELD,
                "progress_ticks",
                "required_ticks",
            ]
            .iter()
            .copied()
            .chain(["work_ticks"].into_iter().filter(|_| finite_workforce))
            .filter_map(|name| {
                entity.fields.get(name).map(|fact| {
                    (
                        name.to_owned(),
                        crate::observation_projection::fact_value(fact, snapshot.tick),
                    )
                })
            })
            .collect();
            json!({
                "entity_id": entity.id.get().to_string(),
                "kind": entity.kind.as_str(),
                "label": entity.label,
                "progress": progress,
            })
        })
        .collect();
    let units: Vec<&EntityRecord> = snapshot
        .graph
        .entities
        .values()
        .filter(|entity| entity.kind == EntityKind::Unit)
        .collect();
    let dwarves: Vec<Json> = units
        .iter()
        .take(MAX_BRIEFING_ITEMS)
        .map(|unit| {
            let labors: Vec<&str> = unit
                .fields
                .iter()
                .filter(|(name, fact)| {
                    name.starts_with(effects::LABOR_FIELD_PREFIX)
                        && fact.observed_at <= snapshot.tick
                        && fact.known_value() == Some(&Value::Bool(true))
                })
                .map(|(name, _)| &name[effects::LABOR_FIELD_PREFIX.len()..])
                .collect();
            json!({
                "entity_id": unit.id.get().to_string(),
                "name": unit.label,
                "profession": text_field(unit, "profession", snapshot.tick),
                "enabled_labors": labors,
                "squad": unit.fields.get(effects::SQUAD_FIELD).map(|fact| crate::observation_projection::fact_value(fact, snapshot.tick)),
            })
        })
        .collect();
    let mut view = json!({
        "counts_by_kind": counts,
        "terrain_chunks_observed": snapshot.graph.chunks.len(),
        "active_work": active_work,
        "active_work_omitted": active.len().saturating_sub(MAX_BRIEFING_ITEMS),
        "dwarves": dwarves,
        "dwarves_omitted": units.len().saturating_sub(MAX_BRIEFING_ITEMS),
        "drill_down": "fortress.query with {\"mode\":\"entities\",\"kind\":...} or {\"mode\":\"terrain\",...}",
    });
    match workforce {
        Ok(Some(report)) => view["workforce"] = report,
        Ok(None) => {}
        Err(error) => {
            view["workforce"] = json!({
                "available": false,
                "epistemic_state": "unknown",
                "evidence_scope": "laboratory_reference_world",
                "source_anchor": crate::observation_projection::anchor_json(&snapshot.anchor()),
                "reason": {"code": error.code.as_str(), "message": error.message},
            });
        }
    }
    match construction_material_json(snapshot) {
        Ok(Some(report)) => view["construction_materials"] = report,
        Ok(None) => {}
        Err(error) => {
            view["construction_materials"] = json!({
                "available": false,
                "epistemic_state": "unknown",
                "evidence_scope": "laboratory_reference_world",
                "source_anchor": crate::observation_projection::anchor_json(&snapshot.anchor()),
                "reason": {"code": error.code.as_str(), "message": error.message},
            });
        }
    }
    match provisions_json(snapshot) {
        Ok(Some(report)) => view["provisions"] = report,
        Ok(None) => {}
        Err(error) => {
            view["provisions"] = json!({
                "available": false,
                "epistemic_state": "unknown",
                "evidence_scope": "laboratory_reference_world",
                "source_anchor": crate::observation_projection::anchor_json(&snapshot.anchor()),
                "reason": {"code": error.code.as_str(), "message": error.message},
            });
        }
    }
    match harvest_json(snapshot) {
        Ok(Some(report)) => view["harvesting"] = report,
        Ok(None) => {}
        Err(error) => {
            view["harvesting"] = json!({
                "available": false,
                "epistemic_state": "unknown",
                "evidence_scope": "laboratory_reference_world",
                "source_anchor": crate::observation_projection::anchor_json(&snapshot.anchor()),
                "reason": {"code": error.code.as_str(), "message": error.message},
            });
        }
    }
    view
}

/// A page always names exactly one collection of a profiled observation.
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ObservationSection {
    Entities,
    Relations,
    Chunks,
    Events,
}

impl ObservationSection {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Entities => "entities",
            Self::Relations => "relations",
            Self::Chunks => "chunks",
            Self::Events => "events",
        }
    }

    const fn domain(self) -> &'static str {
        match self {
            Self::Entities => "laboratory.entity_records",
            Self::Relations => "laboratory.relation_records",
            Self::Chunks => "laboratory.chunk_records",
            Self::Events => "laboratory.retained_event_records",
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "domain", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum LexicalCorpus {
    Entities {
        #[serde(skip_serializing_if = "Option::is_none")]
        kind: Option<String>,
    },
    Events {
        #[serde(skip_serializing_if = "Option::is_none")]
        kind: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        from_tick: Option<u64>,
        #[serde(skip_serializing_if = "Option::is_none")]
        through_tick: Option<u64>,
    },
}

impl LexicalCorpus {
    pub(crate) fn selection(&self) -> dfmcp_world::search::SearchCorpus<'_> {
        use dfmcp_world::search::SearchCorpus;
        match self {
            Self::Entities { kind } => SearchCorpus::Entities {
                kind: kind.as_deref(),
            },
            Self::Events {
                kind,
                from_tick,
                through_tick,
            } => SearchCorpus::Events {
                kind: kind.as_deref(),
                from_tick: *from_tick,
                through_tick: *through_tick,
            },
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
enum QuerySpec {
    Observation {
        completeness_profile: String,
        section: Option<ObservationSection>,
        limit: Option<usize>,
        offset: Option<usize>,
    },
    Entities {
        kind: Option<String>,
        limit: Option<usize>,
        offset: Option<usize>,
        /// Row filter: `{"field","op","value"}`, `{"all":[..]}`, `{"any":[..]}`
        /// or `{"not":{..}}`; unknown or absent facts never match.
        #[serde(rename = "where")]
        filter: Option<Json>,
    },
    /// Walkability route between two tiles (six-neighbour, observed dry
    /// floors and complementary stairs; no digging, ramps or hidden tiles).
    Path {
        from: [i32; 3],
        to: [i32; 3],
    },
    /// Ranked lexical search over entity labels, kinds and field values.
    Search {
        text: String,
        corpus: Option<LexicalCorpus>,
        limit: Option<usize>,
        continuation: Option<String>,
    },
    Terrain {
        min: [i32; 3],
        max: [i32; 3],
    },
}

/// Answer the structured laboratory query modes. `raw` is either the bare
/// word `entities` or a closed JSON object naming one of the query modes.
pub(crate) fn query(snapshot: &WorldSnapshot, raw: &str) -> Result<Json> {
    query_for_session(snapshot, raw, SessionId::NIL)
}

pub(crate) fn query_for_session(
    snapshot: &WorldSnapshot,
    raw: &str,
    session: SessionId,
) -> Result<Json> {
    if raw.len() > MAX_QUERY_JSON_BYTES {
        return Err(DfmcpError::new(
            ErrorCode::BudgetExceeded,
            "query specification exceeds its byte bound",
        ));
    }
    let spec = if raw == "entities" {
        QuerySpec::Entities {
            kind: None,
            limit: None,
            offset: None,
            filter: None,
        }
    } else {
        serde_json::from_str(raw).map_err(|error| {
            invalid(format!(
                "query mode must be \"summary\", \"entities\", or a JSON object with mode entities|observation|terrain|search|path: {error}"
            ))
        })?
    };
    match spec {
        QuerySpec::Entities {
            kind,
            limit,
            offset,
            filter,
        } => {
            let predicate = filter
                .as_ref()
                .map(|raw| filter_predicate(raw, 0))
                .transpose()?;
            entities_page(
                snapshot,
                kind.as_deref(),
                limit,
                offset,
                predicate.as_ref(),
                filter.as_ref(),
            )
        }
        QuerySpec::Observation {
            completeness_profile,
            section,
            limit,
            offset,
        } => observation_page(snapshot, &completeness_profile, section, limit, offset),
        QuerySpec::Search {
            text,
            corpus,
            limit,
            continuation,
        } => search(snapshot, session, &text, limit, continuation.as_deref(), corpus.as_ref()),
        QuerySpec::Path { from, to } => path(snapshot, from, to),
        QuerySpec::Terrain { min, max } => terrain(snapshot, coord(min), coord(max)),
    }
}

/// Most nested filter levels.
const MAX_FILTER_DEPTH: usize = 6;
/// Most children of one `all`/`any` filter.
const MAX_FILTER_CHILDREN: usize = 16;

fn filter_value(raw: &Json) -> Result<Value> {
    Ok(match raw {
        Json::Bool(value) => Value::Bool(*value),
        Json::String(text) if text.len() <= MAX_NAME_BYTES => Value::Text(text.clone()),
        Json::Number(number) => match (number.as_u64(), number.as_i64()) {
            (Some(value), _) => Value::U64(value),
            (None, Some(value)) => Value::I64(value),
            _ => return Err(invalid("filter numbers must be integers")),
        },
        _ => {
            return Err(invalid(
                "filter values are booleans, integers or short strings",
            ));
        }
    })
}

/// Compile a row filter into a predicate whose entity references stand for
/// the row (`EntityId::NIL`).
pub(crate) fn filter_predicate(raw: &Json, depth: usize) -> Result<Predicate> {
    if depth > MAX_FILTER_DEPTH {
        return Err(invalid("filter nesting exceeds its bound"));
    }
    let children = |items: &Json| -> Result<Vec<Predicate>> {
        let items = items
            .as_array()
            .filter(|items| !items.is_empty() && items.len() <= MAX_FILTER_CHILDREN)
            .ok_or_else(|| invalid(format!("all/any take 1..={MAX_FILTER_CHILDREN} filters")))?;
        items
            .iter()
            .map(|item| filter_predicate(item, depth + 1))
            .collect()
    };
    let object = raw
        .as_object()
        .ok_or_else(|| invalid("a filter is a JSON object"))?;
    match (object.get("all"), object.get("any"), object.get("not")) {
        (Some(items), None, None) if object.len() == 1 => {
            return Ok(Predicate::All(children(items)?));
        }
        (None, Some(items), None) if object.len() == 1 => {
            return Ok(Predicate::Any(children(items)?));
        }
        (None, None, Some(inner)) if object.len() == 1 => {
            return Ok(Predicate::Not(Box::new(filter_predicate(
                inner,
                depth + 1,
            )?)));
        }
        _ => {}
    }
    let field = object
        .get("field")
        .and_then(Json::as_str)
        .filter(|field| !field.is_empty() && field.len() <= MAX_NAME_BYTES)
        .ok_or_else(|| invalid("a comparison filter names a field"))?;
    let op = match object.get("op").and_then(Json::as_str).unwrap_or("eq") {
        "eq" => CompareOp::Eq,
        "ne" => CompareOp::Ne,
        "lt" => CompareOp::Lt,
        "le" => CompareOp::Le,
        "gt" => CompareOp::Gt,
        "ge" => CompareOp::Ge,
        other => {
            return Err(invalid(format!(
                "unknown filter op {other:?}; use eq|ne|lt|le|gt|ge"
            )));
        }
    };
    let value = filter_value(
        object
            .get("value")
            .ok_or_else(|| invalid("a comparison filter carries a value"))?,
    )?;
    if object
        .keys()
        .any(|key| !matches!(key.as_str(), "field" | "op" | "value"))
    {
        return Err(invalid("a comparison filter has only field, op and value"));
    }
    Ok(Predicate::FieldCompare {
        entity_id: EntityId::NIL,
        field: field.to_owned(),
        op,
        value,
    })
}

/// Largest x/y margin around a path query's endpoints.
const PATH_MARGIN: i32 = 8;
/// Most path points returned.
const MAX_PATH_POINTS: usize = 64;
/// Largest coordinate magnitude a path endpoint may name.
const MAX_PATH_COORDINATE: u32 = 1 << 20;

fn path(snapshot: &WorldSnapshot, from: [i32; 3], to: [i32; 3]) -> Result<Json> {
    use dfmcp_world::map_region::{Cell, MapRegion, Region, Shape, Tile};
    // The bounded route region is the endpoints' bounding box plus a margin; z gets
    // a one-level margin so a single-level route does not sit on the region boundary.
    if from
        .iter()
        .chain(&to)
        .any(|c| c.unsigned_abs() > MAX_PATH_COORDINATE)
    {
        return Err(invalid(format!(
            "path coordinates are bounded by +/-{MAX_PATH_COORDINATE}"
        )));
    }
    let margin = [PATH_MARGIN, PATH_MARGIN, 1];
    let origin: [i32; 3] = std::array::from_fn(|axis| from[axis].min(to[axis]) - margin[axis]);
    let mut size = [0_u32; 3];
    for axis in 0..3 {
        let extent = i64::from(from[axis].max(to[axis])) + i64::from(margin[axis])
            - i64::from(origin[axis])
            + 1;
        size[axis] = u32::try_from(extent)
            .map_err(|_| invalid("path endpoints are too far apart for one bounded route query"))?;
    }
    // Region coordinates are local: the lab map may use negative world coordinates.
    let region = Region {
        origin: [0, 0, 0],
        size,
    };
    let volume = region
        .volume()
        .map_err(|_| invalid("path endpoints are too far apart for one bounded route query"))?;
    let world = |local: [u32; 3]| -> [i32; 3] {
        std::array::from_fn(|axis| origin[axis].saturating_add_unsigned(local[axis]))
    };
    let mut cells = Vec::with_capacity(volume);
    for index in 0..volume {
        let Some(local) = region.position(index) else {
            return Err(invalid("path region indexing failed"));
        };
        let [x, y, z] = world(local);
        cells.push(match snapshot.tile_code_at(MapCoord::new(x, y, z)) {
            None => Cell::Hidden,
            Some(code) => {
                let shape = match code {
                    tile_codes::FLOOR => Shape::Floor,
                    tile_codes::SOLID_WALL | tile_codes::MAGMA_WALL => Shape::Wall,
                    tile_codes::OPEN_SPACE | tile_codes::CHASM => Shape::Empty,
                    tile_codes::STAIR => Shape::StairUpDown,
                    tile_codes::RAMP => Shape::Ramp,
                    _ => Shape::Other,
                };
                Cell::Visible(Tile {
                    native_tiletype: code,
                    shape,
                    liquid_depth: 0,
                    magma: code == tile_codes::MAGMA_WALL,
                    traffic: 0,
                    dig_designation: 0,
                    building_occupancy: 0,
                    unit_occupancy: 0,
                    walkable_region: u32::from(matches!(shape, Shape::Floor | Shape::StairUpDown)),
                    temperature_1: 0,
                    temperature_2: 0,
                })
            }
        });
    }
    let map = MapRegion { region, cells };
    let local =
        |c: [i32; 3]| -> [u32; 3] { std::array::from_fn(|axis| c[axis].abs_diff(origin[axis])) };
    let route = map
        .route(
            local(from),
            local(to),
            dfmcp_world::map_region::MAX_ROUTE_WORK,
        )
        .map_err(|error| invalid(format!("path query failed: {error:?}")))?;
    let reachable = !route.path.is_empty();
    // An unobserved tile can only open a route if some walkable tile could step into
    // it: horizontally always, vertically only through a stair-like shape.
    let borders_unobserved = (0..volume).any(|index| {
        let (Some(Cell::Visible(tile)), Some(position)) =
            (map.cells.get(index), region.position(index))
        else {
            return false;
        };
        if !map.candidate(index) {
            return false;
        }
        (0..3).any(|axis| {
            [false, true].into_iter().any(|increase| {
                if axis == 2
                    && !(if increase {
                        tile.shape.up()
                    } else {
                        tile.shape.down()
                    })
                {
                    return false;
                }
                let mut next = position;
                let moved = if increase {
                    next[axis].checked_add(1)
                } else {
                    next[axis].checked_sub(1)
                };
                moved.is_some_and(|value| {
                    next[axis] = value;
                    region
                        .index(next)
                        .is_some_and(|n| matches!(map.cells.get(n), Some(Cell::Hidden)))
                })
            })
        })
    });
    let certified = reachable
        || route.endpoint_excluded
        || !(route.touched_region_boundary || borders_unobserved);
    Ok(json!({
        "mode": "path",
        "from": from,
        "to": to,
        "reachable": reachable,
        "endpoint_not_walkable": route.endpoint_excluded,
        "path_length": route.path.len().saturating_sub(1),
        "path": route.path.iter().take(MAX_PATH_POINTS).map(|p| world(*p)).collect::<Vec<_>>(),
        "path_truncated": route.path.len() > MAX_PATH_POINTS,
        "visited_tiles": route.visited_tiles,
        "policy": dfmcp_world::map_region::ROUTE_POLICY,
        "region": {"origin": origin, "size": size},
        "touched_region_boundary": route.touched_region_boundary,
        "borders_unobserved_tiles": borders_unobserved,
        "epistemic_state": if certified { "certified_derived" } else { "unknown" },
        "note": if certified {
            "derived from observed terrain under the stated walking policy"
        } else {
            "no route inside the bounded, observed region; a route outside it or through unobserved tiles is not ruled out"
        },
    }))
}

fn search(
    snapshot: &WorldSnapshot,
    session: SessionId,
    text: &str,
    limit: Option<usize>,
    continuation: Option<&str>,
    corpus: Option<&LexicalCorpus>,
) -> Result<Json> {
    let limit = limit.unwrap_or(10);
    if limit == 0
        || limit > MAX_ENTITY_PAGE
        || text.trim().is_empty()
        || text.len() > MAX_NAME_BYTES
    {
        return Err(invalid(format!(
            "search needs non-empty text of at most {MAX_NAME_BYTES} bytes and a limit of 1..={MAX_ENTITY_PAGE}"
        )));
    }
    use dfmcp_world::search::{SearchCorpus, search_snapshot_corpus_page};
    let selection = corpus.map_or(SearchCorpus::All, LexicalCorpus::selection);
    let page = search_snapshot_corpus_page(snapshot, session, text, limit, continuation, selection)?;
    Ok(search_page_json(snapshot, text, limit, corpus, &page))
}

/// Render only a selected complete prefix of an already evaluated ranking.
pub(crate) fn search_page_json(
    snapshot: &WorldSnapshot,
    text: &str,
    limit: usize,
    corpus: Option<&LexicalCorpus>,
    page: &dfmcp_world::search::SnapshotSearchPage,
) -> Json {
    let next = page.continuation.as_ref().map(|token| {
        let mut request = json!({
            "mode":"search", "text":text, "limit":limit,
            "at":snapshot.state_hash.to_hex(), "continuation":token
        });
        if let Some(corpus) = corpus {
            request["corpus"] = json!(corpus);
        }
        request
    });
    let complete_page = page.offset == 0 && next.is_none();
    json!({
        "mode": "search",
        "text": text,
        "corpus": corpus,
        "indexed_documents": page.indexed_documents,
        "matched": page.matched,
        "offset": page.offset,
        "returned": page.hits.len(),
        "truncated": next.is_some(),
        "continuation": next,
        "eligible_as_mutation_evidence": false,
        "epistemic_state": "certified_derived",
        "ranking": "lexical (BM25-style) over eligible entity facts, labels, kinds and retained events; ties by document identity",
        "observation_coverage": {
            "status": if complete_page { "complete_for_named_projection" } else { "partial" },
            "complete_domains": if complete_page { vec!["laboratory.lexical_matches"] } else { vec![] },
            "partial_domains": if complete_page { vec![] } else { vec!["laboratory.lexical_matches"] },
            "scope": "indexed text from eligible entity fields and retained events through the selected tick",
            "absence_proof_scope": [],
            "continuation": next,
        },
        "hits": page.hits.iter().map(|hit| json!({
            "generation": hit.entity_id.and_then(|id| snapshot.graph.entities.get(&id)).map(|entity| entity.generation),
            "revision": hit.entity_id.and_then(|id| snapshot.graph.entities.get(&id)).map(|entity| entity.revision),
            "event_tick": hit.event_id.and_then(|id| snapshot.graph.events.get(&id)).map(|event| event.tick.0),
            "matched_terms": hit.matched_terms,
            "entity_id": hit.entity_id.map(|id| id.get().to_string()),
            "event_id": hit.event_id.map(|id| id.get().to_string()),
            "title": hit.title,
            "snippet": hit.snippet,
            "score_micros": hit.score_micros,
        })).collect::<Vec<_>>(),
    })
}

fn entities_page(
    snapshot: &WorldSnapshot,
    kind: Option<&str>,
    limit: Option<usize>,
    offset: Option<usize>,
    filter: Option<&Predicate>,
    raw_filter: Option<&Json>,
) -> Result<Json> {
    let limit = limit.unwrap_or(25);
    if limit == 0 || limit > MAX_ENTITY_PAGE {
        return Err(invalid(format!(
            "entity page limit must be 1..={MAX_ENTITY_PAGE}"
        )));
    }
    let offset = offset.unwrap_or(0);
    let mut matching = Vec::new();
    let mut unknown_filter_rows = 0usize;
    for entity in snapshot
        .graph
        .entities
        .values()
        .filter(|entity| kind.is_none_or(|kind| entity.kind.as_str() == kind))
    {
        let truth = filter.map_or(dfmcp_world::PredicateTruth::True, |predicate| {
            dfmcp_world::evaluate_truth_for(snapshot, entity.id, predicate)
        });
        match truth {
            dfmcp_world::PredicateTruth::True => matching.push(entity),
            dfmcp_world::PredicateTruth::False => {}
            dfmcp_world::PredicateTruth::Unknown => unknown_filter_rows += 1,
        }
    }
    if offset > matching.len() {
        return Err(DfmcpError::new(
            ErrorCode::CursorGap,
            "entity page offset is beyond the result",
        ));
    }
    let rows: Vec<Json> = matching
        .iter()
        .skip(offset)
        .take(limit)
        .map(|entity| crate::observation_projection::entity_json(entity, snapshot.tick))
        .collect();
    let end = offset + rows.len();
    let page_complete = offset == 0 && end == matching.len();
    let complete_domain = page_complete && unknown_filter_rows == 0;
    let domain = json!({"domain": "laboratory.entities", "kind": kind, "where": raw_filter});
    let mut query = json!({"mode": "entities", "limit": limit, "offset": offset,
        "at": snapshot.state_hash.to_hex()});
    if let Some(kind) = kind {
        query["kind"] = json!(kind);
    }
    if let Some(filter) = raw_filter {
        query["where"] = filter.clone();
    }
    let continuation = (end < matching.len()).then(|| {
        let mut next = query.clone();
        next["offset"] = json!(end);
        next
    });
    Ok(json!({
        "mode": "entities",
        "kind": kind,
        "filtered": filter.is_some(),
        "total": matching.len(),
        "offset": offset,
        "returned": rows.len(),
        "next_offset": (end < matching.len()).then_some(end),
        "truncated": !page_complete,
        "source_complete": true,
        "unknown_filter_rows": unknown_filter_rows,
        "complete_domain": complete_domain,
        "absence_proven": matching.is_empty() && complete_domain,
        "query": query,
        "continuation": continuation,
        "observation_coverage": {
            "status": if complete_domain { "complete_for_named_projection" } else { "partial" },
            "complete_domains": if complete_domain { vec![domain.clone()] } else { vec![] },
            "partial_domains": if complete_domain { vec![] } else { vec![domain.clone()] },
            "source_complete": true,
            "page_complete": page_complete,
            "unknown_filter_rows": unknown_filter_rows,
            "absence_proof_scope": if complete_domain { vec![domain] } else { vec![] },
            "continuation": continuation,
        },
        "rows": rows,
    }))
}

/// Render a bounded page from an immutable typed profile. The canonical
/// envelope and the source snapshot have separate hashes. Only the source
/// hash is a retained history address and may appear in a continuation.
fn observation_page(
    snapshot: &WorldSnapshot,
    profile: &str,
    section: Option<ObservationSection>,
    limit: Option<usize>,
    offset: Option<usize>,
) -> Result<Json> {
    use crate::observation_projection::{
        anchor_json, entity_json, fact_value, presence_json, value_presence,
    };
    use dfmcp_world::{CompletenessProfile, ProfiledSnapshot, ProjectionProvenance};

    let profile = CompletenessProfile::parse(profile)?;
    let section = section.unwrap_or(ObservationSection::Entities);
    let limit = limit.unwrap_or(25);
    if limit == 0 || limit > MAX_ENTITY_PAGE {
        return Err(invalid(format!(
            "observation page limit must be 1..={MAX_ENTITY_PAGE}"
        )));
    }
    let offset = offset.unwrap_or(0);
    let provenance = ProjectionProvenance {
        source_schema: "dfmcp-world-snapshot-v1".to_owned(),
        source_manifest: dfmcp_core::Digest32::of_bytes(
            b"dfmcp.lab-observation-source/1;schema=dfmcp-world-snapshot-v1;engine=dfmcp_intent::effects;scope=process-local-reference",
        ),
    };
    let projected = ProfiledSnapshot::project(snapshot, profile, provenance, BTreeMap::new())?;
    let graph = &projected.snapshot().graph;
    let included = match section {
        ObservationSection::Entities | ObservationSection::Relations => true,
        ObservationSection::Chunks => profile.includes_map_chunks(),
        ObservationSection::Events => profile.includes_events(),
    };
    let (total, source_total) = match section {
        ObservationSection::Entities => (graph.entities.len(), snapshot.graph.entities.len()),
        ObservationSection::Relations => (graph.edges.len(), snapshot.graph.edges.len()),
        ObservationSection::Chunks => (graph.chunks.len(), snapshot.graph.chunks.len()),
        ObservationSection::Events => (
            graph.events.values().filter(|event| event.tick <= snapshot.tick).count(),
            snapshot.graph.events.len(),
        ),
    };
    let future_event_records = if matches!(section, ObservationSection::Events) {
        graph.events.len().saturating_sub(total)
    } else {
        0
    };
    if offset > total {
        return Err(DfmcpError::new(
            ErrorCode::CursorGap,
            "observation page offset is beyond the selected profile section",
        ));
    }
    let rows: Vec<Json> = match section {
        ObservationSection::Entities => graph.entities.values().skip(offset).take(limit)
            .map(|entity| entity_json(entity, snapshot.tick)).collect(),
        ObservationSection::Relations => graph.edges.values().skip(offset).take(limit).map(|edge| {
            json!({
                "edge_id": edge.id.to_string(), "revision": edge.revision, "kind": edge.kind.as_str(),
                "from": edge.from.to_string(), "to": edge.to.to_string(),
                "fields": edge.fields.iter().map(|(name, fact)| (name.clone(), fact_value(fact, snapshot.tick)))
                    .collect::<BTreeMap<_, _>>(),
                "field_presence": edge.fields.iter().map(|(name, fact)| (name.clone(), presence_json(fact, snapshot.tick)))
                    .collect::<BTreeMap<_, _>>(),
            })
        }).collect(),
        ObservationSection::Chunks => graph.chunks.values().skip(offset).take(limit).map(|chunk| {
            json!({
                "coord": [chunk.coord.x, chunk.coord.y, chunk.coord.z],
                "revision": chunk.revision, "width": chunk.width, "height": chunk.height,
                "chunk_hash": chunk.compute_hash().to_hex(),
                "terrain_runs": chunk.terrain_runs.iter().map(|run| {
                    json!({"tile_code": run.tile_code, "length": run.length})
                }).collect::<Vec<_>>(),
                "sparse_overlays": chunk.sparse_overlays.iter().map(|(at, fields)| (at.to_string(),
                    json!({
                        "fields": fields.iter().map(|(name, value)| (name.clone(), value_json(value)))
                            .collect::<BTreeMap<_, _>>(),
                        "field_presence": fields.iter().map(|(name, value)| (name.clone(), value_presence(value)))
                            .collect::<BTreeMap<_, _>>(),
                    })
                )).collect::<BTreeMap<_, _>>(),
            })
        }).collect(),
        ObservationSection::Events => graph.events.values()
            .filter(|event| event.tick <= snapshot.tick).skip(offset).take(limit).map(|event| {
            json!({
                "event_id": event.id.to_string(), "tick": event.tick.0, "kind": event.kind.as_str(),
                "subject": event.subject.map(|id| id.to_string()), "summary": event.summary,
                "fields": event.fields.iter().map(|(name, value)| (name.clone(), value_json(value)))
                    .collect::<BTreeMap<_, _>>(),
                "field_presence": event.fields.iter().map(|(name, value)| (name.clone(), value_presence(value)))
                    .collect::<BTreeMap<_, _>>(),
            })
        }).collect(),
    };
    let end = offset + rows.len();
    let page_complete = offset == 0 && end == total;
    let source_complete = included && future_event_records == 0;
    let complete_domain = source_complete && page_complete;
    let domain = json!({
        "domain": section.domain(), "scope": "record_membership",
        "completeness_profile": profile.as_str(), "section": section.as_str(),
    });
    let query = json!({
        "mode": "observation", "completeness_profile": profile.as_str(), "section": section.as_str(),
        "limit": limit, "offset": offset, "at": snapshot.state_hash.to_hex(),
    });
    let continuation = (included && end < total).then(|| {
        let mut next = query.clone();
        next["offset"] = json!(end);
        next
    });
    let mut omitted_domains = if included {
        vec![]
    } else {
        vec![
            json!({"domain": section.domain(), "reason": "excluded_by_completeness_profile",
            "completeness_profile": profile.as_str()}),
        ]
    };
    if future_event_records > 0 {
        omitted_domains.push(json!({
            "domain": section.domain(), "reason": "event_tick_after_selected_source",
            "records": future_event_records, "source_game_tick": snapshot.tick.0,
        }));
    }
    Ok(json!({
        "mode": "observation", "completeness_profile": profile.as_str(), "section": section.as_str(),
        "anchor": anchor_json(&projected.source_anchor()),
        "source_anchor": anchor_json(&projected.source_anchor()),
        "projected_anchor": anchor_json(&projected.snapshot().anchor()),
        "profile_digest": projected.digest().to_hex(),
        "provenance": {
            "source_schema": projected.provenance().source_schema,
            "source_manifest": projected.provenance().source_manifest.to_hex(),
            "source": "process_local_laboratory_snapshot",
        },
        "rendering": {
            "format": "bounded_json_records", "canonical_envelope": false,
            "binary_payloads": "length_summary_with_explicit_omission",
            "field_knowledge": "consult_each_field_presence",
            "action_authority": "a profile does not authorize an action",
        },
        "included_sections": {
            "entities": true, "relations": true,
            "chunks": profile.includes_map_chunks(), "events": profile.includes_events(),
        },
        "section_included": included, "source_total": source_total, "total": total,
        "offset": offset, "returned": rows.len(), "next_offset": (included && end < total).then_some(end),
        "source_complete": source_complete, "complete_domain": complete_domain,
        "absence_proven": complete_domain && total == 0,
        "truncated": !complete_domain,
        "query": query, "continuation": continuation, "rows": rows,
        "observation_coverage": {
            "status": if complete_domain { "complete_for_named_projection" } else { "partial" },
            "anchor": anchor_json(&projected.source_anchor()),
            "complete_domains": if complete_domain { vec![domain.clone()] } else { vec![] },
            "partial_domains": if !complete_domain && included { vec![domain.clone()] } else { vec![] },
            "omitted_domains": omitted_domains, "page_complete": included && page_complete,
            "absence_proof_scope": if complete_domain { vec![domain] } else { vec![] },
            "continuation": continuation,
        },
    }))
}

fn terrain(snapshot: &WorldSnapshot, min: MapCoord, max: MapCoord) -> Result<Json> {
    let area = MapCuboid::new(min, max)?;
    let tiles = validate_region(area)?;
    if tiles > MAX_TERRAIN_QUERY_TILES {
        return Err(DfmcpError::new(
            ErrorCode::BudgetExceeded,
            format!("terrain queries cover at most {MAX_TERRAIN_QUERY_TILES} tiles"),
        ));
    }
    let mut counts: BTreeMap<&str, u64> = BTreeMap::new();
    let mut levels = Vec::new();
    for z in area.min.z..=area.max.z {
        let mut rows = Vec::new();
        for y in area.min.y..=area.max.y {
            let row: String = (area.min.x..=area.max.x)
                .map(|x| {
                    let code = snapshot.tile_code_at(MapCoord::new(x, y, z));
                    *counts.entry(code.map_or("unknown", tile_name)).or_insert(0) += 1;
                    tile_glyph(code)
                })
                .collect();
            rows.push(row);
        }
        levels.push(json!({"z": z, "rows": rows}));
    }
    Ok(json!({
        "mode": "terrain",
        "min": [min.x, min.y, min.z],
        "max": [max.x, max.y, max.z],
        "legend": {"#": "wall", ".": "floor", " ": "open_space", "X": "stair", "^": "ramp",
                    "~": "magma", "_": "chasm", "T": "tree", "%": "fortification", "?": "unobserved"},
        "row_order": "y ascending; each row is x ascending",
        "counts": counts,
        "levels": levels,
    }))
}

#[cfg(test)]
#[path = "production_prerequisite_tests.rs"]
mod production_prerequisite_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starter_fortress_has_rock_a_hall_and_named_entities() -> Result<()> {
        let snapshot = scenario_snapshot("starter_fortress", FortressId::new(3), true)?;
        assert!(snapshot.hash_is_valid());
        assert_eq!(
            snapshot.tile_code_at(MapCoord::new(9, 2, starter::LEVEL_Z)),
            Some(tile_codes::FLOOR)
        );
        assert_eq!(
            snapshot.tile_code_at(MapCoord::new(10, 2, starter::LEVEL_Z)),
            Some(tile_codes::SOLID_WALL)
        );
        assert_eq!(
            snapshot.tile_code_at(MapCoord::new(-16, -16, starter::LEVEL_Z)),
            Some(tile_codes::SOLID_WALL)
        );
        assert_eq!(
            snapshot.tile_code_at(MapCoord::new(0, 0, 9)),
            Some(tile_codes::SOLID_WALL)
        );
        assert_eq!(snapshot.tile_code_at(MapCoord::new(0, 0, 12)), None);
        assert_eq!(snapshot.graph.entities.len(), 14);
        assert!(scenario_snapshot("moon_base", FortressId::new(3), true).is_err());
        Ok(())
    }

    #[test]
    fn action_requests_are_closed_bounded_and_typed() -> Result<()> {
        let steps = parse_steps(
            r#"[{"action":{"kind":"designate_dig","min":[0,3,10],"max":[4,5,10],"mode":"mine"}},
                {"action":{"kind":"build","building":"workshop:Still","location":[2,4,10],"min":[1,3,10],"max":[3,5,10]},"depends_on":[0]},
                {"action":{"kind":"set_labor","units":["1001"],"labor":"BREW","enabled":true}}]"#,
        )?;
        assert_eq!(steps.len(), 3);
        assert_eq!(steps[1].depends_on, vec![0]);
        for bad in [
            r#"[]"#,
            r#"[{"action":{"kind":"designate_dig","min":[0,0,0],"max":[1,1,0],"mode":"mine","extra":1}}]"#,
            r#"[{"action":{"kind":"designate_dig","min":[0,0,0],"max":[1,1,0],"mode":"blast"}}]"#,
            r#"[{"action":{"kind":"set_labor","units":["01"],"labor":"MINE","enabled":true}}]"#,
            r#"[{"action":{"kind":"set_labor","units":[],"labor":"MINE","enabled":true}}]"#,
            r#"[{"action":{"kind":"build","building":"spaceship","location":[0,0,0],"min":[0,0,0],"max":[0,0,0]}}]"#,
            r#"[{"action":{"kind":"extension"}}]"#,
            r#"[{"action":{"kind":"pause","paused":true},"note":"x"}]"#,
        ] {
            assert!(parse_steps(bad).is_err(), "{bad}");
        }
        Ok(())
    }

    #[test]
    fn setter_guard_requests_lower_exact_typed_predicates_and_preserve_omission() -> Result<()> {
        let action = json!({"kind":"set_labor","units":["1001"],"labor":"MINE","enabled":true});
        let legacy = parse_steps(&json!([{"action":action}]).to_string())?;
        let explicit_empty =
            parse_steps(&json!([{"action":action,"preconditions":[]}]).to_string())?;
        assert_eq!(legacy, explicit_empty);
        let parsed = parse_steps(&json!([{
            "action":action,
            "preconditions":[{"kind":"all","args":[
                {"kind":"edge_exists","edge_id":EdgeId::new(30).to_string(),"edge_kind":"assigned_to"},
                {"kind":"not","arg":{"kind":"edge_exists","edge_id":EdgeId::new(31).to_string()}},
                {"kind":"entity_quantity","entity_kind":"unit","filter_field":"alive",
                 "filter_value":{"type":"bool","value":true},"comparison":"ge","value":7},
            ]}],
        }]).to_string())?;
        assert_eq!(
            parsed[0].preconditions,
            vec![Predicate::All(vec![
                Predicate::EdgeExists {
                    edge_id: EdgeId::new(30),
                    kind: Some(EdgeKind::AssignedTo)
                },
                Predicate::Not(Box::new(Predicate::EdgeExists {
                    edge_id: EdgeId::new(31),
                    kind: None
                })),
                Predicate::EntityQuantity {
                    kind: EntityKind::Unit,
                    filter_field: "alive".into(),
                    filter_value: Value::Bool(true),
                    quantity_field: None,
                    op: CompareOp::Ge,
                    value: 7,
                },
            ])]
        );
        Ok(())
    }

    #[test]
    fn setter_guard_literals_preserve_numeric_types_and_exact_sum_semantics() -> Result<()> {
        for (literal, expected) in [
            (json!({"type":"null"}), Value::Null),
            (json!({"type":"bool","value":true}), Value::Bool(true)),
            (json!({"type":"i64","value":3}), Value::I64(3)),
            (json!({"type":"u64","value":3}), Value::U64(3)),
            (
                json!({"type":"text","value":""}),
                Value::Text(String::new()),
            ),
            (
                json!({"type":"fixed","value":{"units":3,"scale":100}}),
                Value::Fixed {
                    units: 3,
                    scale: 100,
                },
            ),
        ] {
            let parsed = parse_steps(&json!([{
                "action":{"kind":"set_burrow_membership","units":["1001"],"burrow":"3001","assigned":true},
                "preconditions":[{
                    "kind":"entity_quantity","entity_kind":"stock_ledger",
                    "filter_field":"selector","filter_value":literal,
                    "quantity_field":"amount","comparison":"eq","value":0,
                }],
            }]).to_string())?;
            assert_eq!(
                parsed[0].preconditions,
                vec![Predicate::EntityQuantity {
                    kind: EntityKind::Other("stock_ledger".into()),
                    filter_field: "selector".into(),
                    filter_value: expected,
                    quantity_field: Some("amount".into()),
                    op: CompareOp::Eq,
                    value: 0,
                }]
            );
        }
        Ok(())
    }

    #[test]
    fn setter_guard_requests_reject_unknown_duplicate_unbounded_and_effect_expanding_input() {
        let action = json!({"kind":"set_labor","units":["1001"],"labor":"MINE","enabled":true});
        let edge = json!({"kind":"edge_exists","edge_id":EdgeId::new(30).to_string()});
        for guard in [
            json!({"kind":"edge_exists","edge_id":"30"}),
            json!({"kind":"edge_exists","edge_id":"00000000000000000000000000000000"}),
            json!({"kind":"edge_exists","edge_id":"000000000000000000000000000000AF"}),
            json!({"kind":"edge_exists","edge_id":EdgeId::new(30).to_string(),"generation":1}),
            json!({"kind":"all","args":[]}),
            json!({"kind":"any","args":[]}),
            json!({"kind":"all","args":vec![edge.clone();65]}),
            json!({"kind":"entity_quantity","entity_kind":"unit","filter_field":"alive",
                "filter_value":{"type":"u64","value":-1},"comparison":"eq","value":1}),
            json!({"kind":"entity_quantity","entity_kind":"unit","filter_field":"alive",
                "filter_value":{"type":"bool","value":true,"extra":1},"comparison":"eq","value":1}),
            json!({"kind":"entity_quantity","entity_kind":"unit","filter_field":"alive",
                "filter_value":{"type":"null","value":true},"comparison":"eq","value":1}),
            json!({"kind":"extension","command":"anything"}),
        ] {
            let raw = json!([{"action":action,"preconditions":[guard]}]).to_string();
            assert!(parse_steps(&raw).is_err(), "{raw}");
        }
        let mut deep = edge.clone();
        for _ in 0..=MAX_ACTION_GUARD_DEPTH {
            deep = json!({"kind":"not","arg":deep});
        }
        assert!(
            parse_steps(&json!([{"action":action,"preconditions":[deep]}]).to_string()).is_err()
        );
        assert!(
            parse_steps(
                &json!([{
                    "action":{"kind":"pause","paused":false},"preconditions":[edge],
                }])
                .to_string()
            )
            .is_err()
        );
        for raw in [
            r#"[{"action":{"kind":"set_labor","units":["1001"],"labor":"MINE","enabled":true},"preconditions":[],"preconditions":[]}]"#,
            r#"[{"action":{"kind":"set_labor","units":["1001"],"labor":"MINE","enabled":true},"preconditions":[{"kind":"edge_exists","edge_id":"0000000000000000000000000000001e","edge_id":"0000000000000000000000000000001f"}]}]"#,
            r#"[{"action":{"kind":"set_labor","units":["1001"],"labor":"MINE","enabled":true},"preconditions":[{"kind":"entity_quantity","entity_kind":"unit","filter_field":"alive","filter_value":{"type":"bool","value":true,"value":false},"comparison":"eq","value":7}]}]"#,
        ] {
            assert!(parse_steps(raw).is_err(), "{raw}");
        }
    }

    #[test]
    fn furniture_placement_requests_bind_one_exact_item_and_closed_kind() -> Result<()> {
        for (label, kind) in [
            ("bed", FurnitureKind::Bed),
            ("door", FurnitureKind::Door),
            ("table", FurnitureKind::Table),
            ("chair", FurnitureKind::Chair),
        ] {
            let request = json!([{"action":{
                "kind":"place_furniture", "furniture":label,
                "item":"18446744073709551615", "location":[2,4,10],
            }}]);
            let steps = parse_steps(&request.to_string())?;
            assert_eq!(
                steps[0].action,
                Action::PlaceFurniture {
                    kind,
                    item: EntityId::new(u64::MAX),
                    location: MapCoord::new(2, 4, 10),
                }
            );
        }
        for bad in [
            r#"[{"action":{"kind":"place_furniture","furniture":"cabinet","item":"17","location":[2,4,10]}}]"#,
            r#"[{"action":{"kind":"place_furniture","furniture":"bed","item":"017","location":[2,4,10]}}]"#,
            r#"[{"action":{"kind":"place_furniture","furniture":"bed","item":17,"location":[2,4,10]}}]"#,
            r#"[{"action":{"kind":"place_furniture","furniture":"bed","item":"17","location":[2,4,10],"materials":["WOOD"]}}]"#,
        ] {
            assert!(parse_steps(bad).is_err(), "{bad}");
        }
        Ok(())
    }

    #[test]
    fn conditional_work_orders_parse_and_render_every_typed_condition() -> Result<()> {
        let conditions = json!([
            {"kind":"item_count_below","item_token":"DRINK","threshold":50},
            {"kind":"material_available","material_token":"PLANT","minimum":2},
            {"kind":"completed_order","order_name":"first batch"},
        ]);
        let request = json!([{"action":{
            "kind":"create_work_order","name":"conditional","job_token":"BREW_DRINK",
            "amount":2,"conditions":conditions,
        }}]);
        let steps = parse_steps(&request.to_string())?;
        let Action::CreateWorkOrder {
            conditions: parsed, ..
        } = &steps[0].action
        else {
            return Err(invalid("wrong parsed action"));
        };
        assert_eq!(
            parsed
                .iter()
                .map(work_order_condition_json)
                .collect::<Vec<_>>(),
            conditions
                .as_array()
                .cloned()
                .ok_or_else(|| invalid("missing test conditions"))?
        );
        let empty = parse_steps(
            r#"[{"action":{"kind":"create_work_order","name":"legacy request","job_token":"MAKE_TEST","amount":1}}]"#,
        )?;
        assert!(
            matches!(&empty[0].action, Action::CreateWorkOrder { conditions, .. } if conditions.is_empty())
        );
        Ok(())
    }

    #[test]
    fn condition_requests_reject_unknown_shapes_and_excessive_bounds() {
        let mut bad = vec![
            json!([{"kind":"unknown","item_token":"DRINK","threshold":1}]),
            json!([{"kind":"item_count_below","item_token":"DRINK","threshold":1,"extra":true}]),
            json!([{"kind":"item_count_below","item_token":"DRINK","threshold":-1}]),
            json!([{"kind":"material_available","material_token":"WOOD","minimum":u64::from(u32::MAX)+1}]),
            json!([{"kind":"completed_order","order_name":""}]),
            json!([{"kind":"completed_order","order_name":"x".repeat(MAX_NAME_BYTES+1)}]),
        ];
        bad.push(Json::Array(vec![
            json!({"kind":"completed_order","order_name":"x"});
            effects::MAX_WORK_ORDER_CONDITIONS + 1
        ]));
        for conditions in bad {
            let request = json!([{"action":{
                "kind":"create_work_order","name":"bad","job_token":"MAKE_TEST",
                "amount":1,"conditions":conditions,
            }}]);
            assert!(parse_steps(&request.to_string()).is_err(), "{request}");
        }
    }

    #[test]
    fn production_objectives_preserve_stock_thresholds_in_executable_actions() -> Result<()> {
        let snapshot = scenario_snapshot("starter_fortress", FortressId::new(3), false)?;
        let compiled = ProductionRequest::parse(
            r#"{"template":"production","quotas":[{"item":"DRINK","minimum":46},{"item":"FOOD","minimum":66}]}"#,
        )?.compile(&snapshot)?;
        assert_eq!(compiled.analysis["feasible"], true);
        let steps = parse_steps(&compiled.actions)?;
        assert_eq!(steps.len(), 2);
        for step in &steps {
            let Action::CreateWorkOrder {
                job_token,
                amount,
                conditions,
                ..
            } = &step.action
            else {
                return Err(invalid("wrong production action"));
            };
            assert_eq!(*amount, 2);
            let (item, threshold) = if job_token == "BREW_DRINK" {
                ("DRINK", 46)
            } else {
                ("FOOD", 66)
            };
            assert_eq!(
                conditions,
                &vec![WorkOrderCondition::ItemCountBelow {
                    item_token: item.to_owned(),
                    threshold,
                }]
            );
        }
        Ok(())
    }

    #[test]
    fn production_objectives_require_current_source_qualified_stock_counts() -> Result<()> {
        let original = scenario_snapshot("starter_fortress", FortressId::new(3), false)?;
        let request = r#"{"template":"production","quotas":[{"item":"DRINK","minimum":50}]}"#;
        let fact = original.graph.entities[&starter::STOCK_LEDGER].fields
            [effects::STOCK_DRINK_FIELD]
            .clone();
        let mut variants = vec![None];
        for source in [
            FactSource::Replay,
            FactSource::AgentAssertion("unproved stock".to_owned()),
            FactSource::Derived("unregistered forecast".to_owned()),
        ] {
            let mut changed = fact.clone();
            changed.source = source;
            variants.push(Some(changed));
        }
        for presence in [
            dfmcp_world::FactPresence::Absent,
            dfmcp_world::FactPresence::Unknown("not captured".to_owned()),
            dfmcp_world::FactPresence::Omitted("not in profile".to_owned()),
            dfmcp_world::FactPresence::Stale(original.anchor()),
            dfmcp_world::FactPresence::Known(Value::U64(0)),
        ] {
            let mut changed = fact.clone();
            changed.presence = Some(presence);
            variants.push(Some(changed));
        }
        let mut future = fact.clone();
        future.observed_at = GameTick(u64::MAX);
        variants.push(Some(future));
        for replacement in variants {
            let mut snapshot = original.clone();
            let ledger = snapshot
                .graph
                .entities
                .get_mut(&starter::STOCK_LEDGER)
                .ok_or_else(|| invalid("missing fixture ledger"))?;
            match replacement {
                Some(fact) => {
                    ledger
                        .fields
                        .insert(effects::STOCK_DRINK_FIELD.to_owned(), fact);
                }
                None => {
                    ledger.fields.remove(effects::STOCK_DRINK_FIELD);
                }
            }
            snapshot.refresh_hash();
            assert!(
                ProductionRequest::parse(request)?
                    .compile(&snapshot)
                    .is_err_and(|e| e.code == ErrorCode::PreconditionsFailed)
            );
        }
        let mut no_ledger = original.clone();
        no_ledger.graph.entities.remove(&starter::STOCK_LEDGER);
        no_ledger.refresh_hash();
        assert!(
            ProductionRequest::parse(request)?
                .compile(&no_ledger)
                .is_err_and(|e| e.code == ErrorCode::PreconditionsFailed)
        );
        assert!(
            ProductionRequest::parse(request)?
                .compile(&original)
                .is_ok()
        );
        Ok(())
    }

    #[test]
    fn production_requests_normalize_complete_quotas_before_lowering() -> Result<()> {
        let first = ProductionRequest::parse(
            r#"{"template":"production","quotas":[{"item":"FOOD","minimum":70},{"item":"DRINK","minimum":40},{"item":"FOOD","minimum":65}]}"#,
        )?;
        let second = ProductionRequest::parse(
            r#"{"quotas":[{"minimum":40,"item":"DRINK"},{"minimum":70,"item":"FOOD"}],"template":"production"}"#,
        )?;
        assert_eq!(first, second);
        assert_eq!(first.canonical_json(), second.canonical_json());
        assert_eq!(ProductionRequest::parse(&first.canonical_json())?, first);
        let world = scenario_snapshot("starter_fortress", FortressId::new(314), false)?;
        let compiled = first.compile(&world)?;
        let steps = parse_steps(&compiled.actions)?;
        assert_eq!(steps.len(), 1, "the drink quota already holds");
        assert!(matches!(
            &steps[0].action,
            Action::CreateWorkOrder { job_token, amount: 2, .. } if job_token == "PREPARE_MEAL"
        ));
        assert_eq!(
            compiled.terminal,
            Predicate::All(vec![
                Predicate::FieldCompare {
                    entity_id: starter::STOCK_LEDGER,
                    field: effects::STOCK_DRINK_FIELD.to_owned(),
                    op: CompareOp::Ge,
                    value: Value::U64(40),
                },
                Predicate::FieldCompare {
                    entity_id: starter::STOCK_LEDGER,
                    field: effects::STOCK_FOOD_FIELD.to_owned(),
                    op: CompareOp::Ge,
                    value: Value::U64(70),
                },
            ])
            .normalized(),
        );
        Ok(())
    }

    #[test]
    fn production_goal_retains_initially_satisfied_stock_and_unknowns() -> Result<()> {
        let mut world = scenario_snapshot("starter_fortress", FortressId::new(315), false)?;
        let request = ProductionRequest::parse(
            r#"{"template":"production","quotas":[{"item":"DRINK","minimum":40},{"item":"FOOD","minimum":65}]}"#,
        )?;
        let terminal = request.compile(&world)?.terminal;
        let ledger = world
            .graph
            .entities
            .get_mut(&starter::STOCK_LEDGER)
            .ok_or_else(|| invalid("fixture ledger missing"))?;
        ledger.fields.insert(
            effects::STOCK_FOOD_FIELD.to_owned(),
            lab_fact(Value::U64(65)),
        );
        ledger.fields.insert(
            effects::STOCK_DRINK_FIELD.to_owned(),
            lab_fact(Value::U64(39)),
        );
        world.refresh_hash();
        assert_eq!(
            dfmcp_world::PredicateEvidence::laboratory(&world)?.evaluate(&terminal)?,
            dfmcp_world::PredicateTruth::False
        );
        let ledger = world
            .graph
            .entities
            .get_mut(&starter::STOCK_LEDGER)
            .ok_or_else(|| invalid("fixture ledger missing"))?;
        let mut unknown = lab_fact(Value::U64(40));
        unknown.source = FactSource::AgentAssertion("assumed stock".to_owned());
        ledger
            .fields
            .insert(effects::STOCK_DRINK_FIELD.to_owned(), unknown);
        world.refresh_hash();
        assert_eq!(
            dfmcp_world::PredicateEvidence::laboratory(&world)?.evaluate(&terminal)?,
            dfmcp_world::PredicateTruth::Unknown
        );
        assert!(
            request
                .compile(&world)
                .is_err_and(|error| error.code == ErrorCode::PreconditionsFailed)
        );
        Ok(())
    }

    #[test]
    fn production_request_rejects_bad_templates_unknown_zero_quotas_and_input_overflow() {
        for raw in [
            r#"{"template":"blueprint","quotas":[{"item":"DRINK","minimum":50}]}"#,
            r#"{"template":"production","quotas":[]}"#,
            r#"{"template":"production","quotas":[{"item":"STEEL","minimum":0},{"item":"DRINK","minimum":50}]}"#,
            r#"{"template":"production","quotas":[{"item":"DRINK","minimum":4294967296}]}"#,
            r#"{"template":"production","quotas":[{"item":"DRINK","minimum":50,"discard":true}]}"#,
        ] {
            assert!(ProductionRequest::parse(raw).is_err(), "{raw}");
        }
        let maximum = json!({"template":"production",
            "quotas": vec![json!({"item":"DRINK","minimum":50}); MAX_LIST_ITEMS]});
        assert!(ProductionRequest::parse(&maximum.to_string()).is_ok());
        let over = json!({"template":"production",
            "quotas": vec![json!({"item":"DRINK","minimum":50}); MAX_LIST_ITEMS + 1]});
        assert!(ProductionRequest::parse(&over.to_string()).is_err());
        assert!(ProductionRequest::parse(&" ".repeat(MAX_ACTIONS_JSON_BYTES + 1)).is_err());
    }

    #[test]
    fn production_goal_and_order_proof_diverge_on_actual_consumption_timeline() -> Result<()> {
        for (start, elapsed, quotas, expected_drink, expected_food) in [
            (1100, 200, json!([{"item":"DRINK","minimum":60}]), 53, 60),
            (
                1151,
                50,
                json!([{"item":"DRINK","minimum":40},{"item":"FOOD","minimum":65}]),
                33,
                65,
            ),
        ] {
            let mut snapshot = scenario_snapshot("starter_fortress", FortressId::new(316), false)?;
            let to_start = start - snapshot.tick.0;
            snapshot.tick = GameTick(start);
            effects::advance_effects(&mut snapshot, to_start)?;
            snapshot.refresh_hash();
            let request = ProductionRequest::parse(
                &json!({"template":"production","quotas":quotas}).to_string(),
            )?;
            let compiled = request.compile(&snapshot)?;
            let steps = parse_steps(&compiled.actions)?;
            assert_eq!(steps.len(), 1);
            let key = "original-production-timeline";
            let action_proof = Predicate::All(effects::default_postconditions(
                &steps[0].action,
                key,
                snapshot.fortress_id,
            ))
            .normalized();
            effects::apply_effect(&mut snapshot, &steps[0].action, key)?;
            snapshot.tick = GameTick(start + elapsed);
            effects::advance_effects(&mut snapshot, elapsed)?;
            snapshot.refresh_hash();
            let evidence = dfmcp_world::PredicateEvidence::laboratory(&snapshot)?;
            assert_eq!(
                evidence.evaluate(&action_proof)?,
                dfmcp_world::PredicateTruth::True
            );
            assert_eq!(
                evidence.evaluate(&compiled.terminal)?,
                dfmcp_world::PredicateTruth::False
            );
            let ledger = snapshot
                .graph
                .entities
                .get(&starter::STOCK_LEDGER)
                .ok_or_else(|| invalid("fixture ledger missing"))?;
            for (field, expected) in [
                (effects::STOCK_DRINK_FIELD, expected_drink),
                (effects::STOCK_FOOD_FIELD, expected_food),
            ] {
                assert_eq!(
                    ledger.fields.get(field).and_then(Fact::known_value),
                    Some(&Value::U64(expected))
                );
            }
        }
        Ok(())
    }

    #[test]
    fn briefing_counts_everything_and_lists_active_work_and_dwarves() -> Result<()> {
        let mut snapshot = scenario_snapshot("starter_fortress", FortressId::new(3), false)?;
        let dig = Action::DesignateDig {
            area: cuboid([0, 3, 10], [1, 3, 10])?,
            mode: DigMode::Mine,
        };
        effects::apply_effect(&mut snapshot, &dig, "k")?;
        let briefing = briefing(&snapshot);
        assert_eq!(briefing["counts_by_kind"]["unit"], 7);
        assert_eq!(briefing["counts_by_kind"]["dig_designation"], 1);
        assert_eq!(briefing["active_work"][0]["progress"]["tiles_remaining"], 2);
        assert_eq!(briefing["dwarves"].as_array().map(Vec::len), Some(7));
        assert_eq!(briefing["dwarves"][0]["profession"], "miner");
        Ok(())
    }

    #[test]
    fn queries_page_entities_and_render_terrain() -> Result<()> {
        let snapshot = scenario_snapshot("starter_fortress", FortressId::new(3), true)?;
        let page = query(&snapshot, r#"{"mode":"entities","kind":"unit","limit":5}"#)?;
        assert_eq!(page["total"], 7);
        assert_eq!(page["returned"], 5);
        assert_eq!(page["next_offset"], 5);
        assert_eq!(page["rows"][0]["entity_id"], "1001");
        let terrain = query(
            &snapshot,
            r#"{"mode":"terrain","min":[8,0,10],"max":[11,3,10]}"#,
        )?;
        assert_eq!(terrain["levels"][0]["rows"][0], "..##");
        assert_eq!(terrain["levels"][0]["rows"][3], "####");
        assert!(
            query(
                &snapshot,
                r#"{"mode":"terrain","min":[0,0,0],"max":[99,99,0]}"#
            )
            .is_err()
        );
        assert!(query(&snapshot, "everything").is_err());
        Ok(())
    }
}

#[cfg(test)]
mod observation_coverage_tests {
    use super::*;
    use dfmcp_world::FactPresence;

    #[test]
    fn entity_pages_keep_exact_filter_and_anchor_without_claiming_complete_results() -> Result<()> {
        let snapshot = scenario_snapshot("starter_fortress", FortressId::new(71), true)?;
        let page = query(
            &snapshot,
            r#"{"mode":"entities","kind":"unit","limit":2,"where":{"field":"alive","value":true}}"#,
        )?;
        assert_eq!(page["returned"], 2);
        assert_eq!(page["total"], 7);
        assert_eq!(page["complete_domain"], false);
        assert_eq!(page["absence_proven"], false);
        assert_eq!(page["observation_coverage"]["status"], "partial");
        let mut next = page["continuation"].clone();
        assert_eq!(next["at"], snapshot.state_hash.to_hex());
        assert_eq!(next["offset"], 2);
        assert_eq!(next["where"], json!({"field":"alive","value":true}));
        // The server resolves and strips the historical anchor before routing.
        if let Some(object) = next.as_object_mut() {
            object.remove("at");
        }
        let second = query(&snapshot, &next.to_string())?;
        assert_eq!(second["rows"][0]["entity_id"], "1003");
        assert_eq!(second["complete_domain"], false);
        Ok(())
    }

    #[test]
    fn unresolved_filters_cannot_certify_empty_results_even_under_negation() -> Result<()> {
        let snapshot = scenario_snapshot("starter_fortress", FortressId::new(72), true)?;
        let unknown = query(
            &snapshot,
            r#"{"mode":"entities","kind":"unit","where":{"not":{"field":"future.unknown","value":true}}}"#,
        )?;
        assert_eq!(unknown["total"], 0);
        assert_eq!(unknown["unknown_filter_rows"], 7);
        assert_eq!(unknown["complete_domain"], false);
        assert_eq!(unknown["absence_proven"], false);
        assert_eq!(
            unknown["observation_coverage"]["absence_proof_scope"],
            json!([])
        );
        let absent = query(
            &snapshot,
            r#"{"mode":"entities","kind":"unit","where":{"field":"alive","value":false}}"#,
        )?;
        assert_eq!(absent["total"], 0);
        assert_eq!(absent["unknown_filter_rows"], 0);
        assert_eq!(absent["complete_domain"], true);
        assert_eq!(absent["absence_proven"], true);
        Ok(())
    }

    #[test]
    fn entity_and_briefing_views_do_not_reveal_unavailable_retained_values() -> Result<()> {
        let mut snapshot = scenario_snapshot("starter_fortress", FortressId::new(73), true)?;
        let Some(unit) = snapshot
            .graph
            .entities
            .get_mut(&EntityId::new(starter::FIRST_DWARF))
        else {
            return Err(invalid("fixture unit missing"));
        };
        let mut redacted = Fact::with_presence(
            FactPresence::Redacted("test policy".into()),
            snapshot.tick,
            FactSource::Replay,
            dfmcp_core::Digest32::ZERO,
        );
        redacted.value = Value::Text("retained hidden assignment".into());
        unit.fields.insert("squad".into(), redacted.clone());
        unit.fields.insert("profession".into(), redacted);
        snapshot.refresh_hash();
        let page = query(&snapshot, r#"{"mode":"entities","kind":"unit","limit":1}"#)?;
        assert!(page["rows"][0]["fields"]["squad"].is_null());
        assert_eq!(
            page["rows"][0]["field_presence"]["squad"]["state"],
            "redacted"
        );
        assert!(!page.to_string().contains("retained hidden assignment"));
        assert!(
            !briefing(&snapshot)
                .to_string()
                .contains("retained hidden assignment")
        );
        Ok(())
    }
}

#[cfg(test)]
mod profiled_observation_query_tests {
    use super::*;
    use dfmcp_core::{EdgeId, EventId};
    use dfmcp_world::{CompletenessProfile, EdgeKind, EdgeRecord, WorldEvent, WorldEventKind};

    fn fixture() -> Result<WorldSnapshot> {
        let mut snapshot = scenario_snapshot("starter_fortress", FortressId::new(81), true)?;
        let binary = Value::List(vec![Value::Null, Value::Bytes(vec![1, 2, 3, 4])]);
        snapshot.graph.edges.insert(
            EdgeId::new(1),
            EdgeRecord {
                id: EdgeId::new(1),
                revision: 1,
                kind: EdgeKind::AssignedTo,
                from: EntityId::new(starter::FIRST_DWARF),
                to: starter::STILL,
                fields: BTreeMap::from([("future.binary".into(), lab_fact(binary.clone()))]),
            },
        );
        snapshot.graph.events.insert(
            EventId::new(1),
            WorldEvent {
                id: EventId::new(1),
                tick: snapshot.tick,
                kind: WorldEventKind::AdapterNotice,
                subject: Some(starter::STILL),
                summary: "reference observation".into(),
                fields: BTreeMap::from([
                    ("future.binary".into(), binary.clone()),
                    ("known_null".into(), Value::Null),
                ]),
            },
        );
        let Some(chunk) = snapshot.graph.chunks.values_mut().next() else {
            return Err(invalid("fixture chunk missing"));
        };
        chunk
            .sparse_overlays
            .insert(0, BTreeMap::from([("future.binary".into(), binary)]));
        snapshot.refresh_hash();
        Ok(snapshot)
    }

    fn request(
        snapshot: &WorldSnapshot,
        profile: &str,
        section: &str,
        limit: usize,
    ) -> Result<Json> {
        query(
            snapshot,
            &json!({"mode":"observation", "completeness_profile":profile,
            "section":section, "limit":limit})
            .to_string(),
        )
    }

    #[test]
    fn all_five_profiles_keep_the_source_anchor_separate_from_the_projection() -> Result<()> {
        let snapshot = fixture()?;
        for profile in CompletenessProfile::ALL {
            let page = request(&snapshot, profile.as_str(), "entities", 2)?;
            assert_eq!(
                page["source_anchor"]["state_hash"],
                snapshot.state_hash.to_hex()
            );
            assert_eq!(page["anchor"], page["source_anchor"]);
            assert_eq!(page["continuation"]["at"], snapshot.state_hash.to_hex());
            assert_eq!(
                page["continuation"]["completeness_profile"],
                profile.as_str()
            );
            assert_eq!(page["continuation"]["section"], "entities");
            assert_eq!(
                page["rows"][0]["entity_id"],
                starter::FIRST_DWARF.to_string()
            );
            assert_eq!(page["returned"], 2);
            assert_eq!(page["complete_domain"], false);
            assert_eq!(page["rendering"]["canonical_envelope"], false);
            if profile == CompletenessProfile::ResearchFull {
                assert_eq!(page["projected_anchor"], page["source_anchor"]);
            } else {
                assert_ne!(
                    page["projected_anchor"]["state_hash"],
                    page["source_anchor"]["state_hash"]
                );
            }
        }
        let historical = request(&snapshot, "historical", "entities", 2)?;
        assert!(historical["rows"][0]["fields"]["profession"].is_null());
        assert_eq!(
            historical["rows"][0]["field_presence"]["profession"]["state"],
            "omitted"
        );
        assert_eq!(
            historical["rows"][0]["field_presence"]["profession"]["projection"],
            "historical"
        );
        Ok(())
    }

    #[test]
    fn continuations_keep_the_profile_and_section_and_resume_at_the_next_record() -> Result<()> {
        let snapshot = fixture()?;
        let first = request(&snapshot, "spatial", "chunks", 2)?;
        let mut continuation = first["continuation"].clone();
        assert_eq!(continuation["offset"], 2);
        assert_eq!(continuation["at"], snapshot.state_hash.to_hex());
        assert_eq!(continuation["completeness_profile"], "spatial");
        assert_eq!(continuation["section"], "chunks");
        let Some(object) = continuation.as_object_mut() else {
            return Err(invalid("expected continuation"));
        };
        object.remove("at"); // Resolved by the server's existing retained-history router.
        let second = query(&snapshot, &continuation.to_string())?;
        let Some(expected) = snapshot.graph.chunks.values().nth(2) else {
            return Err(invalid("fixture third chunk missing"));
        };
        assert_eq!(
            second["rows"][0]["coord"],
            json!([expected.coord.x, expected.coord.y, expected.coord.z])
        );
        assert_ne!(second["rows"][0]["coord"], first["rows"][1]["coord"]);
        assert_eq!(second["complete_domain"], false);
        Ok(())
    }

    #[test]
    fn excluded_sections_do_not_turn_present_records_into_proven_absence() -> Result<()> {
        let snapshot = fixture()?;
        for (profile, section) in [
            ("operations", "chunks"),
            ("control-minimum", "events"),
            ("spatial", "events"),
            ("historical", "chunks"),
        ] {
            let page = request(&snapshot, profile, section, 100)?;
            assert_eq!(page["section_included"], false);
            assert!(page["source_total"].as_u64().is_some_and(|total| total > 0));
            assert_eq!(page["total"], 0);
            assert_eq!(page["rows"], json!([]));
            assert_eq!(page["complete_domain"], false);
            assert_eq!(page["absence_proven"], false);
            assert_eq!(page["observation_coverage"]["status"], "partial");
            assert_eq!(
                page["observation_coverage"]["absence_proof_scope"],
                json!([])
            );
            assert_eq!(
                page["observation_coverage"]["omitted_domains"][0]["reason"],
                "excluded_by_completeness_profile"
            );
        }
        let empty = scenario_snapshot("empty", FortressId::new(82), true)?;
        let included = request(&empty, "research-full", "events", 100)?;
        assert_eq!(included["absence_proven"], true);
        let omitted = request(&empty, "control-minimum", "events", 100)?;
        assert_eq!(omitted["absence_proven"], false);
        Ok(())
    }

    #[test]
    fn relations_chunks_and_events_preserve_structure_and_mark_binary_omission() -> Result<()> {
        let snapshot = fixture()?;
        let relations = request(&snapshot, "research-full", "relations", 100)?;
        assert_eq!(
            relations["rows"][0]["from"],
            starter::FIRST_DWARF.to_string()
        );
        assert_eq!(relations["rows"][0]["to"], starter::STILL.to_string());
        assert_eq!(
            relations["rows"][0]["fields"]["future.binary"],
            json!([null, {"bytes":4}])
        );
        assert_eq!(
            relations["rows"][0]["field_presence"]["future.binary"]["state"],
            "omitted"
        );
        let chunks = request(&snapshot, "spatial", "chunks", 100)?;
        assert_eq!(chunks["rows"][0]["terrain_runs"][0]["length"], 256);
        assert_eq!(
            chunks["rows"][0]["sparse_overlays"]["0"]["fields"]["future.binary"],
            json!([null, {"bytes":4}])
        );
        assert_eq!(
            chunks["rows"][0]["sparse_overlays"]["0"]["field_presence"]["future.binary"]["state"],
            "omitted"
        );
        let events = request(&snapshot, "historical", "events", 100)?;
        assert_eq!(
            events["rows"][0]["field_presence"]["future.binary"]["state"],
            "omitted"
        );
        assert!(events["rows"][0]["fields"].get("known_null").is_some());
        assert_eq!(
            events["rows"][0]["field_presence"]["known_null"]["state"],
            "known"
        );
        assert_eq!(events["complete_domain"], true);
        assert_eq!(
            events["observation_coverage"]["complete_domains"][0]["scope"],
            "record_membership"
        );
        Ok(())
    }

    #[test]
    fn future_events_preserve_eligible_pagination_without_claiming_complete_membership() -> Result<()> {
        let mut snapshot = fixture()?;
        let future_tick = GameTick(snapshot.tick.0 + 1);
        snapshot.graph.events.clear();
        for id in 1..=4 {
            let future = id % 2 == 1;
            snapshot.graph.events.insert(
                EventId::new(id),
                WorldEvent {
                    id: EventId::new(id),
                    tick: if future { future_tick } else { snapshot.tick },
                    kind: WorldEventKind::AdapterNotice,
                    subject: None,
                    summary: if future { "future-event-payload" } else { "current event" }.into(),
                    fields: BTreeMap::new(),
                },
            );
        }
        snapshot.refresh_hash();
        let first = request(&snapshot, "historical", "events", 1)?;
        assert_eq!(first["source_total"], 4);
        assert_eq!(first["total"], 2);
        assert_eq!(first["rows"][0]["event_id"], EventId::new(2).to_string());
        assert_eq!(first["next_offset"], 1);
        assert!(!first.to_string().contains("future-event-payload"));
        let mut continuation = first["continuation"].clone();
        let Some(object) = continuation.as_object_mut() else {
            return Err(invalid("expected event continuation"));
        };
        object.remove("at");
        let second = query(&snapshot, &continuation.to_string())?;
        assert_eq!(second["rows"][0]["event_id"], EventId::new(4).to_string());
        assert!(second["continuation"].is_null());
        assert!(second["next_offset"].is_null());
        assert!(!second.to_string().contains("future-event-payload"));

        let whole = request(&snapshot, "historical", "events", 100)?;
        assert_eq!(whole["source_complete"], false);
        assert_eq!(whole["complete_domain"], false);
        assert_eq!(whole["absence_proven"], false);
        assert_eq!(whole["observation_coverage"]["page_complete"], true);
        assert_eq!(whole["observation_coverage"]["absence_proof_scope"], json!([]));
        assert_eq!(
            whole["observation_coverage"]["omitted_domains"][0]["reason"],
            "event_tick_after_selected_source"
        );
        assert_eq!(whole["observation_coverage"]["omitted_domains"][0]["records"], 2);
        assert_eq!(whole["source_anchor"]["state_hash"], snapshot.state_hash.to_hex());

        let mut only_future = snapshot.clone();
        only_future.graph.events.retain(|_, event| event.tick > only_future.tick);
        only_future.refresh_hash();
        let empty = request(&only_future, "historical", "events", 100)?;
        assert_eq!(empty["total"], 0);
        assert_eq!(empty["rows"], json!([]));
        assert_eq!(empty["complete_domain"], false);
        assert_eq!(empty["absence_proven"], false);
        assert!(empty["continuation"].is_null());

        let mut later = snapshot.clone();
        later.tick = future_tick;
        later.cursor.sequence += 1;
        later.refresh_hash();
        let available = request(&later, "historical", "events", 100)?;
        assert_eq!(available["total"], 4);
        assert_eq!(available["source_complete"], true);
        assert_eq!(available["complete_domain"], true);
        assert!(available.to_string().contains("future-event-payload"));
        assert_eq!(request(&snapshot, "historical", "events", 1)?, first);
        assert!(snapshot.hash_is_valid());
        Ok(())
    }

    #[test]
    fn observation_requests_refuse_unknown_profiles_sections_and_invalid_pages() -> Result<()> {
        let snapshot = fixture()?;
        for raw in [
            r#"{"mode":"observation","completeness_profile":"everything"}"#,
            r#"{"mode":"observation","completeness_profile":"research-full","section":"memory"}"#,
            r#"{"mode":"observation","completeness_profile":"spatial","limit":0}"#,
            r#"{"mode":"observation","completeness_profile":"spatial","limit":101}"#,
            r#"{"mode":"observation","completeness_profile":"historical","offset":1000}"#,
        ] {
            assert!(query(&snapshot, raw).is_err(), "{raw}");
        }
        Ok(())
    }
}
