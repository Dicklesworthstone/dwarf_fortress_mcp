//! One bounded foreground Map/1.5 read for Tree staging discovery.
//! This client owns no Tree methods, native writes, custody, retry or clock control.
use super::rpc::Binding;
use crate::build_placement::rpc::{
    BuildCancellation,
    codec::{Message, bytes, number},
    link::Link,
};
use crate::live_map::{LiveMapObservation, map_error};
use dfmcp_core::{
    Capability, DfmcpError, ErrorCode, GameTick, MapCoord, MapCuboid, OperationContext, Result,
    RiskTier,
};
use dfmcp_world::map_region::Region;
use std::cell::Cell;
use std::time::{Duration, Instant};

pub const WORK_BYTES: u64 = 2 * 1024 * 1024;
pub const MAX_TILES: usize = 4096;
const MAX_PAYLOAD: usize = 128 * 1024;
pub type ReadPermission = Box<dyn Fn() -> Result<()> + Send>;

fn invalid(message: &str) -> DfmcpError {
    DfmcpError::new(ErrorCode::AdapterRejected, message).retryable(false)
}
fn require(condition: bool, message: &str) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(invalid(message))
    }
}
fn exhausted() -> DfmcpError {
    DfmcpError::new(
        ErrorCode::BudgetExceeded,
        "Tree staging map acquisition allowance exhausted",
    )
    .retryable(false)
}

struct Work<'a> {
    binding: &'a Binding,
    context: &'a OperationContext,
    area: MapCuboid,
    cancellation: &'a BuildCancellation,
    permission: &'a ReadPermission,
    deadline: Instant,
    high_tick: &'a Cell<u64>,
}
impl Work<'_> {
    fn remaining(&self) -> Result<Duration> {
        self.deadline
            .checked_duration_since(Instant::now())
            .filter(|left| *left >= Duration::from_millis(1))
            .ok_or_else(exhausted)
    }
    fn check(&self) -> Result<()> {
        self.cancellation.check()?;
        (self.permission)()?;
        let mut current = self.context.clone();
        current.anchor.tick = GameTick(self.high_tick.get());
        current.budget.max_wall_millis = self.remaining()?.as_millis() as u64;
        if current.anchor.fortress_id != self.binding.source.fortress_id() {
            return Err(DfmcpError::new(
                ErrorCode::CapabilityDenied,
                "Tree staging map authority belongs to another fortress",
            ));
        }
        current.authorize(Capability::Query, RiskTier::ReadOnly, &[], Some(self.area))?;
        current.authorize(
            Capability::Observe,
            RiskTier::ReadOnly,
            &[],
            Some(self.area),
        )
    }
}

fn bind(link: &mut Link, work: &Work<'_>) -> Result<[i16; 2]> {
    let mut methods = [0; 2];
    for (index, name) in ["Handshake", "ReadObservation"].iter().enumerate() {
        let mut request = Vec::new();
        for (tag, value) in [
            (1, *name),
            (2, "dfmcp.map.v1_5.Request"),
            (3, "dfmcp.map.v1_5.Reply"),
            (4, "dfmcp_map_v1_5"),
        ] {
            bytes(&mut request, tag, value.as_bytes());
        }
        let raw = link.frame_bounded(0, &request, 1024, &|| work.check())?;
        let reply = Message::parse(&raw, 1)?;
        reply.exact(&[1])?;
        let id = reply.number(1)?;
        require(
            (2..=32767).contains(&id) && !methods[..index].contains(&(id as i16)),
            "Tree staging map methods are reserved or aliased",
        )?;
        methods[index] = id as i16;
    }
    Ok(methods)
}

fn request(token: &[u8], nonce: &[u8; 32], region: Region) -> Vec<u8> {
    let mut out = Vec::new();
    bytes(&mut out, 1, token);
    bytes(&mut out, 2, nonce);
    number(&mut out, 3, 1);
    number(&mut out, 4, 5);
    for (index, value) in region.origin.into_iter().chain(region.size).enumerate() {
        number(&mut out, index as u32 + 5, u64::from(value));
    }
    number(&mut out, 11, MAX_PAYLOAD as u64);
    out
}

/// Check each envelope against the independent Map pin, never the Tree epoch.
#[allow(clippy::too_many_arguments)]
fn read(
    link: &mut Link,
    method: i16,
    request: &[u8],
    nonce: &[u8; 32],
    generation: u64,
    region: Region,
    work: &Work<'_>,
    observation: bool,
) -> Result<Option<LiveMapObservation>> {
    let raw = link.frame_bounded(
        method,
        request,
        if observation {
            MAX_PAYLOAD + 4096
        } else {
            4096
        },
        &|| work.check(),
    )?;
    // Link has already enforced the narrower Map envelope ceiling.
    let reply = Message::parse_tree_harvest(&raw, 9)?;
    reply.exact(if observation {
        &[1, 2, 3, 4, 5, 6, 7, 8, 9]
    } else {
        &[1, 2, 3, 4, 5, 6, 7, 8]
    })?;
    require(
        reply.boolean(1)?
            && reply.number(2)? == 0
            && reply.bytes(3)? == nonce
            && reply.number(4)? == 1
            && reply.number(5)? == 5
            && reply.number(6)? == generation
            && reply.bytes(7)? == work.binding.df_version.as_bytes()
            && reply.bytes(8)? == work.binding.dfhack_version.as_bytes(),
        "Tree staging map refused or changed its pinned profile, nonce or software",
    )?;
    if !observation {
        work.check()?;
        return Ok(None);
    }
    let payload = reply.bytes(9)?;
    require(
        !payload.is_empty() && payload.len() <= MAX_PAYLOAD,
        "Tree staging map payload exceeds its fixed bound",
    )?;
    let value = LiveMapObservation::decode_payload(
        payload,
        generation,
        work.binding.df_version.clone(),
        work.binding.dfhack_version.clone(),
    )?;
    // A decoded clock is a conservative authority floor even if a later source,
    // policy, permission, cancellation or deadline check rejects this capture.
    work.high_tick
        .set(work.high_tick.get().max(value.tick().get()));
    work.check()?;
    require(
        value.map.region == region
            && value.paused
            && value.world_folder == work.binding.source.folder()
            && value.site_id == work.binding.source.site()
            && value.map_dimensions == work.binding.dimensions
            && value.tick().get() >= work.context.anchor.tick.get(),
        "Tree staging map differs from the pinned paused fortress, region or clock floor",
    )?;
    Ok(Some(value))
}

/// Acquire exactly one bounded map on one connection. The host invokes this
/// before and after its Tree search with the same original deadline and pins.
/// Each returned capture is historical evidence, never an atomic cross-profile
/// snapshot or permission to designate. The connection closes before return.
#[allow(clippy::too_many_arguments)]
pub fn acquire(
    binding: &Binding,
    map_generation: u64,
    region: Region,
    token: Vec<u8>,
    nonce: [u8; 32],
    context: &OperationContext,
    cancellation: BuildCancellation,
    permission: ReadPermission,
) -> Result<LiveMapObservation> {
    let started = Instant::now();
    let high_tick = Cell::new(context.anchor.tick.get());
    let result = (|| {
        context.budget.validate()?;
        binding.validate()?;
        let cells = region.volume().map_err(map_error)?;
        require(
            map_generation > 0
                && map_generation < u64::MAX
                && cells <= MAX_TILES
                && (0..3).all(|axis| {
                    region.origin[axis] + region.size[axis] <= binding.dimensions[axis]
                })
                && nonce != [0; 32]
                && (32..=256).contains(&token.len())
                && !token.contains(&0),
            "invalid Tree staging map bounds, generation, credentials or nonce",
        )?;
        if context.budget.max_bytes < WORK_BYTES
            || cells > context.budget.max_entities as usize
            || !(1..=60000).contains(&context.budget.max_wall_millis)
        {
            return Err(exhausted());
        }
        let last = [
            region.origin[0] + region.size[0] - 1,
            region.origin[1] + region.size[1] - 1,
            region.origin[2] + region.size[2] - 1,
        ];
        let area = MapCuboid::new(
            MapCoord::new(
                region.origin[0] as i32,
                region.origin[1] as i32,
                region.origin[2] as i32,
            ),
            MapCoord::new(last[0] as i32, last[1] as i32, last[2] as i32),
        )?;
        let work = Work {
            binding,
            context,
            area,
            cancellation: &cancellation,
            permission: &permission,
            deadline: started
                .checked_add(Duration::from_millis(context.budget.max_wall_millis))
                .ok_or_else(exhausted)?,
            high_tick: &high_tick,
        };
        work.check()?;
        let mut link = Link::connect_tree_map(
            binding.endpoint,
            work.remaining()?,
            WORK_BYTES,
            cancellation.clone(),
            &|| work.check(),
        )?;
        let result = (|| {
            link.greeting(&|| work.check())?;
            let methods = bind(&mut link, &work)?;
            let request = request(&token, &nonce, region);
            read(
                &mut link,
                methods[0],
                &request,
                &nonce,
                map_generation,
                region,
                &work,
                false,
            )?;
            let value = read(
                &mut link,
                methods[1],
                &request,
                &nonce,
                map_generation,
                region,
                &work,
                true,
            )?
            .ok_or_else(|| invalid("Tree staging map observation is missing"))?;
            work.check()?;
            Ok(value)
        })();
        link.fence();
        result
    })();
    result.map_err(|cause| {
        let floor = cause
            .details
            .iter()
            .filter(|(key, _)| key == "consumed_tree_tick")
            .filter_map(|(_, value)| value.parse::<u64>().ok())
            .fold(high_tick.get(), u64::max);
        cause.with_detail("consumed_tree_tick", floor.to_string())
    })
}

#[cfg(all(test, target_os = "linux"))]
#[path = "map_rpc_tests.rs"]
mod tests;
