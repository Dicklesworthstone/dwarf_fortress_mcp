"""Read the canonical DFMWC020 capture of one Carpenter's workshop selection.

Eligibility uses the same predicates and blocker order as WorkshopCapture in
dfmcp-adapter. All facts refer to the supplied capture and confer no authority.
"""
from __future__ import annotations

import hashlib

from build_placement_wire import MAX_I32, MAX_TICK, MAX_U64, Reader, integer, require, text

MAX_CAPTURE_BYTES = 2048
MAX_WORKERS = 32
COMPUTED_ITEM_FLAGS = (1 << 28) | (1 << 29)
WORKER_FIELDS = ('visible', 'adult', 'sane', 'labor', 'labor_valid', 'job_available', 'reachable')


def _position(reader, dimensions):
    return [integer(reader.number(4), 0, dimension - 1) for dimension in dimensions]


def _presence(reader):
    return ('missing', 'hidden', 'visible')[integer(reader.number(1), 0, 2)]


def _tile(reader):
    tile = {'presence': _presence(reader)}
    if tile['presence'] == 'visible':
        tile.update(tiletype=integer(reader.number(4), 0, MAX_I32),
                    shape=integer(reader.number(1), 0, 8), liquid=integer(reader.number(1), 0, 7),
                    dig=integer(reader.number(1), 0, 7), pile=reader.flag(),
                    smooth=integer(reader.number(1), 0, 3), occupancy_other=reader.number(4),
                    occupied=reader.flag(),
                    building=integer(reader.number(4), 0, MAX_I32 - 1) if reader.flag() else None,
                    zone=reader.flag())
    return tile


def _dry_floor(tile):
    return tile['presence'] == 'visible' and tile['shape'] == 3 and tile['liquid'] == 0


def _empty_floor(tile):
    return (_dry_floor(tile) and tile['dig'] == 0 and not tile['pile'] and tile['smooth'] == 0
            and not tile['occupied'] and tile['building'] is None and tile['occupancy_other'] == 0
            and not tile['zone'])


def _item(reader, dimensions):
    item = {'presence': _presence(reader)}
    if item['presence'] != 'visible':
        return item
    item.update(position=_position(reader, dimensions), log=reader.flag(), wood=reader.flag(),
                native_type=integer(reader.number(4), 0, MAX_I32), subtype=reader.number(4, signed=True),
                material=reader.number(4, signed=True), material_index=reader.number(4, signed=True),
                quality=integer(reader.number(4), 0, MAX_I32), wear=integer(reader.number(4), 0, MAX_I32),
                other_flags=reader.number(4), other_refs=integer(reader.number(4), 0, 4096),
                on_ground=reader.flag(), in_job=reader.flag())
    jobs = [integer(reader.number(4), 0, MAX_I32 - 1)
            for _ in range(integer(reader.number(1), 0, 8))]
    require(all(a < b for a, b in zip(jobs, jobs[1:])), 'unordered workshop material jobs')
    ground = _tile(reader)
    require(ground['presence'] == 'visible', 'visible workshop material has no visible ground')
    item.update(jobs=jobs, ground=ground, reachable=reader.flag())
    return item


def _available(item):
    return (item['presence'] == 'visible' and item['log'] and item['wood'] and item['on_ground']
            and not item['in_job'] and item['other_flags'] & ~COMPUTED_ITEM_FLAGS == 0
            and item['other_refs'] == 0 and not item['jobs'] and item['wear'] == 0
            and item['material'] >= 0 and item['reachable'] and _dry_floor(item['ground'])
            and not item['ground']['occupied'] and item['ground']['building'] is None)


def _inside_footprint(item, center):
    if item['presence'] != 'visible':
        return False
    x, y, z = item['position']
    return z == center[2] and abs(x - center[0]) <= 1 and abs(y - center[1]) <= 1


def decode_capture(raw: bytes) -> dict:
    """Decode one exact capture, rejecting truncation, trailing bytes and impossible native fields."""
    reader = Reader(raw, MAX_CAPTURE_BYTES)
    require(reader.take(8) == b'DFMWC020', 'not a workshop/1.20 capture')
    generation = integer(reader.number(8), 1, MAX_U64 - 1)
    sequence = integer(reader.number(8), 0, MAX_U64 - 1)
    tick = integer(reader.number(8), 0, MAX_TICK)
    site = integer(reader.number(4), 0, MAX_I32)
    dimensions = [integer(reader.number(4), 1, 32768) for _ in range(3)]
    next_building = integer(reader.number(4), 0, MAX_I32)
    next_job = integer(reader.number(4), 0, MAX_I32)
    building_count = integer(reader.number(4), 0, 65536)
    zone_count = integer(reader.number(4), 0, building_count)
    folder = text(reader.bounded(512), 512)
    paused, free_footprint, supported, census_complete = (reader.flag() for _ in range(4))
    require(reader.number(1) == 1, 'unsupported workshop kind')
    item_id = integer(reader.number(4), 0, MAX_I32 - 1)
    center = _position(reader, dimensions)
    require(0 < center[0] < dimensions[0] - 1 and 0 < center[1] < dimensions[1] - 1,
            'workshop footprint outside map')
    tiles = [_tile(reader) for _ in range(9)]
    item = _item(reader, dimensions)
    workers = []
    count = integer(reader.number(1), 0, MAX_WORKERS if census_complete else 0)
    for _ in range(count):
        identity = integer(reader.number(4), 0, MAX_I32 - 1)
        require(not workers or workers[-1]['id'] < identity, 'unordered workshop workers')
        worker = {'id': identity, 'position': _position(reader, dimensions)}
        worker.update((field, reader.flag()) for field in WORKER_FIELDS)
        worker['eligible'] = all(worker[field] for field in WORKER_FIELDS)
        workers.append(worker)
    reader.finish()

    eligible_workers = [worker for worker in workers if worker['eligible']]
    blockers = [reason for blocked, reason in (
        (not paused, 'game_not_paused'),
        (not free_footprint, 'footprint_not_free'),
        (not supported, 'footprint_not_supported'),
        (not census_complete, 'worker_census_incomplete'),
        (sequence >= MAX_U64 - 1, 'sequence_exhausted'),
        (next_building >= MAX_I32, 'building_id_exhausted'),
        (next_job >= MAX_I32, 'job_id_exhausted'),
        (building_count >= 65536, 'building_capacity_exhausted'),
        (not all(tile['presence'] == 'visible' for tile in tiles), 'footprint_not_fully_visible'),
        (not all(_empty_floor(tile) for tile in tiles), 'footprint_not_empty_floor'),
        (not _available(item), 'material_unavailable'),
        (_inside_footprint(item, center), 'material_inside_footprint'),
        (not eligible_workers, 'no_observed_available_carpenter'),
    ) if blocked]
    return dict(generation=generation, sequence=sequence, tick=tick, folder=folder, site=site,
                dimensions=dimensions, paused=paused, center=center, item_id=item_id,
                next_building=next_building, next_job=next_job, building_count=building_count,
                zone_count=zone_count, free_footprint=free_footprint, supported=supported,
                census_complete=census_complete, tiles=tiles, item=item, workers=workers,
                eligible_workers=eligible_workers, blockers=blockers, eligible=not blockers,
                witness=hashlib.sha256(raw).hexdigest())
