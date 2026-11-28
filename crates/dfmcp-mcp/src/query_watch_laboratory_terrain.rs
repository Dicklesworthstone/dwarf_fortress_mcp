//! Counts over an exact requested mask in the canonical laboratory terrain.
//! Missing, malformed and explicitly UNKNOWN cells remain possible matches.
//! The owner supplies a hash-valid reference snapshot; native observation and
//! archived native watches cannot acquire this evidence policy from JSON.

use super::*;
use dfmcp_core::{MapCoord, MapCuboid};
use dfmcp_world::terrain::{TERRAIN_CHUNK_TILES, region_tiles, tile_codes, tile_slot};

pub(in super::super) const MAX_AREAS: usize = 64;
pub(in super::super) const MAX_TILES: u64 = 16_384;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in super::super) struct Area {
    pub min: [i32; 3],
    pub max: [i32; 3],
}

impl Area {
    fn cuboid(&self) -> Result<MapCuboid> {
        MapCuboid::new(
            MapCoord::new(self.min[0], self.min[1], self.min[2]),
            MapCoord::new(self.max[0], self.max[1], self.max[2]),
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(in super::super) enum Tile {
    OpenSpace,
    Floor,
    SolidWall,
    Stair,
    Ramp,
    Fortification,
    Tree,
    MagmaWall,
    Chasm,
}

impl Tile {
    fn code(self) -> u32 {
        match self {
            Self::OpenSpace => tile_codes::OPEN_SPACE,
            Self::Floor => tile_codes::FLOOR,
            Self::SolidWall => tile_codes::SOLID_WALL,
            Self::Stair => tile_codes::STAIR,
            Self::Ramp => tile_codes::RAMP,
            Self::Fortification => tile_codes::FORTIFICATION,
            Self::Tree => tile_codes::TREE,
            Self::MagmaWall => tile_codes::MAGMA_WALL,
            Self::Chasm => tile_codes::CHASM,
        }
    }
}

/// Charge each requested coordinate once. Overlapping masks are ambiguous and
/// rejected before iteration; signed coordinates retain canonical chunk rules.
pub(in super::super) fn validate(areas: &[Area]) -> Result<u64> {
    if areas.is_empty() || areas.len() > MAX_AREAS {
        return Err(bounded(
            "laboratory terrain requires 1..64 disjoint cuboids",
        ));
    }
    let mut total = 0u64;
    for (index, area) in areas.iter().enumerate() {
        let tiles = area
            .cuboid()?
            .tile_count()
            .ok_or_else(|| bounded("laboratory terrain mask size overflows"))?;
        total = total
            .checked_add(tiles)
            .ok_or_else(|| bounded("laboratory terrain mask size overflows"))?;
        if total > MAX_TILES {
            return Err(bounded(
                "laboratory terrain mask exceeds 16384 requested tiles",
            ));
        }
        if areas[..index].iter().any(|other| {
            (0..3)
                .all(|axis| area.min[axis] <= other.max[axis] && other.min[axis] <= area.max[axis])
        }) {
            return Err(invalid("laboratory terrain mask cuboids must not overlap"));
        }
    }
    Ok(total)
}

pub(in super::super) fn evaluate(
    probe: &mut Probe,
    snapshot: &WorldSnapshot,
    areas: &[Area],
    tile: Tile,
    comparison: Comparison,
    threshold: u64,
    budget: &mut EvaluationBudget,
) -> Result<Truth> {
    if probe.source_policy != SourcePolicy::LaboratoryReference {
        return Err(invalid(
            "laboratory_terrain_count requires the owner-issued laboratory reference evidence policy",
        ));
    }
    let requested = validate(areas)?;
    let mut matched = 0u64;
    let mut differing = 0u64;
    let mut unknown = 0u64;
    let mut matching_examples = Vec::new();
    let mut differing_examples = Vec::new();
    let mut unknown_examples = Vec::new();
    for area in areas {
        for at in region_tiles(area.cuboid()?) {
            budget.charge()?;
            // RegionTerrain evidence uses this same canonical decoder. Its
            // validation/count/lookup scans each visit at most 256 runs. Charge
            // the conservative complete scan cost before inspecting a cell;
            // malformed oversized runs are rejected by the decoder without a
            // scan, and missing cells still consume one requested-cell unit.
            if let Some(chunk) = snapshot.graph.chunks.get(&tile_slot(at).chunk)
                && chunk.terrain_runs.len() <= TERRAIN_CHUNK_TILES as usize
            {
                for _ in 0..chunk.terrain_runs.len() {
                    budget.charge()?;
                    budget.charge()?;
                    budget.charge()?;
                }
            }
            let (count, examples) = match snapshot.tile_code_at(at) {
                Some(code) if code == tile.code() => (&mut matched, &mut matching_examples),
                Some(_) => (&mut differing, &mut differing_examples),
                None => (&mut unknown, &mut unknown_examples),
            };
            *count += 1;
            if examples.len() < 2 {
                examples.push([at.x, at.y, at.z]);
            }
        }
    }
    budget.check()?;
    let upper = matched + unknown;
    let truth = interval_truth(matched, upper, comparison, threshold);
    probe.facts.push(json!({
        "op":"laboratory_terrain_count", "scope":"requested_laboratory_terrain",
        "areas":areas, "tile":tile, "tile_code":tile.code(),
        "requested_tiles":requested, "matched_min":matched, "matched_max":upper,
        "differing_tiles":differing, "unestablished_tiles":unknown,
        "count_exact":unknown == 0, "comparison":comparison,
        "threshold":threshold, "truth":truth.text(),
        "matching_examples":matching_examples, "differing_examples":differing_examples,
        "unestablished_examples":unknown_examples,
        "examples_complete":matched <= 2 && differing <= 2 && unknown <= 2,
        "source_policy":"laboratory_reference/1",
        "terrain_policy":"canonical_chunk_16x16/1",
        "snapshot_hash":snapshot.state_hash.to_string(),
        "continuous_between_observations":false, "native_terrain_proven":false,
        "game_action_completion_proven":false,
    }));
    budget.check()?;
    Ok(truth)
}

#[cfg(test)]
#[path = "query_watch_laboratory_terrain_tests.rs"]
mod tests;
