"""Find candidate log IDs in one released operations/1.4 capture for Workshop/1.20."""
from __future__ import annotations

from dataclasses import dataclass
from types import MappingProxyType
from typing import Mapping

from build_placement_wire import require
from construction_receipt import Item, decode_operations
from furniture_inventory import InventoryClient, source_reference


def _inside(point, cuboid):
    return all(cuboid[i] <= coordinate <= cuboid[i + 3] for i, coordinate in enumerate(point))


@dataclass(frozen=True)
class LogInventory:
    items: Mapping[int, Item]
    summary: dict

    @property
    def ids(self):
        # The native decoder requires strictly increasing IDs throughout the roster.
        return tuple(self.items)

    def check_source(self, source):
        expected = self.summary
        require((source['folder'], source['site'], source['tick'], source['df_version'],
                 source['dfhack_version']) ==
                (expected['world_folder'], expected['site'], expected['game_tick'],
                 expected['df_version'], expected['dfhack_version']),
                'the log inventory and workshop concern different fortresses, software or ticks')

    def check_selection(self, item_id, position, native_type, material, material_index):
        item = self.items.get(item_id)
        require(item is not None and (tuple(position), native_type, material, material_index) ==
                (item.position, item.native_type, item.material, item.material_index),
                'workshop log differs from the observed inventory item')


def project_logs(raw, manifest, guard, scope=None, protected=()):
    observed = decode_operations(raw, guard)
    require(observed.paused, 'workshop log discovery requires a paused inventory capture')
    manifest.encode()
    related = set()
    for _, item_id, _, _ in observed.attachments:
        guard()
        related.add(item_id)
    for item in observed.items.values():
        guard()
        if item.container is not None:
            related.add(item.container)
    logs = {}
    wood_items = 0
    for item in observed.items.values():
        guard()
        if item.kind != 'WOOD':
            continue
        wood_items += 1
        # Operations exposes nine item flags. Only on_ground may be set.
        # Workshop must still establish plant-WOOD, wear, other flags/refs,
        # visibility, ground tile, walk group, footprint and worker eligibility.
        if (item.flags != 1 << 6 or item.holder is not None or item.container is not None
                or item.id in related or item.stack < 1 or item.material < 0
                or not all(0 <= c <= 32767 for c in item.position)):
            continue
        if scope is not None and not _inside(item.position, scope):
            continue
        if any(_inside(item.position, area) for area in protected):
            continue
        logs[item.id] = item
    return LogInventory(MappingProxyType(logs), {
        **source_reference(observed), 'native_generation': manifest.generation,
        'df_version': manifest.df_version, 'dfhack_version': manifest.dfhack_version,
        'roster_items': len(observed.items), 'wood_items': wood_items,
        'candidate_logs': len(logs)})


def acquire_logs(authority, budget, scope=None, protected=()):
    with InventoryClient(authority, budget) as client:
        manifest, raw = client.capture_once()
    result = project_logs(raw, manifest, budget.work, scope, protected)
    result.summary.update(endpoint=f'{authority.address[0]}:{authority.address[1]}',
                          capture_release_verified=True)
    authority.guard()
    budget.remaining()
    return result
