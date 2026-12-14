//! Shared closed room recipes for excavation and complete delivery queries.
//! Compilation declares one complete original goal without observing inventory,
//! terrain, native eligibility or any game effect.

use dfmcp_adapter::room_intent::RoomIntent;
use dfmcp_adapter::{furniture_allocation, room_layout};
use dfmcp_core::{DfmcpError, ErrorCode, Result};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Input {
    origin: [u32; 3],
    template: Template,
    material: Option<[i32; 2]>,
    subtype: Option<i32>,
    #[serde(default = "max_distance")]
    max_distance: u32,
}

fn max_distance() -> u32 {
    furniture_allocation::MAX_DISTANCE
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

pub(crate) struct Compiled {
    pub(crate) room: RoomIntent,
    pub(crate) work_units: u64,
    pub(crate) evidence: Value,
}

impl Input {
    pub(crate) fn compile(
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
        let work_units = compiled.work_units;
        let intent = compiled.into_room();
        let terrain = intent.terrain();
        let region = terrain.region();
        let entrance = intent.entrance().ok_or_else(|| {
            DfmcpError::new(
                ErrorCode::InvalidRequest,
                "compiled room layout requires its original entrance",
            )
        })?;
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
            "work_units":work_units,
            "geometry_is_observation":false,"excavation_performed":false,
            "room_assignment_created":false
        });
        Ok(Compiled {
            room: intent,
            work_units,
            evidence,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compile(value: Value, excluded_items: Vec<u32>) -> Result<Compiled> {
        serde_json::from_value::<Input>(value)
            .map_err(|_| DfmcpError::new(ErrorCode::InvalidRequest, "invalid test recipe"))?
            .compile(
                "region1",
                2,
                excluded_items,
                room_layout::MAX_WORK,
                &mut || Ok(()),
            )
    }

    #[test]
    fn shared_recipe_defaults_keep_complete_original_identity() -> Result<()> {
        for template in [
            json!({"kind":"bedroom_cluster","rooms":4,"room_size":[3,3]}),
            json!({"kind":"office_cluster","rooms":4,"room_size":[3,3]}),
            json!({"kind":"dormitory","bed_count":16,"columns":8}),
            json!({"kind":"dining_pairs","table_count":8,"columns":4}),
        ] {
            let input = json!({"origin":[12,12,2],"template":template});
            let original = compile(input.clone(), vec![11, 9])?;
            let mut explicit = input.clone();
            explicit["material"] = Value::Null;
            explicit["subtype"] = Value::Null;
            explicit["max_distance"] = json!(furniture_allocation::MAX_DISTANCE);
            let normalized = compile(explicit, vec![9, 11])?;
            assert_eq!(
                original.room.canonical_bytes(),
                normalized.room.canonical_bytes()
            );
            assert_eq!(original.work_units, normalized.work_units);
            assert_eq!(original.evidence, normalized.evidence);
            assert_eq!(original.evidence["template"], template);
            assert_eq!(
                original.evidence["original_room_intent_digest"],
                original.room.digest().to_string()
            );
            assert_eq!(
                original.evidence["original_request_digest"],
                original.room.furniture().digest().to_string()
            );
            assert_eq!(original.evidence["work_units"], original.work_units);
            assert_eq!(original.evidence["geometry_is_observation"], false);
            assert_eq!(original.evidence["excavation_performed"], false);
            assert_eq!(original.evidence["room_assignment_created"], false);
            let mut constrained = input;
            constrained["material"] = json!([419, -1]);
            constrained["subtype"] = json!(-1);
            constrained["max_distance"] = json!(7);
            let constrained = compile(constrained, vec![11, 9])?;
            assert_ne!(original.room.digest(), constrained.room.digest());
            assert_eq!(
                original.room.terrain().canonical_bytes(),
                constrained.room.terrain().canonical_bytes()
            );
            assert_eq!(original.room.entrance(), constrained.room.entrance());
            assert_eq!(
                constrained.room.furniture().request().excluded_items,
                [9, 11]
            );
            for slot in &constrained.room.furniture().request().slots {
                assert_eq!(slot.material, Some((419, -1)));
                assert_eq!(slot.subtype, Some(-1));
                assert_eq!(slot.max_distance, 7);
            }
        }
        Ok(())
    }

    #[test]
    fn shared_recipe_intake_remains_closed_and_integer_typed() {
        for raw in [
            r#"{"origin":[12,12,2],"template":{"kind":"dormitory","bed_count":1,"columns":1},"origin_grid":[1,1]}"#,
            r#"{"origin":[12,12,2],"origin":[13,12,2],"template":{"kind":"dormitory","bed_count":1,"columns":1}}"#,
            r#"{"origin":[12,12,2],"template":{"kind":"dormitory","bed_count":1,"bed_count":2,"columns":1}}"#,
            r#"{"origin":[12,12,2],"template":{"kind":"dormitory","bed_count":1,"columns":1,"room_size":[3,3]}}"#,
            r#"{"origin":[12,12,2],"template":{"kind":"unknown","bed_count":1,"columns":1}}"#,
            r#"{"origin":[12,12,2],"template":null}"#,
            r#"{"origin":[12.0,12,2],"template":{"kind":"dormitory","bed_count":1,"columns":1}}"#,
            r#"{"origin":[12,12],"template":{"kind":"dormitory","bed_count":1,"columns":1}}"#,
            r#"{"origin":[12,12,2],"template":{"kind":"dormitory","bed_count":1,"columns":256}}"#,
            r#"{"origin":[12,12,2],"template":{"kind":"dormitory","bed_count":1,"columns":1},"max_distance":7.0}"#,
            r#"{"origin":[12,12,2],"template":{"kind":"dormitory","bed_count":1,"columns":1},"max_distance":null}"#,
            r#"{"origin":[12,12,2],"template":{"kind":"dormitory","bed_count":1,"columns":1},"material":[419,-1,0]}"#,
        ] {
            assert!(serde_json::from_str::<Input>(raw).is_err(), "{raw}");
        }
    }
}
