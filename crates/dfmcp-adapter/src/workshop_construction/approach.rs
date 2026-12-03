//! Bounded observed material routes to the outside of a proposed Carpenter
//! workshop. Native readiness remains independent; a route is neither native
//! hauling proof nor construction authority. Owner: dfmcp-reality-wiring-proof-4bf.14.
use super::{WorkshopCapture, WorkshopItem, WorkshopTile, rpc::WorkshopManifest};
use crate::live_map::{LiveMapObservation, map_error};
use dfmcp_core::{DfmcpError, Digest32, ErrorCode, MapCoord, MapCuboid, Result};
use dfmcp_world::map_reachability::{MapCheckError, Reachability};
use dfmcp_world::map_region::{Cell, MapRegion};
use std::collections::BTreeMap;

pub const MAX_TILES: usize = 4096;
pub const MAX_STEPS: u32 = MAX_TILES as u32 - 1;
pub const MAX_WORK: u64 = 20_000_000;
pub const POLICY: &str = "observed-material-to-workshop-outer-perimeter/1";
pub const PATH_POLICY: &str = "material-rooted-bfs-steps-then-stable-tile-index/1";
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

/// Complete source-bound path. Its digest conveys integrity, not authority.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selection {
    pub item_id: u32,
    pub item_position: [u32; 3],
    pub center: [u32; 3],
    pub stance: [u32; 3],
    pub steps: u32,
    pub path: Vec<[u32; 3]>,
    pub map_source_digest: Digest32,
    pub map_payload_digest: Digest32,
    pub workshop_witness: Digest32,
    pub workshop_source_digest: Digest32,
    pub policy_digest: Digest32,
    pub path_witness: Digest32,
    pub work_units: u64,
}

struct Budget {
    used: u64,
    maximum: u64,
}
impl Budget {
    fn charge(&mut self, count: u64, check: &mut impl FnMut() -> Result<()>) -> Result<()> {
        let previous = self.used / 128;
        self.used = self.used.checked_add(count).ok_or_else(exhausted)?;
        if self.used > self.maximum {
            return Err(exhausted());
        }
        if self.used / 128 != previous {
            check()?;
        }
        Ok(())
    }
}

struct Verified {
    capture: WorkshopCapture,
    manifest: WorkshopManifest,
    source_digest: Digest32,
}
enum Computed {
    Blocked(&'static str),
    Route {
        routes: Reachability,
        stance: [u32; 3],
        steps: u32,
    },
}

/// One retained immutable map and one cumulative allowance across all candidate
/// joins, floods and complete witnesses. At most one candidate flood is kept.
pub struct Model {
    observation: LiveMapObservation,
    projection: MapRegion,
    coverage: Coverage,
    max_steps: u32,
    budget: Budget,
    map_source_digest: Digest32,
    map_payload_digest: Digest32,
    policy_digest: Digest32,
    verified: Option<Verified>,
    computed: Option<Computed>,
}
fn refused(message: &str) -> DfmcpError {
    DfmcpError::new(ErrorCode::AdapterRejected, message)
}
fn exhausted() -> DfmcpError {
    DfmcpError::new(
        ErrorCode::BudgetExceeded,
        "complete Workshop approach exceeds its original work allowance",
    )
}
fn checked_map_error(error: MapCheckError<DfmcpError>) -> DfmcpError {
    match error {
        MapCheckError::Map(error) => map_error(error),
        MapCheckError::Control(error) => error,
    }
}
fn coord(out: &mut Vec<u8>, values: [u32; 3]) {
    for value in values {
        out.extend_from_slice(&value.to_be_bytes());
    }
}
fn field(out: &mut Vec<u8>, value: &[u8]) {
    out.extend_from_slice(&(value.len() as u32).to_be_bytes());
    out.extend_from_slice(value);
}
fn corners(area: MapCuboid) -> [i32; 6] {
    [
        area.min.x, area.min.y, area.min.z, area.max.x, area.max.y, area.max.z,
    ]
}
fn valid_area(area: MapCuboid, dimensions: [u32; 3]) -> Result<()> {
    MapCuboid::new(area.min, area.max)?;
    let values = corners(area);
    if (0..3).any(|i| values[i] < 0 || values[i + 3] >= dimensions[i] as i32) {
        return Err(refused("Workshop route policy exceeds the observed map"));
    }
    Ok(())
}

impl Model {
    pub fn new(
        observation: LiveMapObservation,
        scope: MapCuboid,
        protected: &[MapCuboid],
        max_steps: u32,
        maximum_work: u64,
        mut checkpoint: impl FnMut() -> Result<()>,
    ) -> Result<Self> {
        checkpoint()?;
        if max_steps > MAX_STEPS || !(1..=MAX_WORK).contains(&maximum_work) {
            return Err(refused(
                "Workshop approach requires max_steps 0..4095 and max_work 1..20000000",
            ));
        }
        let volume = observation.map.region.volume().map_err(map_error)?;
        if volume > MAX_TILES || observation.map.cells.len() != volume || protected.len() > 32 {
            return Err(refused(
                "Workshop approach needs at most 4096 tiles and 32 protected cuboids",
            ));
        }
        let mut budget = Budget {
            used: 0,
            maximum: maximum_work,
        };
        // Prepay canonical source validation, encoding, decoding, hashes and
        // the projection copy before allocating their complete bounded buffers.
        budget.charge(16 * volume as u64 + 64, &mut checkpoint)?;
        observation.validate()?;
        if !observation.paused {
            return Err(refused("Workshop approach requires a paused map"));
        }
        valid_area(scope, observation.map_dimensions)?;
        let mut areas = Vec::with_capacity(protected.len());
        for &area in protected {
            budget.charge(1, &mut checkpoint)?;
            valid_area(area, observation.map_dimensions)?;
            areas.push(corners(area));
        }
        areas.sort_unstable();
        areas.dedup();
        let payload = observation.encode_payload()?;
        let decoded = LiveMapObservation::decode_payload(
            &payload,
            observation.bridge_generation,
            observation.df_version.clone(),
            observation.dfhack_version.clone(),
        )?;
        if decoded != observation {
            return Err(refused(
                "Workshop approach map is not its complete canonical observation",
            ));
        }
        checkpoint()?;
        let map_source_digest = observation.source_digest()?;
        let map_payload_digest = Digest32::of_bytes(&payload);
        checkpoint()?;
        let mut policy = b"dfmcp-workshop-approach-policy/1\0".to_vec();
        field(&mut policy, POLICY.as_bytes());
        field(&mut policy, PATH_POLICY.as_bytes());
        policy.extend_from_slice(map_source_digest.as_bytes());
        policy.extend_from_slice(map_payload_digest.as_bytes());
        policy.extend_from_slice(&max_steps.to_be_bytes());
        for value in corners(scope) {
            policy.extend_from_slice(&value.to_be_bytes());
        }
        policy.extend_from_slice(&(areas.len() as u32).to_be_bytes());
        for area in areas {
            for value in area {
                policy.extend_from_slice(&value.to_be_bytes());
            }
        }
        let mut projection = observation.map.clone();
        let mut coverage = Coverage {
            tiles: volume,
            ..Coverage::default()
        };
        // Hash the actual admitted shape mask as well as the original source
        // and canonical restrictions. Query budgets do not change this policy.
        policy.extend_from_slice(&(volume as u32).to_be_bytes());
        for (index, cell) in projection.cells.iter_mut().enumerate() {
            if index.is_multiple_of(128) {
                checkpoint()?;
            }
            budget.charge(1 + protected.len() as u64, &mut checkpoint)?;
            match cell {
                Cell::Unallocated => coverage.missing += 1,
                Cell::Hidden => coverage.hidden += 1,
                Cell::Visible(_) => coverage.visible += 1,
            }
            let p = projection
                .region
                .position(index)
                .ok_or_else(|| refused("Workshop route lost a complete map coordinate"))?;
            let point = MapCoord::new(p[0] as i32, p[1] as i32, p[2] as i32);
            let allowed = scope.contains(point)
                && !protected.iter().any(|area| area.contains(point))
                && matches!(*cell, Cell::Visible(tile) if tile.candidate()
                    && !tile.magma && tile.dig_designation == 0
                    && tile.temperature_1 <= MAX_TEMPERATURE
                    && tile.temperature_2 <= MAX_TEMPERATURE);
            if !allowed {
                if matches!(*cell, Cell::Visible(_)) {
                    coverage.excluded_visible_tiles += 1;
                    *cell = Cell::Unallocated;
                }
                policy.push(0);
            } else if let Cell::Visible(tile) = *cell {
                coverage.modeled_route_tiles += 1;
                policy.push(tile.shape as u8 + 1);
            }
        }
        checkpoint()?;
        let policy_digest = Digest32::of_bytes(&policy);
        checkpoint()?;
        Ok(Self {
            observation,
            projection,
            coverage,
            max_steps,
            budget,
            map_source_digest,
            map_payload_digest,
            policy_digest,
            verified: None,
            computed: None,
        })
    }

    pub fn observation(&self) -> &LiveMapObservation {
        &self.observation
    }
    pub fn coverage(&self) -> Coverage {
        self.coverage
    }
    pub fn work_units(&self) -> u64 {
        self.budget.used
    }
    pub fn policy_digest(&self) -> Digest32 {
        self.policy_digest
    }

    /// Join the shared paused frontier and every footprint cell in native y/x
    /// order. Map and Workshop generation numbers stay separate namespaces.
    /// Missing/hidden captures may be joined, but never become route candidates.
    pub fn verify(
        &mut self,
        capture: &WorkshopCapture,
        manifest: &WorkshopManifest,
        mut checkpoint: impl FnMut() -> Result<()>,
    ) -> Result<()> {
        let same = self
            .verified
            .as_ref()
            .is_some_and(|v| v.capture == *capture && v.manifest == *manifest);
        let previous = if same { self.computed.take() } else { None };
        self.computed = None;
        self.verified = None;
        checkpoint()?;
        self.budget.charge(
            4 * capture.canonical_bytes().len() as u64 + 64,
            &mut checkpoint,
        )?;
        if WorkshopCapture::decode(capture.canonical_bytes())? != *capture {
            return Err(refused(
                "Workshop approach needs exact canonical native evidence",
            ));
        }
        if !capture.paused()
            || capture.folder() != self.observation.world_folder
            || capture.site() != self.observation.site_id
            || capture.dimensions() != self.observation.map_dimensions
            || capture.tick() != self.observation.tick().get()
            || manifest.df_version != self.observation.df_version
            || manifest.dfhack_version != self.observation.dfhack_version
            || manifest.fortress != *capture.fortress()
            || manifest.generation != capture.generation()
            || !manifest.endpoint.ip().is_loopback()
            || manifest.endpoint.port() == 0
            || capture.tiles().len() != 9
        {
            return Err(refused("Map and Workshop approach sources disagree"));
        }
        let [x, y, z] = capture.selection().center();
        for (index, tile) in capture.tiles().iter().enumerate() {
            self.budget.charge(1, &mut checkpoint)?;
            self.verify_tile(
                [x - 1 + index as u32 % 3, y - 1 + index as u32 / 3, z],
                tile,
                true,
            )?;
        }
        if let WorkshopItem::Visible(item) = capture.item() {
            self.budget.charge(1, &mut checkpoint)?;
            self.verify_tile(item.position, &item.ground, false)?;
        }
        // Native capture bytes include the exact material, native flags,
        // workers, allocator horizons and Workshop incarnation. The manifest
        // binds the independently authenticated endpoint and software as well.
        let mut source = b"dfmcp-workshop-approach-source/1\0".to_vec();
        field(&mut source, manifest.endpoint.to_string().as_bytes());
        field(&mut source, manifest.df_version.as_bytes());
        field(&mut source, manifest.dfhack_version.as_bytes());
        source.extend_from_slice(capture.witness().as_bytes());
        checkpoint()?;
        let source_digest = Digest32::of_bytes(&source);
        checkpoint()?;
        self.verified = Some(Verified {
            capture: capture.clone(),
            manifest: manifest.clone(),
            source_digest,
        });
        self.computed = previous;
        Ok(())
    }

    fn verify_tile(&self, point: [u32; 3], tile: &WorkshopTile, required: bool) -> Result<()> {
        let Some(index) = self.observation.map.region.index(point) else {
            return if required {
                Err(refused("Workshop footprint escaped its route observation"))
            } else {
                Ok(())
            };
        };
        let agrees = match (self.observation.map.cells[index], tile) {
            (Cell::Unallocated, WorkshopTile::Missing) | (Cell::Hidden, WorkshopTile::Hidden) => {
                true
            }
            (Cell::Visible(a), WorkshopTile::Visible(b)) => {
                a.native_tiletype == b.tiletype
                    && a.shape as u8 == b.shape
                    && a.liquid_depth == b.liquid
                    && a.dig_designation == b.dig
                    && (a.building_occupancy != 0) == b.occupied
            }
            _ => false,
        };
        if !agrees {
            return Err(refused(
                "Map and Workshop shared route cell fields disagree",
            ));
        }
        Ok(())
    }

    fn compute(
        &mut self,
        capture: &WorkshopCapture,
        checkpoint: &mut impl FnMut() -> Result<()>,
    ) -> Result<()> {
        checkpoint()?;
        self.budget
            .charge(capture.canonical_bytes().len() as u64 + 32, checkpoint)?;
        if !self
            .verified
            .as_ref()
            .is_some_and(|v| v.capture == *capture)
            || !capture.eligible()
        {
            return Err(refused(
                "Workshop route requires its exact verified native-ready capture",
            ));
        }
        if self.computed.is_some() {
            return Ok(());
        }
        let item = capture
            .item_position()
            .ok_or_else(|| refused("Workshop material position absent"))?;
        let Some(root) = self.projection.region.index(item) else {
            self.computed = Some(Computed::Blocked("material_outside_route_observation"));
            return Ok(());
        };
        if !self.projection.candidate(root) {
            self.computed = Some(Computed::Blocked("material_route_start_unestablished"));
            return Ok(());
        }
        if capture.selection().contains(item) {
            self.computed = Some(Computed::Blocked("material_inside_footprint"));
            return Ok(());
        }
        // Prepay the complete copy and checked map validation; the flood also
        // charges initialization, vertices and every tested neighbor edge.
        self.budget
            .charge(2 * self.projection.cells.len() as u64, checkpoint)?;
        let mut projection = self.projection.clone();
        let [x, y, z] = capture.selection().center();
        for dy in 0..3 {
            for dx in 0..3 {
                self.budget.charge(1, checkpoint)?;
                let i = projection
                    .region
                    .index([x - 1 + dx, y - 1 + dy, z])
                    .ok_or_else(|| refused("Workshop footprint escaped its joined map"))?;
                projection.cells[i] = Cell::Unallocated;
            }
        }
        let mut targets = BTreeMap::new();
        for delta in 0..3 {
            for point in [
                x.checked_sub(2).map(|a| [a, y - 1 + delta, z]),
                x.checked_add(2).map(|a| [a, y - 1 + delta, z]),
                y.checked_sub(2).map(|a| [x - 1 + delta, a, z]),
                y.checked_add(2).map(|a| [x - 1 + delta, a, z]),
            ] {
                self.budget.charge(1, checkpoint)?;
                if let Some(point) = point
                    && let Some(i) = projection.region.index(point)
                    && projection.candidate(i)
                {
                    targets.insert(i, point);
                }
            }
        }
        if targets.is_empty() {
            self.computed = Some(Computed::Blocked("workshop_approach_unestablished"));
            return Ok(());
        }
        let remaining = self
            .budget
            .maximum
            .saturating_sub(self.budget.used)
            .min(dfmcp_world::map_region::MAX_ROUTE_WORK);
        let routes = match Reachability::compute_checked(
            &projection,
            &[item],
            remaining,
            &mut *checkpoint,
        ) {
            Ok(routes) => routes,
            Err(cause) => {
                // A partially expanded flood cannot renew the cumulative
                // allowance by retrying the same model after failure.
                self.budget.used = self.budget.maximum;
                return Err(checked_map_error(cause));
            }
        };
        self.budget.charge(routes.work_units, checkpoint)?;
        let mut nearest: Option<(u32, usize, [u32; 3])> = None;
        for (index, point) in targets {
            self.budget.charge(1, checkpoint)?;
            if let Some(steps) = routes.distance_to(point)
                && steps <= self.max_steps
            {
                let candidate = (steps, index, point);
                if nearest.is_none_or(|old| candidate < old) {
                    nearest = Some(candidate);
                }
            }
        }
        checkpoint()?;
        self.computed = Some(match nearest {
            Some((steps, _, stance)) => Computed::Route {
                routes,
                stance,
                steps,
            },
            None => Computed::Blocked("no_observed_material_approach_within_limit"),
        });
        Ok(())
    }

    pub fn blocker(
        &mut self,
        capture: &WorkshopCapture,
        mut checkpoint: impl FnMut() -> Result<()>,
    ) -> Result<Option<&'static str>> {
        self.compute(capture, &mut checkpoint)?;
        checkpoint()?;
        match &self.computed {
            Some(Computed::Blocked(reason)) => Ok(Some(*reason)),
            Some(Computed::Route { .. }) => Ok(None),
            None => Err(refused("Workshop route result is absent")),
        }
    }

    pub fn selected(
        &mut self,
        capture: &WorkshopCapture,
        mut checkpoint: impl FnMut() -> Result<()>,
    ) -> Result<Selection> {
        self.compute(capture, &mut checkpoint)?;
        let Some(Computed::Route {
            routes,
            stance,
            steps,
        }) = &self.computed
        else {
            return Err(refused(
                "selected Workshop has no observed material approach",
            ));
        };
        let (stance, steps) = (*stance, *steps);
        let item_position = capture
            .item_position()
            .ok_or_else(|| refused("selected material absent"))?;
        self.budget
            .charge(3 * (u64::from(steps) + 1) + 64, &mut checkpoint)?;
        let path = routes
            .path_to_checked(stance, &mut checkpoint)
            .map_err(checked_map_error)?
            .ok_or_else(|| refused("Workshop approach lost its complete selected path"))?;
        if path.len() != steps as usize + 1
            || path.first() != Some(&item_position)
            || path.last() != Some(&stance)
            || path.iter().any(|p| capture.selection().contains(*p))
        {
            return Err(refused(
                "Workshop approach path differs from its footprint-excluding flood",
            ));
        }
        let workshop_source_digest = self
            .verified
            .as_ref()
            .ok_or_else(|| refused("selected Workshop source was withdrawn"))?
            .source_digest;
        let workshop_witness = capture.witness();
        let item_id = capture.selection().item_id();
        let center = capture.selection().center();
        let mut witness = b"dfmcp-workshop-material-approach-rust/1\0".to_vec();
        for digest in [
            self.policy_digest,
            self.map_source_digest,
            self.map_payload_digest,
            workshop_source_digest,
            workshop_witness,
        ] {
            witness.extend_from_slice(digest.as_bytes());
        }
        witness.extend_from_slice(&item_id.to_be_bytes());
        for point in [item_position, center, stance] {
            coord(&mut witness, point);
        }
        witness.extend_from_slice(&steps.to_be_bytes());
        witness.extend_from_slice(&(path.len() as u32).to_be_bytes());
        for (index, &point) in path.iter().enumerate() {
            if index.is_multiple_of(128) {
                checkpoint()?;
            }
            coord(&mut witness, point);
        }
        checkpoint()?;
        let path_witness = Digest32::of_bytes(&witness);
        checkpoint()?;
        Ok(Selection {
            item_id,
            item_position,
            center,
            stance,
            steps,
            path,
            map_source_digest: self.map_source_digest,
            map_payload_digest: self.map_payload_digest,
            workshop_witness,
            workshop_source_digest,
            policy_digest: self.policy_digest,
            path_witness,
            work_units: self.budget.used,
        })
    }
}

#[cfg(test)]
#[path = "approach_tests.rs"]
mod tests;
