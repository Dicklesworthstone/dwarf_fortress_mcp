//! Inline or losslessly page a session-owned JSON document under its current read authority.

use super::{denial, inspect_session, task_resource_bytes, text_content};
use crate::server::{LabSession, authorize_entry, read_context};
use dfmcp_core::{Capability, Digest32, RiskTier};
use fastmcp_rust::prelude::{McpError, McpResult, ResourceContent};
use serde_json::json;
use std::time::{Duration, Instant};

const MAX_PAGE_BYTES: usize = 16 * 1024;

fn cursor(view: &str, name: &str) -> McpResult<Option<(String, usize)>> {
    if view == name {
        return Ok(None);
    }
    let invalid = || McpError::invalid_params("invalid document digest or byte offset");
    let (digest, raw) = view
        .strip_prefix(name)
        .and_then(|suffix| suffix.strip_prefix('-'))
        .and_then(|v| v.split_once('~'))
        .ok_or_else(invalid)?;
    if digest.len() != 64
        || !digest
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(invalid());
    }
    let offset = raw.parse::<usize>().map_err(|_| invalid())?;
    if offset.to_string() != raw {
        return Err(invalid());
    }
    Ok(Some((digest.to_owned(), offset)))
}

pub(super) fn read(
    session: &str,
    uri: &str,
    view: &str,
    name: &str,
    materialize: impl FnOnce(&LabSession, Instant) -> McpResult<String>,
) -> McpResult<Vec<ResourceContent>> {
    let started = Instant::now();
    if uri.len() > 192 || uri != format!("df://session/{session}/{view}") {
        return Err(McpError::invalid_params(
            "document URI must match its session and view",
        ));
    }
    let cursor = cursor(view, name)?;
    let operation = format!("df://session/{name}");
    inspect_session(session, &operation, |guard| {
        authorize_entry(
            &read_context(guard),
            Capability::Observe,
            RiskTier::ReadOnly,
        )
        .map_err(|error| denial(&operation, error))?;
        let budget = guard.budget;
        let check_wall = || {
            if started.elapsed() >= Duration::from_millis(budget.max_wall_millis) {
                return Err(McpError::invalid_request(
                    "budget_exceeded: resource export exceeded its wall budget",
                ));
            }
            Ok(())
        };
        check_wall()?;
        let document = materialize(guard, started)?;
        check_wall()?;
        if document.len() as u64 > budget.max_bytes {
            return Err(McpError::invalid_request(
                "budget_exceeded: complete resource document exceeds the source byte budget",
            ));
        }
        let maximum = budget.max_bytes.min(
            u64::from(budget.max_output_tokens) * crate::output_budget::BYTES_PER_TOKEN as u64,
        );
        let fits = |text: &str| {
            text.len() as u64 <= maximum && task_resource_bytes(uri, text) as u64 <= maximum
        };
        if cursor.is_none() && fits(&document) {
            check_wall()?;
            return Ok(text_content(uri, document));
        }
        let digest = Digest32::of_bytes(document.as_bytes()).to_hex();
        let mut offset = 0;
        if let Some((expected, start)) = &cursor {
            if expected != &digest {
                return Err(McpError::invalid_request(
                    "cursor_gap: session document changed; restart at the root resource",
                ));
            }
            offset = *start;
        }
        if offset >= document.len() || !document.is_char_boundary(offset) {
            return Err(McpError::invalid_params(
                "document offset must begin a character inside the exact document",
            ));
        }
        let first = document[offset..]
            .chars()
            .next()
            .ok_or_else(|| McpError::invalid_params("empty document page"))?
            .len_utf8();
        let page_uri = |position| format!("df://session/{session}/{name}-{digest}~{position}");
        let encode = |position: usize, part: &str, next: Option<String>| {
            let mut page = json!({
                "schema":format!("dfmcp.{name}.page/1"), "digest":digest, "encoding":"json_utf8",
                "total_bytes":document.len(), "offset":position, "part":part,
                "complete":next.is_none(), "next":next,
            });
            if name == "handoff" {
                // Session orientation references carry these fields even when paged.
                page["ok"] = json!(true);
                page["session_id"] = json!(guard.session_id.to_string());
                page["work_catalog"] = json!(format!("df://session/{}/work", guard.session_id));
            }
            page.to_string()
        };
        let mut end = (offset + MAX_PAGE_BYTES).min(document.len());
        loop {
            while !document.is_char_boundary(end) {
                end -= 1;
            }
            let next = (end < document.len()).then(|| page_uri(end));
            let page = encode(offset, &document[offset..end], next);
            check_wall()?;
            if fits(&page) {
                if end < document.len() {
                    // Future requests have longer URIs than the root and later offsets
                    // may gain decimal digits. Prove that even one maximally escaped
                    // scalar fits there before publishing a continuation.
                    let longest = page_uri(document.len());
                    let minimum = encode(document.len(), "\0", Some(longest.clone()));
                    if task_resource_bytes(&longest, &minimum) as u64 > maximum {
                        return Err(McpError::invalid_request(
                            "budget_exceeded: output allowance cannot sustain document continuations",
                        ));
                    }
                }
                check_wall()?;
                return Ok(text_content(uri, page));
            }
            if end == offset + first {
                return Err(McpError::invalid_request(
                    "budget_exceeded: even the smallest document page exceeds the negotiated output allowance",
                ));
            }
            end = offset + ((end - offset) / 2).max(first);
        }
    })
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::resources::SessionViewResource;
    use crate::server::{fortress_open_session, fortress_plan, lookup_session_str};
    use fastmcp_rust::prelude::{McpContext, ResourceHandler};
    use serde_json::Value;
    use std::collections::HashMap;

    fn open(tokens: u32) -> String {
        let raw = fortress_open_session(
            Some(true), None, None, Some(60_000), None, None, None, Some(tokens), None,
        );
        let session: Value = serde_json::from_str(&raw).expect("open session response");
        assert_eq!(session["ok"], true, "{session}");
        session["session_id"].as_str().expect("session id").to_owned()
    }

    fn fetch(session: &str, uri: &str) -> McpResult<String> {
        let params = HashMap::from([
            ("session_id".to_owned(), session.to_owned()),
            ("view".to_owned(), uri.rsplit('/').next().expect("view").to_owned()),
        ]);
        let runtime = asupersync::runtime::RuntimeBuilder::current_thread()
            .build()
            .expect("owned runtime");
        let contents = runtime.block_on(async {
            let context = McpContext::new(asupersync::Cx::current().expect("runtime context"), 1);
            SessionViewResource.read_with_uri(&context, uri, &params)
        })?;
        Ok(contents.into_iter().next().and_then(|item| item.text).expect("JSON resource"))
    }

    #[test]
    fn inline_handoff_keeps_its_original_schema_and_links() {
        let session = open(8_192);
        let root = format!("df://session/{session}/handoff");
        let raw = fetch(&session, &root).expect("inline handoff");
        let packet: Value = serde_json::from_str(&raw).expect("handoff");
        assert_eq!(packet["schema"], "dfmcp.lab-handoff/1");
        assert_eq!(packet["resource"], root);
        assert_eq!(packet["work_catalog"], format!("df://session/{session}/work"));
        assert!(packet["resume_protocol"].is_array());
    }

    #[test]
    fn default_budget_pages_reassemble_and_recheck_same_tick_changes_and_grants() {
        let session = open(1_500);
        let root = format!("df://session/{session}/handoff");
        let expected = inspect_session(&session, "test", |guard| {
            let mut packet = crate::server::handoff_json(guard);
            packet["resource"] = json!(root);
            packet["work_catalog"] = json!(format!("df://session/{session}/work"));
            Ok(packet.to_string())
        }).expect("expected handoff");
        let digest = Digest32::of_bytes(expected.as_bytes()).to_hex();
        let mut document = String::new();
        let mut uri = root.clone();
        loop {
            let raw = fetch(&session, &uri).expect("handoff page");
            assert!(task_resource_bytes(&uri, &raw) <= 6_000);
            let page: Value = serde_json::from_str(&raw).expect("page");
            assert_eq!(page["schema"], "dfmcp.handoff.page/1");
            assert_eq!(page["ok"], true);
            assert_eq!(page["session_id"], session);
            assert_eq!(page["work_catalog"], format!("df://session/{session}/work"));
            assert_eq!(page["digest"], digest);
            assert_eq!(page["offset"], json!(document.len()));
            assert_eq!(page["total_bytes"], json!(expected.len()));
            let part = page["part"].as_str().expect("page text");
            assert!(!part.is_empty());
            document.push_str(part);
            if page["complete"] == true {
                assert!(page["next"].is_null());
                break;
            }
            uri = page["next"].as_str().expect("next URI").to_owned();
        }
        assert_eq!(document, expected);
        assert_ne!(uri, root);
        let other = open(1_500);
        let foreign = uri.replace(&session, &other);
        let gap = fetch(&other, &foreign).expect_err("another session has a different document");
        assert!(gap.to_string().contains("cursor_gap"), "{gap}");
        let raw = fortress_plan(
            Some(session.clone()),
            Some("resume after a pause".to_owned()),
            Some(false),
        );
        let plan: Value = serde_json::from_str(&raw).expect("plan");
        assert_eq!(plan["ok"], true, "{plan}");
        let stale = fetch(&session, &uri).expect_err("changed handoff");
        assert!(stale.to_string().contains("cursor_gap"), "{stale}");
        let owner = lookup_session_str(&session).expect("session");
        owner.lock().expect("lock").grants.clear();
        let denied = fetch(&session, &uri).expect_err("revoked");
        assert!(denied.to_string().contains("capability_denied"), "{denied}");
    }

    #[test]
    fn handoff_refuses_a_page_that_cannot_be_continued_under_the_same_allowance() {
        let session = open(1_500);
        let owner = lookup_session_str(&session).expect("session");
        // 4,880 bytes fit the root page, but the longer continuation URI
        // and its reserved transport envelope leave no room for one scalar.
        owner.lock().expect("lock").budget.max_output_tokens = 1_220;
        let root = format!("df://session/{session}/handoff");
        let problem = read(&session, &root, "handoff", "handoff", |_, _| {
            Ok(json!({"text":"🎮".repeat(1_024)}).to_string())
        }).expect_err("root would publish an unusable continuation");
        assert!(problem.to_string().contains("budget_exceeded"), "{problem}");
    }

    #[test]
    fn handoff_refuses_unrepresentable_pages_and_malformed_offsets() {
        let session = open(1_500);
        let root = format!("df://session/{session}/handoff");
        let malformed = format!("{root}-{}~01", "0".repeat(64));
        assert!(fetch(&session, &malformed).is_err());
        let owner = lookup_session_str(&session).expect("session");
        owner.lock().expect("lock").budget.max_bytes = 32;
        let source = fetch(&session, &root).expect_err("complete source exceeds byte budget");
        assert!(source.to_string().contains("source byte budget"), "{source}");
        {
            let mut guard = owner.lock().expect("lock");
            guard.budget.max_bytes = 1_048_576;
            guard.budget.max_output_tokens = 1;
        }
        let error = fetch(&session, &root).expect_err("one token cannot hold the page");
        assert!(error.to_string().contains("budget_exceeded"), "{error}");
    }
}
