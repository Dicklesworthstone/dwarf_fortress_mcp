//! Lower complete room recipes into the existing immutable native room intent.
//!
//! The shared blueprint compiler owns geometry. This module preserves every
//! proposed floor, adds the complete private-room wall perimeter, and names all
//! exact furnishing targets and the intended entrance. Geometry is not an
//! observation, digging eligibility, native room assignment or effect authority.
//! Beads: df-dfhack-bridge-plane-c-pic.3/.4; WP-PLN-01.

use std::collections::VecDeque;

use dfmcp_core::{DfmcpError, ErrorCode, MapCoord, Result};
use dfmcp_intent::blueprint::layout::MAX_BLUEPRINT_ACTIONS;
use dfmcp_intent::blueprint::{BlueprintLayout, ExcavationRole};
use dfmcp_intent::{BlueprintPlanner, BlueprintTemplate, DigMode};
use dfmcp_world::map_region::Region;

use crate::furniture_allocation::{self, Kind, Slot};
use crate::furniture_handoff::{FurnitureRequest, MAX_REQUEST_BYTES};
use crate::room_intent::{MAX_ROOM_CELLS, RoomIntent, TerrainRequirements};

pub const POLICY: &str = "dfmcp.native-room-recipe/1";
pub const MAX_WORK: u64 = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recipe {
    BedroomCluster { rooms: u32, room_size: [u8; 2] },
    OfficeCluster { rooms: u32, room_size: [u8; 2] },
    Dormitory { bed_count: u8, columns: u8 },
    DiningPairs { table_count: u8, columns: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Constraints {
    pub material: Option<(i32, i32)>,
    pub subtype: Option<i32>,
    pub max_distance: u32,
}

impl Default for Constraints {
    fn default() -> Self {
        Self {
            material: None,
            subtype: None,
            max_distance: furniture_allocation::MAX_DISTANCE,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub world_folder: String,
    pub site: u32,
    pub origin: [u32; 3],
    pub recipe: Recipe,
    /// Uniform hard selection constraints, retained on every generated slot.
    pub constraints: Constraints,
    pub excluded_items: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    room: RoomIntent,
    /// Conservative geometry, mask, connectivity and codec work, including
    /// prepaid bounded work performed by the existing pure constructors.
    pub work_units: u64,
}

impl Layout {
    pub fn room(&self) -> &RoomIntent {
        &self.room
    }

    pub fn into_room(self) -> RoomIntent {
        self.room
    }
}

fn invalid(message: &str) -> DfmcpError {
    DfmcpError::new(ErrorCode::InvalidRequest, message)
}

fn bounded() -> DfmcpError {
    DfmcpError::new(
        ErrorCode::BudgetExceeded,
        "complete room recipe exceeds allowance",
    )
}

fn invariant(message: &str) -> DfmcpError {
    DfmcpError::new(ErrorCode::InternalInvariantViolation, message)
}

struct Work<'a> {
    maximum: u64,
    used: u64,
    checked: u64,
    check: &'a mut dyn FnMut() -> Result<()>,
}

impl Work<'_> {
    fn charge(&mut self, amount: u64) -> Result<()> {
        let next = self.used.checked_add(amount).ok_or_else(bounded)?;
        if next > self.maximum {
            return Err(bounded());
        }
        self.used = next;
        if self.used.saturating_sub(self.checked) >= 64 {
            self.checkpoint()?;
        }
        Ok(())
    }

    fn checkpoint(&mut self) -> Result<()> {
        (self.check)()?;
        self.checked = self.used;
        Ok(())
    }
}

impl Recipe {
    fn template(self) -> Result<BlueprintTemplate> {
        Ok(match self {
            Self::BedroomCluster { rooms, room_size }
            | Self::OfficeCluster { rooms, room_size } => {
                if room_size[0] < 2 || room_size[1] < 2 {
                    return Err(invalid(
                        "private rooms need at least a two-by-two interior for access",
                    ));
                }
                let room_size = (room_size[0], room_size[1]);
                if matches!(self, Self::BedroomCluster { .. }) {
                    BlueprintTemplate::BedroomCluster {
                        rooms_count: rooms,
                        room_size,
                    }
                } else {
                    BlueprintTemplate::OfficeCluster {
                        rooms_count: rooms,
                        room_size,
                    }
                }
            }
            Self::Dormitory { bed_count, columns } => {
                BlueprintTemplate::Dormitory { bed_count, columns }
            }
            Self::DiningPairs {
                table_count,
                columns,
            } => BlueprintTemplate::DiningPairs {
                table_count,
                columns,
            },
        })
    }

    fn private(self) -> bool {
        matches!(
            self,
            Self::BedroomCluster { .. } | Self::OfficeCluster { .. }
        )
    }
}

fn native(position: MapCoord) -> Result<[u32; 3]> {
    let values = [position.x, position.y, position.z];
    if values.iter().any(|n| !(0..=32_767).contains(n)) {
        return Err(invalid(
            "complete room geometry is outside native coordinates",
        ));
    }
    Ok(values.map(|n| n as u32))
}

/// Compute and admit the complete hull before expanding a single floor or wall.
fn region(layout: &BlueprintLayout, private: bool, work: &mut Work<'_>) -> Result<Region> {
    let mut low = [u32::MAX; 3];
    let mut high = [0u32; 3];
    for part in layout.excavations() {
        work.charge(1)?;
        if part.mode != DigMode::Mine || part.area.min.z != part.area.max.z {
            return Err(invariant(
                "room recipe produced unsupported excavation geometry",
            ));
        }
        let mut min = part.area.min;
        let mut max = part.area.max;
        if private && part.role == ExcavationRole::Room {
            min.x = min.x.checked_sub(1).ok_or_else(bounded)?;
            min.y = min.y.checked_sub(1).ok_or_else(bounded)?;
            max.x = max.x.checked_add(1).ok_or_else(bounded)?;
            max.y = max.y.checked_add(1).ok_or_else(bounded)?;
        }
        let (min, max) = (native(min)?, native(max)?);
        for axis in 0..3 {
            low[axis] = low[axis].min(min[axis]);
            high[axis] = high[axis].max(max[axis]);
        }
    }
    let mut size = [0; 3];
    for axis in 0..3 {
        size[axis] = high[axis]
            .checked_sub(low[axis])
            .and_then(|n| n.checked_add(1))
            .ok_or_else(bounded)?;
    }
    let region = Region { origin: low, size };
    let volume = region.volume().map_err(|_| bounded())?;
    if region.size[2] != 1 || volume > MAX_ROOM_CELLS {
        return Err(bounded());
    }
    Ok(region)
}

fn selected(mask: &[u8], index: usize) -> bool {
    mask[index / 8] & (1 << (index % 8)) != 0
}

fn select(mask: &mut [u8], index: usize) {
    mask[index / 8] |= 1 << (index % 8);
}

fn index(region: Region, position: [u32; 3]) -> Result<usize> {
    region
        .index(position)
        .ok_or_else(|| invariant("room geometry escaped its complete hull"))
}

fn masks(
    layout: &BlueprintLayout,
    region: Region,
    private: bool,
    work: &mut Work<'_>,
) -> Result<(Vec<u8>, Vec<u8>)> {
    let volume = region.volume().map_err(|_| bounded())?;
    work.charge(volume as u64)?;
    let mut floors = vec![0; volume.div_ceil(8)];
    let mut walls = vec![0; volume.div_ceil(8)];
    for part in layout.excavations() {
        let a = native(part.area.min)?;
        let b = native(part.area.max)?;
        for y in a[1]..=b[1] {
            for x in a[0]..=b[0] {
                work.charge(1)?;
                let i = index(region, [x, y, a[2]])?;
                if selected(&floors, i) {
                    return Err(invariant("room recipe produced overlapping floor parts"));
                }
                select(&mut floors, i);
            }
        }
    }
    if private {
        for part in layout
            .excavations()
            .iter()
            .filter(|part| part.role == ExcavationRole::Room)
        {
            // The admitted hull already proves these four neighboring bounds.
            let a = native(part.area.min)?;
            let b = native(part.area.max)?;
            let left = a[0] - 1;
            let right = b[0] + 1;
            let top = a[1] - 1;
            let bottom = b[1] + 1;
            let door = a[0] + (b[0] - a[0]) / 2;
            let mut wall = |x, y| -> Result<()> {
                work.charge(1)?;
                let i = index(region, [x, y, a[2]])?;
                if selected(&floors, i) {
                    return Err(invariant(
                        "private-room wall conflicts with a proposed floor",
                    ));
                }
                // Adjacent private rooms share the same original wall cell.
                select(&mut walls, i);
                Ok(())
            };
            for x in left..=right {
                wall(x, top)?;
                if x != door {
                    wall(x, bottom)?;
                }
            }
            for y in a[1]..=b[1] {
                wall(left, y)?;
                wall(right, y)?;
            }
        }
    }
    Ok((floors, walls))
}

fn slots(
    layout: &BlueprintLayout,
    recipe: Recipe,
    constraints: Constraints,
    work: &mut Work<'_>,
) -> Result<Vec<Slot>> {
    let mut result = Vec::new();
    let mut counts = [0u32; 3];
    let mut add = |kind: Kind, position: MapCoord| -> Result<()> {
        work.charge(1)?;
        if result.len() >= furniture_allocation::MAX_SLOTS {
            return Err(bounded());
        }
        let counter = match kind {
            Kind::Bed => 0,
            Kind::Chair => 1,
            Kind::Table => 2,
        };
        counts[counter] += 1;
        result.push(Slot {
            name: format!("{}_{:04}", kind.as_str(), counts[counter]),
            kind,
            target: native(position)?,
            after: Vec::new(),
            material: constraints.material,
            subtype: constraints.subtype,
            max_distance: constraints.max_distance,
        });
        Ok(())
    };
    match recipe {
        Recipe::BedroomCluster { .. } | Recipe::OfficeCluster { .. } => {
            let kind = if matches!(recipe, Recipe::BedroomCluster { .. }) {
                Kind::Bed
            } else {
                Kind::Chair
            };
            for part in layout
                .excavations()
                .iter()
                .filter(|part| part.role == ExcavationRole::Room)
            {
                let a = part.area;
                add(
                    kind,
                    MapCoord::new(
                        a.min.x + (a.max.x - a.min.x) / 2,
                        a.min.y + (a.max.y - a.min.y) / 2,
                        a.min.z,
                    ),
                )?;
            }
        }
        Recipe::Dormitory { .. } => {
            for &position in layout.dormitory_beds() {
                add(Kind::Bed, position)?;
            }
        }
        Recipe::DiningPairs { .. } => {
            for &(chair, table) in layout.dining_pairs() {
                add(Kind::Chair, chair)?;
                add(Kind::Table, table)?;
            }
        }
    }
    Ok(result)
}

/// Verify the intended finished floor graph without manufacturing a native map.
/// Ascending row-major neighboring indices fix traversal order. Every furniture
/// target is removed before the one flood; nothing traverses undeclared cells.
fn access(
    region: Region,
    floors: &[u8],
    slots: &[Slot],
    entrance: [u32; 3],
    work: &mut Work<'_>,
) -> Result<()> {
    let volume = region.volume().map_err(|_| bounded())?;
    work.charge(volume as u64 + slots.len() as u64)?;
    let mut open = (0..volume)
        .map(|i| selected(floors, i))
        .collect::<Vec<_>>();
    for slot in slots {
        open[index(region, slot.target)?] = false;
    }
    let start = index(region, entrance)?;
    if !open[start] {
        return Err(invalid("room entrance must remain a non-target floor"));
    }
    let mut reached = vec![false; volume];
    reached[start] = true;
    let mut pending = VecDeque::from([start]);
    let width = region.size[0] as usize;
    let neighbors = |i: usize| -> [Option<usize>; 4] {
        [
            i.checked_sub(width),
            (i % width > 0).then(|| i - 1),
            (i % width + 1 < width).then(|| i + 1),
            i.checked_add(width).filter(|n| *n < volume),
        ]
    };
    while let Some(i) = pending.pop_front() {
        work.charge(5)?;
        for next in neighbors(i).into_iter().flatten() {
            if open[next] && !reached[next] {
                reached[next] = true;
                pending.push_back(next);
            }
        }
    }
    work.charge(volume as u64)?;
    if open
        .iter()
        .zip(&reached)
        .any(|(open, reached)| *open && !reached)
    {
        return Err(invalid(
            "finished room recipe contains disconnected intended floors",
        ));
    }
    for slot in slots {
        work.charge(4)?;
        if !neighbors(index(region, slot.target)?)
            .into_iter()
            .flatten()
            .any(|i| reached[i])
        {
            return Err(invalid(
                "finished room recipe leaves a furnishing without an approach",
            ));
        }
    }
    Ok(())
}

/// Pure, atomic lowering under one caller-owned budget and narrowing guard.
/// The host supplies current authority/cancellation/deadline checks. This
/// function reads no observation, claims no source coverage and creates no
/// custody. On any refusal, no partial room or smaller furnishing set escapes.
pub fn compile_with_check(
    request: &Request,
    maximum_work: u64,
    check: &mut dyn FnMut() -> Result<()>,
) -> Result<Layout> {
    let mut work = Work {
        maximum: maximum_work.min(MAX_WORK),
        used: 0,
        checked: 0,
        check,
    };
    work.checkpoint()?;
    if maximum_work == 0 {
        return Err(bounded());
    }
    if request.world_folder.is_empty()
        || request.world_folder.len() > 512
        || request.world_folder.contains('\0')
        || request.site > i32::MAX as u32
        || request.origin.iter().any(|n| *n > 32_767)
        || request.excluded_items.len() > furniture_allocation::MAX_EXCLUDED
        || request.constraints.max_distance > furniture_allocation::MAX_DISTANCE
        || request
            .constraints
            .material
            .is_some_and(|(kind, index)| kind < 0 || index < -1)
        || request.constraints.subtype.is_some_and(|n| n < -1)
    {
        return Err(invalid(
            "invalid complete room recipe or furniture constraints",
        ));
    }
    // The shared generator is limited to 64 parts and does not expand tiles.
    // Prepay its pairwise overlap checks, bounded sorting and wall-strip
    // construction, rather than charging only the number of emitted parts.
    let parts = MAX_BLUEPRINT_ACTIONS as u64;
    work.charge(
        2 * parts * parts
            + 8 * parts
            + request.world_folder.len() as u64
            + request.excluded_items.len() as u64,
    )?;
    let origin = MapCoord::new(
        request.origin[0] as i32,
        request.origin[1] as i32,
        request.origin[2] as i32,
    );
    let geometry = BlueprintPlanner.layout(origin, request.recipe.template()?)?;
    work.checkpoint()?;
    let region = region(&geometry, request.recipe.private(), &mut work)?;
    let (floors, walls) = masks(&geometry, region, request.recipe.private(), &mut work)?;
    let slots = slots(&geometry, request.recipe, request.constraints, &mut work)?;
    let entrance = native(
        geometry
            .access_point()
            .ok_or_else(|| invariant("room recipe has no entrance"))?,
    )?;
    access(region, &floors, &slots, entrance, &mut work)?;
    // Prepay pure normalization, sorted exclusions, canonical encoding and the
    // room constructors before they allocate. Existing codecs own validation.
    let n = slots.len() as u64;
    work.charge(
        MAX_REQUEST_BYTES as u64
            + 3 * region.volume().map_err(|_| bounded())? as u64
            + n * n
            + 16 * request.excluded_items.len() as u64,
    )?;
    work.checkpoint()?;
    let furniture = FurnitureRequest::new(
        request.world_folder.clone(),
        request.site,
        furniture_allocation::Request {
            slots,
            excluded_items: request.excluded_items.clone(),
        },
    )?;
    let terrain = TerrainRequirements::from_masks(region, floors, walls)?;
    let room = RoomIntent::with_entrance(furniture, terrain, entrance)?;
    work.checkpoint()?;
    Ok(Layout {
        room,
        work_units: work.used,
    })
}

#[cfg(test)]
#[path = "room_layout_tests.rs"]
mod tests;
