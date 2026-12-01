"""One read acquisition for complete original rooms and route-aware furnishings.

The injected acquisition port is trusted I/O, not caller-supplied JSON. The
ordinary implementation delegates to the existing strict route-review reader.
No placement, batch write, native method, new credential or retry is introduced.
Beads: df-dfhack-bridge-plane-c-pic.3/.4/.5; dfmcp-wp-pln01-spatial-blueprint-layout-pwd.
"""
from __future__ import annotations

from typing import Callable

from furniture_plan import canonical, integer, require
from room_provisioning import RoomPlan
import room_route_handoff as model
import route_furniture_allocation as routes
import route_furniture_fixed_order as fixed
import route_furniture_optimal as optimal
import route_furniture_review as reviews
import route_furniture_sequence as sequencing

MAX_OUTPUT = 256 * 1024
EXPORT_WORK = 100_000
SCHEMA = 'dfmcp.room-route-workflow/1'
SEQUENCED_SCHEMA = 'dfmcp.room-route-workflow/2'


def validate_delivery_options(*, sequence_deliveries: bool = False,
                              minimize_delivery_cost: bool = False,
                              require_optimal_delivery: bool = False,
                              max_search_nodes: int = optimal.MAX_SEARCH_NODES) -> str:
    """Reject inconsistent modes before inputs or acquisition consume resources."""
    require(all(type(flag) is bool for flag in
                (sequence_deliveries, minimize_delivery_cost, require_optimal_delivery)),
            'room delivery mode requires Boolean options')
    integer(max_search_nodes, 1, optimal.MAX_SEARCH_NODES)
    require(not minimize_delivery_cost or sequence_deliveries,
            'delivery cost optimization requires sequencing')
    require(not require_optimal_delivery or minimize_delivery_cost,
            'required optimality needs delivery cost optimization')
    require(minimize_delivery_cost or max_search_nodes == optimal.MAX_SEARCH_NODES,
            'delivery search limit requires cost optimization')
    return ('minimum_delivery_cost' if minimize_delivery_cost else
            'sequenced_delivery' if sequence_deliveries else 'fixed_delivery_order')


def acquire_native(request, origin, size, authority, budget, original=None):
    """Reuse one complete map/inventory bracket, closed before graph analysis."""
    from route_furniture_inventory import Region
    from route_furniture_review_runtime import acquire
    return acquire(request, Region(origin, size), authority, budget, original)


def _guard(authority, budget) -> None:
    budget.remaining()
    authority.guard()
    budget.remaining()


def _acquire(request, origin, size, authority, budget, original, acquire):
    _guard(authority, budget)
    if original is not None:
        require(original.endpoint == f'{authority.address[0]}:{authority.address[1]}'
                and (original.origin, original.size) == (origin, size),
                'current endpoint or region differs from original room-route scope')
    raw, source, candidates, types, counts = acquire(
        request, origin, size, authority, budget, original)
    _guard(authority, budget)
    require(type(source) is reviews.Source, 'closed room-route source required')
    source.__post_init__()
    require(source.endpoint == f'{authority.address[0]}:{authority.address[1]}'
            and (source.origin, source.size) == (origin, size), 'acquisition substituted room-route scope')
    if original is not None:
        original.permits(source)
    terrain = routes.decode_terrain(raw, budget.work)
    require((terrain.digest, terrain.folder, terrain.site, terrain.tick, terrain.paused,
             terrain.dimensions, terrain.origin, terrain.size) ==
            (source.map_sha256, request.folder, request.site, source.tick, True,
             source.dimensions, origin, size), 'room-route map differs from selected source')
    return raw, source, candidates, types, counts


def _reserve(authority, budget) -> routes.Work:
    allowance = min(routes.MAX_WORK, budget.work_steps - EXPORT_WORK)
    require(allowance > 0, 'no room-route solve allowance after export reservation')
    budget.work_steps -= allowance
    return routes.Work(allowance, lambda: _guard(authority, budget))


def packet(operation: str, result=None, handoff=None) -> dict:
    success = result is not None
    binding = result.get('request_binding') if success else None
    sequenced = binding is not None and binding['policy'] == model.SEQUENCED_POLICY
    value = {'schema': SEQUENCED_SCHEMA if sequenced else SCHEMA, 'operation': operation, 'ok': success,
        'result': result, 'handoff': handoff,
        'error': None if success else {'code': 'ROOM_ROUTE_REFUSED',
            'detail': 'Original intent, source, input, authority or budget refused. No room-route result established.'},
        'agent_turn': {'schema': 'dfmcp.agent_turn/1', 'operation': 'rooms.route.' + operation,
            'phase': 'propose' if operation in ('create', 'bind') else 'inspect',
            'session_id': None, 'turn_id': None, 'request_id': None, 'anchor': None,
            'continuity': {'status': 'indeterminate', 'basis': None, 'gap': None},
            'profile': 'tactical', 'briefing': {'runtime_admitted': False,
                'mutation_admissible': False, 'room_completion_proven': False,
                'status': result['status'] if success else 'unestablished'},
            'changes': [], 'attention': [], 'active_work': [], 'affordances': [],
            'recommendations': [], 'references': [] if not success else [
                {'kind': 'original_room_plan', 'digest': result['room_plan_digest'],
                 'canonical_world_anchor': False},
                {'kind': 'original_room_route_handoff', 'digest': result.get('handoff_digest'),
                 'canonical_world_anchor': False},
                *([{'kind': 'current_room_route_source', **result['source']}]
                  if result.get('source') is not None else [])],
            'coverage': {'complete_original_intent': success,
                'fresh_read_requested': operation in ('create', 'check'),
                'active_effects': 'not_queried', 'canonical_world_anchor': False},
            'uncertainty': [
                'Room intent, original items and full delivery order must all match; nested allocation alone is not readiness.',
                'Equal paused map endpoints bracket inventory, not an atomic cross-profile snapshot.',
                'This unstarted-plan diagnostic grants no placement or room-assignment authority and is not a native commit gate.',
                'No current room usability, continuous stability, native hauling or effect reconciliation is proved.'],
            'budget': {'maximum_output_bytes': MAX_OUTPUT, 'token_count_measured': False}}}
    if sequenced:
        value['agent_turn']['coverage']['request_binding'] = binding
        value['agent_turn']['uncertainty'].append(
            'Creation permits added delivery dependencies only; checks preserve the complete original room, selected items and frozen order.')
        allocation = result.get('allocation')
        proof = allocation.get('delivery_optimization') if allocation is not None else None
        if proof is not None:
            value['agent_turn']['briefing'].update(
                delivery_cost_optimality_proven=proof['cost_optimality_proven'],
                delivery_cost_gap=proof['absolute_cost_gap'])
            value['agent_turn']['uncertainty'].append(
                'Delivery cost proof is limited to supplied items and the captured target-removal route model; it does not minimize native hauling time.')
    return value


def encode(value: dict) -> bytes:
    raw = canonical(value) + b'\n'
    require(len(raw) <= MAX_OUTPUT, 'complete room-route response exceeds output reservation')
    return raw


def _finish(operation, room, allocation, assessment, source, handoff, work, authority, budget,
            *, binding=None, delivery_planning=None):
    _guard(authority, budget)
    result = {'status': assessment['status'] if assessment is not None else allocation['status'],
        'room_plan': room.json(), 'room_plan_digest': room.digest,
        'handoff_digest': handoff.digest if handoff is not None else None,
        'allocation': allocation, 'assessment': assessment,
        'plan': assessment['plan'] if assessment is not None else None,
        'source': source.json(), 'structural_work_units': work.used,
        'structural_work_reserved': work.maximum,
        'original_request_unchanged': True, 'room_completion_proven': False,
        'placement_gate_enforced': False, 'game_effect_performed': False,
        'native_acquisition_independently_attested': False}
    if binding is not None:
        result['request_binding'] = binding
        result['original_request_unchanged'] = binding['original_request_unchanged']
    if delivery_planning is not None:
        result['delivery_planning'] = delivery_planning
    # Export an original artifact only for create. Check returns its identity and
    # complete diagnostics, never a newly allocated or silently replaced review.
    artifact = handoff.json(budget.work) if operation == 'create' and handoff is not None else None
    output = encode(packet(operation, result, artifact))
    _guard(authority, budget)  # Serialization cannot bypass current authority.
    return output


def create(room: RoomPlan, origin: tuple[int, int, int], size: tuple[int, int, int],
           authority, budget, *, max_route_steps: int = routes.MAX_ROUTE_STEPS,
           sequence_deliveries: bool = False, minimize_delivery_cost: bool = False,
           require_optimal_delivery: bool = False,
           max_search_nodes: int = optimal.MAX_SEARCH_NODES,
           acquire: Callable = acquire_native) -> bytes:
    """Select NEW items, optionally order/optimize them, then assess the whole room.

    Default mode preserves the exact original request. Explicit sequencing uses
    the versioned added-dependency policy without changing furnishing constraints.
    A complete handoff may retain blocked/unknown intent for later rechecking;
    only result.plan is conditional on combined readiness. Shortage has no handoff.
    """
    mode = validate_delivery_options(sequence_deliveries=sequence_deliveries,
        minimize_delivery_cost=minimize_delivery_cost, require_optimal_delivery=require_optimal_delivery,
        max_search_nodes=max_search_nodes)
    integer(max_route_steps, 0, routes.MAX_ROUTE_STEPS)
    require(budget.work_steps > EXPORT_WORK, 'reserve complete room-route export before contact')
    room = model.check_region(room, origin, size, budget.work)
    request = room.request()
    raw, source, candidates, types, _ = _acquire(
        request, origin, size, authority, budget, None, acquire)
    work = _reserve(authority, budget)
    if minimize_delivery_cost:
        effective, allocation = optimal.allocate_optimal_routes(request, candidates, raw, work.check,
            max_route_steps=max_route_steps, maximum_work=work.maximum,
            max_search_nodes=max_search_nodes, require_optimal=require_optimal_delivery)
    elif sequence_deliveries:
        effective, allocation = sequencing.allocate_sequenced_routes(request, candidates, raw, work.check,
            max_route_steps=max_route_steps, maximum_work=work.maximum)
    else:
        effective, allocation = fixed.allocate_fixed_order_routes(request, candidates, raw, work.check,
            max_route_steps=max_route_steps, maximum_work=work.maximum)
    work.used = allocation['work_units']
    binding = None
    if sequence_deliveries:
        binding = model.request_binding(room, effective, work, allow_added_dependencies=True)
    else:
        require(canonical(effective.json()) == canonical(request.json()), 'allocator changed original room request')
    assessment, handoff = None, None
    if allocation['status'] == 'allocated':
        selected_types = {}
        for row in allocation['assignments']:
            work()
            selected_types[row['item']] = types[row['item']]
        review = reviews.create(effective, allocation, source, selected_types, work)
        handoff = model.RoomRouteHandoff.create(room, review, work,
                                               allow_added_dependencies=sequence_deliveries)
        allowance = work.maximum - work.used
        require(allowance > 0, 'no complete room check allowance remains')
        assessment = model.revalidate(handoff, candidates, types, raw, source,
                                      work.check, maximum_work=allowance)
        work.used += assessment['work_units']
    work.check()
    planning = ({'mode': mode, 'require_optimal_delivery': require_optimal_delivery,
                 'maximum_search_nodes': max_search_nodes if minimize_delivery_cost else None}
                if sequence_deliveries else None)
    return _finish('create', room, allocation, assessment, source, handoff, work, authority, budget,
                   binding=binding, delivery_planning=planning)


def check(handoff: model.RoomRouteHandoff, authority, budget,
          *, acquire: Callable = acquire_native) -> bytes:
    """Refresh exactly the retained region/items/room; never rerun allocation."""
    require(type(handoff) is model.RoomRouteHandoff, 'complete original room-route handoff required')
    require(budget.work_steps > EXPORT_WORK, 'reserve complete room check export before contact')
    room, review = handoff.unpack(budget.work)
    _, request, original, _ = review.unpack(budget.work)
    raw, source, candidates, types, _ = _acquire(
        request, original.origin, original.size, authority, budget, original, acquire)
    work = _reserve(authority, budget)
    assessment = model.revalidate(handoff, candidates, types, raw, source,
                                  work.check, maximum_work=work.maximum)
    work.used = assessment['work_units']
    return _finish('check', room, None, assessment, source, handoff, work, authority, budget,
                   binding=assessment.get('request_binding'))
