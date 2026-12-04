#![forbid(unsafe_code)]

//! Public laboratory lexical retrieval keeps the canonical presence boundary.
//! Owning roadmap bead: dfmcp-reality-wiring-proof-4bf.9 (not closed by this slice).

use std::collections::BTreeMap;

use dfmcp_core::{Capability, Digest32, EntityId, EventId, GameTick};
use dfmcp_world::{
    EntityKind, EntityRecord, Fact, FactPresence, FactSource, Value as WorldValue, WorldEvent,
    WorldEventKind, WorldSnapshot,
};
use serde_json::{Value, json};

use crate::agent_facade::{fortress_open_session, fortress_query};

type TestResult<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

const SEARCH_ENTITY: u64 = 96_101;
const HIDDEN_MARKERS: [&str; 8] = [
    "absentpayload",
    "unknownpayload",
    "unsupportedpayload",
    "omittedpayload",
    "redactedpayload",
    "stalepayload",
    "mismatchedpayload",
    "claimedpayload",
];

fn parsed(raw: &str) -> TestResult<Value> {
    Ok(serde_json::from_str(raw)?)
}

fn open_fixture() -> TestResult<(String, WorldSnapshot)> {
    let opened = parsed(&fortress_open_session(
        Some(true),
        None,
        Some(vec![
            ("observe".to_owned(), "read_only".to_owned()),
            ("query".to_owned(), "read_only".to_owned()),
        ]),
        None,
        None,
        None,
        None,
        Some(8_192),
        None,
        Some("empty".to_owned()),
        Some(false),
        Some(false),
    ))?;
    assert_eq!(opened["ok"], true, "{opened}");
    let session_id = opened["session_id"]
        .as_str()
        .ok_or("session_id missing")?
        .to_owned();
    let session = crate::server::resolve_session(Some(session_id.clone()))?;
    let snapshot = {
        let mut guard = session.lock().map_err(|_| "session poisoned")?;
        let mut snapshot = guard.adapter.snapshot().clone();
        let mut fields = BTreeMap::from([
            (
                "legacy_visible".to_owned(),
                Fact::known(
                    WorldValue::Text("legacymarker".to_owned()),
                    snapshot.tick,
                    FactSource::Replay,
                    Digest32::ZERO,
                ),
            ),
            (
                "explicit_visible".to_owned(),
                Fact::with_presence(
                    FactPresence::Known(WorldValue::Text("explicitmarker".to_owned())),
                    snapshot.tick,
                    FactSource::Replay,
                    Digest32::ZERO,
                ),
            ),
        ]);
        let presences = [
            FactPresence::Absent,
            FactPresence::Unknown("unavailable".to_owned()),
            FactPresence::Unsupported("unsupported".to_owned()),
            FactPresence::Omitted("projection".to_owned()),
            FactPresence::Redacted("policy".to_owned()),
            FactPresence::Stale(snapshot.anchor()),
            FactPresence::Known(WorldValue::Text(HIDDEN_MARKERS[7].to_owned())),
        ];
        for (index, presence) in presences.into_iter().enumerate() {
            let mut fact =
                Fact::with_presence(presence, snapshot.tick, FactSource::Replay, Digest32::ZERO);
            fact.value = WorldValue::Text(HIDDEN_MARKERS[index].to_owned());
            fields.insert(format!("unavailable_{index}"), fact);
        }
        let id = EntityId::new(SEARCH_ENTITY);
        snapshot.graph.entities.insert(
            id,
            EntityRecord {
                id,
                kind: EntityKind::Other("searchsubject".to_owned()),
                generation: 1,
                revision: 1,
                label: "Needle specimen".to_owned(),
                fields,
            },
        );
        snapshot.cursor = snapshot.cursor.checked_next().ok_or("cursor exhausted")?;
        snapshot.refresh_hash();
        guard.adapter.inject_snapshot(snapshot.clone())?;
        snapshot
    };
    Ok((session_id, snapshot))
}

fn search(session_id: &str, text: &str) -> TestResult<Value> {
    parsed(&fortress_query(
        Some(session_id.to_owned()),
        Some(json!({"mode":"search","text":text,"limit":5}).to_string()),
    ))
}

#[test]
fn public_lexical_query_preserves_presence_kind_and_current_query_authority() -> TestResult {
    let _serial = crate::test_serial();
    let (session_id, snapshot) = open_fixture()?;
    let expected_anchor = crate::observation_projection::anchor_json(&snapshot.anchor());

    for marker in HIDDEN_MARKERS {
        let result = search(&session_id, marker)?;
        assert_eq!(result["ok"], true, "{result}");
        assert_eq!(result["returned"], 0, "{result}");
        assert_eq!(result["hits"], json!([]));
        assert_eq!(result["anchor"], expected_anchor);
        assert_eq!(result["agent_turn"]["anchor"], expected_anchor);
        assert_eq!(
            result["agent_turn"]["coverage"]["absence_proof_scope"],
            json!([])
        );
    }
    for text in ["needle", "legacymarker", "explicitmarker", "searchsubject"] {
        let result = search(&session_id, text)?;
        assert_eq!(result["ok"], true, "{result}");
        assert_eq!(result["returned"], 1, "{result}");
        assert_eq!(result["hits"][0]["entity_id"], SEARCH_ENTITY.to_string());
        assert_eq!(result["anchor"], expected_anchor);
        assert_eq!(result["agent_turn"]["operation"], "fortress.query");
        let visible_hits = result["hits"].to_string();
        assert!(
            HIDDEN_MARKERS
                .iter()
                .all(|marker| !visible_hits.contains(*marker)),
            "{visible_hits}"
        );
    }

    let session = crate::server::resolve_session(Some(session_id.clone()))?;
    {
        let mut guard = session.lock().map_err(|_| "session poisoned")?;
        assert_eq!(guard.adapter.snapshot(), &snapshot);
        guard
            .grants
            .retain(|grant| grant.capability != Capability::Query);
    }
    let denied = search(&session_id, "legacymarker")?;
    assert_eq!(denied["ok"], false, "{denied}");
    assert_eq!(denied["error"]["code"], "capability_denied");
    assert!(denied.get("hits").is_none());
    Ok(())
}

#[test]
fn public_lexical_query_withdraws_a_fact_when_the_current_presence_changes() -> TestResult {
    let _serial = crate::test_serial();
    let (session_id, before) = open_fixture()?;
    assert_eq!(search(&session_id, "legacymarker")?["returned"], 1);
    let session = crate::server::resolve_session(Some(session_id.clone()))?;
    let after = {
        let mut guard = session.lock().map_err(|_| "session poisoned")?;
        let mut snapshot = guard.adapter.snapshot().clone();
        let entity = snapshot
            .graph
            .entities
            .get_mut(&EntityId::new(SEARCH_ENTITY))
            .ok_or("search entity missing")?;
        entity
            .fields
            .get_mut("legacy_visible")
            .ok_or("search field missing")?
            .presence = Some(FactPresence::Redacted("policy/2".to_owned()));
        entity.revision += 1;
        snapshot.cursor = snapshot.cursor.checked_next().ok_or("cursor exhausted")?;
        snapshot.refresh_hash();
        guard.adapter.inject_snapshot(snapshot.clone())?;
        snapshot
    };

    let withdrawn = search(&session_id, "legacymarker")?;
    assert_eq!(withdrawn["ok"], true, "{withdrawn}");
    assert_eq!(withdrawn["returned"], 0);
    assert_eq!(withdrawn["hits"], json!([]));
    assert_eq!(
        withdrawn["anchor"],
        crate::observation_projection::anchor_json(&after.anchor())
    );
    assert_ne!(after.anchor(), before.anchor());
    let visible = search(&session_id, "needle")?;
    assert_eq!(visible["returned"], 1);
    assert!(!visible["hits"].to_string().contains("legacymarker"));
    assert_eq!(
        session
            .lock()
            .map_err(|_| "session poisoned")?
            .adapter
            .snapshot(),
        &after
    );
    Ok(())
}

#[test]
fn public_lexical_search_accepts_long_announcements_without_losing_their_suffix() -> TestResult {
    let _serial = crate::test_serial();
    let (session_id, _) = open_fixture()?;
    let session = crate::server::resolve_session(Some(session_id.clone()))?;
    let snapshot = {
        let mut guard = session.lock().map_err(|_| "session poisoned")?;
        let mut snapshot = guard.adapter.snapshot().clone();
        let event = WorldEvent {
            id: EventId::new(96_102),
            tick: snapshot.tick,
            kind: WorldEventKind::Announcement,
            subject: None,
            summary: format!("{}🪨 tailannouncementmarker", "岩".repeat(85)),
            fields: BTreeMap::new(),
        };
        snapshot.graph.events.insert(event.id, event);
        snapshot.cursor = snapshot.cursor.checked_next().ok_or("cursor exhausted")?;
        snapshot.refresh_hash();
        guard.adapter.inject_snapshot(snapshot.clone())?;
        snapshot
    };
    let expected_anchor = crate::observation_projection::anchor_json(&snapshot.anchor());
    let result = search(&session_id, "tailannouncementmarker")?;
    assert_eq!(result["ok"], true, "{result}");
    assert_eq!(result["returned"], 1);
    assert_eq!(result["hits"][0]["event_id"], "96102");
    assert_eq!(result["hits"][0]["entity_id"], Value::Null);
    assert_eq!(
        result["hits"][0]["title"],
        format!("{}...", "岩".repeat(84))
    );
    assert_eq!(result["anchor"], expected_anchor);
    assert_eq!(result["agent_turn"]["anchor"], expected_anchor);
    assert_eq!(
        result["agent_turn"]["coverage"]["absence_proof_scope"],
        json!([])
    );

    // One long event must not disable unrelated entity retrieval.
    let unrelated = search(&session_id, "needle")?;
    assert_eq!(unrelated["ok"], true, "{unrelated}");
    assert_eq!(unrelated["returned"], 1);
    assert_eq!(unrelated["hits"][0]["entity_id"], SEARCH_ENTITY.to_string());
    {
        let mut guard = session.lock().map_err(|_| "session poisoned")?;
        assert_eq!(guard.adapter.snapshot(), &snapshot);
        guard
            .grants
            .retain(|grant| grant.capability != Capability::Query);
    }
    let denied = search(&session_id, "tailannouncementmarker")?;
    assert_eq!(denied["ok"], false, "{denied}");
    assert_eq!(denied["error"]["code"], "capability_denied");
    assert!(denied.get("hits").is_none());
    Ok(())
}

#[test]
fn public_lexical_search_uses_selected_source_time_and_preserves_current_authority() -> TestResult {
    let _serial = crate::test_serial();
    let (session_id, initial) = open_fixture()?;
    let baseline_hits = search(&session_id, "needle")?["hits"].clone();
    let future_tick = GameTick(initial.tick.0.checked_add(1).ok_or("tick exhausted")?);
    let session = crate::server::resolve_session(Some(session_id.clone()))?;
    let earlier = {
        let mut guard = session.lock().map_err(|_| "session poisoned")?;
        let mut snapshot = guard.adapter.snapshot().clone();
        let entity = snapshot
            .graph
            .entities
            .get_mut(&EntityId::new(SEARCH_ENTITY))
            .ok_or("search entity missing")?;
        entity.fields.insert(
            "futurelegacyfield".to_owned(),
            Fact::known(
                WorldValue::Text("needle futurelegacymarker".to_owned()),
                future_tick,
                FactSource::Replay,
                Digest32::ZERO,
            ),
        );
        entity.fields.insert(
            "futureexplicitfield".to_owned(),
            Fact::with_presence(
                FactPresence::Known(WorldValue::Text("futureexplicitmarker".to_owned())),
                future_tick,
                FactSource::Replay,
                Digest32::ZERO,
            ),
        );
        let event = WorldEvent {
            id: EventId::new(96_103),
            tick: future_tick,
            kind: WorldEventKind::Announcement,
            subject: Some(entity.id),
            summary: "needle futureeventmarker".to_owned(),
            fields: BTreeMap::from([(
                "futureeventfield".to_owned(),
                WorldValue::Text("futureeventpayload".to_owned()),
            )]),
        };
        snapshot.graph.events.insert(event.id, event);
        snapshot.cursor = snapshot.cursor.checked_next().ok_or("cursor exhausted")?;
        snapshot.refresh_hash();
        guard.adapter.inject_snapshot(snapshot.clone())?;
        guard.history.record(&snapshot);
        snapshot
    };
    let earlier_anchor = crate::observation_projection::anchor_json(&earlier.anchor());
    let future_markers = [
        "futurelegacyfield",
        "futurelegacymarker",
        "futureexplicitfield",
        "futureexplicitmarker",
        "futureeventmarker",
        "futureeventfield",
        "futureeventpayload",
    ];
    for marker in future_markers {
        let result = search(&session_id, marker)?;
        assert_eq!(result["ok"], true, "{result}");
        assert_eq!(result["hits"], json!([]), "{result}");
        assert_eq!(result["anchor"], earlier_anchor);
        assert_eq!(result["agent_turn"]["anchor"], earlier_anchor);
        assert_eq!(
            result["agent_turn"]["coverage"]["absence_proof_scope"],
            json!([])
        );
    }
    assert_eq!(search(&session_id, "needle")?["hits"], baseline_hits);

    let later = {
        let mut guard = session.lock().map_err(|_| "session poisoned")?;
        assert_eq!(guard.adapter.snapshot(), &earlier);
        let mut snapshot = earlier.clone();
        snapshot.tick = future_tick;
        snapshot.cursor = snapshot.cursor.checked_next().ok_or("cursor exhausted")?;
        snapshot.refresh_hash();
        guard.adapter.inject_snapshot(snapshot.clone())?;
        snapshot
    };
    for marker in future_markers {
        let result = search(&session_id, marker)?;
        assert_eq!(result["ok"], true, "{result}");
        assert_eq!(result["returned"], 1, "{result}");
    }

    // A later current world must not make a retained earlier source eligible
    // for facts or reports that were still in that source's future.
    let historical_mode = |text| {
        json!({"mode":"search","text":text,"limit":5,"at":earlier.state_hash.to_hex()}).to_string()
    };
    for marker in future_markers {
        let result = parsed(&fortress_query(
            Some(session_id.clone()),
            Some(historical_mode(marker)),
        ))?;
        assert_eq!(result["ok"], true, "{result}");
        assert_eq!(result["hits"], json!([]), "{result}");
        assert_eq!(result["historical"], true);
        assert_eq!(result["anchor"], earlier_anchor);
        assert_eq!(
            result["current_anchor"],
            crate::observation_projection::anchor_json(&later.anchor())
        );
    }
    let historical_visible = parsed(&fortress_query(
        Some(session_id.clone()),
        Some(historical_mode("needle")),
    ))?;
    assert_eq!(historical_visible["ok"], true, "{historical_visible}");
    assert_eq!(historical_visible["hits"], baseline_hits);
    {
        let mut guard = session.lock().map_err(|_| "session poisoned")?;
        assert_eq!(guard.adapter.snapshot(), &later);
        guard
            .grants
            .retain(|grant| grant.capability != Capability::Query);
    }
    let denied = parsed(&fortress_query(
        Some(session_id),
        Some(historical_mode("needle")),
    ))?;
    assert_eq!(denied["ok"], false, "{denied}");
    assert_eq!(denied["error"]["code"], "capability_denied");
    assert!(denied.get("hits").is_none());
    Ok(())
}

#[test]
fn public_lexical_pages_bind_ranked_results_to_the_original_authorized_source() -> TestResult {
    let _serial = crate::test_serial();
    let (session_id, initial) = open_fixture()?;
    let session = crate::server::resolve_session(Some(session_id.clone()))?;
    let before = {
        let mut guard = session.lock().map_err(|_| "session poisoned")?;
        let mut snapshot = initial;
        for id in [1, 2, 3] {
            let event = WorldEvent {
                id: EventId::new(id),
                tick: snapshot.tick,
                kind: WorldEventKind::Announcement,
                subject: None,
                summary: "named historical report".to_owned(),
                fields: BTreeMap::new(),
            };
            snapshot.graph.events.insert(event.id, event);
        }
        snapshot.cursor = snapshot.cursor.checked_next().ok_or("cursor exhausted")?;
        snapshot.refresh_hash();
        guard.adapter.inject_snapshot(snapshot.clone())?;
        snapshot
    };
    let page = |request: &Value| {
        parsed(&fortress_query(
            Some(session_id.clone()),
            Some(request.to_string()),
        ))
    };
    let first = page(&json!({"mode":"search","text":"historical","limit":1}))?;
    assert_eq!(first["ok"], true, "{first}");
    assert_eq!(first["matched"], 3);
    assert_eq!(first["offset"], 0);
    assert_eq!(first["hits"][0]["event_id"], "1");
    assert_eq!(first["hits"][0]["event_tick"], before.tick.0);
    assert_eq!(first["hits"][0]["matched_terms"], json!(["historical"]));
    assert_eq!(first["agent_turn"]["continuity"]["status"], "partial");
    let mut next = first["continuation"].clone();
    assert_eq!(next["at"], before.state_hash.to_hex());
    next["limit"] = json!(10);
    let after = {
        let mut guard = session.lock().map_err(|_| "session poisoned")?;
        let mut snapshot = before.clone();
        snapshot.graph.events.clear();
        snapshot.cursor = snapshot.cursor.checked_next().ok_or("cursor exhausted")?;
        snapshot.refresh_hash();
        guard.adapter.inject_snapshot(snapshot.clone())?;
        snapshot
    };
    let mut wrong = next.clone();
    wrong["at"] = json!(after.state_hash.to_hex());
    assert_eq!(page(&wrong)?["error"]["code"], "stale_anchor");
    wrong = next.clone();
    wrong["text"] = json!("report");
    assert_eq!(page(&wrong)?["error"]["code"], "stale_anchor");
    let last = page(&next)?;
    assert_eq!(last["ok"], true, "{last}");
    assert_eq!(last["offset"], 1);
    assert_eq!(last["returned"], 2);
    assert_eq!(last["hits"][0]["event_id"], "2");
    assert_eq!(last["hits"][1]["event_id"], "3");
    assert_eq!(last["continuation"], Value::Null);
    assert_eq!(last["truncated"], false);
    assert_eq!(last["eligible_as_mutation_evidence"], false);
    assert_eq!(last["agent_turn"]["continuity"]["status"], "stale");
    assert_eq!(last["epistemic_state"], "certified_derived");
    assert_eq!(
        last["agent_turn"]["coverage"]["absence_proof_scope"],
        json!([])
    );
    session
        .lock()
        .map_err(|_| "session poisoned")?
        .grants
        .retain(|grant| grant.capability != Capability::Query);
    let denied = page(&next)?;
    assert_eq!(denied["error"]["code"], "capability_denied");
    assert!(denied.get("hits").is_none());
    Ok(())
}

#[test]
fn public_search_retains_event_corpus_and_rejects_cross_corpus_cursors() -> TestResult {
    let _serial = crate::test_serial();
    let (session_id, mut source) = open_fixture()?;
    let session = crate::server::resolve_session(Some(session_id.clone()))?;
    for id in 1..=3 {
        let event = WorldEvent {
            id: EventId::new(id),
            tick: source.tick,
            kind: if id == 3 {
                WorldEventKind::JobChanged
            } else {
                WorldEventKind::Announcement
            },
            subject: None,
            summary: "Needle report".to_owned(),
            fields: BTreeMap::new(),
        };
        source.graph.events.insert(event.id, event);
    }
    source.cursor = source.cursor.checked_next().ok_or("cursor exhausted")?;
    source.refresh_hash();
    session
        .lock()
        .map_err(|_| "session poisoned")?
        .adapter
        .inject_snapshot(source.clone())?;
    let query = |request: &Value| {
        parsed(&fortress_query(
            Some(session_id.clone()),
            Some(request.to_string()),
        ))
    };
    let corpus = json!({"domain":"events","kind":"announcement","from_tick":source.tick.0});
    let first = query(&json!({"mode":"search","text":"needle","corpus":corpus,"limit":1}))?;
    assert_eq!(first["ok"], true, "{first}");
    assert_eq!(first["matched"], 2);
    assert_eq!(first["indexed_documents"], 2);
    assert_eq!(first["hits"][0]["event_id"], "1");
    let next = &first["continuation"];
    assert_eq!(next["corpus"], corpus);
    assert_eq!(next["at"], source.state_hash.to_hex());
    let second = query(next)?;
    assert_eq!(second["hits"][0]["event_id"], "2");
    assert_eq!(second["eligible_as_mutation_evidence"], false);
    assert_eq!(
        second["observation_coverage"]["absence_proof_scope"],
        json!([])
    );
    let entities = json!({"domain":"entities","kind":"searchsubject"});
    let mut changed = next.clone();
    changed["corpus"] = entities.clone();
    assert_eq!(query(&changed)?["error"]["code"], "stale_anchor");
    let selected = query(&json!({"mode":"search","text":"needle","corpus":entities}))?;
    assert_eq!(selected["hits"][0]["entity_id"], SEARCH_ENTITY.to_string());
    assert_eq!(selected["indexed_documents"], 1);
    let invalid = query(
        &json!({"mode":"search","text":"needle","corpus":{"domain":"entities","from_tick":0}}),
    )?;
    assert_eq!(invalid["error"]["code"], "invalid_request");
    Ok(())
}

#[test]
fn public_ranked_corpus_pages_fit_complete_turns_and_resume_exact_history() -> TestResult {
    let _serial = crate::test_serial();
    let (session_id, _) = open_fixture()?;
    let owner = crate::server::resolve_session(Some(session_id.clone()))?;
    let original = {
        let mut guard = owner.lock().map_err(|_| "session poisoned")?;
        let mut source = guard.adapter.snapshot().clone();
        for id in 1..=32 {
            let id = EntityId::new(id);
            source.graph.entities.insert(
                id,
                EntityRecord {
                    id,
                    kind: EntityKind::Unit,
                    generation: 1,
                    revision: 1,
                    label: format!(
                        "Needle citizen {id} with recorded context {}",
                        "careful ".repeat(12)
                    ),
                    fields: BTreeMap::new(),
                },
            );
        }
        source.refresh_hash();
        guard.adapter.inject_snapshot(source.clone())?;
        source
    };
    let base = json!({"mode":"search","text":"needle","corpus":{"domain":"entities","kind":"unit"},"limit":1});
    // Publish initial orientation before measuring a steady one-hit packet.
    let warmup = parsed(&fortress_query(Some(session_id.clone()), Some(base.to_string())))?;
    assert_eq!(warmup["ok"], true, "{warmup}");
    let first_raw = fortress_query(Some(session_id.clone()), Some(base.to_string()));
    let first = parsed(&first_raw)?;
    assert_eq!(first["ok"], true, "{first}");
    assert_eq!(first["returned"], 1);
    let tokens = u32::try_from((first_raw.len() + 256).div_ceil(4))?;
    owner
        .lock()
        .map_err(|_| "session poisoned")?
        .budget
        .max_output_tokens = tokens;
    let mut selected = base;
    selected["limit"] = json!(32);
    let mut hits = Vec::new();
    let mut pages = 0;
    loop {
        let raw = fortress_query(Some(session_id.clone()), Some(selected.to_string()));
        let result = parsed(&raw)?;
        assert_eq!(result["ok"], true, "{result}");
        assert!(raw.len() <= tokens as usize * 4);
        assert_eq!(result["matched"], 32);
        let rows = result["hits"].as_array().ok_or("hits missing")?;
        assert!(!rows.is_empty());
        if pages == 0 {
            assert!(
                rows.len() < 32,
                "large requested pages must shrink before publication"
            );
        } else {
            assert_eq!(result["historical"], true);
            assert_eq!(result["agent_turn"]["continuity"]["status"], "stale");
        }
        assert_eq!(
            result["anchor"],
            crate::observation_projection::anchor_json(&original.anchor())
        );
        hits.extend(
            rows.iter()
                .map(|row| {
                    row["entity_id"]
                        .as_str()
                        .ok_or("id missing")
                        .and_then(|id| id.parse::<u64>().map_err(|_| "invalid id"))
                })
                .collect::<std::result::Result<Vec<_>, _>>()?,
        );
        pages += 1;
        assert!(pages <= 32);
        if result["continuation"].is_null() {
            break;
        }
        selected = result["continuation"].clone();
        assert_eq!(selected["at"], original.state_hash.to_hex());
        assert_eq!(
            selected["corpus"],
            json!({"domain":"entities","kind":"unit"})
        );
        if pages == 1 {
            let mut guard = owner.lock().map_err(|_| "session poisoned")?;
            let mut newer = guard.adapter.snapshot().clone();
            newer.tick = GameTick(newer.tick.0 + 5);
            newer.cursor = newer.cursor.checked_next().ok_or("cursor exhausted")?;
            newer
                .graph
                .entities
                .get_mut(&EntityId::new(1))
                .ok_or("entity missing")?
                .label = "changed after retained source".into();
            newer.refresh_hash();
            guard.adapter.inject_snapshot(newer)?;
        }
    }
    let expected = dfmcp_world::search::search_snapshot_corpus_page(
        &original,
        dfmcp_core::SessionId::NIL,
        "needle",
        32,
        None,
        dfmcp_world::search::SearchCorpus::Entities { kind: Some("unit") },
    )?
    .hits
    .into_iter()
    .filter_map(|hit| hit.entity_id.map(|id| id.get()))
    .collect::<Vec<_>>();
    assert_eq!(hits, expected);
    {
        let mut guard = owner.lock().map_err(|_| "session poisoned")?;
        let grant = guard
            .grants
            .iter_mut()
            .find(|grant| grant.capability == Capability::Query)
            .ok_or("query grant missing")?;
        grant.expires_at_tick = Some(original.tick);
    }
    let refused = parsed(&fortress_query(
        Some(session_id),
        Some(selected.to_string()),
    ))?;
    assert_eq!(refused["ok"], false);
    assert_eq!(refused["error"]["code"], "capability_denied");
    assert!(refused.get("hits").is_none());
    Ok(())
}

#[test]
fn deferred_legacy_search_rechecks_changed_authority_before_any_ranked_page() -> TestResult {
    let _serial = crate::test_serial();
    let (session_id, _) = open_fixture()?;
    let started = std::time::Instant::now();
    let crate::server::QueryPublication::Projected { query, .. } =
        crate::server::fortress_query_publication(
            Some(session_id.clone()),
            Some(json!({"mode":"search","text":"needle","limit":5}).to_string()),
            started,
        )
    else {
        return Err("legacy search did not defer complete-packet fitting".into());
    };
    let owner = crate::server::resolve_session(Some(session_id))?;
    owner
        .lock()
        .map_err(|_| "session poisoned")?
        .grants
        .retain(|grant| grant.capability != Capability::Query);
    let calls = std::cell::Cell::new(0);
    let result = query.execute(started, &|_| {
        calls.set(calls.get() + 1);
        Ok(true)
    });
    assert_eq!(result["ok"], false);
    assert_eq!(result["mode"], "search");
    assert_eq!(result["error"]["code"], "capability_denied");
    assert!(result.get("hits").is_none());
    assert_eq!(calls.get(), 0);
    Ok(())
}
