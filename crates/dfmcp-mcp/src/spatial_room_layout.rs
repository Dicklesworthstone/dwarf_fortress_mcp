//! Closed room recipes lowered into the existing complete delivery query.
//! Geometry is a declared objective; only the enclosing observation can qualify
//! its terrain, inventory, deliveries and retained entrance.

use super::{artifact_digest, room};
use crate::room_recipe_request;
use dfmcp_adapter::furniture_allocation;
use dfmcp_core::Result;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(transparent)]
pub(super) struct Input(room_recipe_request::Input);

pub(super) struct Compiled {
    pub request: furniture_allocation::Request,
    pub terrain: room::Layout,
    pub work_units: u64,
    pub evidence: Value,
}

impl Input {
    pub(super) fn compile(
        self,
        world_folder: &str,
        site: u32,
        excluded_items: Vec<u32>,
        maximum_work: u64,
        check: &mut dyn FnMut() -> Result<()>,
    ) -> Result<Compiled> {
        let compiled = self
            .0
            .compile(world_folder, site, excluded_items, maximum_work, check)?;
        Ok(Compiled {
            request: compiled.room.furniture().request().clone(),
            terrain: room::Layout::from_intent(&compiled.room),
            work_units: compiled.work_units,
            evidence: compiled.evidence,
        })
    }
}

pub(super) fn apply(payload: &mut Value, evidence: Value) -> Result<()> {
    let identity = json!({
        "layout":evidence,
        "room_analysis_digest":payload["analysis_digest"],
        "maximum_work":payload["maximum_work"],
        "work_units":payload["work_units"]
    });
    let digest = artifact_digest(&identity, b"dfmcp-room-layout-route-analysis/1\0")?;
    payload["room_layout"] = evidence;
    payload["analysis_digest"] = json!(digest.to_string());
    Ok(())
}
