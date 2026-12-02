//! One read-only staging flood shared by a bounded native Tree discovery scan.
//! Paths end beside the actual chopping designation, not the root. A missing
//! modeled path never establishes game unreachability or future harvest outcomes.

use super::{Capture, field, put_coord, rpc::Binding};
use crate::live_map::{LiveMapObservation, map_error};
use dfmcp_core::{DfmcpError, Digest32, ErrorCode, MapCoord, MapCuboid, Result};
use dfmcp_world::map_reachability::Reachability;
use dfmcp_world::map_region::{Cell, Region, Shape};

pub const MAX_TILES: usize = 4096;
pub const MAX_WORK: u64 = 1_000_000;
pub const POLICY: &str = "observed-cardinal-floor-stairs-to-tree-chopping-side/1";
pub const PATH_POLICY: &str = "staging-rooted-bfs-stable-tile-index/1";
const MAX_TEMPERATURE: u16 = 10080;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Coverage {
    pub tiles: usize,
    pub visible: usize,
    pub hidden: usize,
    pub missing: usize,
    pub modeled_route_tiles: usize,
    pub excluded_visible_tiles: usize,
}

/// Complete source-bound route; its witness is integrity, not effect authority.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selection {
    pub staging: [u32; 3],
    pub tree_root: [u32; 3],
    pub designation: [u32; 3],
    pub stance: [u32; 3],
    pub steps: u32,
    pub path: Vec<[u32; 3]>,
    pub map_source_digest: Digest32,
    pub map_payload_digest: Digest32,
    pub tree_witness: Digest32,
    pub policy_digest: Digest32,
    pub path_witness: Digest32,
    pub work_units: u64,
}

/// No I/O or native effects. One lifetime work ceiling includes projection,
/// flood, capture joins, candidate comparison and complete path extraction.
pub struct Model {
    observation: LiveMapObservation,
    staging: [u32; 3],
    routes: Reachability,
    coverage: Coverage,
    map_source_digest: Digest32,
    map_payload_digest: Digest32,
    policy_digest: Digest32,
    maximum_work: u64,
    work_units: u64,
    verified: Option<Capture>,
}

fn refused(message: &str) -> DfmcpError {
    DfmcpError::new(ErrorCode::AdapterRejected, message)
}

fn charge(work: &mut u64, maximum: u64, amount: u64) -> Result<()> {
    *work = work
        .checked_add(amount)
        .ok_or_else(|| DfmcpError::new(ErrorCode::BudgetExceeded, "Tree approach work overflow"))?;
    if *work > maximum {
        return Err(DfmcpError::new(
            ErrorCode::BudgetExceeded,
            "complete Tree approach work exceeds its original allowance",
        ));
    }
    Ok(())
}

fn presence(cell: Cell) -> u8 {
    match cell {
        Cell::Unallocated => 0,
        Cell::Hidden => 1,
        Cell::Visible(_) => 2,
    }
}

impl Model {
    pub fn new(
        observation: LiveMapObservation,
        staging: [u32; 3],
        protected: &[MapCuboid],
        maximum_work: u64,
        mut checkpoint: impl FnMut() -> Result<()>,
    ) -> Result<Self> {
        checkpoint()?;
        if maximum_work == 0 || maximum_work > MAX_WORK {
            return Err(DfmcpError::new(
                ErrorCode::BudgetExceeded,
                "Tree approach requires a work allowance in 1..=1000000",
            ));
        }
        let volume = observation.map.region.volume().map_err(map_error)?;
        if volume > MAX_TILES || observation.map.cells.len() != volume || protected.len() > 32 {
            return Err(refused(
                "Tree approach needs at most 4096 cells and 32 protected cuboids",
            ));
        }
        let mut work_units = 0;
        // Conservatively count validation, canonical encoding/decoding, source
        // hashing and the complete map copy before constructing the projection.
        charge(&mut work_units, maximum_work, 16 * volume as u64)?;
        observation.validate()?;
        if !observation.paused || staging.iter().any(|n| *n >= 32768) {
            return Err(refused(
                "Tree approach requires a paused map and bounded staging coordinates",
            ));
        }
        let payload = observation.encode_payload()?;
        let decoded = LiveMapObservation::decode_payload(
            &payload,
            observation.bridge_generation,
            observation.df_version.clone(),
            observation.dfhack_version.clone(),
        )?;
        if decoded != observation {
            return Err(refused(
                "Tree approach map differs from its canonical payload",
            ));
        }
        let map_source_digest = observation.source_digest()?;
        let map_payload_digest = Digest32::of_bytes(&payload);
        let mut policy = b"dfmcp-tree-staging-policy/1\0".to_vec();
        field(&mut policy, POLICY.as_bytes());
        field(&mut policy, PATH_POLICY.as_bytes());
        put_coord(&mut policy, staging);
        policy.push(protected.len() as u8);
        for area in protected {
            charge(&mut work_units, maximum_work, 1)?;
            MapCuboid::new(area.min, area.max)?;
            let lo = [area.min.x, area.min.y, area.min.z];
            let hi = [area.max.x, area.max.y, area.max.z];
            if (0..3)
                .any(|axis| lo[axis] < 0 || hi[axis] >= observation.map_dimensions[axis] as i32)
            {
                return Err(refused(
                    "Tree approach protected cuboid exceeds the loaded map",
                ));
            }
            for n in lo.into_iter().chain(hi) {
                policy.extend_from_slice(&n.to_be_bytes());
            }
        }
        let policy_digest = Digest32::of_bytes(&policy);
        let mut projection = observation.map.clone();
        let mut coverage = Coverage {
            tiles: volume,
            ..Coverage::default()
        };
        for (index, cell) in projection.cells.iter_mut().enumerate() {
            if index.is_multiple_of(128) {
                checkpoint()?;
            }
            charge(&mut work_units, maximum_work, 1 + protected.len() as u64)?;
            match cell {
                Cell::Unallocated => coverage.missing += 1,
                Cell::Hidden => coverage.hidden += 1,
                Cell::Visible(_) => coverage.visible += 1,
            }
            let [x, y, z] = projection
                .region
                .position(index)
                .ok_or_else(|| refused("Tree approach map lost its complete cell domain"))?;
            let point = MapCoord::new(x as i32, y as i32, z as i32);
            if protected.iter().any(|area| area.contains(point))
                || matches!(cell, Cell::Visible(tile) if tile.magma || tile.dig_designation != 0
                    || tile.temperature_1 > MAX_TEMPERATURE || tile.temperature_2 > MAX_TEMPERATURE)
            {
                *cell = Cell::Unallocated;
            }
            let modeled = matches!(cell, Cell::Visible(tile) if tile.candidate());
            coverage.modeled_route_tiles += usize::from(modeled);
            coverage.excluded_visible_tiles +=
                usize::from(matches!(observation.map.cells[index], Cell::Visible(_)) && !modeled);
        }
        checkpoint()?;
        let remaining = maximum_work
            .checked_sub(work_units)
            .filter(|n| *n > 0)
            .ok_or_else(|| {
                DfmcpError::new(
                    ErrorCode::BudgetExceeded,
                    "Tree approach flood allowance exhausted",
                )
            })?;
        let routes =
            Reachability::compute(&projection, &[staging], remaining).map_err(map_error)?;
        charge(&mut work_units, maximum_work, routes.work_units)?;
        checkpoint()?;
        Ok(Self {
            observation,
            staging,
            routes,
            coverage,
            map_source_digest,
            map_payload_digest,
            policy_digest,
            maximum_work,
            work_units,
            verified: None,
        })
    }

    pub fn observation(&self) -> &LiveMapObservation {
        &self.observation
    }

    pub fn coverage(&self) -> Coverage {
        self.coverage
    }

    pub fn work_units(&self) -> u64 {
        self.work_units
    }

    pub fn region(&self) -> Region {
        self.observation.map.region
    }

    /// Join every overlapping shared field before testing native eligibility.
    /// Map and Tree generation counters remain in their respective namespaces.
    pub fn verify(
        &mut self,
        capture: &Capture,
        binding: &Binding,
        mut checkpoint: impl FnMut() -> Result<()>,
    ) -> Result<()> {
        self.verified = None;
        checkpoint()?;
        if capture.cells.len() > super::MAX_CELLS
            || capture.body.len() > super::MAX_CELLS
            || capture.workers.len() > 32
            || capture.tools.len() > 8
        {
            return Err(refused("Tree approach capture exceeds native bounds"));
        }
        // Decode, compare and retain the complete canonical evidence.
        charge(
            &mut self.work_units,
            self.maximum_work,
            4 * (capture.cells.len()
                + capture.body.len()
                + capture.workers.len()
                + capture.tools.len()) as u64
                + 1,
        )?;
        if Capture::decode(capture.bytes())? != *capture {
            return Err(refused(
                "Tree approach capture projection differs from its canonical bytes",
            ));
        }
        binding.capture(capture)?;
        let source = &self.observation;
        if !capture.paused
            || binding.df_version != source.df_version
            || binding.dfhack_version != source.dfhack_version
            || capture.source.folder() != source.world_folder
            || capture.source.site() != source.site_id
            || capture.dimensions != source.map_dimensions
            || capture.tick != source.tick().get()
        {
            return Err(refused("Map and Tree approach sources disagree"));
        }
        let root = source
            .map
            .region
            .index(capture.root)
            .ok_or_else(|| refused("Tree root is outside the explicit route observation"))?;
        if presence(source.map.cells[root]) != capture.root_presence {
            return Err(refused("Map and Tree root visibility disagree"));
        }
        for (index, tree_cell) in capture.cells.iter().enumerate() {
            if index.is_multiple_of(128) {
                checkpoint()?;
            }
            charge(&mut self.work_units, self.maximum_work, 1)?;
            let Some(index) = source.map.region.index(tree_cell.position) else {
                continue;
            };
            let cell = source.map.cells[index];
            if presence(cell) != tree_cell.presence {
                return Err(refused("Map and Tree cell visibility disagree"));
            }
            if let Cell::Visible(tile) = cell
                && (tile.native_tiletype != tree_cell.tile_type
                    || tile.liquid_depth != tree_cell.liquid
                    || tile.dig_designation != tree_cell.dig
                    || [tile.temperature_1, tile.temperature_2] != tree_cell.temperature)
            {
                return Err(refused("Map and Tree shared cell fields disagree"));
            }
        }
        if capture.mature && !capture.body.is_empty() {
            for point in [capture.root, capture.designation] {
                charge(&mut self.work_units, self.maximum_work, 1)?;
                if let Some(index) = source.map.region.index(point)
                    && !matches!(source.map.cells[index], Cell::Visible(tile) if tile.shape == Shape::Wall)
                {
                    return Err(refused("Map contradicts the native Tree trunk geometry"));
                }
            }
        }
        checkpoint()?;
        self.verified = Some(capture.clone());
        Ok(())
    }

    fn nearest(&mut self, capture: &Capture) -> Result<Option<([u32; 3], u32)>> {
        // Full equality and eligibility checks are part of each selection's cost.
        charge(
            &mut self.work_units,
            self.maximum_work,
            2 * (capture.cells.len()
                + capture.body.len()
                + capture.workers.len()
                + capture.tools.len()) as u64
                + 1,
        )?;
        if self.verified.as_ref() != Some(capture) || !capture.eligible() {
            return Err(refused(
                "Tree approach requires the exact verified native-ready capture",
            ));
        }
        let region = self.observation.map.region;
        if region.index(capture.designation).is_none() {
            return Ok(None);
        }
        let [x, y, z] = capture.designation;
        let points = [
            x.checked_sub(1).map(|x| [x, y, z]),
            x.checked_add(1).map(|x| [x, y, z]),
            y.checked_sub(1).map(|y| [x, y, z]),
            y.checked_add(1).map(|y| [x, y, z]),
        ];
        let mut best: Option<(u32, usize, [u32; 3])> = None;
        for point in points.into_iter().flatten() {
            charge(&mut self.work_units, self.maximum_work, 1)?;
            if let (Some(index), Some(steps)) =
                (region.index(point), self.routes.distance_to(point))
            {
                let candidate = (steps, index, point);
                if best.is_none_or(|old| candidate < old) {
                    best = Some(candidate);
                }
            }
        }
        Ok(best.map(|(steps, _, stance)| (stance, steps)))
    }

    /// Names only a limitation of this observed staging model.
    pub fn blocker(&mut self, capture: &Capture) -> Result<Option<&'static str>> {
        let nearest = self.nearest(capture)?;
        Ok(
            if self
                .observation
                .map
                .region
                .index(capture.designation)
                .is_none()
            {
                Some("tree_chopping_target_outside_route_observation")
            } else if nearest.is_none() {
                Some("no_observed_staging_approach")
            } else {
                None
            },
        )
    }

    pub fn selected(&mut self, capture: &Capture) -> Result<Selection> {
        let (stance, steps) = self
            .nearest(capture)?
            .ok_or_else(|| refused("selected Tree has no observed staging approach"))?;
        if steps as usize >= MAX_TILES {
            return Err(refused("Tree approach path exceeds its map bound"));
        }
        // Count extraction and canonical witness serialization before allocation.
        charge(
            &mut self.work_units,
            self.maximum_work,
            2 * (u64::from(steps) + 1),
        )?;
        let path = self
            .routes
            .path_to(stance)
            .map_err(map_error)?
            .ok_or_else(|| refused("Tree approach lost its previously established path"))?;
        if path.len() != steps as usize + 1
            || path.first() != Some(&self.staging)
            || path.last() != Some(&stance)
        {
            return Err(refused(
                "Tree approach path differs from its original staging flood",
            ));
        }
        let tree_witness = capture.witness();
        let mut witness = b"dfmcp-tree-staging-approach-rust/1\0".to_vec();
        for digest in [
            self.policy_digest,
            self.map_source_digest,
            self.map_payload_digest,
            tree_witness,
        ] {
            witness.extend_from_slice(digest.as_bytes());
        }
        for point in [self.staging, capture.root, capture.designation, stance] {
            put_coord(&mut witness, point);
        }
        witness.extend_from_slice(&steps.to_be_bytes());
        witness.extend_from_slice(&(path.len() as u32).to_be_bytes());
        for &point in &path {
            put_coord(&mut witness, point);
        }
        Ok(Selection {
            staging: self.staging,
            tree_root: capture.root,
            designation: capture.designation,
            stance,
            steps,
            path,
            map_source_digest: self.map_source_digest,
            map_payload_digest: self.map_payload_digest,
            tree_witness,
            policy_digest: self.policy_digest,
            path_witness: Digest32::of_bytes(&witness),
            work_units: self.work_units,
        })
    }
}

#[cfg(test)]
#[path = "approach_tests.rs"]
mod tests;
