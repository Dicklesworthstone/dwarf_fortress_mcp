//! Explicit observed stages retain one complete original room objective.

use super::super::super::{
    connected_room::ConnectedRoomRequest, connected_room_continuation::ConnectedRoomContinuation,
    room_continuation::RoomContinuation,
};
use super::*;

#[derive(Clone)]
enum OriginalRoom {
    Plain(ProvisionedRoomRequest),
    Connected(ConnectedRoomRequest),
}

impl OriginalRoom {
    fn canonical_json(&self) -> String {
        match self {
            Self::Plain(request) => request.canonical_json(),
            Self::Connected(request) => request.canonical_json(),
        }
    }

    fn truth(&self, source: &WorldSnapshot) -> Result<PredicateTruth> {
        match self {
            Self::Plain(request) => request.semantic_goal_truth(source),
            Self::Connected(request) => request.semantic_goal_truth(source),
        }
    }

    fn compile(
        &self,
        id: IntentId,
        source: &WorldSnapshot,
        lineage: Option<(Digest32, Digest32)>,
    ) -> Result<(Intent, Json)> {
        match (self, lineage) {
            (Self::Plain(request), None) => request.compile(id, source, ""),
            (Self::Connected(request), None) => request.compile(id, source, ""),
            (Self::Plain(request), Some((parent, root))) => {
                let continuation = RoomContinuation::new(parent, root, request.clone())?;
                assert!(continuation.is_staged());
                assert_eq!(
                    RoomContinuation::parse(&continuation.canonical_json())?,
                    continuation
                );
                continuation.compile(id, source, "")
            }
            (Self::Connected(request), Some((parent, root))) => {
                let continuation = ConnectedRoomContinuation::new(parent, root, request.clone())?;
                assert!(continuation.is_staged());
                assert_eq!(
                    ConnectedRoomContinuation::parse(&continuation.canonical_json())?,
                    continuation
                );
                continuation.compile(id, source, "")
            }
        }
    }
}

fn staged_value(missing_workshop: bool) -> Json {
    let mut room = json!({
        "template":"provisioned_room", "planner":"provisioned_room_staged_resources_v1",
        "layout":{"template":"bedroom_cluster", "origin":[2,6,10],
            "rooms":2, "room_size":[3,3]},
        "acquire_resources":{"assign_labor":false},
    });
    if missing_workshop {
        room["prerequisites"] = json!({"assign_labor":false,
            "workshops":[{"building":"workshop:Carpenters", "location":[0,0,10]}]});
    }
    room
}

fn staged_source(wood: u64, missing_workshop: bool) -> Result<WorldSnapshot> {
    let mut source = crate::lab_world::scenario_snapshot(
        "starter_fortress_resources",
        FortressId::new(11030),
        false,
    )?;
    let ledger = effects::stock_ledger(&source)
        .ok_or_else(|| invalid("staged room fixture ledger missing"))?;
    source
        .graph
        .entities
        .get_mut(&ledger)
        .ok_or_else(|| invalid("staged room fixture ledger missing"))?
        .fields
        .insert(
            effects::STOCK_WOOD_FIELD.to_owned(),
            fact(Value::U64(wood), source.tick),
        );
    if missing_workshop {
        source
            .graph
            .entities
            .remove(&crate::lab_world::starter::CARPENTERS);
    }
    source.refresh_hash();
    Ok(source)
}

fn staged_request(connected: bool, missing_workshop: bool) -> Result<OriginalRoom> {
    let room = staged_value(missing_workshop);
    if connected {
        Ok(OriginalRoom::Connected(
            ConnectedRoomRequest::parse_current(
                &json!({
                    "template":"connected_room", "room":room,
                    "access":{"entry":[0,2,10], "region":{"min":[0,0,10],"max":[12,12,10]}},
                })
                .to_string(),
            )?,
        ))
    } else {
        Ok(OriginalRoom::Plain(ProvisionedRoomRequest::parse_current(
            &room.to_string(),
        )?))
    }
}

#[test]
fn staged_rooms_execute_four_observed_phases_and_preserve_every_original_target() -> Result<()> {
    for (case, (connected, missing_workshop)) in
        [(false, false), (true, false), (false, true), (true, true)]
            .into_iter()
            .enumerate()
    {
        let request = staged_request(connected, missing_workshop)?;
        let canonical: Json = serde_json::from_str(&request.canonical_json())
            .map_err(|error| invalid(error.to_string()))?;
        let mut source = staged_source(0, missing_workshop)?;
        let mut lineage = None;
        let mut acquisition_terminal = None;
        let phases = [
            (
                "acquire_resources",
                "resource_acquisition_stage",
                RoomCompileStage::ResourceAcquisition,
            ),
            (
                "produce_furniture",
                "furniture_production_stage",
                RoomCompileStage::FurnitureProduction,
            ),
            (
                "excavate_room",
                "room_excavation_stage",
                RoomCompileStage::RoomExcavation,
            ),
            (
                "room",
                "reviewed_room_pursuit",
                RoomCompileStage::FurnishRoom,
            ),
        ];
        for (index, (name, scope, expected_stage)) in phases.into_iter().enumerate() {
            assert_eq!(request.truth(&source)?, PredicateTruth::False);
            let before = source.clone();
            let (intent, analysis) = request.compile(
                IntentId::new(110300 + (case * 10 + index) as u128),
                &source,
                lineage,
            )?;
            assert_eq!(source, before, "planning changed observed source custody");
            assert_eq!(classify_room_stage(&intent), expected_stage);
            assert_eq!(
                analysis["resource_workflow"]["schema"],
                "dfmcp.staged-resource-room/1"
            );
            assert_eq!(analysis["resource_workflow"]["stage"], name);
            assert_eq!(analysis["goal_scope"], scope);
            assert_eq!(analysis["resource_workflow"]["original_request"], canonical);
            assert_eq!(
                analysis["resource_workflow"]["automatic_continuation"],
                false
            );
            assert_eq!(
                analysis["resource_workflow"]["next_stage_requires_separate_review"],
                name != "room"
            );
            match expected_stage {
                RoomCompileStage::ResourceAcquisition => {
                    assert!(
                        intent
                            .requested_actions
                            .iter()
                            .all(|step| { matches!(step.action, Action::HarvestResource { .. }) })
                    );
                    acquisition_terminal = Some(intent.terminal_condition.clone());
                }
                RoomCompileStage::FurnitureProduction => {
                    assert_eq!(
                        intent
                            .requested_actions
                            .iter()
                            .filter(|step| matches!(step.action, Action::Build { .. }))
                            .count(),
                        usize::from(missing_workshop)
                    );
                    assert_eq!(
                        intent
                            .requested_actions
                            .iter()
                            .filter(|step| matches!(step.action, Action::CreateWorkOrder { .. }))
                            .count(),
                        1
                    );
                    assert!(intent.requested_actions.iter().all(|step| {
                        !matches!(
                            step.action,
                            Action::PlaceFurniture { .. } | Action::HarvestResource { .. }
                        )
                    }));
                    assert_eq!(analysis["allocation"], json!([]));
                }
                RoomCompileStage::RoomExcavation => {
                    assert!(
                        intent
                            .requested_actions
                            .iter()
                            .all(|step| { matches!(step.action, Action::DesignateDig { .. }) })
                    );
                    assert_eq!(
                        effects::loose_furniture_items(&source, FurnitureKind::Bed)?.len(),
                        2
                    );
                }
                RoomCompileStage::FurnishRoom => {
                    let available = effects::loose_furniture_items(&source, FurnitureKind::Bed)?;
                    assert_eq!(intent.requested_actions.len(), 2);
                    for step in &intent.requested_actions {
                        let Action::PlaceFurniture { item, .. } = step.action else {
                            return Err(invariant(
                                "final staged room contains deferred non-furniture work",
                            ));
                        };
                        assert!(
                            available.contains(&item),
                            "placement spent predicted furniture"
                        );
                    }
                }
            }
            let (completed, plan) = execute(source, &intent)?;
            assert_eq!(classify_room_plan_stage(&plan), expected_stage);
            assert_eq!(
                crate::lab_world::plan_goal_truth(&completed, &plan)?,
                PredicateTruth::True
            );
            assert_eq!(
                request.truth(&completed)?,
                if name == "room" {
                    PredicateTruth::True
                } else {
                    PredicateTruth::False
                },
                "an intermediate stage was mistaken for the original furnished room"
            );
            let root = lineage.map_or(plan.digest, |(_, root)| root);
            lineage = Some((plan.digest, root));
            source = completed;
        }
        assert_eq!(material(&source)?, 0);
        assert!(effects::loose_furniture_items(&source, FurnitureKind::Bed)?.is_empty());
        assert_eq!(
            PredicateEvidence::laboratory(&source)?.evaluate(
                &acquisition_terminal.ok_or_else(|| invariant("missing acquisition proof"))?
            )?,
            PredicateTruth::False,
            "consumed intermediate stock is distinct from current whole-room truth"
        );
    }
    Ok(())
}

#[test]
fn staged_room_generation_is_explicit_and_cannot_downgrade_its_continuation() -> Result<()> {
    let staged = ProvisionedRoomRequest::parse_current(&staged_value(false).to_string())?;
    assert!(staged.is_staged());
    assert_eq!(
        ProvisionedRoomRequest::parse(&staged.canonical_json())?,
        staged
    );
    let mut legacy_value = staged_value(false);
    legacy_value
        .as_object_mut()
        .ok_or_else(|| invalid("fixture object"))?
        .remove("planner");
    let legacy = ProvisionedRoomRequest::parse_current(&legacy_value.to_string())?;
    assert!(!legacy.is_staged());
    assert_eq!(legacy.planner(), RESOURCE_PLANNER);
    let source = staged_source(2, false)?;
    let (legacy_intent, _) = legacy.compile(IntentId::new(110350), &source, "")?;
    assert!(
        legacy_intent
            .requested_actions
            .iter()
            .any(|step| matches!(step.action, Action::CreateWorkOrder { .. }))
    );
    assert!(
        legacy_intent
            .requested_actions
            .iter()
            .any(|step| matches!(step.action, Action::PlaceFurniture { .. }))
    );
    let (staged_intent, _) = staged.compile(IntentId::new(110350), &source, "")?;
    assert_eq!(
        classify_room_stage(&staged_intent),
        RoomCompileStage::FurnitureProduction
    );
    assert_ne!(staged_intent.summary, legacy_intent.summary);

    let parent = Digest32::of_bytes(b"observed staged original");
    let continuation = RoomContinuation::new(parent, parent, staged)?;
    assert!(
        continuation
            .canonical_json()
            .contains("dfmcp.room-continuation/3")
    );
    assert_eq!(
        RoomContinuation::parse(&continuation.canonical_json())?,
        continuation
    );
    assert!(
        RoomContinuation::parse(
            &continuation
                .canonical_json()
                .replace("dfmcp.room-continuation/3", "dfmcp.room-continuation/2")
        )
        .is_err()
    );
    let mut no_policy = staged_value(false);
    no_policy
        .as_object_mut()
        .ok_or_else(|| invalid("fixture object"))?
        .remove("acquire_resources");
    assert!(ProvisionedRoomRequest::parse_current(&no_policy.to_string()).is_err());
    let repeated = staged_value(false).to_string().replace(
        "\"planner\":\"provisioned_room_staged_resources_v1\"",
        "\"planner\":\"provisioned_room_staged_resources_v1\",\"planner\":\"provisioned_room_resources_v1\"",
    );
    assert!(ProvisionedRoomRequest::parse_current(&repeated).is_err());
    Ok(())
}

#[test]
fn connected_staged_generations_preserve_cardinal_and_paired_stair_access() -> Result<()> {
    for (planner, residual) in [
        (
            "connected_room_staged_resources_v1",
            "connected_room_staged_resources_residual_v1",
        ),
        (
            "connected_room_stairs_staged_resources_v1",
            "connected_room_stairs_staged_resources_residual_v1",
        ),
    ] {
        let value = json!({
            "template":"connected_room", "planner":planner, "room":staged_value(false),
            "access":{"entry":[0,2,10], "region":{"min":[0,0,10],"max":[12,12,10]}},
        });
        let request = ConnectedRoomRequest::parse_current(&value.to_string())?;
        assert!(request.is_staged());
        assert_eq!(request.planner(), planner);
        assert_eq!(request.residual_planner(), residual);
        assert_eq!(
            ConnectedRoomRequest::parse(&request.canonical_json())?,
            request
        );
        let digest = Digest32::of_bytes(b"staged connected original");
        let continuation = ConnectedRoomContinuation::new(digest, digest, request)?;
        assert!(
            continuation
                .canonical_json()
                .contains("dfmcp.connected-room-continuation/3")
        );
        assert_eq!(
            ConnectedRoomContinuation::parse(&continuation.canonical_json())?,
            continuation
        );
        assert!(
            ConnectedRoomContinuation::parse(&continuation.canonical_json().replace(
                "dfmcp.connected-room-continuation/3",
                "dfmcp.connected-room-continuation/2"
            ))
            .is_err()
        );
        let mut crossed = value;
        crossed["planner"] = json!("connected_room_resources_v1");
        assert!(ConnectedRoomRequest::parse_current(&crossed.to_string()).is_err());
    }
    Ok(())
}

#[test]
fn staged_production_preflights_original_geometry_and_downstream_staffing() -> Result<()> {
    let request = ProvisionedRoomRequest::parse_current(&staged_value(false).to_string())?;
    let mut hazardous = staged_source(2, false)?;
    hazardous.set_tile_code(MapCoord::new(2, 6, 10), tile_codes::MAGMA_WALL)?;
    hazardous.refresh_hash();
    let before = hazardous.clone();
    assert!(
        request
            .compile(IntentId::new(110351), &hazardous, "")
            .is_err()
    );
    assert_eq!(hazardous, before);
    let mut unstaffed = staged_source(2, false)?;
    for unit in unstaffed
        .graph
        .entities
        .values_mut()
        .filter(|entity| entity.kind == EntityKind::Unit)
    {
        unit.fields.insert(
            "labor.MINING".to_owned(),
            fact(Value::Bool(false), unstaffed.tick),
        );
    }
    unstaffed.refresh_hash();
    let before = unstaffed.clone();
    assert!(
        request
            .compile(IntentId::new(110352), &unstaffed, "")
            .is_err()
    );
    assert_eq!(unstaffed, before);
    Ok(())
}

#[test]
fn staged_initial_review_subtracts_observed_terrain_and_reindexes_remaining_work() -> Result<()> {
    let request = ProvisionedRoomRequest::parse_current(&staged_value(false).to_string())?;
    let (layout, _) = request.access_geometry()?;
    for complete_floor in [false, true] {
        let mut source = produce(staged_source(2, false)?, "BED", 2)?;
        let count = if complete_floor {
            layout.excavations().len()
        } else {
            1
        };
        for part in layout.excavations().iter().take(count) {
            for z in part.area.min.z..=part.area.max.z {
                for y in part.area.min.y..=part.area.max.y {
                    for x in part.area.min.x..=part.area.max.x {
                        source.set_tile_code(
                            MapCoord::new(x, y, z),
                            effects::dig_target_tile_code(part.mode),
                        )?;
                    }
                }
            }
        }
        source.refresh_hash();
        let (intent, _) = request.compile(
            IntentId::new(if complete_floor { 110353 } else { 110354 }),
            &source,
            "",
        )?;
        assert_eq!(
            classify_room_stage(&intent),
            if complete_floor {
                RoomCompileStage::FurnishRoom
            } else {
                RoomCompileStage::RoomExcavation
            }
        );
        for (index, step) in intent.requested_actions.iter().enumerate() {
            assert!(
                step.depends_on
                    .iter()
                    .all(|dependency| (*dependency as usize) < index)
            );
        }
        let (mut completed, _) = execute(source, &intent)?;
        if !complete_floor {
            assert_eq!(
                request.semantic_goal_truth(&completed)?,
                PredicateTruth::False
            );
            let (placement, _) = request.compile_residual(IntentId::new(110355), &completed, "")?;
            assert_eq!(
                classify_room_stage(&placement),
                RoomCompileStage::FurnishRoom
            );
            completed = execute(completed, &placement)?.0;
        }
        assert_eq!(
            request.semantic_goal_truth(&completed)?,
            PredicateTruth::True
        );
    }
    Ok(())
}

#[test]
fn staged_factory_preserves_the_exact_capacity_bound_setup_program() -> Result<()> {
    for rock_workshop in [false, true] {
        let mut source = staged_source(3, true)?;
        for unit in source
            .graph
            .entities
            .values_mut()
            .filter(|entity| entity.kind == EntityKind::Unit)
        {
            for labor in ["MINING", "CONSTRUCTION"] {
                unit.fields.insert(
                    format!("labor.{labor}"),
                    fact(Value::Bool(false), source.tick),
                );
            }
        }
        let mut value = staged_value(true);
        value["prerequisites"]["assign_labor"] = json!(true);
        value["prerequisites"]["workforce"] = json!("complete_project_v1");
        if rock_workshop {
            value["prerequisites"]["workshops"][0]["preparation"] = json!("mine_rock_v1");
            source.set_tile_code(MapCoord::new(0, 0, 10), tile_codes::SOLID_WALL)?;
        }
        source.refresh_hash();
        let room = ProvisionedRoomRequest::parse_current(&value.to_string())?;
        let id = IntentId::new(if rock_workshop { 110357 } else { 110356 });
        let (factory, analysis) = room.compile(id, &source, "")?;
        assert_eq!(classify_room_stage(&factory), RoomCompileStage::FurnitureProduction);
        assert!(analysis["deferred_setup_workforce"].is_object());
        let deferred_labor = analysis["deferred_setup_workforce"]["actions_added"]
            .as_u64()
            .ok_or_else(|| invalid("missing deferred staffing count"))?;
        let (layout, targets) = room.access_geometry()?;
        assert_eq!(
            analysis["downstream_preflight"]["deferred_steps"].as_u64(),
            Some(
                (factory.requested_actions.len() + layout.excavations().len() + targets.len()) as u64
                    + deferred_labor
            ),
            "shared action bound omitted deferred room labor"
        );

        // The production compiler owns queued service, site mining guards,
        // staffing dependencies and their exact step identities. Room-wide
        // preflight must preserve that whole executable program.
        let production = ProductionRequest::parse_current(
            &json!({
                "template":"production", "quotas":[{"item":"BED","minimum":2}],
                "prerequisites":value["prerequisites"],
                "acquire_resources":value["acquire_resources"],
            })
            .to_string(),
        )?;
        let compiled = production.compile(&source)?;
        let mut expected = Intent {
            id,
            anchor: source.anchor(),
            summary: "independent factory capacity contract".to_owned(),
            terminal_condition: compiled.terminal.clone(),
            constraints: vec![Constraint::MaxRisk(RiskTier::Guarded)],
            requested_actions: parse_steps(&compiled.actions)?,
        };
        compiled.apply_capacity_horizon(&mut expected)?;
        assert_eq!(factory.requested_actions, expected.requested_actions);
        assert_eq!(factory.terminal_condition, expected.terminal_condition);

        let (produced, _) = execute(source, &factory)?;
        assert_eq!(effects::loose_furniture_items(&produced, FurnitureKind::Bed)?.len(), 2);
        assert_eq!(room.semantic_goal_truth(&produced)?, PredicateTruth::False);
        assert!(
            PredicateEvidence::laboratory(&produced)?.establishes(&Predicate::RegionTerrain {
                area: MapCuboid::new(MapCoord::new(3, 7, 10), MapCoord::new(3, 7, 10))?,
                tile_code: tile_codes::SOLID_WALL,
            })?,
            "factory setup dispatched original room excavation"
        );
        if !rock_workshop {
            for unit in produced
                .graph
                .entities
                .values()
                .filter(|entity| entity.kind == EntityKind::Unit)
            {
                assert_eq!(field(&produced, unit.id, "labor.MINING")?, &Value::Bool(false));
            }
        }
        let (terrain, _) = room.compile_residual(IntentId::new(110358), &produced, "")?;
        assert_eq!(classify_room_stage(&terrain), RoomCompileStage::RoomExcavation);
        let (excavated, _) = execute(produced, &terrain)?;
        assert_eq!(room.semantic_goal_truth(&excavated)?, PredicateTruth::False);
        let (furnishing, _) = room.compile_residual(IntentId::new(110359), &excavated, "")?;
        assert_eq!(classify_room_stage(&furnishing), RoomCompileStage::FurnishRoom);
        let (completed, _) = execute(excavated, &furnishing)?;
        assert_eq!(room.semantic_goal_truth(&completed)?, PredicateTruth::True);
    }
    Ok(())
}
