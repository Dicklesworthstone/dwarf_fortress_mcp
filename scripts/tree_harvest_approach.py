"""Observed staging-to-chopping-side routes for Tree/1.21 discovery.

Native Tree already checks eligible workers and tools with DFHack pathfinding.
This extra model connects an explicit staging tile to a cardinal neighboring
stance of the actual southeast chopping designation. It adds no game authority.
"""
from __future__ import annotations

from dataclasses import replace
import hashlib

from build_placement_wire import canonical, integer, require
from excavation_observer import Capture, Manifest, Region, decode_capture
from route_furniture_allocation import ROUTE_POLICY, Work, decode_terrain, distances

MAX_TILES = 4096
MAX_WORK = 1_000_000
MAX_OUTPUT = 128 * 1024
MAX_TEMPERATURE = 10080
POLICY = 'observed-cardinal-floor-stairs-to-tree-chopping-side/1'
PATH_POLICY = 'staging-rooted-bfs-stable-tile-index/1'


class _Work(Work):
    """Every route unit also consumes the caller's whole-operation work pool."""
    def __init__(self, guard, charge):
        self.charge = charge
        super().__init__(MAX_WORK, guard)

    def __call__(self):
        self.charge()
        super().__call__()


def _inside(bounds, point):
    return all(bounds[i] <= point[i] <= bounds[i + 3] for i in range(3))


class Approach:
    """One bounded flood, exact source joins and route witnesses; no native I/O."""

    def __init__(self, capture, staging, protected=(), *, guard=lambda: None,
                 charge=lambda: None):
        require(callable(guard) and callable(charge), 'approach needs work and deadline guards')
        self._work = _Work(guard, charge)
        require(type(capture) is Capture and type(capture.region) is Region
                and type(capture.manifest) is Manifest, 'exact native map evidence required')
        capture.region.__post_init__()
        capture.manifest.__post_init__()
        require(capture.region.volume <= MAX_TILES and type(capture.raw) is bytes
                and len(capture.raw) <= 575 + 20 * MAX_TILES,
                'Tree approach observation exceeds 4096 tiles')
        # A retained projection cannot override its encoded terrain.
        checked = decode_capture(capture.raw, capture.manifest, capture.region)
        require(checked == capture and checked.paused,
                'Tree approach requires an exact paused map capture')
        require(type(staging) is tuple and len(staging) == 3, 'three staging coordinates required')
        for coordinate in staging:
            integer(coordinate, 0, 32767)
        require(type(protected) is tuple and len(protected) <= 32, 'too many protected cuboids')
        for box in protected:
            require(type(box) is tuple and len(box) == 6, 'invalid protected cuboid')
            for axis in range(3):
                integer(box[axis], 0, checked.dimensions[axis] - 1)
                integer(box[axis + 3], box[axis], checked.dimensions[axis] - 1)
        self._work.check()
        terrain = decode_terrain(checked.raw, self._work)
        shapes = list(terrain.shapes)
        self.coverage = {'tiles': len(checked.tiles), 'visible': 0, 'hidden': 0, 'missing': 0,
                         'modeled_route_tiles': 0, 'excluded_visible_tiles': 0}
        for index, tile in enumerate(checked.tiles):
            self._work()
            self.coverage[('missing', 'hidden', 'visible')[tile.presence]] += 1
            point = terrain.position(index)
            excluded = False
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
        terrain = replace(terrain, shapes=tuple(shapes))
        index = terrain.index(staging)
        require(index is not None and terrain.shapes[index] != 0,
                'staging tile must be an empty observed permitted floor or stair')
        self._work.check()
        graph = terrain.adjacency(self._work)
        steps, parents = distances(graph, index, self._work)
        self.capture, self.staging, self.protected = checked, staging, protected
        self._terrain, self._root = terrain, index
        self._steps, self._parents = steps, parents
        self._work.check()

    def verify(self, observed, manifest):
        """Join source headers AND every overlapping shared cell field.

        Plugin generation counters are intentionally independent. Equal paused
        headers are insufficient when the actual overlapping terrain differs.
        Tree's raw occupancy bitfield is not Map's normalized occupancy subsets.
        """
        self._work.check()
        source = self.capture
        require(observed['paused'] is True
                and manifest['df_version'] == source.manifest.df_version
                and manifest['dfhack_version'] == source.manifest.dfhack_version
                and observed['folder'] == source.folder and observed['site'] == source.site
                and observed['dimensions'] == list(source.dimensions)
                and observed['tick'] == source.tick, 'Map and Tree sources disagree')
        root_index = self._terrain.index(tuple(observed['root']))
        require(root_index is not None, 'Tree root is outside the explicit route observation')
        require(source.tiles[root_index].presence == observed['root_presence'],
                'Map and Tree root visibility disagree')
        for cell in observed['cells']:
            self._work()
            index = self._terrain.index(tuple(cell['position']))
            if index is None:
                continue
            tile = source.tiles[index]
            require(tile.presence == cell['presence'], 'Map and Tree cell visibility disagree')
            if tile.presence == 2:
                values = tile.attributes
                require((values[0], values[2], values[5], values[9], values[10])
                        == (cell['tile_type'], cell['liquid'], cell['dig'],
                            *cell['temperature']), 'Map and Tree shared cell fields disagree')
        # The producer requires a TREE/WALL root; the southeast designation
        # follows trunk body bits. Require wall geometry at both endpoints for
        # this conservative model; other body flags do not establish a Map shape.
        if observed['mature'] and observed['body']:
            for point in (observed['root'], observed['designation']):
                self._work()
                index = self._terrain.index(tuple(point))
                if index is not None:
                    tile = source.tiles[index]
                    require(tile.presence == 2 and tile.attributes[1] == 2,
                            'Map contradicts the native Tree trunk geometry')
        self._work.check()

    def _nearest(self, designation):
        self._work.check()
        require(type(designation) in (list, tuple) and len(designation) == 3,
                'three chopping coordinates required')
        for coordinate in designation:
            integer(coordinate, 0, 32767)
        x, y, z = designation
        center = self._terrain.index((x, y, z))
        if center is None:
            return None, 'tree_chopping_target_outside_route_observation'
        tile = self.capture.tiles[center]
        require(tile.presence == 2 and tile.attributes[1] == 2,
                'Tree chopping target must be an observed wall')
        best = None
        for point in ((x - 1, y, z), (x + 1, y, z), (x, y - 1, z), (x, y + 1, z)):
            self._work()
            index = self._terrain.index(point)
            if index is not None and self._steps[index] >= 0:
                candidate = (self._steps[index], index)
                best = candidate if best is None else min(best, candidate)
        self._work.check()
        return best, None if best is not None else 'no_observed_staging_approach'

    def blocker(self, designation):
        return self._nearest(designation)[1]

    def source(self):
        self._work.check()
        return {'policy': POLICY, 'route_policy': ROUTE_POLICY, 'path_policy': PATH_POLICY,
                'staging': list(self.staging), 'protected': self.protected,
                'map_witness': self.capture.witness, 'map_sha256': self._terrain.digest,
                'map_manifest': self.capture.manifest.json(), 'map_region': self.capture.region.json(),
                'map_coverage': dict(self.coverage), 'map_bytes': len(self.capture.raw)}

    def selected(self, selection):
        nearest, _ = self._nearest(selection['designation'])
        require(nearest is not None, 'selected Tree has no observed staging approach')
        count, current = nearest
        require(0 <= count < MAX_TILES, 'Tree approach path exceeds terrain bound')
        stance, path = self._terrain.position(current), []
        for step in range(count + 1):
            self._work()
            require(0 <= current < len(self._parents), 'Tree approach path escaped terrain')
            path.append(list(self._terrain.position(current)))
            if step == count:
                require(current == self._root, 'Tree approach path did not reach staging')
            else:
                require(current != self._root, 'Tree approach path ended early')
                current = self._parents[current]
        path.reverse()
        result = {**self.source(), 'tree_root': selection['root'],
                  'designation': selection['designation'], 'tree_witness': selection['witness'],
                  'stance': list(stance), 'steps': count, 'path': path,
                  'native_staging_pathfinding_proven': False, 'haul_route_proven': False,
                  'harvest_completion_proven': False, 'continuous_stability_proven': False}
        result['path_witness'] = hashlib.sha256(
            b'dfmcp-tree-staging-approach/1\0' + canonical(result)).hexdigest()
        require(len(canonical(result)) <= MAX_OUTPUT, 'complete Tree approach exceeds output bound')
        self._work.check()
        return result

