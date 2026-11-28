//! Export the exact input accepted by the replay CLI. Resource transport
//! metadata belongs outside the closed bundle schema.

use super::{denial, document};
use crate::server::resource_replay_bundle;
use fastmcp_rust::prelude::{McpError, McpResult, ResourceContent};

pub(super) fn read(session: &str, uri: &str, view: &str) -> McpResult<Vec<ResourceContent>> {
    document::read(session, uri, view, "replay", |guard, started| {
        guard
            .replay
            .admit_export(guard.budget, started)
            .map_err(|error| denial("df://session/replay", error))?;
        let bundle = resource_replay_bundle(guard).to_string();
        if bundle.len() > crate::replay::MAX_BUNDLE_BYTES {
            return Err(McpError::invalid_request(
                "budget_exceeded: complete replay document exceeds its source byte bound",
            ));
        }
        Ok(bundle)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::task_resource_bytes;
    use crate::agent_facade as facade;
    use dfmcp_core::Digest32;
    use serde_json::Value;

    type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

    fn open(selector: &str, tokens: u32) -> TestResult<String> {
        let value: Value = serde_json::from_str(&facade::fortress_open_session(
            Some(true),
            Some(selector.to_owned()),
            None,
            Some(60_000),
            None,
            None,
            None,
            Some(tokens),
            None,
            None,
            None,
            None,
        ))?;
        assert_eq!(value["ok"], true, "{value}");
        Ok(value["session_id"]
            .as_str()
            .ok_or("missing session")?
            .to_owned())
    }

    fn fetch(session: &str, uri: &str) -> McpResult<String> {
        let view = uri
            .rsplit('/')
            .next()
            .ok_or_else(|| McpError::invalid_params("missing view"))?;
        read(session, uri, view)?
            .into_iter()
            .next()
            .and_then(|item| item.text)
            .ok_or_else(|| McpError::invalid_params("missing replay text"))
    }

    #[test]
    fn inline_resource_is_an_exact_cli_bundle() -> TestResult {
        let session = open("7893702", 8_192)?;
        let uri = format!("df://session/{session}/replay");
        let text = fetch(&session, &uri)?;
        let bundle: Value = serde_json::from_str(&text)?;
        assert_eq!(bundle, crate::server::replay_bundle_for(&session)?);
        let report = crate::replay::replay_bundle(&bundle);
        assert_eq!(report["ok"], true, "{report}");
        Ok(())
    }

    #[test]
    fn paged_export_replays_and_rechecks_digest_and_authority() -> TestResult {
        let session = open("7893703", 1_500)?;
        for _ in 0..12 {
            let _ = facade::fortress_observe(Some(session.clone()));
        }
        let root = format!("df://session/{session}/replay");
        let mut uri = root.clone();
        let mut document = String::new();
        let expected = crate::server::replay_bundle_for(&session)?.to_string();
        let digest = Digest32::of_bytes(expected.as_bytes()).to_hex();
        let mut pages = 0;
        loop {
            let text = fetch(&session, &uri)?;
            let page: Value = serde_json::from_str(&text)?;
            assert_eq!(page["schema"], "dfmcp.replay.page/1");
            assert!(task_resource_bytes(&uri, &text) <= 6_000);
            assert_eq!(page["digest"], digest);
            assert_eq!(page["offset"].as_u64(), Some(document.len() as u64));
            assert_eq!(page["total_bytes"].as_u64(), Some(expected.len() as u64));
            let part = page["part"].as_str().ok_or("missing replay bytes")?;
            assert!(!part.is_empty());
            document.push_str(part);
            pages += 1;
            if page["next"].is_null() {
                assert_eq!(page["complete"], true);
                break;
            }
            uri = page["next"]
                .as_str()
                .ok_or("missing continuation")?
                .to_owned();
        }
        assert!(pages > 1);
        assert_eq!(document, expected);
        let report = crate::replay::replay_bundle(&serde_json::from_str(&document)?);
        assert_eq!(report["ok"], true, "{report}");
        let _ = facade::fortress_observe(Some(session.clone()));
        let stale = fetch(&session, &uri).expect_err("transcript changed");
        assert!(stale.to_string().contains("cursor_gap"), "{stale}");
        let owner = crate::server::lookup_session_str(&session)?;
        owner.lock().map_err(|_| "session lock")?.grants.clear();
        let denied = fetch(&session, &uri).expect_err("revoked Observe");
        assert!(denied.to_string().contains("capability_denied"), "{denied}");
        Ok(())
    }
}
