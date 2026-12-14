//! Canonical assessment identity. No debug formatting or presentation JSON is
//! an input to the hash; complete original intent and source remain bound.

use super::{Assessment, RoomIntent};
use crate::room_condition::Counts;
use dfmcp_core::Digest32;

fn field(raw: &mut Vec<u8>, bytes: &[u8]) {
    raw.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
    raw.extend_from_slice(bytes);
}
fn text(raw: &mut Vec<u8>, value: &str) {
    field(raw, value.as_bytes());
}
fn position(raw: &mut Vec<u8>, value: [u32; 3]) {
    for n in value {
        raw.extend_from_slice(&n.to_be_bytes());
    }
}
fn optional_position(raw: &mut Vec<u8>, value: Option<[u32; 3]>) {
    raw.push(u8::from(value.is_some()));
    if let Some(value) = value {
        position(raw, value);
    }
}
fn counts(raw: &mut Vec<u8>, value: &Counts) {
    for n in [
        value.total,
        value.matched,
        value.hidden,
        value.missing,
        value.wrong_shape,
        value.liquid,
        value.designated,
        value.occupied,
        value.unoccupied,
    ] {
        raw.extend_from_slice(&n.to_be_bytes());
    }
}

pub(super) fn digest(room: &RoomIntent, value: &Assessment) -> Digest32 {
    let mut raw = b"dfmcp-room-residual-excavation-rust/1\0".to_vec();
    text(&mut raw, super::POLICY);
    field(&mut raw, room.canonical_bytes());
    raw.extend_from_slice(value.room_intent_digest.as_bytes());
    raw.extend_from_slice(value.furniture_request_digest.as_bytes());
    let source = &value.source;
    for n in [
        source.anchor.fortress_id.get(),
        source.anchor.cursor.epoch,
        source.anchor.cursor.sequence,
        source.anchor.tick.get(),
        source.generation,
        source.tick.get(),
    ] {
        raw.extend_from_slice(&n.to_be_bytes());
    }
    raw.extend_from_slice(source.anchor.state_hash.as_bytes());
    raw.extend_from_slice(source.map_digest.as_bytes());
    text(&mut raw, &source.df_version);
    text(&mut raw, &source.dfhack_version);
    text(&mut raw, &source.world_folder);
    raw.extend_from_slice(&source.site_id.to_be_bytes());
    position(&mut raw, source.map_dimensions);
    position(&mut raw, source.capture_region.origin);
    position(&mut raw, source.capture_region.size);
    raw.push(u8::from(source.paused));
    for value in [
        &value.terrain.floors,
        &value.terrain.walls,
        &value.terrain.furnishings,
    ] {
        counts(&mut raw, value);
    }
    raw.extend_from_slice(&(value.terrain.deficits.len() as u32).to_be_bytes());
    for deficit in &value.terrain.deficits {
        position(&mut raw, deficit.position);
        text(&mut raw, deficit.requirement);
        text(&mut raw, deficit.status);
    }
    raw.push(u8::from(value.access.is_some()));
    if let Some(access) = &value.access {
        position(&mut raw, access.entrance);
        text(&mut raw, access.status);
        raw.extend_from_slice(&access.visited.to_be_bytes());
        raw.extend_from_slice(&access.work_units.to_be_bytes());
        raw.extend_from_slice(&(access.approaches.len() as u32).to_be_bytes());
        for approach in &access.approaches {
            text(&mut raw, &approach.slot);
            position(&mut raw, approach.target);
            optional_position(&mut raw, approach.position);
            raw.push(u8::from(approach.steps.is_some()));
            if let Some(steps) = approach.steps {
                raw.extend_from_slice(&steps.to_be_bytes());
            }
        }
    }
    raw.extend_from_slice(&(value.residual_targets.len() as u32).to_be_bytes());
    for &target in &value.residual_targets {
        position(&mut raw, target);
    }
    field(&mut raw, &value.residual_mask);
    raw.push(u8::from(value.layout.is_some()));
    if let Some(layout) = &value.layout {
        field(&mut raw, layout.canonical_bytes());
        raw.extend_from_slice(layout.blueprint_digest().as_bytes());
        raw.extend_from_slice(layout.digest().as_bytes());
    }
    text(&mut raw, value.status.as_str());
    raw.extend_from_slice(&value.blocker_count.to_be_bytes());
    raw.extend_from_slice(&(value.blocker_counts.len() as u32).to_be_bytes());
    for (kind, count) in &value.blocker_counts {
        text(&mut raw, kind);
        raw.extend_from_slice(&count.to_be_bytes());
    }
    raw.extend_from_slice(&(value.blockers.len() as u32).to_be_bytes());
    for blocker in &value.blockers {
        text(&mut raw, blocker.domain);
        text(&mut raw, blocker.reason);
        optional_position(&mut raw, blocker.position);
    }
    let halo = &value.halo;
    for n in [
        halo.total,
        halo.matched,
        halo.hidden,
        halo.missing,
        halo.liquid,
        halo.designated,
        halo.hot,
        value.occupied_floors,
    ] {
        raw.extend_from_slice(&n.to_be_bytes());
    }
    raw.extend_from_slice(&value.work_units.to_be_bytes());
    Digest32::of_bytes(&raw)
}
