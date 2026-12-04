#![forbid(unsafe_code)]

//! Integration tests for the in-memory lexical search contract prototype.

use std::collections::BTreeMap;

use dfmcp_core::{Digest32, EntityId, EventId, FortressId, GameTick, ObservationCursor};
use dfmcp_world::search::FrankenSearchEngine;
use dfmcp_world::{
    EntityKind, EntityRecord, Fact, FactPresence, FactSource, Value, WorldEvent, WorldEventKind,
    WorldGraph, WorldSnapshot,
};

#[test]
fn test_in_memory_lexical_snapshot_indexing() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = FrankenSearchEngine::new();
    let mut graph = WorldGraph::default();

    let mut fields = BTreeMap::new();
    fields.insert(
        "thought".to_owned(),
        Fact::known(
            Value::Text(
                "felt terrified after encountering a giant spider in the deep caverns".to_owned(),
            ),
            GameTick(100),
            FactSource::Derived("mood_scanner".to_owned()),
            Digest32::ZERO,
        ),
    );

    let dwarf = EntityRecord {
        id: EntityId::new(10),
        kind: EntityKind::Unit,
        generation: 1,
        revision: 1,
        label: "Urist".to_owned(),
        fields,
    };

    graph.entities.insert(EntityId::new(10), dwarf);

    let snapshot = WorldSnapshot::new(
        FortressId::new(1),
        GameTick(100),
        ObservationCursor::ORIGIN,
        true,
        graph,
    );

    engine.index_snapshot(&snapshot)?;

    let results = engine.search("spider caverns", 5)?;
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].entity_id, Some(EntityId::new(10)));
    Ok(())
}

fn snapshot_with_fields(fields: BTreeMap<String, Fact>) -> WorldSnapshot {
    let entity = EntityRecord {
        id: EntityId::new(10),
        kind: EntityKind::Unit,
        generation: 1,
        revision: 1,
        label: "Urist".to_owned(),
        fields,
    };
    WorldSnapshot::new(
        FortressId::new(1),
        GameTick(100),
        ObservationCursor::ORIGIN,
        true,
        WorldGraph {
            entities: BTreeMap::from([(entity.id, entity)]),
            ..WorldGraph::default()
        },
    )
}

#[test]
fn snapshot_search_excludes_unavailable_values_from_matches_snippets_and_scores()
-> Result<(), Box<dyn std::error::Error>> {
    let baseline = snapshot_with_fields(BTreeMap::new());
    let mut engine = FrankenSearchEngine::new();
    engine.index_snapshot(&baseline)?;
    let baseline_hits = engine.search("Urist", 5)?;
    assert_eq!(baseline_hits.len(), 1);

    for presence in [
        FactPresence::Absent,
        FactPresence::Unknown("withheldmetadata".to_owned()),
        FactPresence::Unsupported("withheldmetadata".to_owned()),
        FactPresence::Omitted("withheldmetadata".to_owned()),
        FactPresence::Redacted("withheldmetadata".to_owned()),
        FactPresence::Stale(baseline.anchor()),
        FactPresence::Known(Value::Text("claimedmarker".to_owned())),
    ] {
        let mut fact =
            Fact::with_presence(presence, GameTick(100), FactSource::Replay, Digest32::ZERO);
        fact.value = Value::Text("retainedmarker".to_owned());
        let snapshot = snapshot_with_fields(BTreeMap::from([("message".to_owned(), fact)]));
        engine.index_snapshot(&snapshot)?;

        for text in [
            "retainedmarker",
            "claimedmarker",
            "withheldmetadata",
            "message",
        ] {
            assert!(
                engine.search(text, 5)?.is_empty(),
                "unavailable field data became searchable: {text}"
            );
        }
        // Hidden bytes must not influence document length, scores or snippets,
        // including when the visible label independently matches the query.
        assert_eq!(engine.search("Urist", 5)?, baseline_hits);
    }
    Ok(())
}

#[test]
fn snapshot_search_excludes_future_facts_without_changing_visible_scores_or_snippets()
-> Result<(), Box<dyn std::error::Error>> {
    let baseline = snapshot_with_fields(BTreeMap::from([
        (
            "prior".to_owned(),
            Fact::known(
                Value::Text("priorvisible".to_owned()),
                GameTick(0),
                FactSource::Replay,
                Digest32::ZERO,
            ),
        ),
        (
            "current".to_owned(),
            Fact::with_presence(
                FactPresence::Known(Value::Text("currentvisible".to_owned())),
                GameTick(100),
                FactSource::Replay,
                Digest32::ZERO,
            ),
        ),
    ]));
    let mut engine = FrankenSearchEngine::new();
    engine.index_snapshot(&baseline)?;
    let baseline_hits = engine.search("Urist priorvisible currentvisible", 5)?;
    assert_eq!(baseline_hits.len(), 1);

    for tick in [GameTick(101), GameTick(u64::MAX)] {
        for explicit in [false, true] {
            let value = Value::Text("Urist priorvisible futurepayloadmarker".to_owned());
            let fact = if explicit {
                Fact::with_presence(
                    FactPresence::Known(value),
                    tick,
                    FactSource::Replay,
                    Digest32::ZERO,
                )
            } else {
                Fact::known(value, tick, FactSource::Replay, Digest32::ZERO)
            };
            let mut snapshot = baseline.clone();
            snapshot
                .graph
                .entities
                .get_mut(&EntityId::new(10))
                .ok_or("fixture entity is missing")?
                .fields
                .insert("futurefieldmarker".to_owned(), fact);
            snapshot.refresh_hash();
            let unchanged_source = snapshot.clone();
            engine.index_snapshot(&snapshot)?;

            for query in ["futurefieldmarker", "futurepayloadmarker"] {
                assert!(engine.search(query, 5)?.is_empty(), "{query}");
            }
            // Excluding only a hit is insufficient: future values must not
            // change the corpus, document length, score or displayed snippet.
            assert_eq!(
                engine.search("Urist priorvisible currentvisible", 5)?,
                baseline_hits
            );
            assert_eq!(snapshot, unchanged_source);
        }
    }
    Ok(())
}

#[test]
fn snapshot_search_excludes_future_events_from_matches_and_corpus_statistics()
-> Result<(), Box<dyn std::error::Error>> {
    let mut baseline = snapshot_with_fields(BTreeMap::new());
    for (id, tick, summary) in [
        (91, GameTick(0), "Urist priorreportmarker"),
        (92, GameTick(100), "Urist currentreportmarker"),
    ] {
        let event = WorldEvent {
            id: EventId::new(id),
            tick,
            kind: WorldEventKind::Announcement,
            subject: None,
            summary: summary.to_owned(),
            fields: BTreeMap::new(),
        };
        baseline.graph.events.insert(event.id, event);
    }
    baseline.refresh_hash();
    let mut engine = FrankenSearchEngine::new();
    engine.index_snapshot(&baseline)?;
    let baseline_hits = engine.search("Urist", 5)?;
    assert_eq!(baseline_hits.len(), 3);

    for tick in [GameTick(101), GameTick(u64::MAX)] {
        let mut snapshot = baseline.clone();
        let event = WorldEvent {
            id: EventId::new(90),
            tick,
            kind: WorldEventKind::Announcement,
            subject: None,
            summary: "Urist futurereportmarker".to_owned(),
            fields: BTreeMap::from([(
                "futureeventfield".to_owned(),
                Value::Text("futureeventpayload".to_owned()),
            )]),
        };
        snapshot.graph.events.insert(event.id, event);
        snapshot.refresh_hash();
        engine.index_snapshot(&snapshot)?;

        for query in [
            "futurereportmarker",
            "futureeventfield",
            "futureeventpayload",
        ] {
            assert!(engine.search(query, 5)?.is_empty(), "{query}");
        }
        assert_eq!(engine.search("Urist", 5)?, baseline_hits);
        for query in ["priorreportmarker", "currentreportmarker"] {
            assert_eq!(engine.search(query, 5)?.len(), 1);
        }
    }
    Ok(())
}

#[test]
fn reindexing_uses_the_selected_source_tick_and_rejects_corrupt_future_data_atomically()
-> Result<(), Box<dyn std::error::Error>> {
    let mut earlier = snapshot_with_fields(BTreeMap::from([(
        "message".to_owned(),
        Fact::known(
            Value::Text("futurefactmarker".to_owned()),
            GameTick(101),
            FactSource::Replay,
            Digest32::ZERO,
        ),
    )]));
    let event = WorldEvent {
        id: EventId::new(91),
        tick: GameTick(101),
        kind: WorldEventKind::Announcement,
        subject: None,
        summary: "futurereportmarker".to_owned(),
        fields: BTreeMap::new(),
    };
    earlier.graph.events.insert(event.id, event);
    earlier.refresh_hash();
    let mut later = earlier.clone();
    later.tick = GameTick(101);
    later.cursor = later.cursor.checked_next().ok_or("cursor exhausted")?;
    later.refresh_hash();
    let mut engine = FrankenSearchEngine::new();

    for source in [&earlier, &later, &earlier] {
        engine.index_snapshot(source)?;
        let expected = usize::from(source.tick == GameTick(101));
        for query in ["futurefactmarker", "futurereportmarker"] {
            assert_eq!(engine.search(query, 5)?.len(), expected, "{query}");
        }
    }

    let before = engine.search("Urist", 5)?;
    let mut corrupt = earlier.clone();
    corrupt
        .graph
        .events
        .get_mut(&EventId::new(91))
        .ok_or("fixture event is missing")?
        .summary = "tampered future report".to_owned();
    // Source validation still covers excluded bytes and must not publish a
    // partially rebuilt index when the future-only change breaks its hash.
    let refused = engine.index_snapshot(&corrupt);
    assert_eq!(
        refused.err().ok_or("corrupt source was admitted")?.code,
        dfmcp_core::ErrorCode::InternalInvariantViolation
    );
    assert_eq!(engine.search("Urist", 5)?, before);
    assert!(engine.search("tampered", 5)?.is_empty());
    Ok(())
}

#[test]
fn snapshot_search_keeps_legacy_and_explicit_known_values_and_retained_events()
-> Result<(), Box<dyn std::error::Error>> {
    let mut snapshot = snapshot_with_fields(BTreeMap::from([
        (
            "legacy".to_owned(),
            Fact::known(
                Value::Text("agatemarker".to_owned()),
                GameTick(100),
                FactSource::Replay,
                Digest32::ZERO,
            ),
        ),
        (
            "explicit".to_owned(),
            Fact::with_presence(
                FactPresence::Known(Value::Text("hematitemarker".to_owned())),
                GameTick(100),
                FactSource::Replay,
                Digest32::ZERO,
            ),
        ),
    ]));
    let event = WorldEvent {
        id: EventId::new(91),
        tick: GameTick(100),
        kind: WorldEventKind::Announcement,
        subject: None,
        summary: "Retained report".to_owned(),
        fields: BTreeMap::from([("message".to_owned(), Value::Text("eventmarker".to_owned()))]),
    };
    snapshot.graph.events.insert(event.id, event);
    snapshot.refresh_hash();

    let mut engine = FrankenSearchEngine::new();
    engine.index_snapshot(&snapshot)?;
    for text in ["agatemarker", "hematitemarker"] {
        let hits = engine.search(text, 5)?;
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].entity_id, Some(EntityId::new(10)));
        assert_eq!(hits[0].event_id, None);
        assert!(hits[0].snippet.contains(text));
    }
    let events = engine.search("eventmarker", 5)?;
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].entity_id, None);
    assert_eq!(events[0].event_id, Some(EventId::new(91)));
    Ok(())
}

#[test]
fn snapshot_search_finds_builtin_and_custom_kinds_with_stable_identity_ties()
-> Result<(), Box<dyn std::error::Error>> {
    let record = |id, kind| EntityRecord {
        id: EntityId::new(id),
        generation: 1,
        revision: 1,
        kind,
        label: "Record".to_owned(),
        fields: BTreeMap::new(),
    };
    let mut snapshot = snapshot_with_fields(BTreeMap::new());
    snapshot.graph.entities.clear();
    // Reverse insertion order must not affect equal-score canonical ties.
    for entity in [
        record(42, EntityKind::Building),
        record(17, EntityKind::Building),
        record(90, EntityKind::Other("special_archive".to_owned())),
    ] {
        snapshot.graph.entities.insert(entity.id, entity);
    }
    snapshot.refresh_hash();

    let mut engine = FrankenSearchEngine::new();
    engine.index_snapshot(&snapshot)?;
    let hits = engine.search("building", 5)?;
    assert_eq!(
        hits.iter().map(|hit| hit.entity_id).collect::<Vec<_>>(),
        vec![Some(EntityId::new(17)), Some(EntityId::new(42))]
    );
    assert_eq!(hits[0].score_micros, hits[1].score_micros);
    let custom = engine.search("special archive", 5)?;
    assert_eq!(custom.len(), 1);
    assert_eq!(custom[0].entity_id, Some(EntityId::new(90)));
    engine.index_snapshot(&snapshot)?;
    assert_eq!(engine.search("building", 5)?, hits);
    Ok(())
}

#[test]
fn rebuilding_search_withdraws_newly_unavailable_values() -> Result<(), Box<dyn std::error::Error>>
{
    let mut snapshot = snapshot_with_fields(BTreeMap::from([(
        "message".to_owned(),
        Fact::known(
            Value::Text("withdrawnmarker".to_owned()),
            GameTick(100),
            FactSource::Replay,
            Digest32::ZERO,
        ),
    )]));
    let mut engine = FrankenSearchEngine::new();
    engine.index_snapshot(&snapshot)?;
    assert_eq!(engine.search("withdrawnmarker", 5)?.len(), 1);

    let entity = snapshot
        .graph
        .entities
        .get_mut(&EntityId::new(10))
        .ok_or("fixture entity is missing")?;
    entity
        .fields
        .get_mut("message")
        .ok_or("fixture field is missing")?
        .presence = Some(FactPresence::Redacted("policy/2".to_owned()));
    entity.revision += 1;
    snapshot.cursor = snapshot.cursor.checked_next().ok_or("cursor exhausted")?;
    snapshot.refresh_hash();

    engine.index_snapshot(&snapshot)?;
    assert!(engine.search("withdrawnmarker", 5)?.is_empty());
    let visible = engine.search("Urist", 5)?;
    assert_eq!(visible.len(), 1);
    assert!(!visible[0].snippet.contains("withdrawnmarker"));
    Ok(())
}

#[test]
fn long_announcement_titles_preserve_suffix_matches_and_identity_ties()
-> Result<(), Box<dyn std::error::Error>> {
    let mut snapshot = snapshot_with_fields(BTreeMap::new());
    let summary = format!("{}buriedmarker", "routine report ".repeat(30));
    assert!(summary.len() > 256);
    for id in [92, 91] {
        let event = WorldEvent {
            id: EventId::new(id),
            tick: snapshot.tick,
            kind: WorldEventKind::Announcement,
            subject: None,
            summary: summary.clone(),
            fields: BTreeMap::new(),
        };
        snapshot.graph.events.insert(event.id, event);
    }
    snapshot.refresh_hash();

    let mut engine = FrankenSearchEngine::new();
    engine.index_snapshot(&snapshot)?;
    let hits = engine.search("buriedmarker", 5)?;
    assert_eq!(
        hits.iter().map(|hit| hit.event_id).collect::<Vec<_>>(),
        vec![Some(EventId::new(91)), Some(EventId::new(92))]
    );
    assert_eq!(hits[0].score_micros, hits[1].score_micros);
    for hit in &hits {
        assert_eq!(hit.entity_id, None);
        assert!(hit.title.len() <= 256);
        assert!(hit.title.ends_with("..."));
        assert!(!hit.title.contains("buriedmarker"));
        assert!(hit.matched_terms.contains(&"buriedmarker".to_owned()));
    }
    let unrelated = engine.search("Urist", 5)?;
    assert_eq!(unrelated.len(), 1);
    assert_eq!(unrelated[0].entity_id, Some(EntityId::new(10)));
    engine.index_snapshot(&snapshot)?;
    assert_eq!(engine.search("buriedmarker", 5)?, hits);
    Ok(())
}

#[test]
fn announcement_display_titles_preserve_exact_bounds_and_utf8()
-> Result<(), Box<dyn std::error::Error>> {
    for (summary, expected_title, query) in [
        ("a".repeat(256), "a".repeat(256), "a".repeat(256)),
        (
            format!("{}🪨 suffixmarker", "岩".repeat(85)),
            format!("{}...", "岩".repeat(84)),
            "suffixmarker".to_owned(),
        ),
    ] {
        let mut snapshot = snapshot_with_fields(BTreeMap::new());
        let event = WorldEvent {
            id: EventId::new(91),
            tick: snapshot.tick,
            kind: WorldEventKind::Announcement,
            subject: None,
            summary,
            fields: BTreeMap::new(),
        };
        snapshot.graph.events.insert(event.id, event);
        snapshot.refresh_hash();
        let mut engine = FrankenSearchEngine::new();
        engine.index_snapshot(&snapshot)?;
        let hits = engine.search(&query, 5)?;
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].event_id, Some(EventId::new(91)));
        assert_eq!(hits[0].title, expected_title);
        assert!(hits[0].title.len() <= 256);
    }
    Ok(())
}

#[test]
fn direct_document_title_and_body_limits_remain_atomic() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = FrankenSearchEngine::new();
    engine.index_document(
        Some(EntityId::new(10)),
        None,
        "retained".to_owned(),
        "beforemarker".to_owned(),
    )?;
    let before = engine.search("beforemarker", 5)?;
    for (title, body) in [
        ("a".repeat(257), "latermarker".to_owned()),
        ("valid".to_owned(), "x".repeat(65_537)),
    ] {
        let refused = engine.index_document(None, Some(EventId::new(91)), title, body);
        assert_eq!(
            refused.err().ok_or("oversized document was admitted")?.code,
            dfmcp_core::ErrorCode::BudgetExceeded
        );
        assert_eq!(engine.search("beforemarker", 5)?, before);
        assert!(engine.search("latermarker", 5)?.is_empty());
    }
    let mut oversized = snapshot_with_fields(BTreeMap::new());
    let event = WorldEvent {
        id: EventId::new(91),
        tick: oversized.tick,
        kind: WorldEventKind::Announcement,
        subject: None,
        summary: "x".repeat(65_537),
        fields: BTreeMap::new(),
    };
    oversized.graph.events.insert(event.id, event);
    oversized.refresh_hash();
    let refused = engine.index_snapshot(&oversized);
    assert_eq!(
        refused
            .err()
            .ok_or("oversized snapshot body was admitted")?
            .code,
        dfmcp_core::ErrorCode::BudgetExceeded
    );
    assert_eq!(engine.search("beforemarker", 5)?, before);
    Ok(())
}

#[test]
fn paged_snapshot_search_keeps_baseline_order_and_reads_beyond_one_result_limit()
-> Result<(), Box<dyn std::error::Error>> {
    use dfmcp_core::{ErrorCode, SessionId};
    use dfmcp_world::search::search_snapshot_page;

    let mut snapshot = snapshot_with_fields(BTreeMap::new());
    for id in (1..=1040).rev() {
        let event = WorldEvent {
            id: EventId::new(id),
            tick: snapshot.tick,
            kind: WorldEventKind::Announcement,
            subject: None,
            summary: "Urist arrives".to_owned(),
            fields: BTreeMap::new(),
        };
        snapshot.graph.events.insert(event.id, event);
    }
    snapshot.refresh_hash();
    let session = SessionId::new(274);
    let mut engine = FrankenSearchEngine::new();
    engine.index_snapshot(&snapshot)?;
    let baseline = engine.search("Urist", 1024)?;
    let duplicates = search_snapshot_page(&snapshot, session, "Urist urist", 10, None)?;
    for (single, repeated) in baseline.iter().zip(&duplicates.hits) {
        assert_eq!(single.event_id, repeated.event_id);
        assert_eq!(single.entity_id, repeated.entity_id);
        assert_eq!(single.score_micros * 2, repeated.score_micros);
        assert_eq!(single.matched_terms, repeated.matched_terms);
    }
    let first = search_snapshot_page(&snapshot, session, "Urist", 1024, None)?;
    assert_eq!(first.hits, baseline);
    assert_eq!(first.matched, 1041);
    let cursor = first.continuation.as_deref().ok_or("missing next page")?;
    let last = search_snapshot_page(&snapshot, session, "Urist", 32, Some(cursor))?;
    assert_eq!(last.offset, 1024);
    assert_eq!(last.hits.len(), 17);
    assert_eq!(last.continuation, None);
    let events: Vec<_> = first
        .hits
        .iter()
        .chain(&last.hits)
        .filter_map(|hit| hit.event_id)
        .collect();
    assert_eq!(events, (1..=1040).map(EventId::new).collect::<Vec<_>>());
    assert_eq!(
        search_snapshot_page(&snapshot, session, "arrives", 32, Some(cursor))
            .unwrap_err()
            .code,
        ErrorCode::StaleAnchor
    );
    assert_eq!(
        search_snapshot_page(&snapshot, SessionId::new(275), "Urist", 32, Some(cursor))
            .unwrap_err()
            .code,
        ErrorCode::StaleAnchor
    );
    let tampered = cursor.replacen(":1024:", ":1023:", 1);
    assert_eq!(
        search_snapshot_page(&snapshot, session, "Urist", 32, Some(&tampered))
            .unwrap_err()
            .code,
        ErrorCode::StaleAnchor
    );
    snapshot.tick.0 += 1;
    snapshot.refresh_hash();
    assert_eq!(
        search_snapshot_page(&snapshot, session, "Urist", 32, Some(cursor))
            .unwrap_err()
            .code,
        ErrorCode::StaleAnchor
    );
    Ok(())
}

#[test]
fn scoped_search_ranks_only_the_selected_documents_and_binds_the_page_to_them()
-> Result<(), Box<dyn std::error::Error>> {
    use dfmcp_core::{ErrorCode, SessionId};
    use dfmcp_world::search::{SearchCorpus, search_snapshot_corpus_page};

    let mut snapshot = snapshot_with_fields(BTreeMap::new());
    for (id, tick, kind) in [
        (1, 1, WorldEventKind::Announcement),
        (2, 98, WorldEventKind::Announcement),
        (3, 100, WorldEventKind::Announcement),
        (4, 99, WorldEventKind::JobChanged),
        (5, 101, WorldEventKind::Announcement),
    ] {
        let event = WorldEvent {
            id: EventId::new(id),
            tick: GameTick(tick),
            kind,
            subject: None,
            summary: "Urist arrives".to_owned(),
            fields: BTreeMap::new(),
        };
        snapshot.graph.events.insert(event.id, event);
    }
    snapshot.refresh_hash();
    let window = SearchCorpus::Events {
        kind: Some("announcement"),
        from_tick: Some(98),
        through_tick: Some(100),
    };
    let page = |corpus, cursor: Option<&str>| {
        search_snapshot_corpus_page(&snapshot, SessionId::new(7), "Urist", 1, cursor, corpus)
    };
    let first = page(window, None)?;
    assert_eq!((first.indexed_documents, first.matched), (2, 2));
    let cursor = first.continuation.as_deref().ok_or("missing cursor")?;
    let last = page(window, Some(cursor))?;
    assert!(last.continuation.is_none());

    // Independently rank the two selected documents. Post-ranking filters
    // would leak the excluded documents into length normalization and IDF.
    let mut selected = snapshot.clone();
    selected.graph.entities.clear();
    selected
        .graph
        .events
        .retain(|id, _| [2, 3].contains(&id.get()));
    selected.refresh_hash();
    let mut reference = FrankenSearchEngine::new();
    reference.index_snapshot(&selected)?;
    assert_eq!(
        [first.hits, last.hits].concat(),
        reference.search("Urist", 10)?
    );
    for changed in [
        SearchCorpus::All,
        SearchCorpus::Entities { kind: Some("unit") },
        SearchCorpus::Events {
            kind: None,
            from_tick: Some(98),
            through_tick: None,
        },
        SearchCorpus::Events {
            kind: Some("announcement"),
            from_tick: Some(97),
            through_tick: None,
        },
    ] {
        assert_eq!(
            page(changed, Some(cursor)).unwrap_err().code,
            ErrorCode::StaleAnchor
        );
    }
    let units = page(SearchCorpus::Entities { kind: Some("unit") }, None)?;
    assert_eq!(units.indexed_documents, 1);
    assert_eq!(units.hits[0].entity_id, Some(EntityId::new(10)));
    assert_eq!(
        page(SearchCorpus::Entities { kind: Some("job") }, None)?.indexed_documents,
        0
    );
    for (first, last) in [(99, 98), (98, 101)] {
        let invalid = SearchCorpus::Events {
            kind: None,
            from_tick: Some(first),
            through_tick: Some(last),
        };
        assert_eq!(
            page(invalid, None).unwrap_err().code,
            ErrorCode::InvalidRequest
        );
    }
    Ok(())
}

fn controlled_search_fixture() -> WorldSnapshot {
    let mut snapshot = snapshot_with_fields(BTreeMap::new());
    snapshot.graph.entities.clear();
    for id in 1..=8 {
        let entity = EntityRecord {
            id: EntityId::new(id),
            kind: EntityKind::Unit,
            generation: 1,
            revision: 1,
            label: format!("Urist {}", "needle ".repeat((id % 3 + 1) as usize)),
            fields: BTreeMap::new(),
        };
        snapshot.graph.entities.insert(entity.id, entity);
    }
    snapshot.refresh_hash();
    snapshot
}

#[test]
fn evaluated_prefixes_keep_exact_ranking_and_cursors_without_revisiting_source()
-> Result<(), Box<dyn std::error::Error>> {
    use dfmcp_core::SessionId;
    use dfmcp_world::search::{SearchCorpus, evaluate_snapshot_search, search_snapshot_page};
    let snapshot = controlled_search_fixture();
    let session = SessionId::new(71);
    let mut checks = 0;
    let evaluated = evaluate_snapshot_search(
        &snapshot,
        session,
        "needle needle",
        8,
        None,
        SearchCorpus::All,
        &mut || {
            checks += 1;
            Ok(())
        },
    )?;
    let completed_checks = checks;
    let all = evaluated.page(8)?;
    assert_eq!(all.matched, 8);
    assert!(all.continuation.is_none());
    for width in 1..=8 {
        let prefix = evaluated.page(width)?;
        let ordinary = search_snapshot_page(&snapshot, session, "needle needle", width, None)?;
        assert_eq!(prefix, ordinary);
        assert_eq!(prefix.hits, all.hits[..width]);
        if let Some(cursor) = prefix.continuation {
            let rest = search_snapshot_page(&snapshot, session, "needle needle", 8, Some(&cursor))?;
            assert_eq!(rest.offset, width);
            assert_eq!(rest.hits, all.hits[width..]);
        }
    }
    assert_eq!(
        checks, completed_checks,
        "prefix projection must not perform search work"
    );
    assert!(evaluated.page(0).is_err());
    // Equal scores still use ascending canonical document identity.
    for pair in all.hits.windows(2) {
        if pair[0].score_micros == pair[1].score_micros {
            assert!(pair[0].entity_id < pair[1].entity_id);
        }
    }
    Ok(())
}

#[test]
fn cancellation_at_every_search_checkpoint_returns_no_partial_ranking()
-> Result<(), Box<dyn std::error::Error>> {
    use dfmcp_core::{DfmcpError, ErrorCode, SessionId};
    use dfmcp_world::search::{SearchCorpus, evaluate_snapshot_search};
    let snapshot = controlled_search_fixture();
    let bytes = snapshot.canonical_bytes();
    let mut count = 0;
    evaluate_snapshot_search(
        &snapshot,
        SessionId::new(72),
        "needle Urist",
        4,
        None,
        SearchCorpus::All,
        &mut || {
            count += 1;
            Ok(())
        },
    )?;
    assert!(
        count > 40,
        "indexing and ranking must remain cooperatively bounded"
    );
    for stop in 1..=count {
        let mut visited = 0;
        let error = evaluate_snapshot_search(
            &snapshot,
            SessionId::new(72),
            "needle Urist",
            4,
            None,
            SearchCorpus::All,
            &mut || {
                visited += 1;
                if visited == stop {
                    Err(DfmcpError::new(
                        ErrorCode::CancellationRequested,
                        "caller cancelled",
                    ))
                } else {
                    Ok(())
                }
            },
        )
        .expect_err("a failing control checkpoint must abort the complete evaluation");
        assert_eq!(error.code, ErrorCode::CancellationRequested);
        assert_eq!(visited, stop);
    }
    assert_eq!(snapshot.canonical_bytes(), bytes);
    Ok(())
}

#[test]
fn cancelled_reindex_keeps_the_original_complete_index() -> Result<(), Box<dyn std::error::Error>> {
    use dfmcp_core::{DfmcpError, ErrorCode};
    let mut engine = FrankenSearchEngine::new();
    engine.index_document(
        Some(EntityId::new(90)),
        None,
        "retained".into(),
        "originalmarker".into(),
    )?;
    let prior = engine.search("originalmarker", 8)?;
    let snapshot = controlled_search_fixture();
    let mut visited = 0;
    let error = engine
        .index_snapshot_with_control(&snapshot, &mut || {
            visited += 1;
            if visited == 40 {
                Err(DfmcpError::new(
                    ErrorCode::BudgetExceeded,
                    "caller work limit",
                ))
            } else {
                Ok(())
            }
        })
        .expect_err("replacement interrupted after indexing began");
    assert_eq!(error.code, ErrorCode::BudgetExceeded);
    assert_eq!(engine.search("originalmarker", 8)?, prior);
    assert!(engine.search("needle", 8)?.is_empty());
    Ok(())
}
