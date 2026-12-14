//! Preserve one original room while proposing its exact remaining excavation.
//! This query has no inventory prerequisite and creates no mutation authority.
use super::anchor_json;
use super::{base, budget, invalid};
use crate::{room_construction_request, room_recipe_request};
use dfmcp_adapter::live_map::LiveMapObservation;
use dfmcp_adapter::live_spatial::SpatialStateView;
use dfmcp_adapter::operations_analysis::OperationsStateView;
use dfmcp_adapter::room_condition::Counts;
use dfmcp_adapter::room_excavation;
use dfmcp_adapter::room_intent::RoomIntent;
use dfmcp_core::{
    Capability, DfmcpError, Digest32, EntityId, ErrorCode, OperationContext, Result, RiskTier,
};
use dfmcp_world::{EntityKind, FactSource, Value as WorldValue};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Instant;

const MAX_WORK: u64 = room_excavation::MAX_WORK;
// Stable logical charges: bounded canonical source lookup, then one unit per
// map cell for the extra map hash performed before the adapter's own recheck.
const SOURCE_LOOKUP_WORK: u64 = 64;
const SOURCE_WORK_POLICY: &str = "published-spatial-source-and-map-hash/1";

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub(super) enum Request {
    Original {
        room_request: String,
        max_work: Option<u64>,
    },
    Recipe {
        world_folder: String,
        site: u32,
        room_layout: room_recipe_request::Input,
        #[serde(default)]
        excluded_items: Vec<u32>,
        max_work: Option<u64>,
    },
}

impl Request {
    fn maximum_work(&self) -> u64 {
        match self {
            Self::Original { max_work, .. } | Self::Recipe { max_work, .. } => {
                max_work.unwrap_or(MAX_WORK)
            }
        }
    }
}

fn counts(value: &Counts) -> Value {
    json!({"total":value.total,"matched":value.matched,"hidden":value.hidden,
        "missing":value.missing,"wrong_shape":value.wrong_shape,"liquid":value.liquid,
        "designated":value.designated,"occupied":value.occupied,"unoccupied":value.unoccupied})
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(DIGITS[usize::from(byte >> 4)] as char);
        out.push(DIGITS[usize::from(byte & 15)] as char);
    }
    out
}

#[derive(Debug)]
pub(super) struct SourceAdmission {
    pub(super) composite_digest: Digest32,
    pub(super) map_digest: Digest32,
    pub(super) work_units: u64,
    pub(super) assessment_allowance: u64,
}

/// OperationsStateView is sealed: the published snapshot and map are borrowed
/// from the same immutable native state. Both spatial publishers bind their
/// complete original source digest to observation_profile before publication.
/// Reusing that fact avoids re-encoding an unrelated complete native roster.
pub(super) fn bind_source<S: SpatialStateView + OperationsStateView + ?Sized>(
    state: &S,
    context: &OperationContext,
    room: &RoomIntent,
    maximum_work: u64,
    check: &mut dyn FnMut() -> Result<()>,
    hash_map: impl FnOnce(&LiveMapObservation) -> Result<Digest32>,
) -> Result<SourceAdmission> {
    check()?;
    let observed = state
        .spatial_observation()
        .ok_or_else(|| invalid("room excavation spatial source absent"))?
        .terrain();
    let cells = observed.map.cells.len() as u64;
    let work_units = cells
        .checked_add(SOURCE_LOOKUP_WORK)
        .ok_or_else(|| budget("room source work overflow"))?;
    let assessment_allowance = maximum_work
        .checked_sub(work_units)
        .ok_or_else(|| budget("room source work exceeds max_work before hashing"))?;
    let terrain = room.terrain();
    let volume = terrain
        .region()
        .volume()
        .map_err(|_| invalid("room region invalid"))? as u64;
    let selected = (terrain.floors().len() + terrain.walls().len()) as u64;
    let access_minimum = if room.entrance().is_some() {
        volume + terrain.floors().len() as u64 + 6 * room.furniture().request().slots.len() as u64
    } else {
        0
    };
    let assessment_minimum = cells
        .checked_add(volume)
        .and_then(|n| n.checked_add(selected))
        .and_then(|n| n.checked_add(access_minimum))
        .ok_or_else(|| budget("room preflight work overflow"))?;
    // The map encoder/hash has bounded header, scratch and digest buffers.
    // The adapter separately admits its larger room/halo/output scratch bound.
    let hash_bytes = cells
        .checked_mul(80)
        .and_then(|n| n.checked_add(4096))
        .ok_or_else(|| budget("room map hash bytes overflow"))?;
    if cells > u64::from(context.budget.max_entities)
        || hash_bytes > context.budget.max_bytes
        || assessment_allowance < assessment_minimum
    {
        return Err(budget(
            "room source or minimum preflight exceeds allowance before hashing",
        ));
    }
    let stale = || {
        DfmcpError::new(
            ErrorCode::StaleAnchor,
            "published spatial source provenance differs",
        )
    };
    let snapshot = state.snapshot().ok_or_else(stale)?;
    if snapshot.anchor() != context.anchor {
        return Err(stale());
    }
    let root = snapshot
        .graph
        .entities
        .get(&EntityId::new(1))
        .ok_or_else(stale)?;
    let fact = root.fields.get("observation_profile").ok_or_else(stale)?;
    let native_field = match fact.known_value() {
        Some(WorldValue::Text(profile)) if profile == "spatial/1.6" => "spatial/1.6.capture",
        Some(WorldValue::Text(profile)) if profile == "spatial/1.8" => "spatial/1.8.capture",
        _ => return Err(stale()),
    };
    if root.id != EntityId::new(1)
        || root.kind != EntityKind::Fortress
        || root.generation == 0
        || root.revision == 0
        || fact.observed_at != context.anchor.tick
        || fact.source_digest == Digest32::ZERO
        || !matches!(&fact.source, FactSource::DfhackField(name) if name == native_field)
    {
        return Err(stale());
    }
    check()?;
    let map_digest = hash_map(observed)?;
    check()?;
    Ok(SourceAdmission {
        composite_digest: fact.source_digest,
        map_digest,
        work_units,
        assessment_allowance,
    })
}

pub(super) fn execute<S: SpatialStateView + OperationsStateView + ?Sized>(
    state: &S,
    context: &OperationContext,
    request: Request,
    maximum_output_bytes: u64,
) -> Result<Value> {
    let started = Instant::now();
    let mut check = || {
        context.authorize(Capability::Query, RiskTier::ReadOnly, &[], None)?;
        if started.elapsed().as_millis() >= u128::from(context.budget.max_wall_millis) {
            return Err(budget("room excavation query exhausted its wall allowance"));
        }
        Ok(())
    };
    check()?;
    let maximum_work = request.maximum_work();
    if !(1..=MAX_WORK).contains(&maximum_work) {
        return Err(budget("room excavation max_work must be 1..1000000"));
    }
    if maximum_work <= SOURCE_LOOKUP_WORK || context.budget.max_bytes < 4096 {
        return Err(budget(
            "room source admission exceeds allowance before hashing",
        ));
    }
    let (room, compilation_work, recipe) = match request {
        Request::Original { room_request, .. } => {
            (room_construction_request::parse(&room_request)?, 0, None)
        }
        Request::Recipe {
            world_folder,
            site,
            room_layout,
            excluded_items,
            ..
        } => {
            let compiled = room_layout.compile(
                &world_folder,
                site,
                excluded_items,
                maximum_work,
                &mut check,
            )?;
            (compiled.room, compiled.work_units, Some(compiled.evidence))
        }
    };
    let remaining_work = maximum_work
        .checked_sub(compilation_work)
        .ok_or_else(|| budget("room recipe compilation exhausted the shared work allowance"))?;
    let admitted = bind_source(
        state,
        context,
        &room,
        remaining_work,
        &mut check,
        LiveMapObservation::source_digest,
    )?;
    let report = room_excavation::assess_with_check(
        state,
        context,
        &room,
        admitted.map_digest,
        admitted.assessment_allowance,
        &mut check,
    )?;
    let original = room_construction_request::request(&room)?;
    let source = &report.source;
    let region = room.terrain().region();
    let deficits = report.terrain.deficits.iter().map(|row| {
        json!({"position":row.position,"requirement":row.requirement,"reason":row.status})
    }).collect::<Vec<_>>();
    let blockers = report
        .blockers
        .iter()
        .map(|row| json!({"domain":row.domain,"reason":row.reason,"position":row.position}))
        .collect::<Vec<_>>();
    let access = report.access.as_ref().map(|access| {
        json!({
            "entrance":access.entrance,"status":access.status,"visited":access.visited,
            "all_reachable":access.established(),"work_units":access.work_units,
            "policy":"declared-floor-cardinal-access-after-target-removal/1",
            "approaches":access.approaches.iter().map(|row| json!({
                "slot":row.slot,"target":row.target,"approach":row.position,"steps":row.steps
            })).collect::<Vec<_>>(),
            "native_pathfinding_proven":false
        })
    });
    let (dig_request, intake_capacity) = match report.layout.as_ref() {
        Some(layout) => match room_construction_request::excavation_request(&original, layout) {
            Ok(request) => (Some(request), None),
            Err(error) if error.code == ErrorCode::BudgetExceeded => (
                None,
                Some(json!({
                    "reason":"complete_original_and_residual_exceed_dig_export_capacity",
                    "required_json_bytes":original.to_string().len() + layout.canonical_bytes().len(),
                    "maximum_json_bytes":room_construction_request::MAX_DIG_PAIR_BYTES,
                    "original_reduced":false
                })),
            ),
            Err(error) => return Err(error),
        },
        None => (None, None),
    };
    let mut out = base(context, admitted.composite_digest, "room_excavation");
    out["assessment_schema"] = json!("dfmcp.room-excavation-assessment/1");
    out["excavation_policy"] = json!(room_excavation::POLICY);
    out["status"] = json!(if intake_capacity.is_some() {
        "dig_intake_capacity_exceeded"
    } else {
        report.status.as_str()
    });
    out["assessment_status"] = json!(report.status.as_str());
    out["dig_intake_blocker"] = json!(intake_capacity);
    out["analysis_digest"] = json!(report.digest().to_string());
    out["room_intent_digest"] = json!(report.room_intent_digest.to_string());
    out["furniture_request_digest"] = json!(report.furniture_request_digest.to_string());
    out["source"] = json!({"anchor":anchor_json(source.anchor),
        "map_digest":source.map_digest.to_string(),"generation":source.generation,
        "df_version":source.df_version,"dfhack_version":source.dfhack_version,
        "world_folder":source.world_folder,"site":source.site_id,
        "map_dimensions":source.map_dimensions,"tick":source.tick.get(),"paused":source.paused,
        "capture_region":{"origin":source.capture_region.origin,"size":source.capture_region.size}});
    out["terrain"] = json!({"floors":counts(&report.terrain.floors),
        "walls":counts(&report.terrain.walls),"terrain_matched":report.terrain.terrain_met(),
        "unknown":report.terrain.unknown(),"deficit_count":report.terrain.deficit_count(),
        "deficits_truncated":deficits.len() < report.terrain.deficit_count() as usize,"deficits":deficits,
        "occupied_floor_count":report.occupied_floors});
    out["access"] = json!(access);
    out["residual"] = json!({"region":{"origin":region.origin,"size":region.size},
        "mask_encoding":"x-fastest-row-major-lsb0-hex","floor_mask":hex(&report.residual_mask),
        "target_count":report.residual_targets.len(),
        "layout_digest":report.layout.as_ref().map(|v|v.digest().to_string()),
        "blueprint_digest":report.layout.as_ref().map(|v|v.blueprint_digest().to_string()),
        "native_region_count":report.layout.as_ref().map(|v|v.regions().len())});
    out["halo"] = json!({"total":report.halo.total,"matched":report.halo.matched,
        "hidden":report.halo.hidden,"missing":report.halo.missing,"liquid":report.halo.liquid,
        "designated":report.halo.designated,"hot":report.halo.hot});
    out["blocker_count"] = json!(report.blocker_count);
    out["blocker_counts"] = json!(report.blocker_counts);
    out["blockers_truncated"] = json!(blockers.len() < report.blocker_count as usize);
    out["blockers"] = json!(blockers);
    out["room_request"] = original;
    out["dig_request_available"] = json!(dig_request.is_some());
    out["dig_request"] = json!(dig_request);
    out["source_work_policy"] = json!(SOURCE_WORK_POLICY);
    out["source_work_units"] = json!(admitted.work_units);
    out["assessment_work_units"] = json!(report.work_units);
    let total_work = compilation_work
        .checked_add(admitted.work_units)
        .and_then(|work| work.checked_add(report.work_units))
        .filter(|work| *work <= maximum_work)
        .ok_or_else(|| budget("complete room recipe survey exceeded its shared work allowance"))?;
    out["work_units"] = json!(total_work);
    out["maximum_work"] = json!(maximum_work);
    if let Some(recipe) = recipe {
        // The assessment digest still names the exact original room and map.
        // Compilation is declared intent, not an additional observed fact.
        out["room_layout"] = recipe;
        out["compilation_work_units"] = json!(compilation_work);
    }
    out["native_eligibility_proven"] = json!(false);
    out["mutation_authority_granted"] = json!(false);
    out["furniture_allocated"] = json!(false);
    out["room_completion_proven"] = json!(false);
    out["interpretation"] = json!(
        "The original room is retained even when prerequisites are missing. A dig_request selects every surveyed remaining floor wall and preserves all required walls. Pass it as the existing dig-control fortress.plan blueprint string to retain the room through separately reviewed designations. Fresh native eligibility is still required. After excavation, reassess the complete original room and allocate all furnishings; residual designation or floor matching alone never proves the room complete."
    );
    let maximum = context
        .budget
        .max_bytes
        .min(maximum_output_bytes)
        .min(u64::from(context.budget.max_output_tokens) * 4);
    if out.to_string().len() as u64 > maximum {
        return Err(budget(
            "complete room excavation result exceeds response allowance",
        ));
    }
    check()?;
    Ok(out)
}

#[cfg(test)]
#[path = "spatial_room_excavation_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "spatial_room_excavation_admission_tests.rs"]
mod admission_tests;
