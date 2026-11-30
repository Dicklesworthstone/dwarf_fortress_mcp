#![forbid(unsafe_code)]

//! Deterministic in-memory attention-search prototype.
//!
//! WP-FRK-02 laboratory: provides a fixed-point lexical relevance ranking over
//! fortress thoughts, combat reports, announcements, and runbooks. It is not an
//! integration with FrankenSearch.

use std::collections::BTreeMap;

use dfmcp_core::{DfmcpError, Digest32, EntityId, ErrorCode, EventId, Result, SessionId};

use crate::model::WorldSnapshot;

const MAX_SEARCH_DOCUMENTS: usize = 65_536;
const MAX_SEARCH_TITLE_BYTES: usize = 256;
const MAX_SEARCH_BODY_BYTES: usize = 65_536;
const MAX_SEARCH_INDEX_BYTES: usize = 64 * 1024 * 1024;
const MAX_SEARCH_TOKENS: usize = 4_000_000;
const MAX_SEARCH_QUERY_BYTES: usize = 4_096;
const MAX_SEARCH_RESULTS: usize = 1_024;

/// A ranked match from the deterministic in-memory lexical index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchHit {
    pub entity_id: Option<EntityId>,
    pub event_id: Option<EventId>,
    pub title: String,
    pub snippet: String,
    pub score_micros: u64,
    pub matched_terms: Vec<String>,
}

/// A bounded page of one immutable snapshot's lexical ranking.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapshotSearchPage {
    pub hits: Vec<SearchHit>,
    pub matched: usize,
    /// Documents admitted before text matching and ranking.
    pub indexed_documents: usize,
    pub offset: usize,
    pub continuation: Option<String>,
}

/// Which documents participate in matching *and* rank normalization. Event
/// tick bounds are inclusive and always relative to the selected snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchCorpus<'a> {
    All,
    Entities {
        kind: Option<&'a str>,
    },
    Events {
        kind: Option<&'a str>,
        from_tick: Option<u64>,
        through_tick: Option<u64>,
    },
}

impl SearchCorpus<'_> {
    fn bind(self, identity: &mut Vec<u8>, source_tick: u64) -> Result<()> {
        let kind = match self {
            // Preserve the existing cursor format for the original corpus.
            Self::All => return Ok(()),
            Self::Entities { kind } => {
                identity.push(1);
                kind
            }
            Self::Events {
                kind,
                from_tick,
                through_tick,
            } => {
                let first = from_tick.unwrap_or(0);
                let last = through_tick.unwrap_or(source_tick);
                if first > last || last > source_tick {
                    return Err(DfmcpError::new(
                        ErrorCode::InvalidRequest,
                        "event search window must end by the selected tick and follow its start",
                    ));
                }
                identity.push(2);
                identity.extend_from_slice(&first.to_be_bytes());
                identity.extend_from_slice(&last.to_be_bytes());
                kind
            }
        };
        if kind.is_some_and(|kind| kind.trim().is_empty() || kind.len() > 256) {
            return Err(DfmcpError::new(
                ErrorCode::InvalidRequest,
                "invalid search kind",
            ));
        }
        crate::canonical::put_str(identity, kind.unwrap_or(""));
        Ok(())
    }

    fn includes_entity(self, kind: &str) -> bool {
        match self {
            Self::All => true,
            Self::Entities { kind: selected } => selected.is_none_or(|name| name == kind),
            Self::Events { .. } => false,
        }
    }

    fn includes_event(self, event: &crate::model::WorldEvent) -> bool {
        match self {
            Self::All => true,
            Self::Events {
                kind,
                from_tick,
                through_tick,
            } => {
                kind.is_none_or(|name| name == event.kind.as_str())
                    && from_tick.is_none_or(|tick| event.tick.0 >= tick)
                    && through_tick.is_none_or(|tick| event.tick.0 <= tick)
            }
            Self::Entities { .. } => false,
        }
    }
}

/// Read one page in stable score/identity order. A continuation commits to
/// the session, exact source anchor, ranking policy, query text and offset.
/// A different page width is safe. The caller must authorize every read.
pub fn search_snapshot_page(
    snapshot: &WorldSnapshot,
    session: SessionId,
    query: &str,
    limit: usize,
    continuation: Option<&str>,
) -> Result<SnapshotSearchPage> {
    search_snapshot_corpus_page(
        snapshot,
        session,
        query,
        limit,
        continuation,
        SearchCorpus::All,
    )
}

/// Search a selected corpus. Excluded documents cannot change scores, ties,
/// match counts, or page boundaries. A cursor cannot cross corpus selections.
pub fn search_snapshot_corpus_page(
    snapshot: &WorldSnapshot,
    session: SessionId,
    query: &str,
    limit: usize,
    continuation: Option<&str>,
    corpus: SearchCorpus<'_>,
) -> Result<SnapshotSearchPage> {
    if limit == 0 || limit > MAX_SEARCH_RESULTS || query.len() > MAX_SEARCH_QUERY_BYTES {
        return Err(DfmcpError::new(
            ErrorCode::BudgetExceeded,
            "invalid search page width or query length",
        ));
    }
    let mut identity = Vec::new();
    crate::canonical::put_str(&mut identity, "dfmcp-snapshot-lexical-page/1");
    identity.extend_from_slice(&session.get().to_be_bytes());
    crate::canonical::put_anchor(&mut identity, snapshot.anchor());
    crate::canonical::put_str(&mut identity, query);
    corpus.bind(&mut identity, snapshot.tick.0)?;
    let identity = Digest32::of_bytes(&identity);
    // q1:<u32 offset>:<SHA-256 hex>; reject oversized input before parsing.
    if continuation.is_some_and(|token| token.len() > 78) {
        return Err(DfmcpError::new(
            ErrorCode::BudgetExceeded,
            "search cursor exceeds its byte bound",
        ));
    }
    let offset = continuation
        .map(|token| crate::query_page::decode_cursor(token, identity))
        .transpose()?
        .unwrap_or(0) as usize;
    let mut engine = FrankenSearchEngine::new();
    engine.index_snapshot_corpus(snapshot, corpus)?;
    let (matched, hits) = engine.ranked_page(query, offset, limit)?;
    if offset > 0 && offset >= matched {
        return Err(DfmcpError::new(
            ErrorCode::CursorGap,
            "search continuation points beyond the ranked matches",
        ));
    }
    // The entire admitted index has at most MAX_SEARCH_DOCUMENTS entries.
    let end = offset + hits.len();
    let continuation =
        (end < matched).then(|| crate::query_page::encode_cursor(end as u32, identity));
    Ok(SnapshotSearchPage {
        hits,
        matched,
        indexed_documents: engine.documents_count,
        offset,
        continuation,
    })
}

/// Tokenizes text into lowercase alphanumeric keywords.
fn tokenize(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty() && w.len() > 1)
        .map(|w| w.to_lowercase())
        .collect()
}

/// Titles are bounded display labels, not the searchable event payload.
/// Keep the complete summary in the body and mark any abbreviated title.
fn event_title(summary: &str) -> String {
    if summary.len() <= MAX_SEARCH_TITLE_BYTES {
        return summary.to_owned();
    }
    let mut end = MAX_SEARCH_TITLE_BYTES - 3;
    while !summary.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}...", &summary[..end])
}

/// Fixed-point full-text and attention ranking laboratory.
#[derive(Clone, Debug, Default)]
pub struct FrankenSearchEngine {
    documents_count: usize,
    total_length: usize,
    indexed_bytes: usize,
    doc_lengths: Vec<usize>,
    inverted_index: BTreeMap<String, Vec<(usize, usize)>>, // term -> [(doc_index, frequency)]
    doc_metadata: Vec<(Option<EntityId>, Option<EventId>, String, String)>,
}

impl FrankenSearchEngine {
    #[must_use]
    pub fn new() -> Self {
        Self {
            documents_count: 0,
            total_length: 0,
            indexed_bytes: 0,
            doc_lengths: Vec::new(),
            inverted_index: BTreeMap::new(),
            doc_metadata: Vec::new(),
        }
    }

    /// Index a document into the search engine.
    pub fn index_document(
        &mut self,
        entity_id: Option<EntityId>,
        event_id: Option<EventId>,
        title: String,
        body: String,
    ) -> Result<()> {
        if self.documents_count >= MAX_SEARCH_DOCUMENTS
            || title.len() > MAX_SEARCH_TITLE_BYTES
            || body.len() > MAX_SEARCH_BODY_BYTES
        {
            return Err(DfmcpError::new(
                ErrorCode::BudgetExceeded,
                "search document exceeds its count, title, or body bound",
            ));
        }
        let document_bytes = title.len().checked_add(body.len()).ok_or_else(|| {
            DfmcpError::new(
                ErrorCode::BudgetExceeded,
                "search document byte count overflowed",
            )
        })?;
        let next_indexed_bytes =
            self.indexed_bytes
                .checked_add(document_bytes)
                .ok_or_else(|| {
                    DfmcpError::new(
                        ErrorCode::BudgetExceeded,
                        "search index byte count overflowed",
                    )
                })?;
        if next_indexed_bytes > MAX_SEARCH_INDEX_BYTES {
            return Err(DfmcpError::new(
                ErrorCode::BudgetExceeded,
                "search index reached its explicit byte bound",
            ));
        }
        let doc_idx = self.documents_count;
        let mut terms = tokenize(&title);
        terms.extend(tokenize(&body));
        let len = terms.len();
        let next_total_length = self.total_length.checked_add(len).ok_or_else(|| {
            DfmcpError::new(ErrorCode::BudgetExceeded, "search token count overflowed")
        })?;
        if next_total_length > MAX_SEARCH_TOKENS {
            return Err(DfmcpError::new(
                ErrorCode::BudgetExceeded,
                "search index reached its explicit token bound",
            ));
        }
        let next_documents_count = self.documents_count.checked_add(1).ok_or_else(|| {
            DfmcpError::new(
                ErrorCode::BudgetExceeded,
                "search document count overflowed",
            )
        })?;

        let mut term_freqs: BTreeMap<String, usize> = BTreeMap::new();
        for t in terms {
            *term_freqs.entry(t).or_insert(0) += 1;
        }

        for (term, freq) in term_freqs {
            self.inverted_index
                .entry(term)
                .or_default()
                .push((doc_idx, freq));
        }

        self.doc_lengths.push(len);
        self.total_length = next_total_length;
        self.indexed_bytes = next_indexed_bytes;
        self.documents_count = next_documents_count;
        self.doc_metadata.push((entity_id, event_id, title, body));
        Ok(())
    }

    /// Index eligible entity facts and retained events through the source tick.
    pub fn index_snapshot(&mut self, snapshot: &WorldSnapshot) -> Result<()> {
        self.index_snapshot_corpus(snapshot, SearchCorpus::All)
    }

    fn index_snapshot_corpus(
        &mut self,
        snapshot: &WorldSnapshot,
        corpus: SearchCorpus<'_>,
    ) -> Result<()> {
        if !snapshot.hash_is_valid() {
            return Err(DfmcpError::new(
                ErrorCode::InternalInvariantViolation,
                "cannot index a snapshot with an invalid canonical state hash",
            ));
        }
        if snapshot
            .graph
            .entities
            .len()
            .checked_add(snapshot.graph.events.len())
            .is_none_or(|count| count > MAX_SEARCH_DOCUMENTS)
            || snapshot.canonical_bytes().len() > MAX_SEARCH_INDEX_BYTES
        {
            return Err(DfmcpError::new(
                ErrorCode::BudgetExceeded,
                "snapshot exceeds the in-memory search indexing bounds or has an invalid hash",
            ));
        }
        let mut replacement = Self::new();
        for (id, entity) in snapshot
            .graph
            .entities
            .iter()
            .filter(|(_, entity)| corpus.includes_entity(entity.kind.as_str()))
        {
            // Compatibility values may survive redaction, omission or expiry.
            // Apply the same presence and source-time boundaries as canonical
            // query selection before these bytes can affect ranking or snippets.
            let facts_text: Vec<String> = entity
                .fields
                .iter()
                .filter(|(_, fact)| fact.observed_at <= snapshot.tick)
                .filter_map(|(name, fact)| {
                    fact.known_value().map(|value| format!("{name}: {value:?}"))
                })
                .collect();
            let body = format!(
                "{} {} {}",
                entity.label,
                entity.kind.as_str(),
                facts_text.join(" ")
            );
            replacement.index_document(Some(*id), None, format!("Entity {:?}", id), body)?;
        }

        // Future reports must not enter the corpus at all: even a nonmatching
        // document changes IDF and length normalization for visible hits.
        for event in snapshot
            .graph
            .events
            .values()
            .filter(|event| event.tick <= snapshot.tick && corpus.includes_event(event))
        {
            let fields_text: Vec<String> = event
                .fields
                .iter()
                .map(|(name, val)| format!("{}: {:?}", name, val))
                .collect();
            let body = format!("{} {}", event.summary, fields_text.join(" "));
            replacement.index_document(None, Some(event.id), event_title(&event.summary), body)?;
        }
        *self = replacement;
        Ok(())
    }

    /// Remove every indexed document.
    pub fn clear(&mut self) {
        self.documents_count = 0;
        self.total_length = 0;
        self.indexed_bytes = 0;
        self.doc_lengths.clear();
        self.inverted_index.clear();
        self.doc_metadata.clear();
    }

    /// Query the index using deterministic fixed-point lexical scoring.
    pub fn search(&self, query: &str, limit: usize) -> Result<Vec<SearchHit>> {
        self.ranked_page(query, 0, limit).map(|(_, hits)| hits)
    }

    fn ranked_page(
        &self,
        query: &str,
        offset: usize,
        limit: usize,
    ) -> Result<(usize, Vec<SearchHit>)> {
        if query.len() > MAX_SEARCH_QUERY_BYTES || limit > MAX_SEARCH_RESULTS {
            return Err(DfmcpError::new(
                ErrorCode::BudgetExceeded,
                "search query or result limit exceeds its explicit bound",
            ));
        }
        let query_terms = tokenize(query);
        if query_terms.is_empty() || self.documents_count == 0 {
            return Ok((0, Vec::new()));
        }

        const SCALE: u128 = 1_000_000;
        const K1_MICROS: u128 = 1_200_000;
        const ONE_PLUS_K1_MICROS: u128 = 2_200_000;
        const B_MICROS: u128 = 750_000;

        // A repeated query term retains its score weight but need only scan its
        // posting list once. Keep term strings for the returned page only.
        let mut weights = BTreeMap::new();
        for term in query_terms {
            *weights.entry(term).or_insert(0_u64) += 1;
        }
        let terms: Vec<_> = weights
            .into_iter()
            .filter_map(|(term, weight)| {
                self.inverted_index
                    .get(&term)
                    .map(|postings| (term, weight, postings))
            })
            .collect();
        let mut doc_scores: BTreeMap<usize, u64> = BTreeMap::new();
        for (_, weight, postings) in &terms {
            let document_count = self.documents_count as u128;
            let document_frequency = postings.len() as u128;
            let idf_micros = (document_count + 1).saturating_mul(SCALE) / (document_frequency + 1);

            for &(doc_idx, freq) in postings.iter() {
                let Some(document_length) = self.doc_lengths.get(doc_idx).copied() else {
                    continue;
                };
                let document_length = document_length as u128;
                let frequency = freq as u128;
                let length_ratio_micros = document_length
                    .saturating_mul(document_count)
                    .saturating_mul(SCALE)
                    / (self.total_length.max(1) as u128);
                let length_normalization_micros = (SCALE - B_MICROS)
                    .saturating_add(B_MICROS.saturating_mul(length_ratio_micros) / SCALE);
                let denominator_micros = frequency
                    .saturating_mul(SCALE)
                    .saturating_add(K1_MICROS.saturating_mul(length_normalization_micros) / SCALE);
                let term_frequency_micros = frequency
                    .saturating_mul(ONE_PLUS_K1_MICROS)
                    .saturating_mul(SCALE)
                    / denominator_micros.max(1);
                let term_score = idf_micros.saturating_mul(term_frequency_micros) / SCALE;
                let term_score = match u64::try_from(term_score) {
                    Ok(value) => value,
                    Err(_) => u64::MAX,
                };
                let score = doc_scores.entry(doc_idx).or_default();
                *score = score.saturating_add(term_score.saturating_mul(*weight));
            }
        }

        let mut ranked: Vec<_> = doc_scores.into_iter().collect();

        // Sort by score desc, then doc_idx asc for deterministic tie-breaking
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

        let matched = ranked.len();
        let hits = ranked
            .into_iter()
            .skip(offset)
            .take(limit)
            .filter_map(|(doc_idx, score)| {
                // Posting lists are appended in increasing document index order.
                let matched_terms = terms
                    .iter()
                    .filter(|(_, _, postings)| {
                        postings
                            .binary_search_by_key(&doc_idx, |&(id, _)| id)
                            .is_ok()
                    })
                    .map(|(term, _, _)| term.clone())
                    .collect();
                let (entity_id, event_id, title, body) = self.doc_metadata.get(doc_idx)?;
                let snippet = if body.len() > 120 {
                    let boundary = body
                        .char_indices()
                        .map(|(index, _)| index)
                        .take_while(|index| *index <= 120)
                        .fold(0, |_, index| index);
                    format!("{}...", &body[..boundary])
                } else {
                    body.clone()
                };
                Some(SearchHit {
                    entity_id: *entity_id,
                    event_id: *event_id,
                    title: title.clone(),
                    snippet,
                    score_micros: score,
                    matched_terms,
                })
            })
            .collect();
        Ok((matched, hits))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bm25_search_ranking() -> Result<()> {
        let mut engine = FrankenSearchEngine::new();

        engine.index_document(
            Some(EntityId::new(1)),
            None,
            "Urist McDwarf".to_owned(),
            "Legendary Miner felt angry after seeing a goblin corpse in the cavern".to_owned(),
        )?;

        engine.index_document(
            Some(EntityId::new(2)),
            None,
            "Zon Armorsmith".to_owned(),
            "Master Armorsmith felt pleasure near a fine waterfall in the dining hall".to_owned(),
        )?;

        let hits = engine.search("goblin corpse", 5)?;
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].entity_id, Some(EntityId::new(1)));
        assert!(hits[0].matched_terms.contains(&"goblin".to_owned()));
        Ok(())
    }
}
