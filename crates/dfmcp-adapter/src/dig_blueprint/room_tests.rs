use super::*;
use crate::furniture_allocation::{Kind, Request, Slot};
use crate::furniture_handoff::{FurnitureRequest, MAX_REQUEST_BYTES};
use crate::room_intent::{MAX_ROOM_CELLS, MAX_ROOM_INTENT_BYTES, TerrainRequirements};
use dfmcp_world::map_region::Region;

fn room(parent: &BatchDefinition, entrance: bool) -> Result<RoomIntent> {
    let furniture = FurnitureRequest::new(
        parent.binding().folder().into(),
        parent.binding().site(),
        Request {
            slots: vec![Slot {
                name: "bed".into(),
                kind: Kind::Bed,
                target: [15, 15, 2],
                after: Vec::new(),
                material: Some((0, 1)),
                subtype: Some(-1),
                max_distance: 300,
            }],
            excluded_items: vec![17, 19],
        },
    )?;
    let region = Region {
        origin: [0, 0, 2],
        size: [32, 16, 1],
    };
    let floors = (1..region.volume().map_err(|_| invalid("fixture region"))?)
        .map(|i| {
            region
                .position(i)
                .ok_or_else(|| invalid("fixture position"))
        })
        .collect::<Result<Vec<_>>>()?;
    let terrain = TerrainRequirements::new(region, floors, vec![[0, 0, 2]])?;
    if entrance {
        RoomIntent::with_entrance(furniture, terrain, [1, 0, 2])
    } else {
        RoomIntent::new(furniture, terrain)
    }
}
fn retained(parent: &BatchDefinition, room: RoomIntent) -> Result<BatchDefinition> {
    BatchDefinition::new_for_room(
        parent.layout().clone(),
        parent.binding().clone(),
        parent.journal_id(),
        parent.bootstrap().clone(),
        room,
    )
}

#[test]
fn legacy_constructor_keeps_exact_original_definition_bytes_digest_and_child_key() -> Result<()> {
    let original = definition(vec![part([2, 3, 2], [1, 1, 1])])?;
    let raw = original.canonical_bytes();
    assert!(original.room().is_none());
    assert_eq!(&raw[..8], b"DFMDBD01");
    assert_eq!(raw.len(), 1101);
    assert_eq!(
        Digest32::of_bytes(&raw).to_hex(),
        "9154bffe53ebe12e5dff5058e29e1a9e39f4b51fe0d327e17f1bcf5d99890ea6"
    );
    assert_eq!(
        original.id().to_hex(),
        "85e0d9591b42607334406de3ebe71d4fc04d30d0b53e290a8c6856fbf12a81fa"
    );
    assert_eq!(
        original.key(0)?,
        "db-85e0d9591b42607334406de3ebe71d4fc04d30d0b53e290a8c6856fbf12a81fa-000"
    );
    assert_eq!(BatchDefinition::decode(&raw)?, original);
    Ok(())
}

#[test]
fn room_generation_retains_complete_goal_and_separates_all_original_child_keys() -> Result<()> {
    let original = definition(vec![
        part([2, 3, 2], [10, 2, 1]),
        part([2, 7, 2], [2, 2, 1]),
    ])?;
    for entrance in [false, true] {
        let room = room(&original, entrance)?;
        let value = retained(&original, room.clone())?;
        let mut independent = original.canonical_bytes();
        independent[..8].copy_from_slice(b"DFMDBD02");
        independent.extend_from_slice(&(room.canonical_bytes().len() as u32).to_be_bytes());
        independent.extend_from_slice(room.canonical_bytes());
        assert_eq!(value.canonical_bytes(), independent);
        assert_eq!(
            value.id(),
            hash(b"dfmcp-dig-blueprint-batch-rust/2", &independent)
        );
        assert_eq!(value.room(), Some(&room));
        assert_eq!(BatchDefinition::decode(&independent)?, value);
        assert_eq!(value.layout(), original.layout());
        assert_eq!(value.binding(), original.binding());
        assert_eq!(value.bootstrap(), original.bootstrap());
        assert_ne!(value.id(), original.id());
        for index in 0..original.layout().regions().len() {
            assert_ne!(value.key(index)?, original.key(index)?);
        }
    }
    Ok(())
}

#[test]
fn changing_unmined_goal_constraints_entrance_or_furniture_changes_custody_identity() -> Result<()>
{
    let original = definition(vec![part([2, 3, 2], [1, 1, 1])])?;
    let intent = room(&original, true)?;
    let parent = retained(&original, intent.clone())?;
    let region = intent.terrain().region();
    let mut floors = intent.terrain().floors().to_vec();
    floors.retain(|&position| position != [30, 14, 2]);
    let changed_terrain = TerrainRequirements::new(region, floors, vec![[0, 0, 2], [30, 14, 2]])?;
    let mut furniture = intent.furniture().request().clone();
    furniture.excluded_items.push(23);
    for changed in [
        RoomIntent::with_entrance(intent.furniture().clone(), changed_terrain, [1, 0, 2])?,
        RoomIntent::with_entrance(
            intent.furniture().clone(),
            intent.terrain().clone(),
            [2, 0, 2],
        )?,
        RoomIntent::with_entrance(
            FurnitureRequest::new("region1".into(), 1, furniture)?,
            intent.terrain().clone(),
            [1, 0, 2],
        )?,
        RoomIntent::new(intent.furniture().clone(), intent.terrain().clone())?,
    ] {
        let different = retained(&original, changed)?;
        assert_eq!(parent.layout(), different.layout());
        assert_ne!(parent.id(), different.id());
        assert_ne!(parent.key(0)?, different.key(0)?);
    }
    Ok(())
}

#[test]
fn pure_subset_guard_and_full_native_binding_reject_changed_walls_gaps_scope_and_world()
-> Result<()> {
    let original = definition(vec![part([2, 3, 2], [1, 1, 1])])?;
    let intent = room(&original, true)?;
    original.layout().validate_room(&intent)?;
    for outside in [[0, 0, 2], [35, 3, 2], [2, 3, 3]] {
        // Native geometry cannot encode coordinate zero, so use a required-wall
        // variant below for that case; the others are valid native proposals.
        if outside[0] != 0 {
            assert!(
                Layout::new(vec![part(outside, [1, 1, 1])])?
                    .validate_room(&intent)
                    .is_err()
            );
        }
    }
    let mut floors = intent.terrain().floors().to_vec();
    floors.retain(|&position| position != [2, 3, 2]);
    for walls in [vec![[0, 0, 2]], vec![[0, 0, 2], [2, 3, 2]]] {
        let changed = RoomIntent::with_entrance(
            intent.furniture().clone(),
            TerrainRequirements::new(intent.terrain().region(), floors.clone(), walls)?,
            [1, 0, 2],
        )?;
        assert!(original.layout().validate_room(&changed).is_err());
        assert!(retained(&original, changed).is_err());
    }
    let furniture = FurnitureRequest::new(
        "another-fort".into(),
        1,
        intent.furniture().request().clone(),
    )?;
    assert!(
        retained(
            &original,
            RoomIntent::with_entrance(furniture, intent.terrain().clone(), [1, 0, 2])?
        )
        .is_err()
    );
    let furniture =
        FurnitureRequest::new("region1".into(), 2, intent.furniture().request().clone())?;
    assert!(
        retained(
            &original,
            RoomIntent::with_entrance(furniture, intent.terrain().clone(), [1, 0, 2])?
        )
        .is_err()
    );
    // Original mining is entirely in the first block; the full room extends
    // into another block even though the only selected target stays in scope.
    let narrow = DigBinding::new(
        original.binding().endpoint(),
        original.binding().manifest().clone(),
        original.bootstrap(),
        MapCuboid::new(MapCoord::new(0, 0, 0), MapCoord::new(15, 31, 7))?,
    )?;
    assert!(
        BatchDefinition::new_for_room(
            original.layout().clone(),
            narrow,
            original.journal_id(),
            original.bootstrap().clone(),
            intent.clone()
        )
        .is_err()
    );
    // Broader authority cannot make the native map larger.
    let broad = DigBinding::new(
        original.binding().endpoint(),
        original.binding().manifest().clone(),
        original.bootstrap(),
        MapCuboid::new(MapCoord::new(0, 0, 0), MapCoord::new(255, 255, 7))?,
    )?;
    let big_region = Region {
        origin: [1, 1, 2],
        size: [128, 16, 1],
    };
    let big_room = RoomIntent::new(
        intent.furniture().clone(),
        TerrainRequirements::new(big_region, vec![[2, 3, 2], [15, 15, 2]], Vec::new())?,
    )?;
    assert!(
        BatchDefinition::new_for_room(
            original.layout().clone(),
            broad,
            original.journal_id(),
            original.bootstrap().clone(),
            big_room
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn room_custody_decoding_rejects_generation_smuggling_noncanonical_and_truncated_goals()
-> Result<()> {
    let legacy = definition(vec![part([2, 3, 2], [1, 1, 1])])?;
    let value = retained(&legacy, room(&legacy, true)?)?;
    let raw = value.canonical_bytes();
    for length in 0..raw.len() {
        assert!(BatchDefinition::decode(&raw[..length]).is_err());
    }
    let mut changed = raw.clone();
    changed[..8].copy_from_slice(b"DFMDBD01");
    assert!(BatchDefinition::decode(&changed).is_err());
    let mut changed = legacy.canonical_bytes();
    changed[..8].copy_from_slice(b"DFMDBD02");
    assert!(BatchDefinition::decode(&changed).is_err());
    let mut changed = raw.clone();
    changed.extend_from_slice(&[0]);
    assert!(BatchDefinition::decode(&changed).is_err());
    let mut changed = raw;
    let offset = legacy.canonical_bytes().len();
    changed[offset..offset + 4].copy_from_slice(&u32::MAX.to_be_bytes());
    assert!(BatchDefinition::decode(&changed).is_err());
    assert!(BatchDefinition::decode(&vec![0; MAX_DEFINITION_BYTES + 1]).is_err());
    Ok(())
}

#[test]
fn largest_encoded_native_capture_and_room_fit_unchanged_definition_and_store_caps() -> Result<()> {
    let region = DigRegion::new(2, 2, 2, 8, 8)?;
    let mut raw = capture(region, 10, 3)?.canonical_bytes().to_vec();
    let folder = "f".repeat(512);
    raw.splice(69..69 + 2 + "region1".len(), {
        let mut field = Vec::new();
        text(&mut field, &folder);
        field
    });
    let bootstrap = DigObservation::decode(&raw)?;
    assert_eq!(bootstrap.canonical_bytes().len(), 10_185);
    let binding = DigBinding::new(
        "[::1]:65535"
            .parse()
            .map_err(|_| invalid("fixture endpoint"))?,
        DigManifest {
            generation: 7,
            df_version: "d".repeat(128),
            dfhack_version: "h".repeat(128),
        },
        &bootstrap,
        MapCuboid::new(MapCoord::new(0, 0, 0), MapCoord::new(127, 127, 7))?,
    )?;
    let mut request = Request {
        slots: (0..32)
            .map(|i| Slot {
                name: format!("{i:02}{}", "x".repeat(46)),
                kind: Kind::Bed,
                target: [15 + i, 15, 2],
                after: (0..i.min(3))
                    .map(|j| format!("{j:02}{}", "x".repeat(46)))
                    .collect(),
                material: None,
                subtype: None,
                max_distance: 65532,
            })
            .collect(),
        excluded_items: Vec::new(),
    };
    // Binary-search the largest admitted full exclusion prefix, not a mocked
    // length field; every request and decoded room is genuinely valid.
    let mut low = 0usize;
    let mut high = 4097usize;
    while high - low > 1 {
        let middle = (low + high) / 2;
        request.excluded_items = (10000..10000 + middle as u32).collect();
        if FurnitureRequest::new(folder.clone(), 1, request.clone()).is_ok() {
            low = middle;
        } else {
            high = middle;
        }
    }
    request.excluded_items = (10000..10000 + low as u32).collect();
    let furniture = FurnitureRequest::new(folder, 1, request)?;
    assert!(furniture.canonical_bytes().len() > MAX_REQUEST_BYTES - 10);
    let room_region = Region {
        origin: [0, 0, 2],
        size: [64, 64, 1],
    };
    let floors = (1..MAX_ROOM_CELLS)
        .map(|i| {
            room_region
                .position(i)
                .ok_or_else(|| invalid("fixture position"))
        })
        .collect::<Result<Vec<_>>>()?;
    let intent = RoomIntent::with_entrance(
        furniture,
        TerrainRequirements::new(room_region, floors, vec![[0, 0, 2]])?,
        [1, 0, 2],
    )?;
    assert!(intent.canonical_bytes().len() > MAX_ROOM_INTENT_BYTES - 10);
    let mut parts = vec![part([2, 2, 2], [8, 8, 1])];
    parts.extend((0..31).map(|i| part([1 + i * 2, 20, 2], [1, 1, 1])));
    // Keep the exact blueprint bounding volume <= 1024 while exercising all
    // 32 original parts and a maximum-width native first capture.
    for value in &mut parts[1..] {
        value.origin[1] = 10;
    }
    let parent = BatchDefinition::new_for_room(
        Layout::new(parts)?,
        binding,
        Digest32::of_bytes(b"maximum valid journal"),
        bootstrap,
        intent,
    )?;
    assert_eq!(MAX_DEFINITION_BYTES, 32 * 1024);
    assert!(parent.canonical_bytes().len() <= 29_501);
    assert_eq!(BatchDefinition::decode(&parent.canonical_bytes())?, parent);
    const _: () =
        assert!(MAX_DEFINITION_BYTES + 256 < crate::dig_blueprint::store::MAX_STORE_BYTES);
    Ok(())
}
