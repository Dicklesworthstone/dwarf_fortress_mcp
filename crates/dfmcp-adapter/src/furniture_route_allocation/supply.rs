//! Inventory-content-pinned stock growth for a complete observed-route shortage.
//!
//! A stock target remedies only the modeled count deficit. Newly produced items
//! still need fresh availability, material, route and whole-room assessment.
//! Nothing here reserves items, proves a workshop can produce, or authorizes work.
//! Bead: df-room-native-handoff-6e3.

use super::{Options, Report, Request, Work, exhausted, invalid, invariant, plan_with_work};
use crate::furniture_allocation::Kind;
use crate::furniture_supply::FurnitureAvailability;
use crate::live_operations::LiveOperationsObservation;
use crate::live_spatial::SpatialStateView;
use crate::operations_analysis::OperationsStateView;
use dfmcp_core::{Capability, Digest32, ErrorCode, OperationContext, Result, RiskTier};
use std::collections::{BTreeMap, BTreeSet};

pub const SUPPLY_GROWTH_POLICY: &str = "complete-route-deficit-native-available-stock-growth/1";
const INVENTORY_CONTENT_DOMAIN: &[u8] = b"dfmcp-operations-inventory-content-v1\0";
const KINDS: [Kind; 3] = [Kind::Bed, Kind::Chair, Kind::Table];
const MAX_STOCK_TARGET: u64 = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SupplyOptions {
    pub routes: Options,
    /// Applies independently to every finite order, within the existing native
    /// stock-target bound. One over-limit kind withholds the complete proposal.
    pub max_order_amount: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SupplyQuantity {
    pub kind: Kind,
    pub required_slots: u32,
    /// The complete census before room exclusions or route/material selection.
    /// Exactly the existing AvailableFurniture policy, not all item records.
    pub available_furniture: u64,
    /// Unknown targets withhold every matching/deficit count, including zero.
    pub maximum_assignable: Option<u32>,
    pub deficit: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SupplyTarget {
    pub kind: Kind,
    pub recipe: &'static str,
    pub baseline_available: u64,
    pub additional_units: u32,
    pub minimum_stack_units: u64,
    pub max_order_amount: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SupplyBlocker {
    pub kind: Option<Kind>,
    pub slot: Option<String>,
    pub reason: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SupplyReport {
    /// The unchanged complete route allocation, including its scoped shortage
    /// or unestablished targets. No successful item subset is introduced.
    pub original: Report,
    /// Complete operations/1.3 content, excluding only protocol-local bridge
    /// generation. Independent plugins have independent source generations;
    /// this equality precondition is never source identity or authority. None
    /// means the native codec cannot represent the complete census in bounds.
    pub inventory_content_digest: Option<Digest32>,
    /// Canonical Bed, Chair, Table order, including unrequested kinds.
    pub quantities: Vec<SupplyQuantity>,
    /// Every positive deficit, or an empty vector. Blocked and unknown reports
    /// never expose a partial production proposal; allocated reports need none.
    pub targets: Vec<SupplyTarget>,
    pub blockers: Vec<SupplyBlocker>,
    pub max_order_amount: u32,
    /// One cumulative allowance spans ordinary routing, the complete stock
    /// census, inventory-content hashing and proposal publication.
    pub work_units: u64,
}

fn increment(value: &mut u32) -> Result<()> {
    *value = value
        .checked_add(1)
        .ok_or_else(|| invariant("furniture supply cardinality overflow"))?;
    Ok(())
}

fn available_counts(
    observation: &LiveOperationsObservation,
    work: &mut Work<'_>,
) -> Result<BTreeMap<Kind, u64>> {
    let availability = FurnitureAvailability::new(observation, &mut || work.charge(1))?;
    let mut counts = BTreeMap::<Kind, u64>::new();
    for item in &observation.items {
        work.charge(1)?;
        if let Ok(candidate) = availability.classify(item) {
            let count = counts.entry(candidate.kind).or_default();
            *count = count
                .checked_add(1)
                .ok_or_else(|| invariant("available furniture stock overflow"))?;
        }
    }
    work.checkpoint()?;
    Ok(counts)
}

/// The matching graph has no cross-kind edges. Its Hall witness begins at ALL
/// unmatched rows and includes every reached neighbor and its owner. Within
/// each kind, reached rows minus reached neighbors is therefore precisely that
/// kind's unmatched count, not a per-slot estimate or one arbitrary deficient
/// component. The sum must equal the complete maximum-matching deficit.
fn quantities(
    report: &Report,
    available: &BTreeMap<Kind, u64>,
    work: &mut Work<'_>,
) -> Result<Vec<SupplyQuantity>> {
    let mut required = BTreeMap::<Kind, u32>::new();
    let mut slots = BTreeMap::new();
    for slot in &report.request.slots {
        work.charge(1)?;
        increment(required.entry(slot.kind).or_default())?;
        if slots.insert(slot.name.as_str(), slot.kind).is_some() {
            return Err(invariant("furniture supply lost unique original slots"));
        }
    }
    let mut deficits = BTreeMap::<Kind, u32>::new();
    if let Some(allocation) = &report.allocation {
        let expected = report
            .request
            .slots
            .len()
            .checked_sub(allocation.maximum_assignable)
            .ok_or_else(|| invariant("furniture supply matching exceeds its original"))?;
        if let Some(shortage) = &allocation.shortage {
            let mut reached_slots = BTreeMap::<Kind, u32>::new();
            let mut reached_items = BTreeMap::<Kind, u32>::new();
            let mut seen_slots = BTreeSet::new();
            let mut seen_items = BTreeSet::new();
            for name in &shortage.slots {
                work.charge(1)?;
                let kind = *slots
                    .get(name.as_str())
                    .ok_or_else(|| invariant("furniture shortage names a foreign slot"))?;
                if !seen_slots.insert(name.as_str()) {
                    return Err(invariant("furniture shortage repeats a slot"));
                }
                increment(reached_slots.entry(kind).or_default())?;
            }
            for identity in &shortage.candidate_items {
                work.charge(1)?;
                let item = report
                    .items
                    .get(identity)
                    .ok_or_else(|| invariant("furniture shortage lacks its complete neighbors"))?;
                if item.candidate.native_id != *identity || !seen_items.insert(*identity) {
                    return Err(invariant("furniture shortage has ambiguous item identity"));
                }
                increment(reached_items.entry(item.candidate.kind).or_default())?;
            }
            let mut total = 0_u32;
            for kind in KINDS {
                work.charge(1)?;
                let rows = reached_slots.get(&kind).map_or(0, |value| *value);
                let neighbors = reached_items.get(&kind).map_or(0, |value| *value);
                let missing = rows.checked_sub(neighbors).ok_or_else(|| {
                    invariant("furniture Hall witness crosses furniture kinds")
                })?;
                total = total
                    .checked_add(missing)
                    .ok_or_else(|| invariant("furniture supply total deficit overflow"))?;
                deficits.insert(kind, missing);
            }
            if total == 0 || total != shortage.missing || total as usize != expected {
                return Err(invariant("furniture supply does not cover every unmatched slot"));
            }
        } else if expected != 0 {
            return Err(invariant("furniture supply lost a maximum-matching shortage"));
        }
    }
    let mut rows = Vec::with_capacity(KINDS.len());
    for kind in KINDS {
        work.charge(1)?;
        let required_slots = required.get(&kind).map_or(0, |value| *value);
        let missing = deficits.get(&kind).map_or(0, |value| *value);
        let maximum = required_slots
            .checked_sub(missing)
            .ok_or_else(|| invariant("furniture kind deficit exceeds original demand"))?;
        rows.push(SupplyQuantity {
            kind,
            required_slots,
            available_furniture: available.get(&kind).map_or(0, |value| *value),
            maximum_assignable: report.allocation.as_ref().map(|_| maximum),
            deficit: report.allocation.as_ref().map(|_| missing),
        });
    }
    Ok(rows)
}

/// Hash the complete native operations/1.3 inventory and observation context.
///
/// Spatial and native operations plugins have independent incarnation counters.
/// This versioned comparison therefore excludes only that protocol-local
/// generation, while binding both engine versions and every byte of the bounded
/// operations/1.3 payload (fortress, tick, pause state, ID horizons, jobs,
/// buildings, items and attachments). The canonical codec validates the complete
/// observation, including its generation, before any digest is returned.
///
/// Equal content does not establish a source's provenance, freshness or authority.
/// A native owner must independently acquire and qualify its own source before
/// comparing this value and preparing a stock-target Plan.
pub fn inventory_content_digest(observation: &LiveOperationsObservation) -> Result<Digest32> {
    let payload = observation.encode_payload()?;
    let mut bytes = INVENTORY_CONTENT_DOMAIN.to_vec();
    for field in [
        observation.jobs.df_version.as_bytes(),
        observation.jobs.dfhack_version.as_bytes(),
        payload.as_slice(),
    ] {
        let length = u32::try_from(field.len())
            .map_err(|_| exhausted("inventory content field exceeds its codec bound"))?;
        bytes.extend_from_slice(&length.to_be_bytes());
        bytes.extend_from_slice(field);
    }
    Ok(Digest32::of_bytes(&bytes))
}

fn inventory_digest(
    observation: &LiveOperationsObservation,
    source_bytes: u64,
    work: &mut Work<'_>,
) -> Result<Option<Digest32>> {
    // Admission already counted every backing value in the complete enclosing
    // snapshot. Charge a conservative 64-byte hash/encoding block for all of
    // it, before the additional bounded native encoding and hashes. Retain the
    // complete V1_3 codec with a separate content domain. Neither the enclosing
    // spatial identity nor its independent generation becomes native provenance.
    work.charge(source_bytes.div_ceil(64))?;
    work.checkpoint()?;
    let result = match inventory_content_digest(observation) {
        Ok(digest) => Some(digest),
        Err(error) if error.code == ErrorCode::BudgetExceeded => None,
        Err(error) => return Err(error),
    };
    work.checkpoint()?;
    Ok(result)
}

fn recipe(kind: Kind) -> &'static str {
    match kind {
        Kind::Bed => "wooden_bed",
        Kind::Chair => "wooden_chair",
        Kind::Table => "wooden_table",
    }
}

fn targets(
    report: &Report,
    quantities: &[SupplyQuantity],
    content_digest: Option<Digest32>,
    max_order_amount: u32,
    work: &mut Work<'_>,
) -> Result<(Vec<SupplyTarget>, Vec<SupplyBlocker>)> {
    let mut blockers = Vec::new();
    if content_digest.is_none() {
        blockers.push(SupplyBlocker {
            kind: None,
            slot: None,
            reason: "native_inventory_capacity_exceeded",
        });
    }
    for target in &report.unestablished_targets {
        work.charge(1)?;
        blockers.push(SupplyBlocker {
            kind: report
                .request
                .slots
                .iter()
                .find(|slot| slot.name == target.slot)
                .map(|slot| slot.kind),
            slot: Some(target.slot.clone()),
            reason: "route_target_unestablished",
        });
    }
    let mut proposals = Vec::new();
    for quantity in quantities {
        work.charge(1)?;
        let Some(deficit) = quantity.deficit.filter(|value| *value > 0) else {
            continue;
        };
        for slot in &report.request.slots {
            work.charge(1)?;
            if slot.kind != quantity.kind {
                continue;
            }
            // A finite wooden order cannot guarantee an exact selected raw
            // material pair or subtype. Conservatively retain the whole room
            // and refuse the entire proposal, including other feasible kinds.
            for (constrained, reason) in [
                (slot.material.is_some(), "material_not_guaranteed_by_wooden_recipe"),
                (slot.subtype.is_some(), "subtype_not_guaranteed_by_wooden_recipe"),
            ] {
                if constrained {
                    blockers.push(SupplyBlocker {
                        kind: Some(quantity.kind),
                        slot: Some(slot.name.clone()),
                        reason,
                    });
                }
            }
        }
        if deficit > max_order_amount {
            blockers.push(SupplyBlocker {
                kind: Some(quantity.kind),
                slot: None,
                reason: "finite_order_amount_exceeded",
            });
        }
        let minimum = quantity
            .available_furniture
            .checked_add(u64::from(deficit))
            .ok_or_else(|| exhausted("furniture stock growth target overflow"))?;
        if minimum > MAX_STOCK_TARGET {
            blockers.push(SupplyBlocker {
                kind: Some(quantity.kind),
                slot: None,
                reason: "stock_target_minimum_exceeded",
            });
        }
        proposals.push(SupplyTarget {
            kind: quantity.kind,
            recipe: recipe(quantity.kind),
            baseline_available: quantity.available_furniture,
            additional_units: deficit,
            minimum_stack_units: minimum,
            max_order_amount,
        });
    }
    if !blockers.is_empty() || report.allocation.is_none() {
        proposals.clear();
    }
    work.checkpoint()?;
    Ok((proposals, blockers))
}

pub fn plan_supply<S: SpatialStateView + OperationsStateView + ?Sized>(
    state: &S,
    context: &OperationContext,
    folder: &str,
    site: u32,
    requested: &Request,
    options: SupplyOptions,
) -> Result<SupplyReport> {
    plan_supply_with_check(state, context, folder, site, requested, options, &mut || Ok(()))
}

/// Analyze the exact complete route graph, then derive finite stock-growth
/// targets from its unmatched kinds and the complete native inventory. One
/// owner, work allowance and nonrenewing deadline cover both stages. The report
/// is a read-only recommendation; a separate native stock Plan must acquire and
/// qualify its own source and the pinned inventory content, workers and
/// prerequisites before any effect.
pub fn plan_supply_with_check<S: SpatialStateView + OperationsStateView + ?Sized>(
    state: &S,
    context: &OperationContext,
    folder: &str,
    site: u32,
    requested: &Request,
    options: SupplyOptions,
    check: &mut dyn FnMut() -> Result<()>,
) -> Result<SupplyReport> {
    context.authorize(Capability::Query, RiskTier::ReadOnly, &[], None)?;
    if !(1..=100).contains(&options.max_order_amount) {
        return Err(invalid("furniture supply finite order limit must be in 1..=100"));
    }
    let mut work = Work::new(options.routes.maximum_work, context.budget.max_wall_millis, check)?;
    let original = plan_with_work(
        state, context, folder, site, requested, options.routes, &mut work,
    )?;
    let observation = state
        .spatial_observation()
        .ok_or_else(|| invariant("furniture supply source disappeared"))?
        .operations();
    let available = available_counts(observation, &mut work)?;
    let quantities = quantities(&original, &available, &mut work)?;
    let inventory_content_digest = inventory_digest(observation, original.source_bytes, &mut work)?;
    let (targets, blockers) = targets(
        &original, &quantities, inventory_content_digest, options.max_order_amount, &mut work,
    )?;
    context.authorize(Capability::Query, RiskTier::ReadOnly, &[], None)?;
    work.charge(1)?;
    work.checkpoint()?;
    Ok(SupplyReport {
        original,
        inventory_content_digest,
        quantities,
        targets,
        blockers,
        max_order_amount: options.max_order_amount,
        work_units: work.used,
    })
}

#[cfg(test)]
#[path = "supply_tests.rs"]
mod tests;
