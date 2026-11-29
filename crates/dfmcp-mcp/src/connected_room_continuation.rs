//! A reviewed residual pursuit retaining the complete room, entrance and domain.
//!
//! The envelope binds the original request and flat lineage to a fixed residual
//! compiler. It carries neither dispatch authority nor replacement evidence for
//! the historical plan's exact item and building identities.

use super::connected_room::ConnectedRoomRequest;
use crate::lab_world::MAX_ACTIONS_JSON_BYTES;
use dfmcp_core::{DfmcpError, Digest32, ErrorCode, IntentId, Result};
use dfmcp_intent::{Intent, StaticPlanner};
use dfmcp_world::{PredicateTruth, WorldSnapshot};
use serde::Deserialize;
use serde_json::{Value, json};

const SOURCE_SCHEMA: &str = "dfmcp.connected-room-continuation/1";
#[cfg(test)]
const PLANNER: &str = "connected_room_residual_v1";
const SOURCE_DOMAIN: &[u8] = b"dfmcp-connected-room-continuation-source/1\0";
const RESOURCE_SOURCE_SCHEMA: &str = "dfmcp.connected-room-continuation/2";
const RESOURCE_SOURCE_DOMAIN: &[u8] = b"dfmcp-connected-room-continuation-source/2\0";
const STAGED_SOURCE_SCHEMA: &str = "dfmcp.connected-room-continuation/3";
const STAGED_SOURCE_DOMAIN: &[u8] = b"dfmcp-connected-room-continuation-source/3\0";
const STAGED_TERRAIN_SOURCE_SCHEMA: &str = "dfmcp.connected-room-continuation/4";
const STAGED_TERRAIN_SOURCE_DOMAIN: &[u8] = b"dfmcp-connected-room-continuation-source/4\0";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ConnectedRoomContinuation {
    pub(crate) parent: Digest32,
    pub(crate) root: Digest32,
    request: ConnectedRoomRequest,
}

fn invalid(message: impl Into<String>) -> DfmcpError {
    DfmcpError::new(ErrorCode::InvalidRequest, message)
}

fn bounded(raw: &str) -> Result<()> {
    if raw.len() > MAX_ACTIONS_JSON_BYTES || raw.contains('\0') {
        return Err(invalid(
            "room continuation exceeds its bounded source contract",
        ));
    }
    Ok(())
}

fn digest(raw: &str) -> Result<Digest32> {
    Digest32::from_hex(raw)
        .filter(|value| *value != Digest32::ZERO)
        .ok_or_else(|| invalid("room continuation requires a nonzero 64-character plan digest"))
}

impl ConnectedRoomContinuation {
    pub(crate) fn new(
        parent: Digest32,
        root: Digest32,
        request: ConnectedRoomRequest,
    ) -> Result<Self> {
        if parent == Digest32::ZERO || root == Digest32::ZERO {
            return Err(invalid(
                "room continuation lineage cannot contain a zero digest",
            ));
        }
        let source = Self {
            parent,
            root,
            request,
        };
        bounded(&source.canonical_json())?;
        Ok(source)
    }

    /// Only retained private source custody uses this parser. Public intake
    /// accepts continue_goal plus a retained digest, never this envelope.
    pub(crate) fn parse(raw: &str) -> Result<Self> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Source {
            schema: String,
            planner: String,
            parent_plan_digest: String,
            root_plan_digest: String,
            connected_room: ConnectedRoomRequest,
        }
        bounded(raw)?;
        let source: Source = serde_json::from_str(raw)
            .map_err(|error| invalid(format!("invalid retained room continuation: {error}")))?;
        if !matches!(
            source.schema.as_str(),
            SOURCE_SCHEMA
                | RESOURCE_SOURCE_SCHEMA
                | STAGED_SOURCE_SCHEMA
                | STAGED_TERRAIN_SOURCE_SCHEMA
        ) {
            return Err(invalid(
                "unknown room continuation schema or residual compiler",
            ));
        }
        let request = source.connected_room;
        let expected_schema = if request.uses_remaining_terrain() {
            STAGED_TERRAIN_SOURCE_SCHEMA
        } else if request.is_staged() {
            STAGED_SOURCE_SCHEMA
        } else if request.is_resource_aware() {
            RESOURCE_SOURCE_SCHEMA
        } else {
            SOURCE_SCHEMA
        };
        if source.schema != expected_schema || source.planner != request.residual_planner() {
            return Err(invalid(
                "room continuation compiler differs from the retained access model or resource policy",
            ));
        }
        Self::new(
            digest(&source.parent_plan_digest)?,
            digest(&source.root_plan_digest)?,
            request,
        )
    }

    pub(crate) fn next(&self, parent: Digest32) -> Result<Self> {
        Self::new(parent, self.root, self.request.clone())
    }

    pub(crate) fn canonical_json(&self) -> String {
        // Embed the complete connected request unchanged, including both fixed
        // marker and supplied setup options that happen not to be needed now.
        format!(
            "{{\"schema\":\"{}\",\"planner\":\"{}\",\"parent_plan_digest\":\"{}\",\"root_plan_digest\":\"{}\",\"connected_room\":{}}}",
            self.source_schema(),
            self.request.residual_planner(),
            self.parent.to_hex(),
            self.root.to_hex(),
            self.request.canonical_json(),
        )
    }

    pub(crate) fn source_digest(&self) -> Digest32 {
        let mut bytes = if self.request.uses_remaining_terrain() {
            STAGED_TERRAIN_SOURCE_DOMAIN.to_vec()
        } else if self.is_staged() {
            STAGED_SOURCE_DOMAIN.to_vec()
        } else if self.is_resource_aware() {
            RESOURCE_SOURCE_DOMAIN.to_vec()
        } else {
            SOURCE_DOMAIN.to_vec()
        };
        bytes.extend_from_slice(self.canonical_json().as_bytes());
        Digest32::of_bytes(&bytes)
    }

    pub(crate) fn lineage_json(&self) -> Value {
        let mut lineage = json!({
            "source_schema":self.source_schema(),
            "planner":self.request.residual_planner(),
            "parent_plan_digest":self.parent.to_hex(),
            "root_plan_digest":self.root.to_hex(),
            "continuation_source_digest":self.source_digest().to_hex(),
            "semantic_request_preserved":true,
            "access_requirement_preserved":true,
            "historical_exact_goal_unchanged":true,
            "completion_proves":"this_reviewed_access_and_room_pursuit_only",
            "requires_explicit_commit":true,
            "replacement_work_dispatched":false,
        });
        if self.is_resource_aware() {
            lineage["original_resource_policy_preserved"] = json!(true);
            lineage["stage_completion_is_project_completion"] = json!(false);
        }
        if self.is_staged() {
            lineage["observed_stages_preserved"] = json!(true);
        }
        lineage
    }

    fn source_schema(&self) -> &'static str {
        if self.request.uses_remaining_terrain() {
            STAGED_TERRAIN_SOURCE_SCHEMA
        } else if self.is_staged() {
            STAGED_SOURCE_SCHEMA
        } else if self.is_resource_aware() {
            RESOURCE_SOURCE_SCHEMA
        } else {
            SOURCE_SCHEMA
        }
    }

    pub(crate) fn is_resource_aware(&self) -> bool {
        self.request.is_resource_aware()
    }

    pub(crate) fn is_staged(&self) -> bool {
        self.request.is_staged()
    }

    pub(crate) fn semantic_goal_truth(&self, snapshot: &WorldSnapshot) -> Result<PredicateTruth> {
        self.request.semantic_goal_truth(snapshot)
    }

    pub(crate) fn same_original_request(&self, other: &Self) -> bool {
        self == other
    }

    pub(crate) fn compile(
        &self,
        id: IntentId,
        snapshot: &WorldSnapshot,
        summary: &str,
    ) -> Result<(Intent, Value)> {
        let summary = format!(
            "{summary} [connected room continuation {}]",
            self.source_digest().to_hex()
        );
        if summary.len() > StaticPlanner::default().policy.max_string_bytes
            || summary.contains('\0')
        {
            return Err(invalid(
                "room continuation summary plus its source seal exceeds the planner bound; supply a shorter summary",
            ));
        }
        let (intent, mut analysis) = self.request.compile_residual(id, snapshot, &summary)?;
        analysis["continuation"] = self.lineage_json();
        Ok((intent, analysis))
    }
}

#[cfg(test)]
#[path = "connected_room_continuation_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "connected_room_resource_continuation_tests.rs"]
mod resource_tests;
