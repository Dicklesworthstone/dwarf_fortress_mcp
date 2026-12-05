//! Optional observed item-to-target delivery routes. This projection does not
//! establish DF pathfinding, labor, hauling, reservations, or future availability.
use super::{DiscoveryPolicy, Work, exhausted, hazardous, invalid};
use crate::live_operations::{
    LiveItem, LiveOperationsObservation, OperationsProfile, item_entity_id,
};
use dfmcp_core::{DfmcpError, Digest32, MapCoord, MapCuboid, Result};
use dfmcp_world::map_reachability::{MapCheckError, Reachability};
use dfmcp_world::map_region::{Cell, MAX_MAP_TILES, MapError, MapRegion};
use std::collections::BTreeSet;

pub const MAX_ROUTE_STEPS: u32 = MAX_MAP_TILES as u32 - 1;
pub const MAX_ROUTE_WORK: u64 = dfmcp_world::map_region::MAX_ROUTE_WORK;
pub const ROUTE_POLICY: &str = "observed-cool-dry-scoped-floor-stairs-delivery/1";
pub const PATH_POLICY: &str = "target-rooted-bfs-stable-tile-index-reversed/1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RouteRequest {
    pub max_steps: u32,
    pub max_work: u64,
}
impl RouteRequest {
    pub fn validate(self) -> Result<()> {
        if self.max_steps > MAX_ROUTE_STEPS || !(1..=MAX_ROUTE_WORK).contains(&self.max_work) {
            return Err(invalid(
                "furniture routes require max_steps 0..16383 and max_work 1..1000000",
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CandidateRoute {
    pub steps: u32,
    /// Binds the complete canonical item-to-target path and exact source/policy.
    pub path_witness: Digest32,
}

/// Coverage of the bounded observed projection, never a complete DF path graph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteCoverage {
    pub tiles: usize,
    pub visible_tiles: usize,
    pub hidden_tiles: usize,
    pub unallocated_tiles: usize,
    pub modeled_tiles: usize,
    pub excluded_visible_tiles: usize,
    pub work_units: u64,
    pub max_work: u64,
    pub max_steps: u32,
    pub map_digest: Digest32,
    pub operations_source_digest: Digest32,
    pub policy_digest: Digest32,
}

struct Budget {
    units: u64,
    maximum: u64,
}
impl Budget {
    fn charge(&mut self, units: u64, work: &mut Work<'_>) -> Result<()> {
        let next = self.units.checked_add(units).ok_or_else(exhausted)?;
        if next > self.maximum {
            return Err(exhausted());
        }
        self.units = next;
        work.charge(units)
    }
    fn remaining(&self) -> u64 {
        self.maximum - self.units
    }
}

pub(super) struct Model {
    map: MapRegion,
    coverage: RouteCoverage,
    budget: Budget,
    target: Option<[u32; 3]>,
    routes: Option<Reachability>,
}
pub(super) enum Selection {
    Candidate(CandidateRoute),
    Rejected(&'static str),
}
fn map_error(error: MapCheckError<DfmcpError>) -> DfmcpError {
    match error {
        MapCheckError::Control(error) => error,
        MapCheckError::Map(MapError::BudgetExceeded) => exhausted(),
        MapCheckError::Map(_) => invalid("invalid furniture delivery route model"),
    }
}
fn coordinates(out: &mut Vec<u8>, position: [u32; 3]) {
    for value in position {
        out.extend_from_slice(&value.to_be_bytes());
    }
}
fn area_coordinates(area: MapCuboid) -> [i32; 6] {
    [
        area.min.x, area.min.y, area.min.z, area.max.x, area.max.y, area.max.z,
    ]
}
fn signed_coordinates(out: &mut Vec<u8>, values: impl IntoIterator<Item = i32>) {
    for value in values {
        out.extend_from_slice(&value.to_be_bytes());
    }
}
fn encode_cell(out: &mut Vec<u8>, cell: Cell) {
    match cell {
        Cell::Unallocated => out.push(0),
        Cell::Hidden => out.push(1),
        Cell::Visible(tile) => {
            out.push(2);
            out.extend_from_slice(&tile.native_tiletype.to_be_bytes());
            out.extend_from_slice(&[
                tile.shape as u8,
                tile.liquid_depth,
                u8::from(tile.magma),
                tile.traffic,
                tile.dig_designation,
                tile.building_occupancy,
                tile.unit_occupancy,
            ]);
            out.extend_from_slice(&tile.walkable_region.to_be_bytes());
            out.extend_from_slice(&tile.temperature_1.to_be_bytes());
            out.extend_from_slice(&tile.temperature_2.to_be_bytes());
        }
    }
}
impl Model {
    pub(super) fn new(
        map: &MapRegion,
        observed: &LiveOperationsObservation,
        policy: &DiscoveryPolicy,
        jobs: &BTreeSet<MapCoord>,
        request: RouteRequest,
        work: &mut Work<'_>,
    ) -> Result<Self> {
        request.validate()?;
        let mut budget = Budget {
            units: 0,
            maximum: request.max_work,
        };
        // Prepay bounded complete-source validation/encoding and map buffers.
        // The canonical encoder validates its fixed PagedV1_4 count/text/byte
        // bounds. Its source digest includes bridge generation and software,
        // fortress identity, tick, counters, and every observed roster record.
        let records = observed.items.len()
            + observed.buildings.len()
            + observed.attachments.len()
            + observed.jobs.jobs.len();
        budget.charge(64 + map.cells.len() as u64 * 3 + records as u64 * 8, work)?;
        work.checkpoint()?;
        let operations_source_digest =
            observed.source_digest_profile(OperationsProfile::PagedV1_4)?;
        work.checkpoint()?;

        let mut source = b"dfmcp-furniture-route-map/1\0".to_vec();
        coordinates(&mut source, map.region.origin);
        coordinates(&mut source, map.region.size);
        source.extend_from_slice(&(map.cells.len() as u32).to_be_bytes());
        let mut projected = Vec::with_capacity(map.cells.len());
        let mut mask = Vec::with_capacity(map.cells.len());
        let (mut visible, mut hidden, mut unallocated, mut modeled) = (0, 0, 0, 0);
        for (index, &cell) in map.cells.iter().enumerate() {
            budget.charge(3 + policy.protected.len() as u64, work)?;
            encode_cell(&mut source, cell);
            let position = map
                .region
                .position(index)
                .ok_or_else(|| invalid("invalid furniture route coordinate"))?;
            let point = MapCoord::new(position[0] as i32, position[1] as i32, position[2] as i32);
            let allowed = policy.scope.contains(point)
                && !jobs.contains(&point)
                && !policy.protected.iter().any(|area| area.contains(point));
            let value = match cell {
                Cell::Unallocated => {
                    unallocated += 1;
                    Cell::Unallocated
                }
                Cell::Hidden => {
                    hidden += 1;
                    Cell::Hidden
                }
                Cell::Visible(tile) => {
                    visible += 1;
                    if allowed && tile.candidate() && !hazardous(tile) && tile.dig_designation == 0
                    {
                        modeled += 1;
                        Cell::Visible(tile)
                    } else {
                        Cell::Unallocated
                    }
                }
            };
            mask.push(match value {
                Cell::Visible(tile) => tile.shape as u8 + 1,
                _ => 0,
            });
            projected.push(value);
        }
        work.checkpoint()?;
        let map_digest = Digest32::of_bytes(&source);
        work.checkpoint()?;

        let mut policy_bytes = b"dfmcp-furniture-route-policy/1\0".to_vec();
        policy_bytes.extend_from_slice(ROUTE_POLICY.as_bytes());
        policy_bytes.push(0);
        policy_bytes.extend_from_slice(PATH_POLICY.as_bytes());
        policy_bytes.push(0);
        policy_bytes.extend_from_slice(map_digest.as_bytes());
        policy_bytes.extend_from_slice(operations_source_digest.as_bytes());
        policy_bytes.extend_from_slice(&request.max_steps.to_be_bytes());
        signed_coordinates(&mut policy_bytes, area_coordinates(policy.scope));
        let mut protected: Vec<_> = policy
            .protected
            .iter()
            .copied()
            .map(area_coordinates)
            .collect();
        protected.sort_unstable();
        protected.dedup();
        policy_bytes.extend_from_slice(&(protected.len() as u32).to_be_bytes());
        for area in protected {
            budget.charge(1, work)?;
            signed_coordinates(&mut policy_bytes, area);
        }
        policy_bytes.extend_from_slice(&(jobs.len() as u32).to_be_bytes());
        for point in jobs {
            budget.charge(1, work)?;
            signed_coordinates(&mut policy_bytes, [point.x, point.y, point.z]);
        }
        policy_bytes.extend_from_slice(&(mask.len() as u32).to_be_bytes());
        policy_bytes.extend_from_slice(&mask);
        work.checkpoint()?;
        let policy_digest = Digest32::of_bytes(&policy_bytes);
        work.checkpoint()?;
        Ok(Self {
            map: MapRegion {
                region: map.region,
                cells: projected,
            },
            coverage: RouteCoverage {
                tiles: map.cells.len(),
                visible_tiles: visible,
                hidden_tiles: hidden,
                unallocated_tiles: unallocated,
                modeled_tiles: modeled,
                excluded_visible_tiles: visible - modeled,
                work_units: 0,
                max_work: request.max_work,
                max_steps: request.max_steps,
                map_digest,
                operations_source_digest,
                policy_digest,
            },
            budget,
            target: None,
            routes: None,
        })
    }

    pub(super) fn select(
        &mut self,
        item: &LiveItem,
        target: [u32; 3],
        work: &mut Work<'_>,
    ) -> Result<Selection> {
        self.budget.charge(1, work)?;
        let source = [
            item.raw_position.x as u32,
            item.raw_position.y as u32,
            item.raw_position.z as u32,
        ];
        if !self
            .map
            .region
            .index(source)
            .is_some_and(|i| self.map.candidate(i))
        {
            return Ok(Selection::Rejected("item_route_endpoint_excluded"));
        }
        if !self
            .map
            .region
            .index(target)
            .is_some_and(|i| self.map.candidate(i))
        {
            return Ok(Selection::Rejected("target_route_endpoint_excluded"));
        }
        if self.target != Some(target) {
            // One target-rooted flood serves the stable contiguous item range.
            // All horizontal and complementary-stair edges are reversible.
            // Charge validation as well as the flood's own initialisation,
            // vertex and neighbor work against the shared page allowance.
            self.budget.charge(self.map.cells.len() as u64, work)?;
            let routes = Reachability::compute_checked(
                &self.map,
                &[target],
                self.budget.remaining(),
                || work.checkpoint(),
            )
            .map_err(map_error)?;
            self.budget.charge(routes.work_units, work)?;
            self.target = Some(target);
            self.routes = Some(routes);
        }
        let routes = self
            .routes
            .as_ref()
            .ok_or_else(|| invalid("missing furniture route field"))?;
        let Some(steps) = routes.distance_to(source) else {
            return Ok(Selection::Rejected("no_observed_delivery_route"));
        };
        if steps > self.coverage.max_steps {
            return Ok(Selection::Rejected("observed_delivery_route_exceeds_limit"));
        }
        // Prepay complete extraction, reversal, encoding and hashing. Never
        // truncate a witness to fit the response or silently return a prefix.
        self.budget.charge(3 * (u64::from(steps) + 1) + 32, work)?;
        let mut path = routes
            .path_to_checked(source, || work.checkpoint())
            .map_err(map_error)?
            .ok_or_else(|| invalid("furniture route distance lost its complete path"))?;
        path.reverse();
        if path.len() != steps as usize + 1
            || path.first() != Some(&source)
            || path.last() != Some(&target)
        {
            return Err(invalid("invalid furniture delivery path witness"));
        }
        let mut witness = b"dfmcp-furniture-delivery-path/1\0".to_vec();
        witness.extend_from_slice(self.coverage.map_digest.as_bytes());
        witness.extend_from_slice(self.coverage.operations_source_digest.as_bytes());
        witness.extend_from_slice(self.coverage.policy_digest.as_bytes());
        witness.extend_from_slice(&item_entity_id(item.native_id).get().to_be_bytes());
        coordinates(&mut witness, source);
        coordinates(&mut witness, target);
        witness.extend_from_slice(&steps.to_be_bytes());
        witness.extend_from_slice(&(path.len() as u32).to_be_bytes());
        for (index, position) in path.into_iter().enumerate() {
            if index.is_multiple_of(128) {
                work.checkpoint()?;
            }
            coordinates(&mut witness, position);
        }
        work.checkpoint()?;
        let path_witness = Digest32::of_bytes(&witness);
        work.checkpoint()?;
        Ok(Selection::Candidate(CandidateRoute {
            steps,
            path_witness,
        }))
    }

    pub(super) fn coverage(mut self) -> RouteCoverage {
        self.coverage.work_units = self.budget.units;
        self.coverage
    }

    /// Immutable source/policy identity for a complete ranking's decision chain.
    pub(super) fn identity(&self) -> &RouteCoverage {
        &self.coverage
    }
}
