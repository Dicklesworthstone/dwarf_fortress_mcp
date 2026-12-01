//! Fallback routing against independently enumerated constrained path models.

use std::collections::{BTreeMap, BTreeSet};

use dfmcp_core::{
    DfmcpError, Digest32, EdgeId, EntityId, ErrorCode, FortressId, GameTick,
    ObservationCursor, Result,
};
use dfmcp_world::graph_query::{
    GraphBudget, GraphDirection, WeightedRouteExclusions, WeightedRouteQuery, WeightedRoutes,
    shortest_routes, shortest_routes_avoiding, shortest_routes_avoiding_with_check,
};
use dfmcp_world::{
    EdgeKind, EdgeRecord, EntityKind, EntityRecord, Fact, FactPresence, FactSource, Value,
    WorldGraph, WorldSnapshot,
};

type Edge = (u128, u64, u64, u64);
type Label = (u64, u32, u64, Option<u64>, Option<u128>);

fn missing() -> DfmcpError {
    DfmcpError::new(ErrorCode::InternalInvariantViolation, "route fixture is missing")
}

fn world(size: u64, edges: &[Edge]) -> WorldSnapshot {
    let mut graph = WorldGraph::default();
    for id in 1..=size {
        let id = EntityId::new(id);
        graph.entities.insert(id, EntityRecord {
            id, generation: 2, revision: 3, kind: EntityKind::Building,
            label: format!("Station {id}"), fields: BTreeMap::new(),
        });
    }
    for &(id, from, to, cost) in edges {
        let id = EdgeId::new(id);
        graph.edges.insert(id, EdgeRecord {
            id, revision: 4, kind: EdgeKind::Uses,
            from: EntityId::new(from), to: EntityId::new(to),
            fields: BTreeMap::from([("cost".to_owned(), Fact::known(
                Value::U64(cost), GameTick(10),
                FactSource::Derived("dfmcp.lab-scenario/1".to_owned()), Digest32::ZERO,
            ))]),
        });
    }
    WorldSnapshot::new(FortressId::new(1), GameTick(10),
        ObservationCursor::ORIGIN, true, graph)
}

fn request(roots: &[u64], incoming: bool) -> WeightedRouteQuery {
    WeightedRouteQuery {
        roots: roots.iter().copied().map(EntityId::new).collect(),
        edge_kinds: vec![EdgeKind::Uses],
        direction: if incoming { GraphDirection::Incoming } else { GraphDirection::Outgoing },
        cost_field: "cost".to_owned(),
    }
}

fn avoid(vertices: &[u64], edges: &[u128]) -> WeightedRouteExclusions {
    WeightedRouteExclusions {
        vertices: vertices.iter().map(|&id| (EntityId::new(id), 2)).collect(),
        edges: edges.iter().map(|&id| (EdgeId::new(id), 4)).collect(),
    }
}

fn run(source: &WorldSnapshot, excluded: &WeightedRouteExclusions) -> Result<WeightedRoutes> {
    shortest_routes_avoiding(source, Digest32::ZERO, &request(&[1], false),
        excluded, GraphBudget::default())
}

#[test]
fn fallback_routes_avoid_exact_objects_and_distinguish_excluded_from_unreachable() -> Result<()> {
    let source = world(5, &[(1,1,2,1),(2,2,4,1),(3,1,3,3),(4,3,4,3),(5,1,4,9)]);
    let before = source.canonical_bytes();
    let baseline = shortest_routes(&source, Digest32::ZERO, &request(&[1], false),
        GraphBudget::default())?;
    assert_eq!(run(&source, &WeightedRouteExclusions::default())?, baseline);
    let skipped_vertex = run(&source, &avoid(&[2], &[]))?;
    let fallback = skipped_vertex.path_to(EntityId::new(4))?.ok_or_else(missing)?;
    assert_eq!(fallback.vertices, [1,3,4].map(EntityId::new));
    assert_eq!(fallback.total_cost, 6);
    assert_eq!(skipped_vertex.unreachable, vec![EntityId::new(5)]);
    assert!(skipped_vertex.entries.iter().all(|entry| entry.entity_id != EntityId::new(2)));
    assert_ne!(baseline.witness.projection_digest, skipped_vertex.witness.projection_digest);
    let skipped_edge = run(&source, &avoid(&[], &[2]))?;
    assert_eq!(skipped_edge.path_to(EntityId::new(4))?.ok_or_else(missing)?, fallback);
    let combined = run(&source, &avoid(&[2,5], &[4]))?;
    assert_eq!(combined.path_to(EntityId::new(4))?.ok_or_else(missing)?.total_cost, 9);
    assert!(combined.unreachable.is_empty());
    assert_eq!(combined.path_to(EntityId::new(2))?, None);
    assert_eq!(source.canonical_bytes(), before);
    Ok(())
}

#[test]
fn incoming_parallel_and_zero_cost_edges_obey_the_same_exclusions() -> Result<()> {
    let source = world(4, &[(1,1,2,0),(2,1,2,1),(3,2,3,0),(4,3,2,0),(5,1,3,7)]);
    let outgoing = run(&source, &avoid(&[], &[1]))?;
    let path = outgoing.path_to(EntityId::new(3))?.ok_or_else(missing)?;
    assert_eq!(path.total_cost, 1);
    assert_eq!(path.edges.iter().map(|edge| edge.0).collect::<Vec<_>>(),
        vec![EdgeId::new(2), EdgeId::new(3)]);
    let incoming = shortest_routes_avoiding(&source, Digest32::ZERO, &request(&[3], true),
        &avoid(&[], &[1]), GraphBudget::default())?;
    assert_eq!(incoming.path_to(EntityId::new(1))?.ok_or_else(missing)?.vertices,
        [3,2,1].map(EntityId::new));
    let without_middle = shortest_routes_avoiding(&source, Digest32::ZERO, &request(&[3], true),
        &avoid(&[2], &[]), GraphBudget::default())?;
    assert_eq!(without_middle.path_to(EntityId::new(1))?.ok_or_else(missing)?.total_cost, 7);
    assert!(!without_middle.unreachable.contains(&EntityId::new(2)));
    Ok(())
}

#[test]
fn exclusions_are_canonical_constraints_even_when_the_route_would_not_use_them() -> Result<()> {
    let source = world(6, &[(1,1,2,1),(2,2,3,1),(3,4,5,1),(4,5,6,1)]);
    let first = run(&source, &avoid(&[4,6], &[3,4]))?;
    let reordered = run(&source, &avoid(&[6,4], &[4,3]))?;
    assert_eq!(first, reordered);
    let baseline = run(&source, &WeightedRouteExclusions::default())?;
    let unused_edge = run(&source, &avoid(&[], &[3]))?;
    assert_eq!(baseline.entries, unused_edge.entries);
    assert_eq!(baseline.unreachable, unused_edge.unreachable);
    assert_ne!(baseline.witness.projection_digest, unused_edge.witness.projection_digest);
    assert_ne!(baseline.witness.decision_digest, unused_edge.witness.decision_digest);
    Ok(())
}

#[test]
fn stale_missing_duplicate_and_out_of_projection_handles_refuse_the_whole_analysis() -> Result<()> {
    let source = world(3, &[(1,1,2,1),(2,2,3,1)]);
    for exclusions in [
        avoid(&[0], &[]), avoid(&[99], &[]), avoid(&[1], &[]),
        avoid(&[2,2], &[]), avoid(&[], &[0]), avoid(&[], &[99]), avoid(&[], &[1,1]),
        WeightedRouteExclusions { vertices: vec![(EntityId::new(2), 0)], edges: vec![] },
    ] {
        assert!(matches!(run(&source, &exclusions), Err(error)
            if error.code == ErrorCode::InvalidRequest));
    }
    for exclusions in [
        WeightedRouteExclusions { vertices: vec![(EntityId::new(2), 1)], edges: vec![] },
        WeightedRouteExclusions { vertices: vec![], edges: vec![(EdgeId::new(1), 3)] },
    ] {
        assert!(matches!(run(&source, &exclusions), Err(error)
            if error.code == ErrorCode::Conflict));
    }
    let mut outside = source.clone();
    outside.graph.edges.get_mut(&EdgeId::new(2)).ok_or_else(missing)?.kind = EdgeKind::Requires;
    outside.refresh_hash();
    assert!(matches!(run(&outside, &avoid(&[], &[2])), Err(error)
        if error.code == ErrorCode::InvalidRequest));
    for exclusions in [avoid(&[2;65], &[]), avoid(&[], &[1;65])] {
        assert!(matches!(run(&source, &exclusions), Err(error)
            if error.code == ErrorCode::BudgetExceeded));
    }
    Ok(())
}

#[test]
fn constraints_never_bypass_complete_source_cost_or_work_budgets() -> Result<()> {
    let source = world(4, &[(1,1,2,1),(2,2,4,1),(3,1,3,3),(4,3,4,3)]);
    let exclusions = avoid(&[2], &[2]);
    let baseline = run(&source, &exclusions)?;
    for budget in [
        GraphBudget { max_vertices: 3, ..GraphBudget::default() },
        GraphBudget { max_edges: 3, ..GraphBudget::default() },
        GraphBudget { max_work: baseline.witness.work_units - 1, ..GraphBudget::default() },
    ] {
        assert!(matches!(shortest_routes_avoiding(&source, Digest32::ZERO,
            &request(&[1], false), &exclusions, budget),
            Err(error) if error.code == ErrorCode::BudgetExceeded));
    }
    let exact = GraphBudget { max_work: baseline.witness.work_units, ..GraphBudget::default() };
    assert!(shortest_routes_avoiding(&source, Digest32::ZERO,
        &request(&[1], false), &exclusions, exact).is_ok());
    let mut unavailable = source.clone();
    unavailable.graph.edges.get_mut(&EdgeId::new(2)).ok_or_else(missing)?
        .fields.get_mut("cost").ok_or_else(missing)?
        .presence = Some(FactPresence::Unknown("not measured".to_owned()));
    unavailable.refresh_hash();
    assert!(matches!(run(&unavailable, &exclusions), Err(error)
        if error.code == ErrorCode::PreconditionsFailed));
    let maximum = world(66, &(1..=65).map(|id| (u128::from(id),id,id+1,1)).collect::<Vec<_>>());
    let all_edges = avoid(&[], &(1..=64).collect::<Vec<_>>());
    assert_eq!(run(&maximum, &all_edges)?.entries.len(), 1);
    Ok(())
}

#[test]
fn fallback_analysis_preserves_cancellation_and_source_identity() -> Result<()> {
    let source = world(300, &(1..300).map(|id| (u128::from(id),id,id+1,1)).collect::<Vec<_>>());
    let before = source.canonical_bytes();
    let mut calls = 0;
    let result = shortest_routes_avoiding_with_check(
        &source, Digest32::ZERO, &request(&[1], false), &avoid(&[200], &[]),
        GraphBudget::default(), || {
            calls += 1;
            if calls == 3 {
                Err(DfmcpError::new(ErrorCode::BudgetExceeded, "cancelled fallback analysis"))
            } else { Ok(()) }
        },
    );
    assert!(matches!(result, Err(error) if error.message == "cancelled fallback analysis"));
    assert_eq!(calls, 3);
    assert_eq!(source.canonical_bytes(), before);
    let mut invalid_hash = source.clone();
    invalid_hash.tick = GameTick(11);
    assert!(run(&invalid_hash, &avoid(&[200], &[])).is_err());
    Ok(())
}

// Independent oracle enumerates simple paths in the constrained relation set.
// Nonnegative costs and secondary hop minimization imply an optimum is simple.
fn oracle(edges: &[Edge], roots: &[u64], incoming: bool,
    forbidden_vertices: &BTreeSet<u64>, forbidden_edges: &BTreeSet<u128>) -> BTreeMap<u64, Label>
{
    let mut best = BTreeMap::new();
    for &root in roots {
        let mut stack = vec![(root, 0_u64, 0_u32, BTreeSet::from([root]), None, None)];
        while let Some((node, cost, hops, seen, parent, edge)) = stack.pop() {
            let candidate = (cost, hops, root, parent, edge);
            if best.get(&node).is_none_or(|prior| candidate < *prior) {
                best.insert(node, candidate);
            }
            for &(id, a, b, weight) in edges {
                let (from, to) = if incoming { (b,a) } else { (a,b) };
                if from != node || seen.contains(&to)
                    || forbidden_vertices.contains(&to) || forbidden_edges.contains(&id)
                { continue; }
                let mut next = seen.clone();
                next.insert(to);
                stack.push((to, cost+weight, hops+1, next, Some(node), Some(id)));
            }
        }
    }
    best
}

#[test]
fn every_small_digraph_and_exclusion_subset_matches_independent_path_enumeration() -> Result<()> {
    let pairs = [(1,2),(1,3),(2,1),(2,3),(3,1),(3,2)];
    for topology in 0_u32..64 {
        let edges: Vec<Edge> = pairs.iter().enumerate()
            .filter(|(index, _)| topology & (1 << index) != 0)
            .map(|(index, &(from,to))| (index as u128+1, from,to,index as u64 % 3))
            .collect();
        let source = world(3, &edges);
        for edge_mask in 0_u32..(1 << edges.len()) {
            let forbidden_edges: BTreeSet<u128> = edges.iter().enumerate()
                .filter(|(index, _)| edge_mask & (1 << index) != 0)
                .map(|(_, edge)| edge.0).collect();
            for vertex_mask in 0_u32..8 {
                let forbidden_vertices: BTreeSet<u64> = (1..=3)
                    .filter(|id| vertex_mask & (1 << (id-1)) != 0).collect();
                for roots in [&[1][..], &[1,3][..]] {
                    if roots.iter().any(|id| forbidden_vertices.contains(id)) { continue; }
                    for incoming in [false,true] {
                        let constraints = avoid(
                            &forbidden_vertices.iter().copied().collect::<Vec<_>>(),
                            &forbidden_edges.iter().copied().collect::<Vec<_>>());
                        let result = shortest_routes_avoiding(&source, Digest32::ZERO,
                            &request(roots, incoming), &constraints, GraphBudget::default())?;
                        let expected = oracle(&edges, roots, incoming,
                            &forbidden_vertices, &forbidden_edges);
                        let actual: BTreeMap<u64, Label> = result.entries.iter().map(|entry| (
                            entry.entity_id.get(), (entry.total_cost,entry.hops,entry.root.get(),
                                entry.parent.map(EntityId::get),entry.via_edge.map(EdgeId::get))
                        )).collect();
                        assert_eq!(actual, expected,
                            "topology={topology} edges={edge_mask} vertices={vertex_mask} roots={roots:?} incoming={incoming}");
                        assert_eq!(result.unreachable, (1..=3)
                            .filter(|id| !forbidden_vertices.contains(id) && !expected.contains_key(id))
                            .map(EntityId::new).collect::<Vec<_>>());
                        for entry in &result.entries {
                            let path = result.path_to(entry.entity_id)?.ok_or_else(missing)?;
                            assert!(path.vertices.iter().all(|id| !forbidden_vertices.contains(&id.get())));
                            assert!(path.edges.iter().all(|edge| !forbidden_edges.contains(&edge.0.get())));
                            assert_eq!(path.total_cost, path.edges.iter().map(|edge| edge.2).sum::<u64>());
                        }
                    }
                }
            }
        }
    }
    Ok(())
}
