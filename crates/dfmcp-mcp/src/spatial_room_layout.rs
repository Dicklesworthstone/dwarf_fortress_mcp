//! Closed room recipes lowered into the existing complete delivery query.
//! Geometry is a declared objective; only the enclosing observation can qualify
//! its terrain, inventory, deliveries and retained entrance.

use super::{artifact_digest, invalid, room};
use dfmcp_adapter::{furniture_allocation, room_layout};
use dfmcp_core::Result;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Input {
    origin: [u32; 3],
    template: Template,
    material: Option<[i32; 2]>,
    subtype: Option<i32>,
    #[serde(default = "super::max_distance")]
    max_distance: u32,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Template {
    BedroomCluster { rooms: u32, room_size: [u8; 2] },
    OfficeCluster { rooms: u32, room_size: [u8; 2] },
    Dormitory { bed_count: u8, columns: u8 },
    DiningPairs { table_count: u8, columns: u8 },
}

impl Template {
    fn recipe(&self) -> room_layout::Recipe {
        match *self {
            Self::BedroomCluster { rooms, room_size } => {
                room_layout::Recipe::BedroomCluster { rooms, room_size }
            }
            Self::OfficeCluster { rooms, room_size } => {
                room_layout::Recipe::OfficeCluster { rooms, room_size }
            }
            Self::Dormitory { bed_count, columns } => {
                room_layout::Recipe::Dormitory { bed_count, columns }
            }
            Self::DiningPairs {
                table_count,
                columns,
            } => room_layout::Recipe::DiningPairs {
                table_count,
                columns,
            },
        }
    }

    fn json(&self) -> Value {
        match self {
            Self::BedroomCluster { rooms, room_size } => {
                json!({"kind":"bedroom_cluster","rooms":rooms,"room_size":room_size})
            }
            Self::OfficeCluster { rooms, room_size } => {
                json!({"kind":"office_cluster","rooms":rooms,"room_size":room_size})
            }
            Self::Dormitory { bed_count, columns } => {
                json!({"kind":"dormitory","bed_count":bed_count,"columns":columns})
            }
            Self::DiningPairs {
                table_count,
                columns,
            } => {
                json!({"kind":"dining_pairs","table_count":table_count,"columns":columns})
            }
        }
    }
}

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
        let requested = room_layout::Request {
            world_folder: world_folder.to_owned(),
            site,
            origin: self.origin,
            recipe: self.template.recipe(),
            constraints: room_layout::Constraints {
                material: self.material.map(|[kind, index]| (kind, index)),
                subtype: self.subtype,
                max_distance: self.max_distance,
            },
            excluded_items,
        };
        let compiled = room_layout::compile_with_check(&requested, maximum_work, check)?;
        let intent = compiled.room();
        let terrain = intent.terrain();
        let region = terrain.region();
        let entrance = intent
            .entrance()
            .ok_or_else(|| invalid("compiled room layout requires its original entrance"))?;
        let evidence = json!({
            "policy":room_layout::POLICY,
            "origin":self.origin,"template":self.template.json(),
            "constraints":{"material":self.material,"subtype":self.subtype,
                "max_distance":self.max_distance},
            "region":{"origin":region.origin,"size":region.size},
            "entrance":entrance,"floor_count":terrain.floors().len(),
            "wall_count":terrain.walls().len(),
            "slot_count":intent.furniture().request().slots.len(),
            "original_room_intent_digest":intent.digest().to_string(),
            "original_request_digest":intent.furniture().digest().to_string(),
            "work_units":compiled.work_units,
            "geometry_is_observation":false,"excavation_performed":false,
            "room_assignment_created":false
        });
        Ok(Compiled {
            request: intent.furniture().request().clone(),
            terrain: room::Layout::from_intent(intent),
            work_units: compiled.work_units,
            evidence,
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
