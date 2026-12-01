"""Strict read-only Tree/1.21 capture decoding and observed harvest readiness.

The native field order is defined by bridge/common/tree_harvest.h. Geometry,
southeast-trunk selection and direct effect scope match the Rust Tree adapter.
A root is a coordinate predicate, never a stable plant identity. This module
does not prepare, designate, reserve tools, assign workers or advance game time.
Bead: dfmcp-reality-wiring-proof-4bf.14.
"""
from __future__ import annotations

import hashlib
import math
from typing import Callable

from build_placement_wire import MAX_I32, MAX_TICK, MAX_U64, Reader, integer, require, text

MAX_CAPTURE_BYTES = 128 * 1024
MAX_CELLS = 2048
WORKER_FIELDS = ('visible', 'adult', 'sane', 'labor', 'labor_valid', 'job_available', 'reachable')
TOOL_FIELDS = ('axe', 'visible', 'reciprocal', 'reachable')
OFFER_FLAGS = (1 << 14) | (1 << 28) | (1 << 29)
Guard = Callable[[], None]


def idle() -> None:
    """Pure decoders still enforce every fixed structural bound."""


def _position(reader, dimensions):
    return [integer(reader.number(4), 0, dimension - 1) for dimension in dimensions]


def _cell(reader, dimensions):
    cell = {'position': _position(reader, dimensions),
            'presence': integer(reader.number(1), 0, 2)}
    if cell['presence'] == 2:
        cell.update((name, reader.number(4)) for name in
                    ('tile_type', 'designation_other', 'occupancy', 'block_other'))
        cell.update(temperature=[reader.number(2), reader.number(2)],
                    dig=integer(reader.number(1), 0, 7), liquid=integer(reader.number(1), 0, 7),
                    designated=reader.flag())
    return cell


def _actors(reader, dimensions, guard):
    workers = []
    for _ in range(integer(reader.number(1), 0, 32)):
        guard()
        identity = integer(reader.number(4), 0, MAX_I32 - 1)
        require(not workers or workers[-1]['id'] < identity, 'unordered Tree workers')
        worker = {'id': identity, 'position': _position(reader, dimensions)}
        worker.update((name, reader.flag()) for name in WORKER_FIELDS)
        worker['eligible'] = all(worker[name] for name in WORKER_FIELDS)
        workers.append(worker)
    tools = []
    for _ in range(integer(reader.number(1), 0, 8)):
        guard()
        identity = integer(reader.number(4), 0, MAX_I32 - 1)
        require(not tools or tools[-1]['id'] < identity, 'unordered Tree tools')
        tool = {'id': identity, 'flags': reader.number(4), 'flags2': reader.number(4),
                'holder': integer(reader.number(4), 0, MAX_I32 - 1),
                'role': integer(reader.number(4, signed=True), -1, 2),
                'position': _position(reader, dimensions)}
        tool.update((name, reader.flag()) for name in TOOL_FIELDS)
        tool['offered'] = (all(tool[name] for name in TOOL_FIELDS) and tool['role'] == 0
                           and tool['flags2'] == 0 and tool['flags'] & ~OFFER_FLAGS == 0)
        tools.append(tool)
    return workers, tools


def _geometry(capture, guard):
    """Check even incomplete native halos before exposing any body evidence."""
    c = capture
    if not c['mature']:
        require(c['size'] == [0, 0, 0] and not c['body'] and not c['cells']
                and c['species'] == -1 and c['designation'] == [0, 0, 0]
                and not any(c[k] for k in ('alive', 'complete', 'existing_job', 'workers', 'tools')),
                'non-tree capture contains tree evidence')
        return None
    require(c['root_presence'] == 2 and all(1 <= side <= 64 for side in c['size']),
            'invalid mature Tree geometry')
    width, height, levels = c['size']
    volume = math.prod(c['size'])
    halo_volume = (width + 2) * (height + 2) * levels
    require(volume <= MAX_CELLS and halo_volume <= MAX_CELLS, 'Tree geometry exceeds native bound')
    x1, y1 = c['root'][0] - width // 2, c['root'][1] - height // 2
    z1 = c['root'][2]
    require(x1 > 0 and y1 > 0 and x1 + width < c['dimensions'][0]
            and y1 + height < c['dimensions'][1] and z1 + levels < c['dimensions'][2]
            and len(c['cells']) == halo_volume, 'Tree halo differs from its bounded body domain')
    for index, cell in enumerate(c['cells']):
        guard()
        plane, dx = divmod(index, width + 2)
        dz, dy = divmod(plane, height + 2)
        require(cell['position'] == [x1 - 1 + dx, y1 - 1 + dy, z1 + dz],
                'Tree cells are not the exact ordered halo')
    if any(cell['presence'] != 2 for cell in c['cells']):
        require(not c['body'] and not c['complete'] and c['designation'] == [0, 0, 0]
                and not c['existing_job'] and not c['workers'] and not c['tools'],
                'unobserved Tree halo exposes body or readiness evidence')
        return None
    require(len(c['body']) == volume, 'Tree body is incomplete')
    xx, yy = width // 2, height // 2
    require(c['body'][yy * width + xx] & 1 != 0, 'Tree root has no observed trunk')
    while xx + 1 < width and yy + 1 < height:
        guard()
        if c['body'][yy * width + xx + 1] & 1:
            xx += 1
        elif c['body'][(yy + 1) * width + xx] & 1:
            yy += 1
        else:
            break
    require(c['designation'] == [x1 + xx, y1 + yy, z1], 'Tree southeast designation differs')
    # markPlant also changes the complete target map block's scheduling flag.
    target = c['designation']
    low = [min(x1 - 1, target[0] // 16 * 16), min(y1 - 1, target[1] // 16 * 16), z1]
    high = [max(x1 + width, min(target[0] // 16 * 16 + 15, c['dimensions'][0] - 1)),
            max(y1 + height, min(target[1] // 16 * 16 + 15, c['dimensions'][1] - 1)),
            z1 + levels - 1]
    return low + high


def decode_capture(raw: bytes, guard: Guard = idle) -> dict:
    """Decode one complete canonical capture; unavailable evidence stays unavailable."""
    guard()
    reader = Reader(raw, MAX_CAPTURE_BYTES)
    require(reader.take(8) == b'DFMTC021', 'not a Tree/1.21 capture')
    generation = integer(reader.number(8), 1, MAX_U64 - 1)
    sequence = integer(reader.number(8), 0, MAX_U64 - 1)
    tick = integer(reader.number(8), 0, MAX_TICK)
    site = integer(reader.number(4), 0, MAX_I32)
    dimensions = [integer(reader.number(4), 1, 32768) for _ in range(3)]
    next_item = integer(reader.number(4), 0, MAX_I32)
    folder = text(reader.bounded(512), 512)
    root = _position(reader, dimensions)
    root_presence = integer(reader.number(1), 0, 2)
    species = reader.number(4, signed=True)
    size = [reader.number(4) for _ in range(3)]
    designation = _position(reader, dimensions)
    paused, mature, alive, complete, existing_job = (reader.flag() for _ in range(5))
    body = []
    for _ in range(integer(reader.number(2), 0, MAX_CELLS)):
        guard()
        body.append(reader.number(2))
    cells = []
    for _ in range(integer(reader.number(2), 0, MAX_CELLS)):
        guard()
        cells.append(_cell(reader, dimensions))
    workers, tools = _actors(reader, dimensions, guard)
    reader.finish()
    capture = dict(generation=generation, sequence=sequence, tick=tick, site=site,
                   dimensions=dimensions, next_item=next_item, folder=folder, root=root,
                   root_presence=root_presence, species=species, size=size, designation=designation,
                   paused=paused, mature=mature, alive=alive, complete=complete,
                   existing_job=existing_job, body=body, cells=cells, workers=workers, tools=tools)
    capture['effect_scope'] = _geometry(capture, guard)
    target = next((cell for cell in cells if cell['position'] == designation), None)
    eligible_workers = [worker for worker in workers if worker['eligible']]
    offered_tools = [tool for tool in tools if tool['offered']]
    blockers = [reason for blocked, reason in (
        (not paused, 'game_not_paused'),
        (root_presence != 2, 'root_not_visible'),
        (not mature, 'no_mature_tree_at_root'),
        (mature and not alive, 'tree_not_alive'),
        (mature and not complete, 'tree_capture_incomplete'),
        (existing_job, 'existing_target_job'),
        (mature and species < 0, 'tree_species_unknown'),
        (mature and not body, 'tree_body_unavailable'),
        (mature and not cells, 'tree_halo_unavailable'),
        (sequence >= MAX_U64 - 1, 'sequence_exhausted'),
        (any(cell['presence'] != 2 for cell in cells), 'tree_halo_not_fully_visible'),
        (any(cell.get('liquid', 0) for cell in cells), 'tree_halo_liquid'),
        (any(any(t > 10080 for t in cell.get('temperature', ())) for cell in cells),
         'tree_halo_too_hot'),
        (bool(body) and (target is None or target['presence'] != 2
                        or target['dig'] != 0 or target['occupancy'] != 0), 'designation_not_free'),
        (bool(body) and not eligible_workers, 'no_observed_available_woodcutter'),
        (bool(body) and not offered_tools, 'no_observed_available_axe'),
    ) if blocked]
    capture.update(eligible_workers=eligible_workers, offered_tools=offered_tools,
                   blockers=blockers, eligible=not blockers,
                   witness=hashlib.sha256(raw).hexdigest(), capture_bytes=len(raw))
    guard()
    return capture
