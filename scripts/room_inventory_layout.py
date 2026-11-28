"""Site a complete room project against one released operations/1.4 inventory."""
from __future__ import annotations

from construction_receipt import Manifest, decode_operations
import furniture_inventory as inventory
from furniture_allocation import _maximum_matching, allocate, compatible_item
from furniture_plan import MAX_STEPS, canonical, integer, require
import room_layout as layout
from room_furniture_handoff import RoomFurnitureHandoff
from room_provisioning import RoomPlan

SCHEMA = 'dfmcp.inventory-room-layout/1'
MAX_REPORT = 160 * 1024


def prepare(raw: bytes, guard: layout.Guard):
    request, profiles, work = layout.prepare_request(raw, guard)
    for area in request['areas']:
        for constraint in area['item_constraints'].values():
            require(not constraint.get('max_vertical_distance'),
                    'cross-level item movement requires the observed route allocator')
    return request, profiles, work


def _domain_supply(request, profiles, candidates, work):
    """Prove unavoidable shortages with a relaxation of every possible placement."""
    slots = [slot for profile in profiles for slot in profile.furnishings]
    (x, y, _), (width, height, _) = request['region']['origin'], request['region']['size']
    edges = [{} for slot in slots]
    for item in candidates:
        work()
        px, py, _ = item.position
        # Even the nearest tile in this rectangle may be unusable for a real
        # slot. Ignoring that geometry can only increase apparent supply.
        nearest = max(x - px, px - (x + width - 1), 0) + max(y - py, py - (y + height - 1), 0)
        for slot, possible in zip(slots, edges):
            work()
            if len(possible) < len(slots) and nearest <= slot.max_distance and compatible_item(slot, item):
                possible[item.id] = 0
    # For N slots, retaining N neighbors per slot preserves the existence of
    # a full matching. Every deficient subset has fewer than N neighbors, so
    # its reported neighbor IDs cover that subset's entire eligible census.
    owners, deficiency = _maximum_matching(tuple(edges), work)
    witness = None
    if deficiency is not None:
        witness = {'slots': [slots[index].name for index in deficiency['rows']],
                   'candidate_items': deficiency['candidate_items'],
                   'missing_at_least': deficiency['missing']}
    return {'scope': 'all_targets_anywhere_in_the_declared_same_level_region',
            'requested_slots': len(slots), 'maximum_assignable_in_relaxed_domain': len(owners),
            'shortage': witness}


def _shortfall_cap(maximum, minimize):
    require(type(minimize) is bool, 'minimize_missing_items must be boolean')
    return integer((MAX_STEPS if minimize else 0) if maximum is None else maximum, 0, MAX_STEPS)


def evaluate(prepared, capture: bytes, manifest: Manifest, address: str, site=None,
             *, max_missing_items: int | None = None, minimize_missing_items: bool = False) -> dict:
    max_missing_items = _shortfall_cap(max_missing_items, minimize_missing_items)
    request, profiles, work = prepared
    observed = decode_operations(capture, work)
    require((observed.folder, observed.site) == (request['world_folder'], request['site']),
            'inventory is not from the requested fortress')
    inventory.endpoint(address)
    manifest.encode()
    if site is not None:
        require(address == site.address, 'inventory endpoint differs from the replayed map')
        site.check_census(observed, manifest)
    candidates, counts = inventory.eligible_items(observed, request['excluded_items'], work)
    tested = shortages = terrain_refusals = 0

    def reject_site(plan: RoomPlan) -> str | int | None:
        nonlocal tested, shortages, terrain_refusals
        slots = plan.request()
        allocation = allocate(slots, candidates, work)
        tested += 1
        missing = len(slots.slots) - allocation['maximum_assignable']
        if missing > max_missing_items:
            shortages += 1
            return 'inventory_shortage'
        if site is not None:
            survey, _ = site.survey(plan, work)
            if survey['status'] == 'blocked':
                terrain_refusals += 1
                return 'terrain_blocked'
        return missing if minimize_missing_items else None

    supply = _domain_supply(request, profiles, candidates, work)
    domain_missing = supply['requested_slots'] - supply['maximum_assignable_in_relaxed_domain']
    if domain_missing <= max_missing_items:
        result = layout._search(request, profiles, work, reject_site,
                                stock_floor=domain_missing if minimize_missing_items else None)
    else:
        result = {'status': 'inventory_shortage_in_domain',
                  'search': {'nodes_visited': 0, 'domain_exhausted': False,
                             'stop_reason': ('inventory_shortfall_exceeds_allowance' if max_missing_items
                                             else 'insufficient_distinct_furniture_for_any_layout'),
                             'work_limit': work.maximum, 'node_limit': request['search']['max_nodes']}}
    handoff = survey = dig = shortfall = None
    if result['status'] == 'layout_found':
        plan = RoomPlan.decode(canonical(result['room_plan']), work)
        slots = plan.request()
        selection = allocate(slots, candidates, work)
        if minimize_missing_items:
            require(result['stock_optimization']['selected_missing'] == len(slots.slots) - selection['maximum_assignable'],
                    'replayed allocation differs from selected stock score')
        if selection['status'] == 'allocated':
            allocation = inventory.bind_allocation(slots, selection, observed, address, manifest, work)
            handoff = RoomFurnitureHandoff(plan, allocation, checkpoint=work).json()
        else:
            needs = selection['replenishment']
            require(0 < needs['minimum_additional_items'] <= max_missing_items,
                    'selected room exceeds the original stock shortfall allowance')
            result['status'] = 'layout_requires_furniture'
            shortfall = {'room_plan': plan.json(), 'furniture_request_digest': slots.digest,
                         'maximum_assignable': selection['maximum_assignable'],
                         'shortage': selection['shortage'], 'replenishment': needs}
        if site is not None:
            survey, dig = site.summarize(plan, work)

    source = {**inventory.source_reference(observed), 'endpoint': address,
              'native_generation': manifest.generation, 'df_version': manifest.df_version,
              'dfhack_version': manifest.dfhack_version}
    report = {'schema': SCHEMA, 'request': request, 'source': source,
              'projection': inventory.projection_summary(observed, counts), 'domain_supply': supply,
              'status': result['status'], 'search': result['search'],
              'complete_layouts_checked_for_inventory': tested,
              'layouts_rejected_for_inventory_shortage': shortages,
              'room_handoff': handoff, 'terrain_observed': False, 'items_reserved': False,
              'game_effect_performed': False, 'production_admitted': False}
    if minimize_missing_items:
        report['stock_optimization'] = result.get('stock_optimization') or {
            'objective': 'minimum-missing-furniture/1', 'domain_lower_bound': domain_missing,
            'first_feasible_missing': None, 'selected_missing': None, 'selected_plan_digest': None,
            'minimum_missing_in_domain_proven': False, 'stop_reason': 'domain_lower_bound_exceeds_allowance',
            'tie_break': request.get('objective', 'first_in_deterministic_search_order')}
    if max_missing_items or minimize_missing_items:
        report.update(max_missing_items=max_missing_items, stock_shortfall=shortfall)
    if 'optimization' in result:
        report['optimization'] = dict(result['optimization'])
        report['optimization']['scope'] += ('_within_captured_stock_shortfall_allowance'
                                            if max_missing_items else '_with_complete_captured_inventory_assignment')
        if minimize_missing_items:
            report['optimization']['scope'] += '_at_selected_furniture_shortage'
    if 'residual_partition' in result:
        report['residual_partition'] = result['residual_partition']
    if site is not None:
        report.update(schema='dfmcp.terrain-inventory-room-layout/1', request=site.original,
                      constrained_request=request, map_source=site.source,
                      map_compilation_digest=site.compilation_digest,
                      map_endpoint=site.address, terrain_observed=True, terrain_survey=survey,
                      layouts_rejected_by_final_terrain_survey=terrain_refusals,
                      excavation_handoff=dig, independent_capture_atomicity_proven=False)
        if 'optimization' in report:
            optimization = report['optimization']
            optimization['scope'] += '_and_replayed_padded_terrain'
            if site.original.get('objective') == 'minimum-observed-excavation/1':
                optimization['cost_evidence'] = 'replayed_complete_padded_map'
                if survey is not None:
                    remaining = survey['target_counts']['remaining_wall']
                    require(optimization['score']['excavation_cost'] == remaining,
                            'selected excavation cost differs from observed remaining wall targets')
                    optimization['observed_wall_targets'] = remaining
                    optimization['observed_floor_targets'] = survey['target_counts']['observed_floor']
    work()
    report['search']['work_units'] = work.used
    if site is not None:
        report['combined_work_units'] = site.work.used
    require(len(canonical(report)) <= (512 * 1024 if site is not None else MAX_REPORT), 'complete inventory layout report exceeds its byte bound')
    return report


def acquire(raw: bytes, authority: inventory.Authority, budget: inventory.Budget, emit: str,
            *, terrain_archive: bool = False, max_missing_items: int | None = None, minimize_missing_items: bool = False) -> bytes:
    max_missing_items = _shortfall_cap(max_missing_items, minimize_missing_items)
    authority.guard()

    def guard():
        budget.work()
        # During CPU-only search, poll read authority at bounded intervals.
        # The client checks it at I/O boundaries and again before publication.
        if budget.work_steps % 128 == 0:
            authority.guard()
    address = f'{authority.address[0]}:{authority.address[1]}'
    site = None
    if terrain_archive:
        from room_inventory_terrain import CapturedSite
        site = CapturedSite.replay(raw, address, guard)
        prepared = prepare(canonical(site.constrained), site.work)
    else:
        require(emit != 'excavation-handoff', 'excavation export requires an archived terrain capture')
        prepared = prepare(raw, guard)
    with inventory.InventoryClient(authority, budget) as client:
        manifest, capture = client.capture_once()
    report = evaluate(prepared, capture, manifest, address, site, max_missing_items=max_missing_items,
                      minimize_missing_items=minimize_missing_items)
    report.update(native_capture_established=True, capture_release_verified=True)
    if emit == 'room-handoff':
        require(report['room_handoff'] is not None, 'a complete room allocation is required for export')
        result = canonical(report['room_handoff'])
    elif emit == 'room-plan':
        selected = report['room_handoff'] or report.get('stock_shortfall')
        require(selected is not None, 'a complete sited room plan is required for export')
        result = canonical(selected['room_plan'])
    elif emit == 'excavation-handoff':
        require(report['excavation_handoff'] is not None, 'site has no complete residual excavation proposal')
        result = canonical(report['excavation_handoff'])
    else:
        require(emit == 'report', 'unsupported inventory layout export')
        result = canonical(report)
    guard()
    authority.guard()
    return result
