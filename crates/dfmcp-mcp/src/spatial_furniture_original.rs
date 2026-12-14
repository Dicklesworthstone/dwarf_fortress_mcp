//! Route a retained complete room without replacing its original constraints.
//! Sequencing and optimization may diagnose a stronger dependency graph, but
//! only the unchanged original can become the placement handoff.

use super::{artifact_digest, furniture, invalid, invariant, request_json, room};
use crate::room_construction_request;
use dfmcp_adapter::furniture_batch::FurniturePlan;
use dfmcp_adapter::furniture_handoff::{FurnitureRequest, Handoff};
use dfmcp_adapter::room_intent::RoomIntent;
use dfmcp_core::{Digest32, Result};
use serde_json::{Value, json};

const POLICY: &str = "preserve-exact-original-room-and-dependencies/1";
const CONFLICT: &str = "room_original_dependency_conflict";

pub(super) struct Original {
    room: RoomIntent,
}

pub(super) struct Preserved {
    room: RoomIntent,
    candidate_request_digest: Digest32,
    candidate_plan_digest: Option<Digest32>,
    candidate_analysis_digest: Value,
    dependency_conflict: bool,
}

impl Original {
    pub(super) fn parse(
        raw: Option<String>,
        query: &Value,
        world_folder: &str,
        site: u32,
        sequence_deliveries: bool,
    ) -> Result<Option<Self>> {
        if query.get("room_request").is_none() && raw.is_none() {
            return Ok(None);
        }
        let raw =
            raw.ok_or_else(|| invalid("room_request requires a complete original JSON string"))?;
        if query.get("room_request").and_then(Value::as_str) != Some(raw.as_str())
            || !sequence_deliveries
            || [
                "slots",
                "room_layout",
                "room_terrain",
                "room_entrance",
                "excluded_items",
            ]
            .iter()
            .any(|name| query.get(*name).is_some())
        {
            return Err(invalid(
                "room_request requires sequencing and replaces all separate room and furniture inputs",
            ));
        }
        let room = room_construction_request::parse(&raw)?;
        if room.furniture().folder() != world_folder || room.furniture().site() != site {
            return Err(invalid(
                "room_request fortress identity differs from the enclosing query",
            ));
        }
        Ok(Some(Self { room }))
    }

    pub(super) fn request(&self) -> &furniture::Request {
        self.room.furniture().request()
    }

    pub(super) fn layout(&self) -> room::Layout {
        room::Layout::from_intent(&self.room)
    }

    /// Preserve the original before whole-room preflight. The effective
    /// candidate remains diagnostic if its delivery order requires added edges.
    pub(super) fn preserve(self, payload: &mut Value) -> Result<Preserved> {
        let original = self.room.furniture();
        let effective = FurnitureRequest::decode(payload["request"].to_string().as_bytes())?;
        if payload["request_digest"] != effective.digest().to_string()
            || effective.folder() != original.folder()
            || effective.site() != original.site()
        {
            return Err(invariant(
                "original room delivery lost its effective request identity",
            ));
        }
        let dependency_conflict = effective.canonical_bytes() != original.canonical_bytes();
        if dependency_conflict {
            // The delivery algorithms may only add dependencies. Any other
            // change is an invariant failure, never a recoverable alternative.
            let mut restored = effective.request().clone();
            for (selected, required) in restored.slots.iter_mut().zip(&original.request().slots) {
                if required
                    .after
                    .iter()
                    .any(|name| !selected.after.contains(name))
                {
                    return Err(invariant(
                        "original room delivery removed a required dependency",
                    ));
                }
                selected.after = required.after.clone();
            }
            if restored != *original.request() {
                return Err(invariant(
                    "original room delivery changed a nondependency constraint",
                ));
            }
        }
        let has_plan = !payload["plan"].is_null();
        if has_plan != (payload["status"] == "allocated") {
            return Err(invariant(
                "original room delivery plan and outcome disagree",
            ));
        }
        let candidate_plan_digest = if has_plan {
            let plan = FurniturePlan::decode(payload["plan"].to_string().as_bytes())?;
            if payload["plan_digest"] != plan.digest().to_string() {
                return Err(invariant(
                    "original room delivery changed its candidate plan identity",
                ));
            }
            Handoff::validate_fixed_plan(&effective, &plan)?;
            if !dependency_conflict {
                Handoff::validate_fixed_plan(original, &plan)?;
            }
            Some(plan.digest())
        } else {
            if !payload["plan_digest"].is_null() {
                return Err(invariant(
                    "original room delivery retained a digest without a plan",
                ));
            }
            None
        };
        let candidate_analysis_digest = payload["analysis_digest"].clone();
        if dependency_conflict {
            payload["request"] =
                request_json(original.request(), original.folder(), original.site());
            payload["request_digest"] = json!(original.digest().to_string());
            payload["plan"] = Value::Null;
            payload["plan_digest"] = Value::Null;
            payload["room_request"] = Value::Null;
            payload["status"] = json!(CONFLICT);
        }
        Ok(Preserved {
            room: self.room,
            candidate_request_digest: effective.digest(),
            candidate_plan_digest,
            candidate_analysis_digest,
            dependency_conflict,
        })
    }
}

impl Preserved {
    pub(super) fn apply(self, payload: &mut Value) -> Result<()> {
        let original = self.room.furniture();
        if payload["request_digest"] != original.digest().to_string()
            || payload["room_preflight"]["room_intent_digest"] != self.room.digest().to_string()
        {
            return Err(invariant(
                "room preflight did not preserve the complete original identity",
            ));
        }
        let available = payload["room_preflight"]["handoff_available"]
            .as_bool()
            .ok_or_else(|| invariant("original room preflight lost handoff availability"))?;
        if available != (!payload["plan"].is_null() && !payload["room_request"].is_null())
            || (!available
                && (!payload["plan"].is_null()
                    || !payload["plan_digest"].is_null()
                    || !payload["room_request"].is_null()))
            || (self.dependency_conflict && (available || payload["status"] != CONFLICT))
        {
            return Err(invariant(
                "original room exposes an inconsistent complete handoff",
            ));
        }
        if available {
            let exported = room_construction_request::parse(&payload["room_request"].to_string())?;
            if exported.canonical_bytes() != self.room.canonical_bytes() {
                return Err(invariant(
                    "room handoff changed the complete retained original",
                ));
            }
            let plan = FurniturePlan::decode(payload["plan"].to_string().as_bytes())?;
            if payload["plan_digest"] != plan.digest().to_string() {
                return Err(invariant(
                    "original room handoff changed its exact furniture plan",
                ));
            }
            Handoff::validate_fixed_plan(original, &plan)?;
        }
        let evidence = json!({
            "schema":"dfmcp.room-original-route/1",
            "policy":POLICY,
            "room_intent_digest":self.room.digest().to_string(),
            "furniture_request_digest":original.digest().to_string(),
            "original_preserved":true,
            "candidate_dependencies_match_original":!self.dependency_conflict,
            "candidate_request_digest":self.candidate_request_digest.to_string(),
            "candidate_plan_digest":self.candidate_plan_digest.map(|value| value.to_string()),
            "handoff_available":available,
            "native_infeasibility_proven":false
        });
        let identity = json!({
            "original":evidence,
            "candidate_analysis_digest":self.candidate_analysis_digest,
            "room_analysis_digest":payload["analysis_digest"],
            "status":payload["status"],
            "request_digest":payload["request_digest"],
            "plan_digest":payload["plan_digest"],
            "maximum_work":payload["maximum_work"],
            "work_units":payload["work_units"]
        });
        let digest = artifact_digest(&identity, b"dfmcp-retained-room-route-analysis/1\0")?;
        payload["room_original"] = evidence;
        payload["analysis_digest"] = json!(digest.to_string());
        payload["room_interpretation"] = json!(if self.dependency_conflict {
            "The complete original room and its dependencies are preserved. The selected delivery candidate requires added dependencies, so its sequence and optimization results remain diagnostics and no placement handoff is exported. This does not prove the original room or another item assignment infeasible. Reassess or explicitly plan a separate original; never replace retained custody."
        } else {
            "The complete original room, every furniture constraint and the exact original dependencies are preserved. A handoff is available only when the selected delivery and the whole-room terrain/access checks succeed together. The exported room is canonically identical to the supplied original; placement still requires fresh exact review and no dig custody is automatically transferred."
        });
        Ok(())
    }
}
