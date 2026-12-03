"""Bounded observed material routes to a Carpenter workshop's outer perimeter.

Native readiness remains mandatory. This additional Map/1.5 model supplies
neither native hauling proof nor construction authority.
Owner: dfmcp-reality-wiring-proof-4bf.14.
"""
from __future__ import annotations

from collections import deque
from dataclasses import replace
import hashlib

from build_placement_wire import canonical, integer, require
from excavation_observer import Capture, Manifest, Region, decode_capture
from route_furniture_allocation import ROUTE_POLICY, Work, decode_terrain

MAX_TILES = 4096
MAX_WORK = 20_000_000
MAX_OUTPUT = 128 * 1024
MAX_TEMPERATURE = 10080
POLICY = 'observed-material-to-workshop-outer-perimeter/1'
PATH_POLICY = 'material-rooted-bfs-steps-then-stable-tile-index/1'


class _Work(Work):
    def __init__(self, guard, charge):
        self.charge = charge
        super().__init__(MAX_WORK, guard)

    def __call__(self):
        self.charge()
        super().__call__()


def _inside(box, point):
    return all(box[i] <= point[i] <= box[i + 3] for i in range(3))


class Approach:
    """One exact map, fixed restrictions and cumulatively bounded pair searches."""

    def __init__(self, capture, scope=None, protected=(), *, max_steps=MAX_TILES - 1,
                 guard=lambda: None, charge=lambda: None):
        require(callable(guard) and callable(charge), 'approach needs work and deadline guards')
        self._work = _Work(guard, charge)
        require(type(capture) is Capture and type(capture.region) is Region
                and type(capture.manifest) is Manifest, 'exact native Map evidence required')
        capture.region.__post_init__()
        capture.manifest.__post_init__()
        require(capture.region.volume <= MAX_TILES and type(capture.raw) is bytes
                and len(capture.raw) <= 575 + 20 * MAX_TILES,
                'Workshop approach observation exceeds 4096 tiles')
        checked = decode_capture(capture.raw, capture.manifest, capture.region)
        require(checked == capture and checked.paused,
                'Workshop approach requires an exact paused Map capture')
        integer(max_steps, 0, MAX_TILES - 1)
        require(type(protected) is tuple and len(protected) <= 32,
                'too many protected approach cuboids')
        for box in protected if scope is None else (*protected, scope):
            require(type(box) is tuple and len(box) == 6, 'invalid approach policy cuboid')
            for axis in range(3):
                integer(box[axis], 0, checked.dimensions[axis] - 1)
                integer(box[axis + 3], box[axis], checked.dimensions[axis] - 1)
        terrain = decode_terrain(checked.raw, self._work)
        shapes = list(terrain.shapes)
        self.coverage = {'tiles': len(checked.tiles), 'visible': 0, 'hidden': 0, 'missing': 0,
                         'modeled_route_tiles': 0, 'excluded_visible_tiles': 0}
        for index, tile in enumerate(checked.tiles):
            self._work()
            self.coverage[('missing', 'hidden', 'visible')[tile.presence]] += 1
            point = terrain.position(index)
            excluded = scope is not None and not _inside(scope, point)
            for box in protected:
                self._work()
                excluded |= _inside(box, point)
            if tile.presence == 2:
                values = tile.attributes
                excluded |= bool(values[3] or values[5]
                                 or values[9] > MAX_TEMPERATURE or values[10] > MAX_TEMPERATURE)
            if excluded:
                shapes[index] = 0
            self.coverage['modeled_route_tiles'] += int(shapes[index] != 0)
            self.coverage['excluded_visible_tiles'] += int(tile.presence == 2 and shapes[index] == 0)
        self.capture, self.scope, self.protected = checked, scope, protected
        self.max_steps = max_steps
        self._terrain = replace(terrain, shapes=tuple(shapes))
        self._graph = self._terrain.adjacency(self._work)
        self._work.check()

    def verify(self, observed, manifest):
        """Join shared headers and selected footprint/material ground cells.

        Native Workshop emits y-then-x footprint cells. Its shape_value and
        Map's shape_tag use the same explicit 0..8 canonical tags. Their
        generation numbers and occupancy projections remain separate.
        """
        self._work.check()
        source = self.capture
        require(observed['paused'] is True
                and manifest['df_version'] == source.manifest.df_version
                and manifest['dfhack_version'] == source.manifest.dfhack_version
                and observed['folder'] == source.folder and observed['site'] == source.site
                and observed['dimensions'] == list(source.dimensions)
                and observed['tick'] == source.tick, 'Map and Workshop sources disagree')
        x, y, z = observed['center']
        for offset, tile in enumerate(observed['tiles']):
            self._work()
            point = (x - 1 + offset % 3, y - 1 + offset // 3, z)
            self._verify_tile(point, tile, required=True)
        item = observed['item']
        if item['presence'] == 'visible':
            self._verify_tile(tuple(item['position']), item['ground'])
        self._work.check()

    def _verify_tile(self, point, observed, required=False):
        self._work()
        index = self._terrain.index(point)
        require(not required or index is not None, 'Workshop footprint escaped route observation')
        if index is None:
            return
        tile = self.capture.tiles[index]
        require(('missing', 'hidden', 'visible')[tile.presence] == observed['presence'],
                'Map and Workshop cell visibility disagree')
        if tile.presence == 2:
            values = tile.attributes
            require((values[0], values[1], values[2], values[5])
                    == (observed['tiletype'], observed['shape'], observed['liquid'], observed['dig']),
                    'Map and Workshop shared cell fields disagree')

    def _route(self, position, center):
        self._work.check()
        require(type(position) in (list, tuple) and type(center) in (list, tuple)
                and len(position) == len(center) == 3, 'three route endpoint coordinates required')
        for coordinate in (*position, *center):
            integer(coordinate, 0, 32767)
        root = self._terrain.index(tuple(position))
        if root is None:
            return None, 'material_outside_route_observation'
        if not self._terrain.shapes[root]:
            return None, 'material_route_start_unestablished'
        x, y, z = center
        excluded = set()
        for dy in (-1, 0, 1):
            for dx in (-1, 0, 1):
                self._work()
                index = self._terrain.index((x + dx, y + dy, z))
                require(index is not None, 'Workshop footprint escaped route observation')
                excluded.add(index)
        if root in excluded:
            return None, 'material_inside_footprint'
        targets = set()
        for delta in (-1, 0, 1):
            for point in ((x - 2, y + delta, z), (x + 2, y + delta, z),
                          (x + delta, y - 2, z), (x + delta, y + 2, z)):
                self._work()
                index = self._terrain.index(point)
                if index is not None and self._terrain.shapes[index]:
                    targets.add(index)
        if not targets:
            return None, 'workshop_approach_unestablished'
        parents, steps = [-1] * len(self._graph), [-1] * len(self._graph)
        parents[root], steps[root] = root, 0
        pending, best = deque([root]), None
        while pending:
            current = pending.popleft()
            self._work()
            if best is not None and steps[current] > best[0]:
                break
            if current in targets:
                candidate = (steps[current], current)
                best = candidate if best is None else min(best, candidate)
                continue
            if steps[current] >= self.max_steps:
                continue
            for following in self._graph[current]:
                self._work()
                if following not in excluded and parents[following] == -1:
                    parents[following] = current
                    steps[following] = steps[current] + 1
                    pending.append(following)
        self._work.check()
        if best is None:
            return None, 'no_observed_material_approach_within_limit'
        count, current = best
        path = []
        for step in range(count + 1):
            self._work()
            require(0 <= current < len(parents) and current not in excluded,
                    'Workshop approach path escaped its permitted graph')
            path.append(list(self._terrain.position(current)))
            if step == count:
                require(current == root, 'Workshop approach path did not reach material')
            else:
                require(current != root, 'Workshop approach path ended early')
                current = parents[current]
        path.reverse()
        self._work.check()
        return path, None

    def blocker(self, observed):
        require(observed['item']['presence'] == 'visible', 'route needs observed material')
        return self._route(observed['item']['position'], observed['center'])[1]

    def source(self):
        self._work.check()
        return {'policy': POLICY, 'route_policy': ROUTE_POLICY, 'path_policy': PATH_POLICY,
                'scope': self.scope, 'protected': self.protected, 'max_steps': self.max_steps,
                'map_witness': self.capture.witness, 'map_sha256': self._terrain.digest,
                'map_manifest': self.capture.manifest.json(), 'map_region': self.capture.region.json(),
                'map_coverage': dict(self.coverage), 'map_bytes': len(self.capture.raw),
                'footprint_traversal_allowed': False}

    def selected(self, selection):
        path, _ = self._route(selection['item_position'], selection['center'])
        require(path is not None, 'selected Workshop has no observed material approach')
        result = {**self.source(), 'item_id': selection['item_id'],
                  'item_position': selection['item_position'], 'center': selection['center'],
                  'workshop_witness': selection['witness'], 'stance': path[-1],
                  'steps': len(path) - 1, 'path': path,
                  'native_hauling_pathfinding_proven': False, 'construction_completion_proven': False,
                  'continuous_stability_proven': False}
        result['path_witness'] = hashlib.sha256(
            b'dfmcp-workshop-material-approach/1\0' + canonical(result)).hexdigest()
        require(len(canonical(result)) <= MAX_OUTPUT, 'complete Workshop approach exceeds output bound')
        self._work.check()
        return result
