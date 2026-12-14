//! The cross-producer guard is a content precondition, never a replacement
//! for either plugin's native source generation or normal execution checks.
use super::*;
use dfmcp_adapter::live_jobs::LiveJobObservation;
use dfmcp_adapter::live_operations::LiveItem;
use dfmcp_core::MapCoord;
use serde_json::json;

fn request() -> Result<StockTargetsRequest> {
    StockTargetsRequest::parse(
        &json!({
            "kind":"stock_targets","expected_observation":"11".repeat(32),
            "units":["43"],"labor":"CARPENTER","deadline_tick":300,
            "targets":[{"recipe":"wooden_bed","minimum_stack_units":2}]
        })
        .to_string(),
    )
}
fn observed() -> LiveOperationsObservation {
    LiveOperationsObservation {
        jobs: LiveJobObservation {
            bridge_generation: 601,
            df_version: "0.51.11".into(),
            dfhack_version: "0.51.11-r1".into(),
            year: 0,
            year_tick: 120,
            paused: true,
            site_id: 4,
            world_folder: "region1".into(),
            next_job_id: 100,
            jobs: Vec::new(),
        },
        next_building_id: 200,
        next_item_id: 300,
        buildings: Vec::new(),
        attachments: Vec::new(),
        items: [(1, "BED"), (2, "BAR")]
            .into_iter()
            .map(|(native_id, key)| LiveItem {
                native_id,
                item_type: 5,
                type_key: key.into(),
                subtype: -1,
                material_type: 420,
                material_index: 0,
                stack_size: 1,
                raw_position: MapCoord::new(1, 1, 1),
                flags: 64,
                container_native_id: None,
                holder_building_native_id: None,
            })
            .collect(),
    }
}

#[test]
fn census_pin_is_optional_strict_and_separate_from_exact_source() -> Result<()> {
    let legacy = request()?;
    assert_eq!(legacy.inventory_census_digest()?, None);
    let mut raw = serde_json::to_value(&legacy).map_err(|_| invalid("test encoding"))?;
    assert!(raw.get("expected_inventory_census_digest").is_none());
    let census = observed().inventory_census_digest()?;
    let source = observed().source_digest()?;
    raw["expected_inventory_census_digest"] = json!(census.to_hex());
    raw["expected_inventory_source_digest"] = json!(source.to_hex());
    let guarded = StockTargetsRequest::parse(&raw.to_string())?;
    assert_eq!(guarded.inventory_census_digest()?, Some(census));
    assert_eq!(guarded.inventory_source_digest()?, Some(source));
    assert_ne!(census, source);
    for value in [
        json!(null),
        json!(false),
        json!(1),
        json!([]),
        json!({}),
        json!("0".repeat(64)),
        json!("g".repeat(64)),
        json!("1".repeat(63)),
        json!("1".repeat(65)),
        json!(census.to_hex().to_uppercase()),
        json!(format!(" {}", census.to_hex())),
    ] {
        raw["expected_inventory_census_digest"] = value;
        assert!(StockTargetsRequest::parse(&raw.to_string()).is_err());
    }
    raw["expected_inventory_census_digest"] = json!(census.to_hex());
    let duplicate = raw.to_string().replacen(
        "{",
        &format!(
            "{{\"expected_inventory_census_digest\":\"{}\",",
            census.to_hex()
        ),
        1,
    );
    assert!(StockTargetsRequest::parse(&duplicate).is_err());
    raw["targets"][0]["expected_inventory_census_digest"] = json!(census.to_hex());
    assert!(StockTargetsRequest::parse(&raw.to_string()).is_err());
    Ok(())
}

#[test]
fn spatial_census_accepts_independent_native_generation_without_rebinding_source() -> Result<()> {
    let spatial = observed();
    let expected = spatial.inventory_census_digest()?;
    let spatial_source = spatial.source_digest()?;
    let mut native = spatial.clone();
    native.jobs.bridge_generation = 912;
    let native_source = native.source_digest()?;
    assert_ne!(native_source, spatial_source);
    require_inventory_census(Some(expected), &native)?;
    // Matching content did not change either producer's identity; the old
    // exact-source pin would still fail against the independently read source.
    assert_eq!(native.source_digest()?, native_source);
    assert_eq!(spatial.source_digest()?, spatial_source);
    let mut guarded = request()?;
    guarded.expected_inventory_census_digest = Some(expected.to_hex());
    guarded.expected_inventory_source_digest = Some(spatial_source.to_hex());
    assert_eq!(
        guarded.inventory_census_digest()?,
        Some(native.inventory_census_digest()?)
    );
    assert_ne!(guarded.inventory_source_digest()?, Some(native_source));
    Ok(())
}

#[test]
fn census_guard_rejects_complete_content_drift_including_unselected_items() -> Result<()> {
    let initial = observed();
    let expected = initial.inventory_census_digest()?;
    for mode in 0..6 {
        let mut changed = initial.clone();
        match mode {
            0 => changed.items[1].material_index += 1,
            1 => changed.items[0].raw_position.x += 1,
            2 => changed.jobs.year_tick += 1,
            3 => changed.jobs.paused = false,
            4 => changed.jobs.dfhack_version.push_str("-other"),
            _ => changed.next_item_id += 1,
        }
        let error = require_inventory_census(Some(expected), &changed).unwrap_err();
        assert_eq!(error.code, ErrorCode::StaleAnchor);
        require_inventory_census(None, &changed)?;
    }
    Ok(())
}
