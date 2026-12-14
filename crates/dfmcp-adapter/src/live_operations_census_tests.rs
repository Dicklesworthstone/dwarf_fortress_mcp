//! Cross-profile census expectations never replace native source identities.
use super::{
    JobItemAttachment, LiveBuilding, LiveItem, LiveOperationsObservation, OperationsProfile,
};
use crate::live_jobs::{LiveJob, LiveJobObservation};
use dfmcp_core::MapCoord;

fn fixture() -> LiveOperationsObservation {
    LiveOperationsObservation {
        jobs: LiveJobObservation {
            bridge_generation: 71,
            df_version: "53.06".into(),
            dfhack_version: "53.06-r1".into(),
            year: 251,
            year_tick: 120,
            paused: true,
            site_id: 2,
            world_folder: "census-fixture".into(),
            next_job_id: 12,
            jobs: vec![
                LiveJob {
                    native_id: 7,
                    job_type: 1,
                    type_key: "ConstructBed".into(),
                    reaction: String::new(),
                    suspended: false,
                    repeating: false,
                    position: MapCoord::new(10, 10, 1),
                    worker_native_id: Some(42),
                    holder_native_id: Some(10),
                    completion_timer: 0,
                    attached_item_count: 1,
                    required_item_filter_count: 1,
                },
                LiveJob {
                    native_id: 8,
                    job_type: 2,
                    type_key: "Fish".into(),
                    reaction: String::new(),
                    suspended: false,
                    repeating: false,
                    position: MapCoord::new(20, 20, 1),
                    worker_native_id: None,
                    holder_native_id: None,
                    completion_timer: -1,
                    attached_item_count: 0,
                    required_item_filter_count: 0,
                },
            ],
        },
        next_building_id: 14,
        next_item_id: 30,
        buildings: [10, 11]
            .into_iter()
            .map(|native_id| LiveBuilding {
                native_id,
                building_type: 1,
                type_key: "Workshop".into(),
                x1: 8,
                y1: 8,
                x2: 10,
                y2: 10,
                z: 1,
                build_stage: 1,
                max_build_stage: 3,
            })
            .collect(),
        items: [20, 21, 22]
            .into_iter()
            .map(|native_id| LiveItem {
                native_id,
                item_type: 5,
                type_key: if native_id == 20 { "BED" } else { "BOX" }.into(),
                subtype: -1,
                material_type: 419,
                material_index: 0,
                stack_size: 1,
                raw_position: MapCoord::new(10, 10, 1),
                flags: 64,
                container_native_id: (native_id == 22).then_some(21),
                holder_building_native_id: (native_id == 21).then_some(10),
            })
            .collect(),
        attachments: vec![JobItemAttachment {
            job_native_id: 7,
            item_native_id: 22,
            role: 0,
            filter_index: 0,
        }],
    }
}

#[test]
fn independently_decoded_profiles_compare_census_without_conflating_sources() {
    let input = fixture();
    // Spatial capture decodes embedded Operations/1.4 with the spatial plugin's
    // generation. The native inventory owner decodes Operations/1.3 with its own.
    let spatial_operations = LiveOperationsObservation::decode_profile(
        &input
            .encode_profile(OperationsProfile::PagedV1_4)
            .expect("paged operations"),
        71,
        input.jobs.df_version.clone(),
        input.jobs.dfhack_version.clone(),
        OperationsProfile::PagedV1_4,
    )
    .expect("spatial operations");
    let native_operations = LiveOperationsObservation::decode_payload(
        &input.encode_payload().expect("native operations"),
        909,
        input.jobs.df_version.clone(),
        input.jobs.dfhack_version.clone(),
    )
    .expect("independent native operations");

    assert_ne!(
        spatial_operations.source_digest().expect("spatial source"),
        native_operations.source_digest().expect("native source"),
    );
    assert_eq!(
        spatial_operations
            .inventory_census_digest()
            .expect("spatial census"),
        native_operations
            .inventory_census_digest()
            .expect("native census"),
    );
    // The new comparison does not rewrite either generation, source or codec.
    assert_eq!(spatial_operations.jobs.bridge_generation, 71);
    assert_eq!(native_operations.jobs.bridge_generation, 909);
    assert_eq!(input, spatial_operations);
    assert_eq!(
        input.source_digest().expect("original source"),
        spatial_operations.source_digest().expect("retained source"),
    );
    assert_eq!(
        input.encode_payload().expect("original payload"),
        native_operations.encode_payload().expect("native payload"),
    );
}

#[test]
fn census_covers_complete_rosters_frontiers_versions_and_relationships() {
    type Change = fn(&mut LiveOperationsObservation);
    let changes: &[(&str, Change)] = &[
        ("DF version", |o| o.jobs.df_version.push_str("-changed")),
        ("DFHack version", |o| {
            o.jobs.dfhack_version.push_str("-changed")
        }),
        ("year", |o| o.jobs.year += 1),
        ("tick", |o| o.jobs.year_tick += 1),
        ("pause", |o| o.jobs.paused = false),
        ("site", |o| o.jobs.site_id += 1),
        ("world", |o| o.jobs.world_folder.push_str("-other")),
        ("job frontier", |o| o.jobs.next_job_id += 1),
        ("building frontier", |o| o.next_building_id += 1),
        ("item frontier", |o| o.next_item_id += 1),
        ("job identity", |o| {
            o.jobs.jobs[0].native_id = 6;
            o.attachments[0].job_native_id = 6;
        }),
        ("job type", |o| o.jobs.jobs[1].job_type += 1),
        ("job type key", |o| {
            o.jobs.jobs[1].type_key = "GatherPlants".into()
        }),
        ("custom reaction", |o| {
            o.jobs.jobs[1].reaction = "MOD_REACTION".into()
        }),
        ("job suspension", |o| o.jobs.jobs[1].suspended = true),
        ("job repetition", |o| o.jobs.jobs[1].repeating = true),
        ("job position", |o| o.jobs.jobs[1].position.x += 1),
        ("job worker", |o| o.jobs.jobs[0].worker_native_id = Some(43)),
        ("job holder", |o| o.jobs.jobs[0].holder_native_id = Some(11)),
        ("job timer", |o| o.jobs.jobs[0].completion_timer += 1),
        ("job requirements", |o| {
            o.jobs.jobs[0].required_item_filter_count += 1
        }),
        ("job membership", |o| {
            o.jobs.jobs.pop();
        }),
        ("building identity", |o| o.buildings[1].native_id = 12),
        ("building type", |o| o.buildings[1].building_type += 1),
        ("building type key", |o| {
            o.buildings[1].type_key = "Stockpile".into()
        }),
        ("building minimum", |o| o.buildings[1].x1 -= 1),
        ("building maximum", |o| o.buildings[1].y2 += 1),
        ("building level", |o| o.buildings[1].z += 1),
        ("building progress", |o| o.buildings[1].build_stage += 1),
        ("building maximum stage", |o| {
            o.buildings[1].max_build_stage += 1
        }),
        ("building membership", |o| {
            o.buildings.pop();
        }),
        ("item identity", |o| o.items[0].native_id = 19),
        ("item type", |o| o.items[0].item_type += 1),
        ("item type key", |o| o.items[0].type_key = "CHAIR".into()),
        ("item subtype", |o| o.items[0].subtype = 0),
        ("item material type", |o| o.items[0].material_type += 1),
        ("item material index", |o| o.items[0].material_index += 1),
        ("item stack size", |o| o.items[0].stack_size += 1),
        ("item position", |o| o.items[0].raw_position.y += 1),
        ("item flags", |o| o.items[0].flags |= 1),
        ("item container", |o| {
            o.items[2].container_native_id = Some(20)
        }),
        ("item building holder", |o| {
            o.items[1].holder_building_native_id = Some(11)
        }),
        ("item membership", |o| {
            o.items.remove(0);
        }),
        ("attachment role", |o| o.attachments[0].role += 1),
        ("attachment filter", |o| o.attachments[0].filter_index = -1),
        ("attachment item", |o| o.attachments[0].item_native_id = 20),
        ("attachment job", |o| {
            o.attachments[0].job_native_id = 8;
            o.jobs.jobs[0].attached_item_count = 0;
            o.jobs.jobs[1].attached_item_count = 1;
            o.jobs.jobs[1].required_item_filter_count = 1;
        }),
        ("attachment membership", |o| {
            o.attachments.clear();
            o.jobs.jobs[0].attached_item_count = 0;
        }),
    ];
    let original = fixture();
    let expected = original.inventory_census_digest().expect("original census");
    for &(label, change) in changes {
        let mut current = original.clone();
        change(&mut current);
        current
            .validate()
            .unwrap_or_else(|error| panic!("{label}: invalid changed fixture: {error:?}"));
        assert_ne!(
            expected,
            current
                .inventory_census_digest()
                .unwrap_or_else(|error| panic!("{label}: census failure: {error:?}")),
            "{label} must change the complete census",
        );
    }
}

#[test]
fn version_components_are_framed_and_census_has_its_own_domain() {
    let mut first = fixture();
    first.jobs.df_version = "ab".into();
    first.jobs.dfhack_version = "c".into();
    let mut second = first.clone();
    second.jobs.df_version = "a".into();
    second.jobs.dfhack_version = "bc".into();
    assert_eq!(
        first.encode_payload().expect("first payload"),
        second.encode_payload().expect("second payload"),
    );
    assert_ne!(
        first.inventory_census_digest().expect("first versions"),
        second.inventory_census_digest().expect("second versions"),
    );
    assert_ne!(
        first.inventory_census_digest().expect("census identity"),
        first.source_digest().expect("source identity"),
    );
}

#[test]
fn census_comparison_cannot_make_invalid_or_incomplete_capture_eligible() {
    let original = fixture();
    let changes: &[fn(&mut LiveOperationsObservation)] = &[
        |o| o.jobs.bridge_generation = 0,
        |o| o.jobs.year_tick = 403_200,
        |o| o.jobs.jobs[0].attached_item_count = 0,
        |o| o.attachments[0].item_native_id = 999,
        |o| o.items[0].native_id = o.next_item_id,
        |o| o.items[1].container_native_id = Some(22),
        |o| o.jobs.df_version = String::new(),
        |o| o.jobs.dfhack_version.push('\0'),
    ];
    for change in changes {
        let mut current = original.clone();
        change(&mut current);
        assert!(current.inventory_census_digest().is_err());
    }
}
