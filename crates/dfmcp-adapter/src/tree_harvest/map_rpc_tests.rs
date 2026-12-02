//! Real native framing, bounded loopback peers and independently encoded maps.
//! These are read-only component tests, not live DFHack evidence.
use super::*;
use crate::tree_harvest::FortressIdentity;
use dfmcp_core::{
    CapabilityGrant, CapabilityScope, Digest32, FortressId, ObservationCursor, RequestId,
    SessionId, StateAnchor, WorkBudget,
};
use dfmcp_world::map_region::{Cell as TerrainCell, MapRegion, Shape, Tile};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::thread::{self, JoinHandle};

const MAP_GENERATION: u64 = 23;
const NONCE: [u8; 32] = [b'n'; 32];

fn io_error(_: std::io::Error) -> DfmcpError {
    invalid("Tree map test peer I/O")
}
fn region() -> Region {
    Region {
        origin: [2, 3, 4],
        size: [2, 2, 1],
    }
}
fn observed(region: Region) -> Result<LiveMapObservation> {
    Ok(LiveMapObservation {
        bridge_generation: MAP_GENERATION,
        df_version: "test-df".into(),
        dfhack_version: "test-dfhack".into(),
        year: 1,
        year_tick: 30,
        paused: true,
        site_id: 7,
        world_folder: "test-world".into(),
        map_dimensions: [64, 64, 8],
        map: MapRegion {
            region,
            cells: vec![
                TerrainCell::Visible(Tile {
                    native_tiletype: 1,
                    shape: Shape::Floor,
                    liquid_depth: 0,
                    magma: false,
                    traffic: 0,
                    dig_designation: 0,
                    building_occupancy: 0,
                    unit_occupancy: 0,
                    walkable_region: 1,
                    temperature_1: 10015,
                    temperature_2: 10015,
                });
                region.volume().map_err(map_error)?
            ],
        },
    })
}
fn binding(endpoint: SocketAddr) -> Result<Binding> {
    Ok(Binding {
        endpoint,
        source: FortressIdentity::new("test-world", 7)?,
        generation: 17,
        dimensions: [64, 64, 8],
        scope: MapCuboid::new(MapCoord::new(0, 0, 0), MapCoord::new(63, 63, 7))?,
        df_version: "test-df".into(),
        dfhack_version: "test-dfhack".into(),
    })
}
fn context(binding: &Binding, region: Region) -> Result<OperationContext> {
    let scope = MapCuboid::new(
        MapCoord::new(
            region.origin[0] as i32,
            region.origin[1] as i32,
            region.origin[2] as i32,
        ),
        MapCoord::new(
            (region.origin[0] + region.size[0] - 1) as i32,
            (region.origin[1] + region.size[1] - 1) as i32,
            (region.origin[2] + region.size[2] - 1) as i32,
        ),
    )?;
    Ok(OperationContext {
        session_id: SessionId::new(1),
        request_id: RequestId::new(1),
        anchor: StateAnchor {
            fortress_id: binding.source.fortress_id(),
            cursor: ObservationCursor::ORIGIN,
            tick: GameTick(403220),
            state_hash: Digest32::ZERO,
        },
        budget: WorkBudget {
            max_wall_millis: 5000,
            max_game_ticks: 0,
            max_entities: 4096,
            max_bytes: WORK_BYTES,
            ..WorkBudget::CONSERVATIVE_DEFAULT
        },
        grants: [Capability::Query, Capability::Observe]
            .into_iter()
            .map(|capability| CapabilityGrant {
                capability,
                scope: CapabilityScope {
                    fortress_id: Some(binding.source.fortress_id()),
                    map_area: Some(scope),
                    ..CapabilityScope::default()
                },
                max_risk: RiskTier::ReadOnly,
                expires_at_tick: None,
                remaining_uses: None,
            })
            .collect(),
        cancellation_requested: false,
    })
}

#[derive(Clone)]
struct Envelope {
    generation: u64,
    df: Vec<u8>,
    dfhack: Vec<u8>,
    nonce: [u8; 32],
    minor: u64,
}
impl Default for Envelope {
    fn default() -> Self {
        Self {
            generation: MAP_GENERATION,
            df: b"test-df".to_vec(),
            dfhack: b"test-dfhack".to_vec(),
            nonce: NONCE,
            minor: 5,
        }
    }
}
impl Envelope {
    fn encode(&self, payload: Option<&[u8]>) -> Vec<u8> {
        let mut raw = vec![];
        for (tag, value) in [
            (1, 1),
            (2, 0),
            (4, 1),
            (5, self.minor),
            (6, self.generation),
        ] {
            number(&mut raw, tag, value);
        }
        bytes(&mut raw, 3, &self.nonce);
        bytes(&mut raw, 7, &self.df);
        bytes(&mut raw, 8, &self.dfhack);
        if let Some(payload) = payload {
            bytes(&mut raw, 9, payload);
        }
        raw
    }
}
#[derive(Clone)]
struct Reply {
    raw: Vec<u8>,
    declared: Option<i32>,
}
impl Reply {
    fn raw(raw: Vec<u8>) -> Self {
        Self {
            raw,
            declared: None,
        }
    }
    fn binding(id: u64) -> Self {
        let mut raw = vec![];
        number(&mut raw, 1, id);
        Self::raw(raw)
    }
}
fn replies(value: &LiveMapObservation) -> Result<Vec<Reply>> {
    Ok(vec![
        Reply::binding(2),
        Reply::binding(3),
        Reply::raw(Envelope::default().encode(None)),
        Reply::raw(Envelope::default().encode(Some(&value.encode_payload()?))),
    ])
}
struct Peer {
    endpoint: SocketAddr,
    join: Option<JoinHandle<Result<usize>>>,
}
impl Peer {
    fn finish(mut self) -> Result<usize> {
        self.join
            .take()
            .ok_or_else(|| invalid("missing map peer"))?
            .join()
            .map_err(|_| invalid("map peer panicked"))?
    }
}
impl Drop for Peer {
    fn drop(&mut self) {
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}
fn receive(stream: &mut TcpStream) -> Result<(i16, Vec<u8>)> {
    let mut header = [0; 8];
    stream.read_exact(&mut header).map_err(io_error)?;
    require(header[2..4] == [0, 0], "map request header padding")?;
    let size = i32::from_le_bytes(header[4..8].try_into().map_err(|_| invalid("map header"))?);
    require((0..=2048).contains(&size), "map request size")?;
    let mut raw = vec![0; size as usize];
    stream.read_exact(&mut raw).map_err(io_error)?;
    Ok((i16::from_le_bytes([header[0], header[1]]), raw))
}
fn verify_request(index: usize, id: i16, raw: &[u8], region: Region) -> Result<()> {
    let message = Message::parse(raw, 11)?;
    if index < 2 {
        message.exact(&[1, 2, 3, 4])?;
        require(
            id == 0
                && message.bytes(1)?
                    == if index == 0 {
                        b"Handshake".as_slice()
                    } else {
                        b"ReadObservation".as_slice()
                    }
                && message.bytes(2)? == b"dfmcp.map.v1_5.Request"
                && message.bytes(3)? == b"dfmcp.map.v1_5.Reply"
                && message.bytes(4)? == b"dfmcp_map_v1_5",
            "map acquisition selected an unexpected method",
        )
    } else {
        message.exact(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11])?;
        require(
            id == index as i16
                && message.bytes(1)? == [b't'; 32]
                && message.bytes(2)? == NONCE
                && message.number(3)? == 1
                && message.number(4)? == 5
                && message.number(11)? == 128 * 1024,
            "map acquisition request changed",
        )?;
        for (axis, value) in region.origin.into_iter().chain(region.size).enumerate() {
            require(
                message.number(axis as u32 + 5)? == u64::from(value),
                "map region request changed",
            )?;
        }
        Ok(())
    }
}
fn peer(region: Region, responses: Vec<Reply>, withdraw: Option<Arc<AtomicBool>>) -> Result<Peer> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(io_error)?;
    let endpoint = listener.local_addr().map_err(io_error)?;
    listener.set_nonblocking(true).map_err(io_error)?;
    let join = thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut stream = loop {
            match listener.accept() {
                Ok((stream, _)) => break stream,
                Err(cause)
                    if cause.kind() == std::io::ErrorKind::WouldBlock
                        && Instant::now() < deadline =>
                {
                    thread::sleep(Duration::from_millis(2));
                }
                Err(cause) => return Err(io_error(cause)),
            }
        };
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .map_err(io_error)?;
        stream
            .set_write_timeout(Some(Duration::from_secs(5)))
            .map_err(io_error)?;
        let mut greeting = [0; 12];
        stream.read_exact(&mut greeting).map_err(io_error)?;
        require(&greeting == b"DFHack?\n\x01\0\0\0", "map greeting changed")?;
        stream.write_all(b"DFHack!\n\x01\0\0\0").map_err(io_error)?;
        for (index, response) in responses.iter().enumerate() {
            let (id, raw) = receive(&mut stream)?;
            verify_request(index, id, &raw, region)?;
            let mut header = [0; 8];
            header[..2].copy_from_slice(&(-1i16).to_le_bytes());
            header[4..].copy_from_slice(
                &response
                    .declared
                    .unwrap_or(response.raw.len() as i32)
                    .to_le_bytes(),
            );
            if index + 1 == responses.len()
                && let Some(withdraw) = &withdraw
            {
                withdraw.store(true, Ordering::Release);
            }
            if let Err(cause) = stream
                .write_all(&header)
                .and_then(|_| stream.write_all(&response.raw))
            {
                if withdraw.is_some()
                    && index + 1 == responses.len()
                    && matches!(
                        cause.kind(),
                        std::io::ErrorKind::BrokenPipe | std::io::ErrorKind::ConnectionReset
                    )
                {
                    return Ok(responses.len());
                }
                return Err(io_error(cause));
            }
        }
        let mut extra = [0; 1];
        match stream.read(&mut extra) {
            Ok(0) => {}
            Err(cause) if cause.kind() == std::io::ErrorKind::ConnectionReset => {}
            _ => {
                return Err(invalid(
                    "map client kept a connection or sent an extra method",
                ));
            }
        }
        Ok(responses.len())
    });
    Ok(Peer {
        endpoint,
        join: Some(join),
    })
}
fn invoke(
    peer: &Peer,
    region: Region,
    context: &OperationContext,
    cancellation: BuildCancellation,
    permission: ReadPermission,
) -> Result<LiveMapObservation> {
    acquire(
        &binding(peer.endpoint)?,
        MAP_GENERATION,
        region,
        vec![b't'; 32],
        NONCE,
        context,
        cancellation,
        permission,
    )
}
fn floor(cause: &DfmcpError) -> Option<u64> {
    cause
        .details
        .iter()
        .filter(|(key, _)| key == "consumed_tree_tick")
        .filter_map(|(_, value)| value.parse().ok())
        .max()
}

#[test]
fn map_reader_uses_four_read_only_calls_and_independent_generation() -> Result<()> {
    let value = observed(region())?;
    let peer = peer(region(), replies(&value)?, None)?;
    let context = context(&binding(peer.endpoint)?, region())?;
    let got = invoke(
        &peer,
        region(),
        &context,
        BuildCancellation::default(),
        Box::new(|| Ok(())),
    )?;
    assert_eq!(got, value);
    assert_ne!(got.bridge_generation, binding(peer.endpoint)?.generation);
    assert_eq!(peer.finish()?, 4);
    Ok(())
}

#[test]
fn map_reader_admits_complete_maximum_map_beyond_furniture_envelope() -> Result<()> {
    let region = Region {
        origin: [0, 0, 0],
        size: [64, 64, 1],
    };
    let value = observed(region)?;
    assert!(value.encode_payload()?.len() > 8192);
    let peer = peer(region, replies(&value)?, None)?;
    let context = context(&binding(peer.endpoint)?, region)?;
    assert_eq!(
        invoke(
            &peer,
            region,
            &context,
            BuildCancellation::default(),
            Box::new(|| Ok(()))
        )?,
        value,
    );
    assert_eq!(peer.finish()?, 4);
    Ok(())
}

#[test]
fn map_reader_invalid_inputs_and_authority_fail_before_native_contact() -> Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(io_error)?;
    listener.set_nonblocking(true).map_err(io_error)?;
    let pinned = binding(listener.local_addr().map_err(io_error)?)?;
    for case in 0..17 {
        let mut binding = pinned.clone();
        let mut context = context(&binding, region())?;
        let mut selected = region();
        let mut generation = MAP_GENERATION;
        let mut token = vec![b't'; 32];
        let mut nonce = NONCE;
        let cancellation = BuildCancellation::default();
        match case {
            0 => generation = 0,
            1 => generation = u64::MAX,
            2 => token.truncate(31),
            3 => token[0] = 0,
            4 => nonce = [0; 32],
            5 => context.budget.max_bytes = WORK_BYTES - 1,
            6 => context.budget.max_entities = 3,
            7 => context.budget.max_wall_millis = 60001,
            8 => {
                selected = Region {
                    origin: [0, 0, 0],
                    size: [64, 64, 2],
                }
            }
            9 => selected.origin[0] = 63,
            10 => context
                .grants
                .retain(|grant| grant.capability != Capability::Observe),
            11 => context
                .grants
                .retain(|grant| grant.capability != Capability::Query),
            12 => context.anchor.fortress_id = FortressId::NIL,
            13 => {
                context.grants[0].scope.map_area = Some(MapCuboid::new(
                    MapCoord::new(0, 0, 0),
                    MapCoord::new(0, 0, 0),
                )?)
            }
            14 => cancellation.cancel(),
            15 => context.cancellation_requested = true,
            16 => binding.endpoint.set_port(0),
            _ => return Err(invalid("unexpected test mutation case")),
        }
        assert!(
            acquire(
                &binding,
                generation,
                selected,
                token,
                nonce,
                &context,
                cancellation,
                Box::new(|| Ok(())),
            )
            .is_err(),
            "case {case}"
        );
        assert!(
            matches!(listener.accept(), Err(cause) if cause.kind() == std::io::ErrorKind::WouldBlock),
            "case {case} contacted native peer"
        );
    }
    Ok(())
}

#[test]
fn map_reader_reserved_aliased_and_malformed_bindings_close_without_read() -> Result<()> {
    for case in 0..5 {
        let mut responses = vec![Reply::binding(2), Reply::binding(3)];
        match case {
            0 => responses = vec![Reply::binding(1)],
            1 => responses[1] = Reply::binding(2),
            2 => responses = vec![Reply::binding(32768)],
            3 => {
                number(&mut responses[0].raw, 2, 4);
                responses.truncate(1);
            }
            4 => {
                responses[0].raw = vec![8, 0x82, 0];
                responses.truncate(1);
            }
            _ => return Err(invalid("unexpected test mutation case")),
        }
        let count = responses.len();
        let peer = peer(region(), responses, None)?;
        let context = context(&binding(peer.endpoint)?, region())?;
        assert!(
            invoke(
                &peer,
                region(),
                &context,
                BuildCancellation::default(),
                Box::new(|| Ok(()))
            )
            .is_err()
        );
        assert_eq!(peer.finish()?, count);
    }
    Ok(())
}

#[test]
fn map_reader_rejects_handshake_and_read_identity_drift() -> Result<()> {
    for at_read in [false, true] {
        for case in 0..7 {
            let value = observed(region())?;
            let raw = value.encode_payload()?;
            let mut envelope = Envelope::default();
            match case {
                0 => envelope.generation = 17,
                1 => envelope.generation += 1,
                2 => envelope.df = b"other-df".to_vec(),
                3 => envelope.dfhack = b"other-dfhack".to_vec(),
                4 => envelope.nonce[0] ^= 1,
                5 => envelope.minor = 21,
                6 => {}
                _ => return Err(invalid("unexpected test mutation case")),
            }
            let mut reply = envelope.encode(at_read.then_some(raw.as_slice()));
            if case == 6 {
                number(&mut reply, 10, 0);
            }
            let mut responses = replies(&value)?;
            responses.truncate(if at_read { 4 } else { 3 });
            let last = responses.len() - 1;
            responses[last] = Reply::raw(reply);
            let peer = peer(region(), responses, None)?;
            let context = context(&binding(peer.endpoint)?, region())?;
            let cause = invoke(
                &peer,
                region(),
                &context,
                BuildCancellation::default(),
                Box::new(|| Ok(())),
            )
            .err()
            .ok_or_else(|| invalid("identity drift accepted"))?;
            assert_eq!(floor(&cause), Some(context.anchor.tick.get()));
            assert_eq!(peer.finish()?, if at_read { 4 } else { 3 });
        }
    }
    Ok(())
}

#[test]
fn map_reader_preserves_decoded_floor_on_source_region_and_authority_refusal() -> Result<()> {
    for case in 0..7 {
        let mut value = observed(region())?;
        match case {
            0 => value.world_folder = "other-world".into(),
            1 => value.site_id += 1,
            2 => value.map_dimensions[0] += 1,
            3 => value.paused = false,
            4 => value.map.region.origin[0] += 1,
            5 => value.year_tick = 10,
            6 => {}
            _ => return Err(invalid("unexpected test mutation case")),
        }
        let peer = peer(region(), replies(&value)?, None)?;
        let mut context = context(&binding(peer.endpoint)?, region())?;
        if case == 6 {
            for grant in &mut context.grants {
                grant.expires_at_tick = Some(GameTick(403225));
            }
        }
        let cause = invoke(
            &peer,
            region(),
            &context,
            BuildCancellation::default(),
            Box::new(|| Ok(())),
        )
        .err()
        .ok_or_else(|| invalid("source drift accepted"))?;
        assert_eq!(
            floor(&cause),
            Some(context.anchor.tick.get().max(value.tick().get()))
        );
        if case == 6 {
            assert_eq!(cause.code, ErrorCode::CapabilityDenied);
        }
        assert_eq!(peer.finish()?, 4);
    }
    Ok(())
}

#[test]
fn map_reader_refuses_malformed_payload_and_oversized_frames() -> Result<()> {
    let value = observed(region())?;
    let payload = value.encode_payload()?;
    for case in 0..4 {
        let mut responses = replies(&value)?;
        responses[3] = match case {
            0 => Reply::raw(Envelope::default().encode(Some(&payload[..payload.len() - 1]))),
            1 => {
                let mut raw = payload.clone();
                raw.push(0);
                Reply::raw(Envelope::default().encode(Some(&raw)))
            }
            2 => Reply {
                raw: vec![],
                declared: Some((MAX_PAYLOAD + 4097) as i32),
            },
            3 => Reply::raw(Envelope::default().encode(None)),
            _ => return Err(invalid("unexpected test mutation case")),
        };
        let peer = peer(region(), responses, None)?;
        let context = context(&binding(peer.endpoint)?, region())?;
        assert!(
            invoke(
                &peer,
                region(),
                &context,
                BuildCancellation::default(),
                Box::new(|| Ok(()))
            )
            .is_err()
        );
        assert_eq!(peer.finish()?, 4);
    }
    Ok(())
}

#[test]
fn map_reader_rechecks_permission_during_foreground_acquisition() -> Result<()> {
    let withdrawn = Arc::new(AtomicBool::new(false));
    let peer = peer(
        region(),
        replies(&observed(region())?)?,
        Some(withdrawn.clone()),
    )?;
    let context = context(&binding(peer.endpoint)?, region())?;
    let cause = invoke(
        &peer,
        region(),
        &context,
        BuildCancellation::default(),
        Box::new(move || {
            if withdrawn.load(Ordering::Acquire) {
                Err(DfmcpError::new(
                    ErrorCode::CapabilityDenied,
                    "test read permission withdrawn",
                ))
            } else {
                Ok(())
            }
        }),
    )
    .err()
    .ok_or_else(|| invalid("withdrawn map permission accepted"))?;
    assert_eq!(cause.code, ErrorCode::CapabilityDenied);
    assert_eq!(peer.finish()?, 4);
    Ok(())
}

#[test]
fn map_reader_rechecks_runtime_cancellation_during_foreground_acquisition() -> Result<()> {
    let withdrawn = Arc::new(AtomicBool::new(false));
    let peer = peer(
        region(),
        replies(&observed(region())?)?,
        Some(withdrawn.clone()),
    )?;
    let context = context(&binding(peer.endpoint)?, region())?;
    let cancellation = BuildCancellation::with_check(Arc::new(move || {
        if withdrawn.load(Ordering::Acquire) {
            Err(DfmcpError::new(
                ErrorCode::CancellationRequested,
                "test map cancellation",
            ))
        } else {
            Ok(())
        }
    }));
    let cause = invoke(&peer, region(), &context, cancellation, Box::new(|| Ok(())))
        .err()
        .ok_or_else(|| invalid("map cancellation ignored"))?;
    assert_eq!(cause.code, ErrorCode::CancellationRequested);
    assert_eq!(peer.finish()?, 4);
    Ok(())
}
