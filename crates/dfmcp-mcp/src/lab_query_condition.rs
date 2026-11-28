//! Closed laboratory condition syntax shared by explicit foreground watches
//! and stateless preflight. Deserializing original request bytes preserves
//! duplicate-field rejection at every predicate boundary. Source policy and
//! bounded three-valued evaluation remain in the existing semantic engine.

use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
#[serde(
    tag = "type",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub(super) enum Literal {
    Null,
    Bool(bool),
    I64(i64),
    U64(u64),
    Text(String),
    Fixed { units: i64, scale: u32 },
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Comparison {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum CountScope {
    ObservedProjection,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum CountKind {
    Unit,
    Job,
    Building,
    Item,
    TileFeature,
    Announcement,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum CountPredicate {
    Always {},
    Field {
        field: String,
        comparison: Comparison,
        value: Literal,
    },
    All {
        args: Vec<CountPredicate>,
    },
    Any {
        args: Vec<CountPredicate>,
    },
    Not {
        arg: Box<CountPredicate>,
    },
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum SumKind {
    Unit,
    Job,
    Building,
    Item,
    TileFeature,
    Announcement,
    StockLedger,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TerrainArea {
    min: [i32; 3],
    max: [i32; 3],
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum TerrainTile {
    OpenSpace,
    Floor,
    SolidWall,
    Stair,
    Ramp,
    Fortification,
    Tree,
    MagmaWall,
    Chasm,
}

/// Only predicates with an explicit laboratory evidence policy are reachable.
/// Native stack, relationship, terrain, furniture and shelter probes retain
/// their existing independently scoped native entry points.
#[derive(Deserialize, Serialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Condition {
    Field {
        entity_id: String,
        generation: u32,
        field: String,
        comparison: Comparison,
        value: Literal,
    },
    EntityCount {
        scope: CountScope,
        kind: CountKind,
        predicate: CountPredicate,
        comparison: Comparison,
        value: u64,
    },
    FieldSum {
        scope: CountScope,
        kind: SumKind,
        field: String,
        predicate: CountPredicate,
        comparison: Comparison,
        value: u64,
    },
    LaboratoryTerrainCount {
        areas: Vec<TerrainArea>,
        tile: TerrainTile,
        comparison: Comparison,
        value: u64,
    },
    Paused {
        value: bool,
    },
    TickAtLeast {
        value: u64,
    },
    All {
        args: Vec<Condition>,
    },
    Any {
        args: Vec<Condition>,
    },
    Not {
        arg: Box<Condition>,
    },
}

#[cfg(test)]
mod terrain_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn terrain_condition_uses_exact_signed_coordinates_and_named_canonical_tiles()
    -> Result<(), serde_json::Error> {
        for tile in [
            "open_space",
            "floor",
            "solid_wall",
            "stair",
            "ramp",
            "fortification",
            "tree",
            "magma_wall",
            "chasm",
        ] {
            let original = json!({"op":"laboratory_terrain_count",
                "areas":[{"min":[i32::MIN,0,i32::MAX],"max":[i32::MIN,0,i32::MAX]}],
                "tile":tile,"comparison":"eq","value":u64::MAX});
            let typed: Condition = serde_json::from_str(&original.to_string())?;
            assert_eq!(serde_json::to_value(typed)?, original);
        }
        Ok(())
    }

    #[test]
    fn terrain_condition_refuses_unknown_native_and_ambiguous_original_bytes() {
        let original = r#"{"op":"laboratory_terrain_count","areas":[{"min":[0,0,10],"max":[1,0,10]}],"tile":"floor","comparison":"eq","value":2}"#;
        for raw in [
            original.replace(r#""tile":"floor""#, r#""tile":"unknown""#),
            original.replace(r#""tile":"floor""#, r#""tile":1"#),
            original.replace(r#""tile":"floor""#, r#""tile":"floor","tile":"solid_wall""#),
            original.replace(r#""max":[1,0,10]"#, r#""max":[1,0,10],"max":[2,0,10]"#),
            original.replace(r#""min":[0,0,10]"#, r#""min":[-2147483649,0,10]"#),
            original.replace(r#""min":[0,0,10]"#, r#""min":[2147483648,0,10]"#),
            original.replace(r#""min":[0,0,10]"#, r#""min":[0,0]"#),
            original.replace(r#""min":[0,0,10]"#, r#""min":[0,0,10,1]"#),
            original.replace(r#""value":2"#, r#""value":-1"#),
            original.replace(r#""value":2"#, r#""value":2.5"#),
            original.replace(r#""value":2"#, r#""value":2,"source_policy":"native""#),
            original.replace("laboratory_terrain_count", "terrain_count"),
        ] {
            assert!(serde_json::from_str::<Condition>(&raw).is_err(), "{raw}");
        }
        let native = json!({"op":"terrain_count","areas":[{"min":[0,0,10],"max":[1,0,10]}],
            "predicate":{"op":"always"},"comparison":"eq","value":2});
        assert!(serde_json::from_value::<Condition>(native).is_err());
    }
}
