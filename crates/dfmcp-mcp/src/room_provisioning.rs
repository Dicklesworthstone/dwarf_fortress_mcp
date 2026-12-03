//! Original room goals compiled into bounded procurement, excavation and exact
//! item-backed placement. This compiler is a laboratory generation; native
//! room assignment, item routing and live admission remain separate contracts.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use dfmcp_core::{
    DfmcpError, Digest32, EntityId, ErrorCode, IntentId, MapCoord, MapCuboid, Result, RiskTier,
    StepId,
};
use dfmcp_intent::blueprint::{BlueprintLayout, ExcavationRole};
use dfmcp_intent::{
    Action, BlueprintPlanner, BlueprintTemplate, Constraint, FurnitureKind, Intent, PreparedPlan,
    RequestedAction, StaticPlanner, derive_step_idempotency_key, effects,
};
use dfmcp_world::{
    EntityKind, Predicate, PredicateEvidence, PredicateTruth, Value, WorldSnapshot,
    laboratory_building_footprints, laboratory_fact_value,
};
use serde::{Deserialize, Deserializer};
use serde_json::{Value as Json, json};

use crate::lab_world::{
    ProductionPrerequisitesInput, ProductionRequest, parse_steps, spatial_index,
};

#[path = "room_siting.rs"]
pub(crate) mod siting;

const PLANNER: &str = "provisioned_room_v1";
const RESIDUAL_PLANNER: &str = "provisioned_room_residual_v1";
const RESOURCE_PLANNER: &str = "provisioned_room_resources_v1";
const RESOURCE_RESIDUAL_PLANNER: &str = "provisioned_room_resources_residual_v1";
const STAGED_PLANNER: &str = "provisioned_room_staged_resources_v1";
const STAGED_RESIDUAL_PLANNER: &str = "provisioned_room_staged_resources_residual_v1";
const STAGED_TERRAIN_PLANNER: &str = "provisioned_room_staged_resources_v2";
const STAGED_TERRAIN_RESIDUAL_PLANNER: &str = "provisioned_room_staged_resources_residual_v2";
const MAX_REQUEST_BYTES: usize = 64 * 1_024;
const MAX_SLOTS: usize = 16;
const MAX_STEPS: usize = 64;
const MAX_ENTITIES: usize = 65_536;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "template", rename_all = "snake_case", deny_unknown_fields)]
enum RoomLayout {
    BedroomCluster {
        origin: [i32; 3],
        rooms: u32,
        room_size: [u8; 2],
    },
    OfficeCluster {
        origin: [i32; 3],
        rooms: u32,
        room_size: [u8; 2],
    },
    Dormitory {
        origin: [i32; 3],
        bed_count: u8,
        #[serde(default = "default_furniture_columns")]
        columns: u8,
    },
    DiningPairs {
        origin: [i32; 3],
        table_count: u8,
        #[serde(default = "default_furniture_columns")]
        columns: u8,
    },
    DiningHall {
        origin: [i32; 3],
        width: u8,
        height: u8,
    },
}

const fn default_furniture_columns() -> u8 {
    4
}

impl RoomLayout {
    fn geometry(&self) -> (MapCoord, BlueprintTemplate) {
        match self {
            Self::BedroomCluster {
                origin,
                rooms,
                room_size,
            } => (
                coordinate(*origin),
                BlueprintTemplate::BedroomCluster {
                    rooms_count: *rooms,
                    room_size: (room_size[0], room_size[1]),
                },
            ),
            Self::OfficeCluster {
                origin,
                rooms,
                room_size,
            } => (
                coordinate(*origin),
                BlueprintTemplate::OfficeCluster {
                    rooms_count: *rooms,
                    room_size: (room_size[0], room_size[1]),
                },
            ),
            Self::Dormitory {
                origin,
                bed_count,
                columns,
            } => (
                coordinate(*origin),
                BlueprintTemplate::Dormitory {
                    bed_count: *bed_count,
                    columns: *columns,
                },
            ),
            Self::DiningPairs {
                origin,
                table_count,
                columns,
            } => (
                coordinate(*origin),
                BlueprintTemplate::DiningPairs {
                    table_count: *table_count,
                    columns: *columns,
                },
            ),
            Self::DiningHall {
                origin,
                width,
                height,
            } => (
                coordinate(*origin),
                BlueprintTemplate::DiningHall {
                    width: *width,
                    height: *height,
                },
            ),
        }
    }

    fn canonical_value(&self) -> Json {
        match self {
            Self::BedroomCluster {
                origin,
                rooms,
                room_size,
            } => json!({
                "template":"bedroom_cluster", "origin":origin,
                "rooms":rooms, "room_size":room_size,
            }),
            Self::OfficeCluster {
                origin,
                rooms,
                room_size,
            } => json!({
                "template":"office_cluster", "origin":origin,
                "rooms":rooms, "room_size":room_size,
            }),
            Self::Dormitory {
                origin,
                bed_count,
                columns,
            } => json!({
                "template":"dormitory", "origin":origin, "bed_count":bed_count, "columns":columns,
            }),
            Self::DiningPairs {
                origin,
                table_count,
                columns,
            } => json!({
                "template":"dining_pairs", "origin":origin, "table_count":table_count, "columns":columns,
            }),
            Self::DiningHall {
                origin,
                width,
                height,
            } => json!({
                "template":"dining_hall", "origin":origin,
                "width":width, "height":height,
            }),
        }
    }

    fn furniture(&self) -> &'static [FurnitureKind] {
        match self {
            Self::OfficeCluster { .. } => &[FurnitureKind::Chair],
            Self::BedroomCluster { .. } | Self::Dormitory { .. } => &[FurnitureKind::Bed],
            Self::DiningHall { .. } | Self::DiningPairs { .. } => {
                &[FurnitureKind::Table, FurnitureKind::Chair]
            }
        }
    }
}

/// Original geometry and optional production setup permission, independent of
/// which supplies and sites happen to be useful at the current source anchor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ProvisionedRoomRequest {
    layout: RoomLayout,
    prerequisites: Option<Json>,
    setup_workforce: Option<bool>,
    acquire_resources: Option<RoomResourcePolicy>,
    staged: bool,
    remaining_terrain: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct RoomResourcePolicy {
    #[serde(default)]
    assign_labor: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RoomRequestInput {
    template: String,
    planner: Option<String>,
    layout: RoomLayout,
    prerequisites: Option<ProductionPrerequisitesInput>,
    #[serde(default, deserialize_with = "present_resource_policy")]
    acquire_resources: Option<RoomResourcePolicy>,
}

fn present_resource_policy<'de, D>(
    deserializer: D,
) -> std::result::Result<Option<RoomResourcePolicy>, D::Error>
where
    D: Deserializer<'de>,
{
    RoomResourcePolicy::deserialize(deserializer).map(Some)
}

impl<'de> Deserialize<'de> for ProvisionedRoomRequest {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Self::from_input(RoomRequestInput::deserialize(deserializer)?, false)
            .map_err(serde::de::Error::custom)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RoomCompileStage {
    ResourceAcquisition,
    FurnitureProduction,
    RoomExcavation,
    FurnishRoom,
}

/// Classify only trusted room programs. Owners gate the two intermediate room
/// phases on the explicit staged source generation; older repair plans retain
/// their original whole-room interpretation.
pub(crate) fn classify_room_stage(intent: &Intent) -> RoomCompileStage {
    classify_room_actions(intent.requested_actions.iter().map(|step| &step.action))
}

pub(crate) fn classify_room_plan_stage(plan: &PreparedPlan) -> RoomCompileStage {
    classify_room_actions(plan.steps.iter().map(|step| &step.action))
}

fn classify_room_actions<'a>(actions: impl IntoIterator<Item = &'a Action>) -> RoomCompileStage {
    let (mut harvest, mut production, mut excavation, mut placement) = (false, false, false, false);
    for action in actions {
        match action {
            Action::HarvestResource { .. } => harvest = true,
            Action::CreateWorkOrder { .. } => production = true,
            Action::DesignateDig { .. } => excavation = true,
            Action::PlaceFurniture { .. } => placement = true,
            _ => {}
        }
    }
    if harvest {
        RoomCompileStage::ResourceAcquisition
    } else if production && !placement {
        RoomCompileStage::FurnitureProduction
    } else if excavation && !placement {
        RoomCompileStage::RoomExcavation
    } else {
        RoomCompileStage::FurnishRoom
    }
}

/// Optional work composed before exact furnishing step identities are derived.
/// Existing room compiler generations never install this hook.
pub(crate) struct RoomAccessComposition {
    pub excavations: Vec<RoomAccessExcavation>,
    pub terminal: Predicate,
    pub analysis: Json,
}

pub(crate) struct RoomAccessExcavation {
    pub area: MapCuboid,
    pub mode: dfmcp_intent::DigMode,
}

pub(crate) type RoomAccessBuilder<'a> =
    dyn Fn(&BlueprintLayout, &[MapCoord], &[RequestedAction]) -> Result<RoomAccessComposition> + 'a;

pub(crate) fn is_provisioned_room(raw: &str) -> bool {
    if raw.len() > MAX_REQUEST_BYTES {
        return false;
    }
    #[derive(Deserialize)]
    struct Header {
        template: String,
    }
    serde_json::from_str::<Header>(raw).is_ok_and(|header| header.template == "provisioned_room")
}

impl ProvisionedRoomRequest {
    /// Move only the layout for an explicit bounded site search. Absolute
    /// workshop sites and the retained resource and staffing policies stay fixed.
    pub(crate) fn shifted_for_siting(&self, dx: u8, dy: u8) -> Result<Self> {
        let mut room = self.clone();
        let origin = match &mut room.layout {
            RoomLayout::BedroomCluster { origin, .. }
            | RoomLayout::OfficeCluster { origin, .. }
            | RoomLayout::Dormitory { origin, .. }
            | RoomLayout::DiningPairs { origin, .. }
            | RoomLayout::DiningHall { origin, .. } => origin,
        };
        origin[0] = origin[0]
            .checked_add(i32::from(dx))
            .ok_or_else(|| bounds("site x overflow"))?;
        origin[1] = origin[1]
            .checked_add(i32::from(dy))
            .ok_or_else(|| bounds("site y overflow"))?;
        Ok(room)
    }

    pub(crate) fn siting_origin(&self) -> [i32; 3] {
        let (origin, _) = self.layout.geometry();
        [origin.x, origin.y, origin.z]
    }

    /// New intake installs the compiler identity before retaining the source.
    pub(crate) fn parse_current(raw: &str) -> Result<Self> {
        Self::parse_inner(raw, true)
    }

    /// Archived source must name its exact compiler. No old room or action
    /// source is silently upgraded to item-backed placement semantics.
    pub(crate) fn parse(raw: &str) -> Result<Self> {
        Self::parse_inner(raw, false)
    }

    pub(crate) fn deserialize_current<'de, D>(
        deserializer: D,
    ) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Self::from_input(RoomRequestInput::deserialize(deserializer)?, true)
            .map_err(serde::de::Error::custom)
    }

    fn parse_inner(raw: &str, current: bool) -> Result<Self> {
        if raw.len() > MAX_REQUEST_BYTES {
            return Err(bounds("provisioned room request exceeds 65536 bytes"));
        }
        let input: RoomRequestInput = serde_json::from_str(raw)
            .map_err(|error| invalid(format!("invalid provisioned room request: {error}")))?;
        Self::from_input(input, current)
    }

    fn from_input(input: RoomRequestInput, current: bool) -> Result<Self> {
        let supported_planner = match (input.planner.as_deref(), input.acquire_resources) {
            (Some(PLANNER), None)
            | (Some(RESOURCE_PLANNER | STAGED_PLANNER | STAGED_TERRAIN_PLANNER), Some(_)) => true,
            (None, _) => current,
            _ => false,
        };
        if input.template != "provisioned_room" || !supported_planner {
            return Err(invalid(
                "provisioned_room requires its exact planner generation and matching finite-resource policy",
            ));
        }
        let (origin, template) = input.layout.geometry();
        let layout = BlueprintPlanner.layout(origin, template)?;
        furniture_slots(&layout, input.layout.furniture())?;
        // Reuse the closed production setup grammar, including unused sites.
        // Positive dummy quotas establish only its relevant recipe families;
        // no snapshot is read and no candidate work is compiled here.
        let mut setup_workforce = None;
        let prerequisites = if let Some(options) = input.prerequisites {
            let production = ProductionRequest::parse_current(
                &json!({
                    "template":"production",
                    "quotas":input.layout.furniture().iter().map(|kind| json!({
                        "item":kind.item_token(), "minimum":1,
                    })).collect::<Vec<_>>(),
                    "prerequisites":options,
                })
                .to_string(),
            )?;
            setup_workforce = production.setup_workforce();
            let canonical: Json = serde_json::from_str(&production.canonical_json())
                .map_err(|_| invariant("canonical production request could not be decoded"))?;
            Some(canonical.get("prerequisites").cloned().ok_or_else(|| {
                invariant("production setup normalization lost the original options")
            })?)
        } else {
            None
        };
        Ok(Self {
            layout: input.layout,
            prerequisites,
            setup_workforce,
            acquire_resources: input.acquire_resources,
            staged: matches!(
                input.planner.as_deref(),
                Some(STAGED_PLANNER | STAGED_TERRAIN_PLANNER)
            ),
            remaining_terrain: input.planner.as_deref() == Some(STAGED_TERRAIN_PLANNER),
        })
    }

    pub(crate) fn is_resource_aware(&self) -> bool {
        self.acquire_resources.is_some()
    }

    pub(crate) fn is_staged(&self) -> bool {
        self.staged
    }

    pub(crate) fn uses_remaining_terrain(&self) -> bool {
        self.remaining_terrain
    }

    pub(crate) fn planner(&self) -> &'static str {
        if self.uses_remaining_terrain() {
            STAGED_TERRAIN_PLANNER
        } else if self.is_staged() {
            STAGED_PLANNER
        } else if self.is_resource_aware() {
            RESOURCE_PLANNER
        } else {
            PLANNER
        }
    }

    pub(crate) fn residual_planner(&self) -> &'static str {
        if self.uses_remaining_terrain() {
            STAGED_TERRAIN_RESIDUAL_PLANNER
        } else if self.is_staged() {
            STAGED_RESIDUAL_PLANNER
        } else if self.is_resource_aware() {
            RESOURCE_RESIDUAL_PLANNER
        } else {
            RESIDUAL_PLANNER
        }
    }

    pub(crate) fn canonical_json(&self) -> String {
        let mut value = json!({
            "template":"provisioned_room", "planner":self.planner(),
            "layout":self.layout.canonical_value(),
        });
        if let Some(options) = &self.prerequisites {
            value["prerequisites"] = options.clone();
        }
        if let Some(policy) = self.acquire_resources {
            value["acquire_resources"] = json!({"assign_labor":policy.assign_labor});
        }
        value.to_string()
    }

    /// Current semantic completion of the entire original room, independent of
    /// any acquisition stage's material stock or a prior attempt's action IDs.
    /// Only exact reciprocal, complete item custody satisfies a furnishing.
    pub(crate) fn semantic_goal_truth(&self, snapshot: &WorldSnapshot) -> Result<PredicateTruth> {
        let (origin, template) = self.layout.geometry();
        let layout = BlueprintPlanner.layout(origin, template)?;
        let slots = furniture_slots(&layout, self.layout.furniture())?;
        validate_complete_occupancy(snapshot, &layout)?;
        let evidence = PredicateEvidence::laboratory(snapshot)?;
        // Valid owned placements can still be in progress while the full room
        // goal is observed. They do not count as installed furniture.
        let retained = retained_installations(snapshot, &layout, &slots, true)?;
        let mut terrain_complete = true;
        let mut terrain_unknown = false;
        let terrain = layout
            .excavations()
            .iter()
            .map(|part| Predicate::RegionTerrain {
                area: part.area,
                tile_code: effects::dig_target_tile_code(part.mode),
            })
            .chain(layout.office_wall_conditions());
        for condition in terrain {
            match evidence.evaluate(&condition)? {
                PredicateTruth::True => {}
                PredicateTruth::False => terrain_complete = false,
                PredicateTruth::Unknown => terrain_unknown = true,
            }
        }
        if terrain_unknown {
            Ok(PredicateTruth::Unknown)
        } else if terrain_complete && retained.len() == slots.len() {
            Ok(PredicateTruth::True)
        } else {
            Ok(PredicateTruth::False)
        }
    }

    fn source_digest(&self, residual: bool) -> Digest32 {
        let domain: &[u8] = if self.uses_remaining_terrain() {
            if residual {
                b"dfmcp-provisioned-room-residual-source/4\0"
            } else {
                b"dfmcp-provisioned-room-source/4\0"
            }
        } else if self.is_staged() {
            if residual {
                b"dfmcp-provisioned-room-residual-source/3\0"
            } else {
                b"dfmcp-provisioned-room-source/3\0"
            }
        } else {
            match (self.is_resource_aware(), residual) {
                (false, false) => b"dfmcp-provisioned-room-source/1\0",
                (false, true) => b"dfmcp-provisioned-room-residual-source/1\0",
                (true, false) => b"dfmcp-provisioned-room-source/2\0",
                (true, true) => b"dfmcp-provisioned-room-residual-source/2\0",
            }
        };
        let mut source_bytes = domain.to_vec();
        source_bytes.extend_from_slice(self.canonical_json().as_bytes());
        Digest32::of_bytes(&source_bytes)
    }

    fn resource_workflow(&self, stage: &str, production: &Json) -> Result<Json> {
        let original_request: Json = serde_json::from_str(&self.canonical_json())
            .map_err(|_| invariant("canonical original room request could not be decoded"))?;
        let mut workflow = json!({
            "schema":if self.uses_remaining_terrain() { "dfmcp.staged-resource-room/2" } else if self.is_staged() { "dfmcp.staged-resource-room/1" } else { "dfmcp.resource-room/1" },
            "stage":stage,
            "planner":self.planner(), "original_request":original_request,
            "requirements":production.get("resource_workflow")
                .and_then(|workflow| workflow.get("requirements"))
                .cloned().unwrap_or_else(|| json!([])),
            "next_stage_requires_separate_review":stage != "room",
            "automatic_continuation":false,
            "acquisition_proves_room_goal":false,
            "future_inventory_is_not_credit":true,
        });
        if self.is_staged() {
            workflow["stage_policy"] =
                json!("observed_materials_then_furniture_then_terrain_then_installation");
            workflow["stage_completion_is_project_completion"] = json!(false);
        }
        Ok(workflow)
    }

    pub(crate) fn compile(
        &self,
        id: IntentId,
        snapshot: &WorldSnapshot,
        summary: &str,
    ) -> Result<(Intent, Json)> {
        self.compile_inner(id, snapshot, summary, false, None)
    }

    /// A separately versioned pursuit can retain exact completed installations.
    /// The caller owns current authority, original lineage and quiescence checks;
    /// pure archived reconstruction must not consult a mutable goal book.
    pub(crate) fn compile_residual(
        &self,
        id: IntentId,
        snapshot: &WorldSnapshot,
        summary: &str,
    ) -> Result<(Intent, Json)> {
        self.compile_inner(id, snapshot, summary, true, None)
    }

    pub(crate) fn access_geometry(&self) -> Result<(BlueprintLayout, Vec<MapCoord>)> {
        let (origin, template) = self.layout.geometry();
        let layout = BlueprintPlanner.layout(origin, template)?;
        let targets = furniture_slots(&layout, self.layout.furniture())?
            .into_iter()
            .map(|slot| slot.location)
            .collect();
        Ok((layout, targets))
    }

    pub(crate) fn compile_with_access(
        &self,
        id: IntentId,
        snapshot: &WorldSnapshot,
        residual: bool,
        access: &RoomAccessBuilder<'_>,
    ) -> Result<(Intent, Json)> {
        self.compile_inner(id, snapshot, "", residual, Some(access))
    }

    fn compile_inner(
        &self,
        id: IntentId,
        snapshot: &WorldSnapshot,
        summary: &str,
        residual: bool,
        access_builder: Option<&RoomAccessBuilder<'_>>,
    ) -> Result<(Intent, Json)> {
        if snapshot.graph.entities.len() > MAX_ENTITIES {
            return Err(bounds(
                "room provisioning exceeds its complete entity scan bound",
            ));
        }
        let (origin, template) = self.layout.geometry();
        let layout = BlueprintPlanner.layout(origin, template.clone())?;
        if !layout.office_walls().is_empty() {
            let evidence = PredicateEvidence::laboratory(snapshot)?;
            for condition in layout.office_wall_conditions() {
                if evidence.evaluate(&condition)? != PredicateTruth::True {
                    return Err(invalid(
                        "private office requires observed solid walls around each room",
                    ));
                }
            }
        }
        let slots = furniture_slots(&layout, self.layout.furniture())?;
        if self.is_resource_aware() {
            validate_complete_occupancy(snapshot, &layout)?;
        }
        let retained = if residual {
            retained_installations(snapshot, &layout, &slots, false)?
        } else {
            reject_occupied_geometry(snapshot, &layout)?;
            BTreeMap::new()
        };
        let excavations = BlueprintPlanner.compile_blueprint_intent(
            id,
            snapshot.anchor(),
            origin,
            template,
            &spatial_index(snapshot)?,
        )?;
        let mut needed = BTreeMap::<&'static str, usize>::new();
        for slot in &slots {
            *needed.entry(slot.kind.item_token()).or_default() += 1;
        }
        let mut supply = BTreeMap::<&'static str, VecDeque<(EntityId, bool)>>::new();
        let mut quotas = Vec::new();
        let mut inventory = Vec::new();
        for kind in self.layout.furniture() {
            let token = kind.item_token();
            let required = *needed
                .get(token)
                .ok_or_else(|| invariant("missing slot count"))?;
            let retained_count = retained.values().filter(|item| item.kind == *kind).count();
            let remaining = required.checked_sub(retained_count).ok_or_else(|| {
                invariant("retained furnishings exceed the complete original slot count")
            })?;
            if residual && remaining == 0 {
                supply.insert(token, VecDeque::new());
                inventory.push(json!({
                    "item":token, "required":required, "retained_installations":retained_count,
                    "remaining_furnishings":0, "observed_aggregate":null,
                    "inventory_inspected":false, "eligible_items_selected":0,
                    "new_items_required":0, "procurement_stock_target":null,
                    "legacy_or_unallocated_stock_is_not_item_credit":true,
                }));
                continue;
            }
            let available = effects::loose_furniture_items(snapshot, *kind)?;
            let selected = available.len().min(remaining);
            let missing = remaining - selected;
            let stock = observed_stock(snapshot, *kind)?;
            let minimum = if missing == 0 {
                None
            } else {
                let minimum =
                    stock
                        .checked_add(u64::try_from(missing).map_err(|_| {
                            bounds("room material deficit exceeds its representation")
                        })?)
                        .and_then(|value| u32::try_from(value).ok())
                        .ok_or_else(|| {
                            bounds("room procurement exceeds the finite production quota bound")
                        })?;
                quotas.push(json!({"item":token, "minimum":minimum}));
                Some(minimum)
            };
            supply.insert(
                token,
                available
                    .into_iter()
                    .take(selected)
                    .map(|id| (id, false))
                    .collect(),
            );
            let mut row = json!({
                "item":token, "required":required, "observed_aggregate":stock,
                "eligible_items_selected":selected, "new_items_required":missing,
                "procurement_stock_target":minimum,
                "legacy_or_unallocated_stock_is_not_item_credit":true,
            });
            if residual {
                row["retained_installations"] = json!(retained_count);
                row["remaining_furnishings"] = json!(remaining);
                row["inventory_inspected"] = json!(true);
            }
            inventory.push(row);
        }
        let mut requested_actions = Vec::new();
        let mut production_analysis = Json::Null;
        let mut acquisition_stage = None;
        let mut furniture_terminal = None;
        let mut deferred_production_steps = 0;
        if !quotas.is_empty() {
            let mut source = json!({"template":"production", "quotas":quotas});
            if let Some(options) = &self.prerequisites {
                source["prerequisites"] = options.clone();
                // The legacy complete room owns one setup staffing decision.
                // A staged factory retains the production compiler's own setup
                // policy and exact capacity-bound program; room labor is
                // enabled only in a later reviewed terrain/furnishing stage.
                if self.setup_workforce.is_some()
                    && !self.is_staged()
                    && let Some(options) = source["prerequisites"].as_object_mut()
                {
                    options.remove("workforce");
                }
            }
            if let Some(policy) = self.acquire_resources {
                source["acquire_resources"] = json!({"assign_labor":policy.assign_labor});
            }
            let production = ProductionRequest::parse_current(&source.to_string())?;
            let compiled = production.compile(snapshot)?;
            if let Some(acquisition) = compiled.acquisition_stage() {
                // Downstream setup is inspected only to reject impossible
                // geometry, access and staffing before spending finite stock.
                // The returned executable program remains the exact harvest
                // stage and never contains these unfunded setup actions.
                let preflight = production.room_resource_preflight_actions(snapshot)?;
                requested_actions = preflight.setup_actions;
                deferred_production_steps = preflight.production_steps;
                acquisition_stage = Some(acquisition.clone());
            } else {
                let mut procurement = Intent {
                    id,
                    anchor: snapshot.anchor(),
                    summary: "procure original room furnishings".to_owned(),
                    terminal_condition: compiled.terminal.clone(),
                    constraints: vec![Constraint::MaxRisk(RiskTier::Guarded)],
                    requested_actions: parse_steps(&compiled.actions)?,
                };
                compiled.apply_capacity_horizon(&mut procurement)?;
                if self.is_staged() {
                    furniture_terminal = Some(procurement.terminal_condition.clone());
                }
                requested_actions = procurement.requested_actions;
            }
            production_analysis = compiled.analysis;
        }
        reject_workshop_overlap(&layout, &requested_actions)?;
        let access = access_builder
            .map(|build| {
                let targets: Vec<_> = slots.iter().map(|slot| slot.location).collect();
                build(&layout, &targets, &requested_actions)
            })
            .transpose()?;
        let mut excavation_parts = Vec::new();
        for requested in excavations.requested_actions {
            excavation_parts.push(if self.uses_remaining_terrain() {
                staged_excavations(snapshot, requested)?
            } else if residual || self.is_staged() {
                residual_excavations(snapshot, requested, retained.values())?
            } else {
                vec![requested]
            });
        }
        let mut mining_dependency = None;
        let mut construction_dependency = None;
        // Before depleting a finite source, prove the downstream room can be
        // staffed too. Without explicit complete-project setup permission this
        // may reuse observed labor, but may not synthesize any labor enable.
        let setup_policy = self.setup_workforce.or_else(|| {
            (acquisition_stage.is_some() || furniture_terminal.is_some()).then_some(false)
        });
        let setup_staffing = if let Some(allow_assign) = setup_policy {
            use dfmcp_intent::workforce_planning::{ProjectSetupLabor, ProjectSetupStaffing};
            let mut required = Vec::new();
            let evidence = dfmcp_world::PredicateEvidence::laboratory(snapshot)?;
            let mut needs_mining = requested_actions
                .iter()
                .any(|step| matches!(step.action, Action::DesignateDig { .. }))
                || access
                    .as_ref()
                    .is_some_and(|part| !part.excavations.is_empty());
            for step in excavation_parts.iter().flatten() {
                if let Action::DesignateDig { area, mode } = step.action
                    && !evidence.establishes(&Predicate::RegionTerrain {
                        area,
                        tile_code: effects::dig_target_tile_code(mode),
                    })?
                {
                    needs_mining = true;
                    break;
                }
            }
            // Keep original terrain goals and designation identities, but an
            // already completed designation needs no worker. Unknown terrain
            // never establishes that this prerequisite can be omitted.
            if needs_mining {
                required.push(ProjectSetupLabor::Mining);
            }
            if slots.len() > retained.len()
                || requested_actions
                    .iter()
                    .any(|step| matches!(step.action, Action::Build { .. }))
            {
                required.push(ProjectSetupLabor::Construction);
            }
            let staffing = ProjectSetupStaffing::plan(snapshot, &required, allow_assign)?;
            if furniture_terminal.is_none() {
                mining_dependency =
                    crate::project_staffing::dependency(&staffing, ProjectSetupLabor::Mining);
                construction_dependency =
                    crate::project_staffing::dependency(&staffing, ProjectSetupLabor::Construction);
                let offset = step_number(staffing.actions.len())?;
                for requested in &mut requested_actions {
                    for dependency in &mut requested.depends_on {
                        *dependency = dependency
                            .checked_add(offset)
                            .ok_or_else(|| bounds("project setup dependency overflow"))?;
                    }
                    match requested.action {
                        Action::DesignateDig { .. } => crate::project_staffing::require_dependency(
                            requested,
                            mining_dependency,
                        ),
                        Action::Build { .. } => crate::project_staffing::require_dependency(
                            requested,
                            construction_dependency,
                        ),
                        _ => {}
                    }
                    // These are generated procurement defaults, never caller
                    // deadlines. Seal them only after the complete room program
                    // exists, so mining and placement share its finite queue and
                    // every created-entity predicate uses the final step identity.
                    requested.obligation = None;
                }
                let mut actions = staffing.actions.clone();
                actions.extend(requested_actions);
                requested_actions = actions;
                crate::project_staffing::shift_production_report(&mut production_analysis, offset)?;
            }
            Some(staffing)
        } else {
            None
        };
        if let Some(acquisition) = acquisition_stage {
            let deferred_steps = requested_actions.len()
                + deferred_production_steps
                + excavation_parts.iter().map(Vec::len).sum::<usize>()
                + access.as_ref().map_or(0, |part| part.excavations.len())
                + slots.len().saturating_sub(retained.len());
            if deferred_steps > MAX_STEPS {
                return Err(bounds(
                    "resource acquisition cannot fund a room exceeding 64 deferred production, excavation and placement steps",
                ));
            }
            if acquisition.source_anchor != snapshot.anchor()
                || acquisition.requested_actions.is_empty()
                || !acquisition
                    .requested_actions
                    .iter()
                    .any(|step| matches!(step.action, Action::HarvestResource { .. }))
                || acquisition.requested_actions.iter().any(|step| {
                    !matches!(
                        step.action,
                        Action::HarvestResource { .. } | Action::SetLabor { enabled: true, .. }
                    )
                })
            {
                return Err(invariant(
                    "room acquisition escaped its exact finite-resource stage",
                ));
            }
            let digest = self.source_digest(residual);
            let label = if summary.is_empty() {
                "acquire finite materials for the complete original room"
            } else {
                summary
            };
            let sealed_summary = seal_summary(label, digest)?;
            let workflow = self.resource_workflow("acquire_resources", &production_analysis)?;
            let mut analysis = json!({
                "template":"provisioned_room",
                "planner":if residual { self.residual_planner() } else { self.planner() },
                "source_binding":{"room_source_digest":digest.to_hex(), "original_request_preserved":true},
                "layout":self.layout.canonical_value(), "inventory":inventory,
                "production":production_analysis, "allocation":[],
                "excavation":{"parts":layout.excavations().len(), "tiles":layout.tile_count(), "deferred":true},
                "goal":"the observed finite material stock required by this acquisition stage",
                "goal_scope":"resource_acquisition_stage",
                "semantic_room_goal":"all original excavation regions and every exact installed furnishing",
                "resource_workflow":workflow,
                "downstream_preflight":{"geometry":true, "workshops":true, "staffing":true,
                    "deferred_steps":deferred_steps, "execution_deferred":true},
                "intermediate_stock_quotas_are_final_goals":false,
                "room_assignment_created":false, "native_admission_changed":false,
            });
            if residual {
                analysis["source_planner"] = json!(self.planner());
                analysis["retained_placements"] = json!(retained.len());
                analysis["new_placements"] = json!(0);
                analysis["proves_old_exact_action_goal"] = json!(false);
                analysis["pursuit"] =
                    json!("new reviewed resource stage for every original room target");
            }
            if let Some(access) = access {
                analysis["access"] = access.analysis;
                analysis["downstream_preflight"]["access"] = json!(true);
            }
            if let Some(staffing) = setup_staffing {
                analysis["deferred_setup_workforce"] = crate::project_staffing::report(&staffing);
            }
            return Ok((
                Intent {
                    id,
                    anchor: snapshot.anchor(),
                    summary: sealed_summary,
                    terminal_condition: acquisition.terminal_condition,
                    constraints: vec![Constraint::MaxRisk(RiskTier::Guarded)],
                    requested_actions: acquisition.requested_actions,
                },
                analysis,
            ));
        }
        let mut production_dependencies = Vec::new();
        for (index, requested) in requested_actions.iter().enumerate() {
            match &requested.action {
                Action::Build { footprint, .. } => {
                    if layout
                        .excavations()
                        .iter()
                        .any(|part| overlap(*footprint, part.area))
                    {
                        return Err(precondition(
                            "a planned production workshop overlaps the original room excavation",
                        ));
                    }
                }
                Action::CreateWorkOrder {
                    job_token, amount, ..
                } => {
                    let token = effects::work_order_output_item(job_token)
                        .ok_or_else(|| invariant("room procurement escaped its closed recipes"))?;
                    let outputs = supply.get_mut(token).ok_or_else(|| {
                        invariant("room procurement created an unrequested output")
                    })?;
                    let step = step_number(index)?;
                    production_dependencies.push(step);
                    let key = derive_step_idempotency_key(
                        id,
                        snapshot.anchor(),
                        StepId::new(step),
                        &requested.action.normalized(),
                    );
                    let order = effects::created_entity_id(&key, 0);
                    if usize::try_from(*amount)
                        .ok()
                        .is_none_or(|count| count > MAX_SLOTS)
                    {
                        return Err(bounds("room procurement exceeds sixteen new items"));
                    }
                    for ordinal in 1..=*amount {
                        let item = effects::produced_item_id(order, ordinal);
                        if snapshot.graph.entities.contains_key(&item) {
                            return Err(DfmcpError::new(
                                ErrorCode::Conflict,
                                "future room item identity already exists",
                            ));
                        }
                        outputs.push_back((item, true));
                    }
                }
                _ => {}
            }
        }
        // This generation waits for observed manufactured items before it
        // derives any room placement identity. The original request remains
        // the semantic goal; this executable plan owns only procurement.
        if let Some(terminal_condition) = furniture_terminal {
            let deferred_steps = requested_actions.len()
                + setup_staffing
                    .as_ref()
                    .map_or(0, |staffing| staffing.actions.len())
                + excavation_parts.iter().map(Vec::len).sum::<usize>()
                + access.as_ref().map_or(0, |part| part.excavations.len())
                + slots.len().saturating_sub(retained.len());
            if deferred_steps > MAX_STEPS
                || !requested_actions
                    .iter()
                    .any(|step| matches!(step.action, Action::CreateWorkOrder { .. }))
                || requested_actions.iter().any(|step| {
                    !matches!(
                        step.action,
                        Action::CreateWorkOrder { .. }
                            | Action::Build { .. }
                            | Action::DesignateDig { .. }
                            | Action::SetLabor { enabled: true, .. }
                    )
                })
            {
                return Err(bounds(
                    "staged room procurement requires a bounded complete setup and furniture program",
                ));
            }
            let digest = self.source_digest(residual);
            let label = if summary.is_empty() {
                "produce observed furnishings for the complete original room"
            } else {
                summary
            };
            let workflow = self.resource_workflow("produce_furniture", &production_analysis)?;
            let mut analysis = json!({
                "template":"provisioned_room",
                "planner":if residual { self.residual_planner() } else { self.planner() },
                "source_binding":{"room_source_digest":digest.to_hex(), "original_request_preserved":true},
                "layout":self.layout.canonical_value(), "inventory":inventory,
                "production":production_analysis, "allocation":[],
                "excavation":{"parts":layout.excavations().len(), "tiles":layout.tile_count(), "deferred":true},
                "goal":"the observed furniture stock required by this production stage",
                "goal_scope":"furniture_production_stage",
                "semantic_room_goal":"all original excavation regions and every exact installed furnishing",
                "resource_workflow":workflow,
                "downstream_preflight":{"geometry":true, "workshops":true, "staffing":true,
                    "deferred_steps":deferred_steps, "execution_deferred":true},
                "intermediate_stock_quotas_are_final_goals":false,
                "room_assignment_created":false, "native_admission_changed":false,
                "retained_placements":retained.len(), "new_placements":0,
            });
            if residual {
                analysis["source_planner"] = json!(self.planner());
                analysis["proves_old_exact_action_goal"] = json!(false);
            }
            if let Some(access) = access {
                analysis["access"] = access.analysis;
                analysis["downstream_preflight"]["access"] = json!(true);
            }
            if let Some(staffing) = setup_staffing {
                analysis["deferred_setup_workforce"] = crate::project_staffing::report(&staffing);
            }
            return Ok((
                Intent {
                    id,
                    anchor: snapshot.anchor(),
                    summary: seal_summary(label, digest)?,
                    terminal_condition,
                    constraints: vec![Constraint::MaxRisk(RiskTier::Guarded)],
                    requested_actions,
                },
                analysis,
            ));
        }
        let excavation_offset = step_number(requested_actions.len())?;
        let mut terminal = vec![excavations.terminal_condition];
        let mut excavation_steps: Vec<Vec<u32>> = Vec::new();
        for parts in excavation_parts {
            let mut steps = Vec::new();
            for mut requested in parts {
                // This compiler generation uses the reference model's work-scaled
                // dig horizon. StaticPlanner seals the default obligation and then
                // starts dependent placement horizons after that deadline. Keep
                // the legacy blueprint compiler's fixed horizon unchanged.
                if matches!(requested.action, Action::DesignateDig { .. }) {
                    requested.obligation = None;
                }
                if residual || self.is_staged() {
                    let mut dependencies = Vec::new();
                    for dependency in &requested.depends_on {
                        dependencies.extend_from_slice(
                            excavation_steps.get(*dependency as usize).ok_or_else(|| {
                                invariant("residual excavation dependency is not an earlier part")
                            })?,
                        );
                    }
                    dependencies.sort_unstable();
                    dependencies.dedup();
                    requested.depends_on = dependencies;
                } else {
                    for dependency in &mut requested.depends_on {
                        *dependency = dependency
                            .checked_add(excavation_offset)
                            .ok_or_else(|| bounds("room excavation dependency overflow"))?;
                    }
                }
                crate::project_staffing::require_dependency(&mut requested, mining_dependency);
                steps.push(step_number(requested_actions.len())?);
                requested_actions.push(requested);
            }
            excavation_steps.push(steps);
        }
        let mut access_steps = Vec::new();
        if let Some(access) = &access {
            for excavation in &access.excavations {
                let postcondition = Predicate::RegionTerrain {
                    area: excavation.area,
                    tile_code: effects::dig_target_tile_code(excavation.mode),
                };
                terminal.push(postcondition.clone());
                access_steps.push(step_number(requested_actions.len())?);
                requested_actions.push(RequestedAction {
                    action: Action::DesignateDig {
                        area: excavation.area,
                        mode: excavation.mode,
                    },
                    preconditions: Vec::new(),
                    postconditions: vec![postcondition],
                    compensation: None,
                    obligation: None,
                    depends_on: mining_dependency.into_iter().collect(),
                });
            }
            terminal.push(access.terminal.clone());
        }
        // A separately reviewed terrain stage precedes installation. A
        // completed terrain region is omitted only from this new generation's
        // action program; every original terrain requirement remains terminal.
        if self.is_staged()
            && requested_actions
                .iter()
                .any(|step| matches!(step.action, Action::DesignateDig { .. }))
        {
            let deferred_steps =
                requested_actions.len() + slots.len().saturating_sub(retained.len());
            if deferred_steps > MAX_STEPS
                || requested_actions.iter().any(|step| {
                    !matches!(
                        step.action,
                        Action::DesignateDig { .. } | Action::SetLabor { enabled: true, .. }
                    )
                })
            {
                return Err(bounds(
                    "staged room excavation escaped its complete terrain program",
                ));
            }
            let digest = self.source_digest(residual);
            let label = if summary.is_empty() {
                "excavate observed terrain for the complete original room"
            } else {
                summary
            };
            let terminal_condition = Predicate::All(terminal).normalized();
            terminal_condition.validate_shape()?;
            let workflow = self.resource_workflow("excavate_room", &production_analysis)?;
            let mut analysis = json!({
                "template":"provisioned_room",
                "planner":if residual { self.residual_planner() } else { self.planner() },
                "source_binding":{"room_source_digest":digest.to_hex(), "original_request_preserved":true},
                "layout":self.layout.canonical_value(), "inventory":inventory,
                "production":production_analysis, "allocation":[],
                "excavation":{"parts":layout.excavations().len(), "tiles":layout.tile_count()},
                "goal":"all original room terrain and this stage's connected access",
                "goal_scope":"room_excavation_stage",
                "semantic_room_goal":"all original excavation regions and every exact installed furnishing",
                "resource_workflow":workflow,
                "intermediate_stock_quotas_are_final_goals":false,
                "room_assignment_created":false, "native_admission_changed":false,
                "retained_placements":retained.len(), "new_placements":0,
                "remaining_furnishings":slots.len().saturating_sub(retained.len()),
            });
            if residual {
                analysis["source_planner"] = json!(self.planner());
                analysis["proves_old_exact_action_goal"] = json!(false);
            }
            if let Some(access) = access {
                analysis["access"] = access.analysis;
            }
            if let Some(staffing) = setup_staffing {
                analysis["setup_workforce"] = crate::project_staffing::report(&staffing);
            }
            return Ok((
                Intent {
                    id,
                    anchor: snapshot.anchor(),
                    summary: seal_summary(label, digest)?,
                    terminal_condition,
                    constraints: vec![Constraint::MaxRisk(RiskTier::Guarded)],
                    requested_actions,
                },
                analysis,
            ));
        }
        let mut allocation = Vec::new();
        let mut allocated_ids = BTreeSet::new();
        for (slot_index, slot) in slots.into_iter().enumerate() {
            if let Some(installation) = retained.get(&slot_index) {
                if !allocated_ids.insert(installation.item) {
                    return Err(invariant(
                        "a retained item was allocated to two room targets",
                    ));
                }
                terminal.extend(effects::furniture_completion_predicates(installation));
                allocation.push(json!({
                    "kind":slot.kind.as_str(), "item_token":slot.kind.item_token(),
                    "item":installation.item.get().to_string(),
                    "building":installation.building.get().to_string(),
                    "location":[slot.location.x,slot.location.y,slot.location.z],
                    "supply":"retained_installation", "step":null, "excavation_steps":[],
                }));
                continue;
            }
            let (item, manufactured) = supply
                .get_mut(slot.kind.item_token())
                .and_then(VecDeque::pop_front)
                .ok_or_else(|| invariant("room procurement omitted an original furnishing"))?;
            if !allocated_ids.insert(item) {
                return Err(invariant("an exact item was allocated to two room targets"));
            }
            let action = Action::PlaceFurniture {
                kind: slot.kind,
                item,
                location: slot.location,
            };
            let step = step_number(requested_actions.len())?;
            let key = derive_step_idempotency_key(
                id,
                snapshot.anchor(),
                StepId::new(step),
                &action.normalized(),
            );
            let postconditions =
                effects::default_postconditions(&action, &key, snapshot.fortress_id);
            if postconditions.is_empty() {
                return Err(invariant(
                    "item-backed placement has no registered completion proof",
                ));
            }
            terminal.extend(postconditions.iter().cloned());
            let room_dependencies = excavation_steps
                .get(slot.excavation)
                .ok_or_else(|| invariant("room placement excavation is missing"))?;
            let mut depends_on = production_dependencies.clone();
            depends_on.extend_from_slice(room_dependencies);
            if access.is_some() {
                // Hauling approaches require the complete intended circulation,
                // including doorway/spine parts outside the furnishing's room.
                depends_on.extend(excavation_steps.iter().flatten().copied());
                depends_on.extend_from_slice(&access_steps);
            }
            depends_on.extend(construction_dependency);
            depends_on.sort_unstable();
            depends_on.dedup();
            requested_actions.push(RequestedAction {
                action,
                preconditions: Vec::new(),
                postconditions,
                compensation: None,
                obligation: None,
                depends_on,
            });
            let mut row = json!({
                "kind":slot.kind.as_str(), "item_token":slot.kind.item_token(),
                "item":item.get().to_string(), "location":[slot.location.x,slot.location.y,slot.location.z],
                "supply":if manufactured { "planned_production" } else { "observed_loose_item" },
                "step":step, "excavation_step":room_dependencies.first(),
            });
            if residual {
                row["excavation_steps"] = json!(room_dependencies);
            }
            allocation.push(row);
        }
        if requested_actions.len() > MAX_STEPS {
            return Err(bounds(
                "provisioned room exceeds 64 combined production, excavation and placement steps",
            ));
        }
        if supply.values().any(|items| !items.is_empty()) {
            return Err(invariant(
                "room procurement produced excess unassigned items",
            ));
        }
        let digest = self.source_digest(residual);
        let label = if summary.is_empty() {
            "provision the complete original room"
        } else {
            summary
        };
        let sealed_summary = seal_summary(label, digest)?;
        let terminal_condition = Predicate::All(terminal).normalized();
        terminal_condition.validate_shape()?;
        let intent = Intent {
            id,
            anchor: snapshot.anchor(),
            summary: sealed_summary,
            terminal_condition,
            constraints: vec![Constraint::MaxRisk(RiskTier::Guarded)],
            requested_actions,
        };
        let mut analysis = json!({
            "template":"provisioned_room", "planner":if residual { self.residual_planner() } else { self.planner() },
            "source_binding":{"room_source_digest":digest.to_hex(), "original_request_preserved":true},
            "layout":self.layout.canonical_value(), "inventory":inventory,
            "production":production_analysis, "allocation":allocation,
            "excavation":{"parts":layout.excavations().len(), "tiles":layout.tile_count()},
            "goal":"all original excavation regions and every exact installed furnishing",
            "intermediate_stock_quotas_are_final_goals":false,
            "room_assignment_created":false, "native_admission_changed":false,
        });
        if residual {
            analysis["source_planner"] = json!(self.planner());
            analysis["retained_placements"] = json!(retained.len());
            analysis["new_placements"] = json!(allocated_ids.len() - retained.len());
            analysis["proves_old_exact_action_goal"] = json!(false);
            analysis["pursuit"] = json!("new reviewed pursuit of every original room target");
        }
        if let Some(access) = access {
            analysis["access"] = access.analysis;
        }
        if let Some(staffing) = setup_staffing {
            analysis["setup_workforce"] = crate::project_staffing::report(&staffing);
        }
        if self.is_resource_aware() {
            analysis["goal_scope"] = json!("reviewed_room_pursuit");
            analysis["resource_workflow"] =
                self.resource_workflow("room", &analysis["production"])?;
        }
        Ok((intent, analysis))
    }
}

struct Slot {
    kind: FurnitureKind,
    location: MapCoord,
    excavation: usize,
}

fn seal_summary(label: &str, digest: Digest32) -> Result<String> {
    let summary = format!("{label} [provisioned room source {}]", digest.to_hex());
    if summary.len() > StaticPlanner::default().policy.max_string_bytes || summary.contains('\0') {
        return Err(invalid(
            "room summary plus source seal exceeds the planner bound; supply a shorter summary",
        ));
    }
    Ok(summary)
}

fn reject_workshop_overlap(layout: &BlueprintLayout, actions: &[RequestedAction]) -> Result<()> {
    if actions.iter().any(|step| {
        let area = match step.action {
            Action::DesignateDig { area, .. } => area,
            Action::Build { footprint, .. } => footprint,
            _ => return false,
        };
        layout
            .office_walls()
            .iter()
            .any(|wall| overlap(area, *wall))
    }) {
        return Err(precondition(
            "workshop preparation would breach an original office wall",
        ));
    }
    if actions.iter().any(|step| {
        matches!(step.action, Action::Build { footprint, .. }
            if layout.excavations().iter().any(|part| overlap(footprint, part.area)))
    }) {
        return Err(precondition(
            "a planned production workshop overlaps the original room excavation",
        ));
    }
    Ok(())
}

/// The semantic census must not silently ignore a canonical building alias or
/// an unqualified footprint. Historical room generations retain their original
/// behavior; new resource stages require this complete source before harvesting.
fn validate_complete_occupancy(snapshot: &WorldSnapshot, layout: &BlueprintLayout) -> Result<()> {
    for (id, area) in laboratory_building_footprints(snapshot)? {
        let building = snapshot
            .graph
            .entities
            .get(&id)
            .ok_or_else(|| invariant("complete occupancy lost its building"))?;
        if building.kind != EntityKind::Building
            && layout
                .excavations()
                .iter()
                .any(|part| overlap(area, part.area))
        {
            return Err(precondition(
                "an aliased building occupies the original room geometry without exact furniture custody",
            ));
        }
    }
    Ok(())
}

/// Retain only complete exact-item furniture at the original requested slots.
/// An occupied tile is never interpreted as useful inventory by its name alone.
fn retained_installations(
    snapshot: &WorldSnapshot,
    layout: &BlueprintLayout,
    slots: &[Slot],
    observe_incomplete: bool,
) -> Result<BTreeMap<usize, effects::FurnitureInstallation>> {
    let mut positions = BTreeMap::new();
    for (index, slot) in slots.iter().enumerate() {
        if positions.insert(slot.location, index).is_some() {
            return Err(invariant(
                "the original room contains duplicate furnishing slots",
            ));
        }
    }
    let mut retained = BTreeMap::new();
    let mut items = BTreeSet::new();
    let mut occupied_slots = BTreeSet::new();
    for building in snapshot
        .graph
        .entities
        .values()
        .filter(|record| record.kind == EntityKind::Building)
    {
        let Some(area) = effects::occupied_building_footprint(snapshot, building.id)? else {
            continue;
        };
        if !layout
            .excavations()
            .iter()
            .any(|part| overlap(area, part.area))
        {
            continue;
        }
        let slot_index = positions
            .get(&area.min)
            .copied()
            .filter(|_| area.min == area.max)
            .ok_or_else(|| {
                precondition(
                    "original room geometry is occupied outside an exact requested furnishing slot",
                )
            })?;
        let slot = &slots[slot_index];
        let incomplete = observe_incomplete
            && matches!(
                building
                    .fields
                    .get(effects::CONSTRUCTION_STAGE_FIELD)
                    .and_then(|fact| laboratory_fact_value(fact, snapshot.tick)),
                Some(Value::Text(stage))
                    if stage == effects::STAGE_PLANNED
                        || stage == effects::STAGE_UNDER_CONSTRUCTION
            );
        let installation = if incomplete {
            let item = match building
                .fields
                .get(effects::FURNITURE_SOURCE_ITEM_FIELD)
                .and_then(|fact| laboratory_fact_value(fact, snapshot.tick))
            {
                Some(Value::Entity(item)) => *item,
                _ => {
                    return Err(precondition(
                        "pending furniture has no qualified exact source item",
                    ));
                }
            };
            effects::validate_furniture_identity(
                snapshot,
                building.id,
                slot.kind,
                item,
                slot.location,
            )?;
            effects::validate_furniture_binding(snapshot, building.id)?;
            effects::FurnitureInstallation {
                building: building.id,
                kind: slot.kind,
                item,
                location: slot.location,
            }
        } else {
            effects::inspect_complete_furniture(snapshot, building.id)?
        };
        if installation.kind != slot.kind || installation.location != slot.location {
            return Err(precondition(
                "occupied room slot does not contain its requested furniture kind and location",
            ));
        }
        let target = effects::dig_target_tile_code(layout.excavations()[slot.excavation].mode);
        if snapshot.tile_code_at(installation.location) != Some(target) {
            return Err(precondition(
                "a retained installation does not stand on its original observed room terrain",
            ));
        }
        if !items.insert(installation.item) || !occupied_slots.insert(slot_index) {
            return Err(precondition(
                "duplicate furniture occupancy cannot satisfy distinct original room slots",
            ));
        }
        if !incomplete {
            retained.insert(slot_index, installation);
        }
    }
    Ok(retained)
}

/// The staged generation reviews only terrain still requiring work. Merge
/// identical horizontal runs on consecutive rows, preserving exact holes for
/// every completed tile (including retained installations). Earlier compiler
/// generations keep their original partition and already-satisfied actions.
/// The caller retains every original region in the complete terminal goal.
fn staged_excavations(
    snapshot: &WorldSnapshot,
    requested: RequestedAction,
) -> Result<Vec<RequestedAction>> {
    let Action::DesignateDig { area, mode } = requested.action else {
        return Err(invariant(
            "staged room excavation escaped its closed action family",
        ));
    };
    if area.min.z != area.max.z
        || area
            .tile_count()
            .is_none_or(|tiles| tiles > dfmcp_intent::blueprint::layout::MAX_BLUEPRINT_TILES)
    {
        return Err(bounds(
            "staged room excavation exceeds its bounded single-level domain",
        ));
    }
    effects::validate_dig_terrain(snapshot, area, mode)?;
    let target = effects::dig_target_tile_code(mode);
    let mut pieces = Vec::new();
    let mut open = BTreeMap::<(i32, i32), MapCuboid>::new();
    for y in area.min.y..=area.max.y {
        let mut runs = Vec::new();
        let mut start = None;
        for x in area.min.x..=area.max.x {
            if snapshot.tile_code_at(MapCoord::new(x, y, area.min.z)) != Some(target) {
                start.get_or_insert(x);
            } else if let Some(min_x) = start.take() {
                runs.push((min_x, x - 1));
            }
        }
        if let Some(min_x) = start {
            runs.push((min_x, area.max.x));
        }
        let mut next = BTreeMap::new();
        for (min_x, max_x) in runs {
            let end = MapCoord::new(max_x, y, area.min.z);
            let piece = match open.remove(&(min_x, max_x)) {
                Some(prior) => MapCuboid::new(prior.min, end)?,
                None => MapCuboid::new(MapCoord::new(min_x, y, area.min.z), end)?,
            };
            next.insert((min_x, max_x), piece);
        }
        pieces.extend(open.into_values());
        if pieces.len() + next.len() > MAX_STEPS {
            return Err(bounds(
                "staged room excavation exceeds 64 exact remaining parts",
            ));
        }
        open = next;
    }
    pieces.extend(open.into_values());
    pieces.sort_by_key(|part| {
        (
            part.min.z, part.min.y, part.min.x, part.max.z, part.max.y, part.max.x,
        )
    });
    Ok(pieces
        .into_iter()
        .map(|piece| {
            let mut part = requested.clone();
            part.action = Action::DesignateDig { area: piece, mode };
            part.postconditions = vec![Predicate::RegionTerrain {
                area: piece,
                tile_code: target,
            }];
            part.obligation = None;
            part
        })
        .collect())
}

/// Exact retained tiles are holes in the new effect mask. The full original
/// terrain condition remains in the goal, including every hole and already-dug
/// part, but no residual designation can change terrain beneath an installation.
fn residual_excavations<'a>(
    snapshot: &WorldSnapshot,
    requested: RequestedAction,
    retained: impl Iterator<Item = &'a effects::FurnitureInstallation>,
) -> Result<Vec<RequestedAction>> {
    let Action::DesignateDig { area, mode } = requested.action else {
        return Err(invariant(
            "room excavation escaped its closed action family",
        ));
    };
    let mut holes: Vec<_> = retained
        .map(|installation| installation.location)
        .filter(|location| area.contains(*location))
        .collect();
    if holes.is_empty() {
        return Ok(vec![requested]);
    }
    if area.min.z != area.max.z {
        return Err(invariant(
            "residual room excavation must remain on one level",
        ));
    }
    holes.sort_by_key(|at| (at.z, at.y, at.x));
    holes.dedup();
    let mut pieces = vec![area];
    for hole in holes {
        let mut next = Vec::new();
        for piece in pieces {
            if !piece.contains(hole) {
                next.push(piece);
                continue;
            }
            if piece.min.y < hole.y {
                next.push(MapCuboid::new(
                    piece.min,
                    MapCoord::new(piece.max.x, hole.y - 1, hole.z),
                )?);
            }
            if hole.y < piece.max.y {
                next.push(MapCuboid::new(
                    MapCoord::new(piece.min.x, hole.y + 1, hole.z),
                    piece.max,
                )?);
            }
            if piece.min.x < hole.x {
                next.push(MapCuboid::new(
                    MapCoord::new(piece.min.x, hole.y, hole.z),
                    MapCoord::new(hole.x - 1, hole.y, hole.z),
                )?);
            }
            if hole.x < piece.max.x {
                next.push(MapCuboid::new(
                    MapCoord::new(hole.x + 1, hole.y, hole.z),
                    MapCoord::new(piece.max.x, hole.y, hole.z),
                )?);
            }
        }
        if next.len() > MAX_STEPS {
            return Err(bounds(
                "residual room excavation exceeds its bounded partition",
            ));
        }
        pieces = next;
    }
    pieces.sort_by_key(|part| {
        (
            part.min.z, part.min.y, part.min.x, part.max.z, part.max.y, part.max.x,
        )
    });
    let target = effects::dig_target_tile_code(mode);
    let mut result = Vec::new();
    for piece in pieces {
        if dfmcp_world::terrain::region_tiles(piece)
            .all(|at| snapshot.tile_code_at(at) == Some(target))
        {
            continue;
        }
        let mut part = requested.clone();
        part.action = Action::DesignateDig { area: piece, mode };
        part.postconditions = vec![Predicate::RegionTerrain {
            area: piece,
            tile_code: target,
        }];
        part.obligation = None;
        result.push(part);
    }
    Ok(result)
}

fn furniture_slots(layout: &BlueprintLayout, kinds: &[FurnitureKind]) -> Result<Vec<Slot>> {
    if !layout.dining_pairs().is_empty() {
        return Ok(layout
            .dining_pairs()
            .iter()
            .flat_map(|&(chair, table)| {
                [(FurnitureKind::Chair, chair), (FurnitureKind::Table, table)]
            })
            .map(|(kind, location)| Slot {
                kind,
                location,
                excavation: 0,
            })
            .collect());
    }
    if !layout.dormitory_beds().is_empty() {
        return Ok(layout
            .dormitory_beds()
            .iter()
            .map(|&location| Slot {
                kind: FurnitureKind::Bed,
                location,
                // A shared dormitory has one rectangular excavation.
                excavation: 0,
            })
            .collect());
    }
    let mut slots = Vec::new();
    for (excavation, part) in layout.excavations().iter().enumerate() {
        if part.role != ExcavationRole::Room {
            continue;
        }
        let centre = MapCoord::new(
            part.area.min.x + (part.area.max.x - part.area.min.x) / 2,
            part.area.min.y + (part.area.max.y - part.area.min.y) / 2,
            part.area.min.z,
        );
        for (index, kind) in kinds.iter().enumerate() {
            let location = if index == 0 {
                centre
            } else {
                // A dining chair uses the first interior cardinal neighbour.
                // This also handles one-tile-wide rooms without escaping them.
                [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .into_iter()
                    .find_map(|(dx, dy)| {
                        Some(MapCoord::new(
                            centre.x.checked_add(dx)?,
                            centre.y.checked_add(dy)?,
                            centre.z,
                        ))
                        .filter(|location| part.area.contains(*location))
                    })
                    .ok_or_else(|| {
                        invalid("a dining hall needs two distinct interior furniture tiles")
                    })?
            };
            if slots.len() == MAX_SLOTS {
                return Err(bounds(
                    "provisioned room supports at most sixteen furnishing slots",
                ));
            }
            slots.push(Slot {
                kind: *kind,
                location,
                excavation,
            });
        }
    }
    if slots.is_empty() {
        return Err(invalid("provisioned room requires at least one furnishing"));
    }
    Ok(slots)
}

fn observed_stock(snapshot: &WorldSnapshot, kind: FurnitureKind) -> Result<u64> {
    let field = effects::furniture_stock_field(kind);
    effects::stock_ledger(snapshot)
        .and_then(|id| snapshot.graph.entities.get(&id))
        .and_then(|ledger| ledger.fields.get(field))
        .and_then(|fact| laboratory_fact_value(fact, snapshot.tick))
        .and_then(|value| match value {
            Value::U64(count) => Some(*count),
            _ => None,
        })
        .ok_or_else(|| {
            precondition("room provisioning requires its qualified furniture stock count")
        })
}

fn reject_occupied_geometry(snapshot: &WorldSnapshot, layout: &BlueprintLayout) -> Result<()> {
    for building in snapshot
        .graph
        .entities
        .values()
        .filter(|entity| entity.kind == EntityKind::Building)
    {
        let Some(area) = effects::occupied_building_footprint(snapshot, building.id)? else {
            continue;
        };
        if layout
            .excavations()
            .iter()
            .any(|part| overlap(area, part.area))
        {
            return Err(precondition(
                "the original room excavation overlaps an existing building",
            ));
        }
    }
    Ok(())
}

fn overlap(left: MapCuboid, right: MapCuboid) -> bool {
    left.min.x <= right.max.x
        && left.max.x >= right.min.x
        && left.min.y <= right.max.y
        && left.max.y >= right.min.y
        && left.min.z <= right.max.z
        && left.max.z >= right.min.z
}

fn coordinate(values: [i32; 3]) -> MapCoord {
    MapCoord::new(values[0], values[1], values[2])
}
fn step_number(index: usize) -> Result<u32> {
    u32::try_from(index).map_err(|_| bounds("room step index overflow"))
}
fn invalid(message: impl Into<String>) -> DfmcpError {
    DfmcpError::new(ErrorCode::InvalidRequest, message)
}
fn precondition(message: impl Into<String>) -> DfmcpError {
    DfmcpError::new(ErrorCode::PreconditionsFailed, message)
}
fn bounds(message: impl Into<String>) -> DfmcpError {
    DfmcpError::new(ErrorCode::BudgetExceeded, message)
}
fn invariant(message: impl Into<String>) -> DfmcpError {
    DfmcpError::new(ErrorCode::InternalInvariantViolation, message)
}

#[cfg(test)]
#[path = "room_provisioning_tests.rs"]
mod tests;
