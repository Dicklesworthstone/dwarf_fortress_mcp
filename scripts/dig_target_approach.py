"""Bounded mining approaches from one exact paused map/1.5 observation.

These paths are advisory terrain-model results. They neither establish native
unit pathfinding nor authorize excavation. Dig/1.16 alone has no normalized
floor/stair shapes and must never be used to infer the route graph.
"""
from __future__ import annotations

from dataclasses import replace
import hashlib

import dig_designation_client as dig
from dig_locator_scope import LocatorScope
from excavation_observer import Capture, Manifest, Region, decode_capture
from route_furniture_allocation import ROUTE_POLICY, Work, decode_terrain, distances

MAX_TILES = 4096
MAX_WORK = 1_000_000
MAX_OUTPUT = 128 * 1024
MAX_TEMPERATURE = 10080
POLICY = 'observed-cardinal-floor-stairs-to-mining-side/1'
PATH_POLICY = 'staging-rooted-bfs-stable-tile-index/1'


def _inside(bounds, point):
    return all(bounds[i] <= point[i] <= bounds[i + 3] for i in range(3))


def _bounds(value):
    dig.require(type(value) is tuple and len(value) == 6, 'invalid approach policy cuboid')
    for i in range(3):
        dig.integer(value[i], 0, 32767)
        dig.integer(value[i + 3], value[i], 32767)
    return value


class Approach:
    """Decode, restrict and flood once; reuse that bounded view across dig windows.

    The caller owns acquisition, source joining, endpoint equality, and an exact
    second map capture before publishing any result. The guard must retain its
    original deadline; this object never renews a budget or performs native I/O.
    """

    def __init__(self, capture: Capture, root: tuple[int, int, int],
                 scope: LocatorScope | None = None, guard=lambda: None):
        dig.require(callable(guard), 'approach needs a deadline guard')
        self._work = Work(MAX_WORK, guard)
        dig.require(type(capture) is Capture and type(capture.region) is Region
                    and type(capture.manifest) is Manifest, 'invalid map approach capture')
        capture.region.__post_init__()
        capture.manifest.__post_init__()
        dig.require(capture.region.volume <= MAX_TILES
                    and type(capture.raw) is bytes
                    and len(capture.raw) <= 575 + 20 * MAX_TILES,
                    'approach observation exceeds 4096 tiles')
        dig.require(type(root) is tuple and len(root) == 3, 'approach root needs three coordinates')
        for coordinate in root:
            dig.integer(coordinate, 0, 32767)
        # Retained Python projections cannot override the actual encoded terrain.
        checked = decode_capture(capture.raw, capture.manifest, capture.region)
        dig.require(checked == capture and checked.paused,
                    'approach requires an exact paused map capture')
        self._work.check()
        terrain = decode_terrain(checked.raw, self._work)
        self._scope_digest = None
        bounds, protected = None, ()
        if scope is not None:
            dig.require(type(scope) is LocatorScope, 'invalid approach scope')
            bounds = _bounds(scope.bounds)
            dig.require(type(scope.protected) is tuple and len(scope.protected) <= 32,
                        'approach protected-area bound exceeded')
            protected = tuple(_bounds(area) for area in scope.protected)
            pins = scope.sources
            dig.require(type(pins) is dict
                        and pins.get('df_version') == checked.manifest.df_version
                        and pins.get('dfhack_version') == checked.manifest.dfhack_version
                        and pins.get('world_folder') == checked.folder
                        and type(pins.get('site_id')) is int and pins['site_id'] == checked.site
                        and pins.get('map_dimensions') == list(checked.dimensions),
                        'approach map differs from semantic fortress source')
            dig.exact_hex(scope.digest, 32)
            self._scope_digest = scope.digest

        shapes = list(terrain.shapes)
        for index, tile in enumerate(checked.tiles):
            self._work()
            point = terrain.position(index)
            excluded = bounds is not None and not _inside(bounds, point)
            for area in protected:
                self._work()
                excluded |= _inside(area, point)
            if tile.presence == 2:
                values = tile.attributes
                excluded |= bool(values[3] or values[5]
                                 or values[9] > MAX_TEMPERATURE
                                 or values[10] > MAX_TEMPERATURE)
            if excluded:
                shapes[index] = 0
        terrain = replace(terrain, shapes=tuple(shapes))
        index = terrain.index(root)
        dig.require(index is not None and terrain.shapes[index] != 0,
                    'approach root must be an empty observed permitted floor or stair')
        self._work.check()
        graph = terrain.adjacency(self._work)
        steps, parents = distances(graph, index, self._work)
        self._work.check()
        self.capture, self.root = checked, root
        self._terrain, self._root = terrain, index
        self._steps, self._parents = steps, parents

    def verify_source(self, source: dict) -> None:
        """Join shared identity to dig_target_locator._source, which requires pause.

        Map and Dig generation counters are independent namespaces. The optional
        explicit paused field, when supplied, must retain the same true value.
        """
        self._work.check()
        fields = {'generation', 'df_version', 'dfhack_version', 'folder',
                  'site', 'dimensions', 'sequence', 'tick'}
        dig.require(type(source) is dict and fields <= source.keys() <= fields | {'paused'},
                    'invalid dig source for approach join')
        dig.integer(source['generation'], 1, 2**64 - 2)
        dig.integer(source['sequence'], 0, 2**64 - 2)
        dig.integer(source['tick'], 0, dig.MAX_TICK)
        dig.integer(source['site'], 0, 2**31 - 1)
        dig.require(type(source['dimensions']) is list and len(source['dimensions']) == 3,
                    'invalid dig map dimensions')
        for size in source['dimensions']:
            dig.integer(size, 1, 32768)
        if 'paused' in source:
            dig.require(source['paused'] is True, 'dig approach source must remain paused')
        capture = self.capture
        dig.require(source['df_version'] == capture.manifest.df_version
                    and source['dfhack_version'] == capture.manifest.dfhack_version
                    and source['folder'] == capture.folder and source['site'] == capture.site
                    and source['dimensions'] == list(capture.dimensions)
                    and source['tick'] == capture.tick,
                    'map and dig approach sources disagree')
        self._work.check()

    def verify_observation(self, reply: dict) -> None:
        """Reject contradictory evidence in every shared cell, including halos.

        Compare only fields or implications exported by both native producers.
        Dig's opaque designation/occupancy words are not a portable Map codec;
        its occupied bit additionally includes items that Map does not expose.
        """
        self._work.check()
        dig.require(type(reply) is dict and type(reply.get('observation')) is dict
                    and type(reply.get('manifest')) is dict,
                    'exact native Dig observation required for approach join')
        observed = dig.observation(reply['raw'], reply['observation']['region'])
        dig.require(observed == reply['observation']
                    and observed['generation'] == reply['manifest']['generation'],
                    'Dig projection substituted its native source')
        self.verify_source({**reply['manifest'], 'folder': observed['folder'],
                            'site': observed['site'], 'dimensions': observed['dimensions'],
                            'sequence': observed['sequence'], 'tick': observed['tick'],
                            'paused': observed['paused']})
        for cell in observed['cells']:
            self._work()
            index = self._terrain.index(tuple(cell['coordinate']))
            if index is None:
                continue
            tile = self.capture.tiles[index]
            dig.require(tile.presence == cell['presence'],
                        'Map and Dig cell visibility disagree')
            if tile.presence != 2:
                continue
            values = tile.attributes
            dig.require((values[0], values[5], values[9], values[10])
                        == (cell['tiletype'], cell['dig'],
                            cell['temperature1'], cell['temperature2']),
                        'Map and Dig shared cell fields disagree')
            # Dig's liquid hazard records flow_size, not the liquid-type bit.
            dig.require(bool(values[2]) == bool(cell['hazards'] & 1),
                        'Map and Dig liquid presence disagree')
            dig.require((values[9] > MAX_TEMPERATURE or values[10] > MAX_TEMPERATURE)
                        == bool(cell['hazards'] & 8),
                        'Map and Dig temperature classification disagree')
            # Natural walls imply Map WALL, but a constructed/other wall need
            # not be naturally mineable. Item-only occupancy is also legitimate.
            dig.require(not cell['flags'] & 1 or values[1] == 2,
                        'Dig natural wall contradicts Map shape')
            dig.require(not (values[6] or values[7]) or cell['flags'] & 4,
                        'Dig omitted Map building or unit occupancy')
        self._work.check()

    def _nearest(self, target):
        self._work.check()
        x, y, z, width, height = dig.region(target)
        # A contradictory map must not allow the route to cross cells the
        # independent dig capture claims are walls.
        for py in range(y, y + height):
            for px in range(x, x + width):
                self._work()
                index = self._terrain.index((px, py, z))
                if index is None:
                    return None
                tile = self.capture.tiles[index]
                if tile.presence != 2 or tile.attributes[1] != 2:
                    return None
        candidates = []
        for px in range(x, x + width):
            candidates.extend(((px, y - 1, z), (px, y + height, z)))
        for py in range(y, y + height):
            candidates.extend(((x - 1, py, z), (x + width, py, z)))
        best = None
        for point in candidates:
            self._work()
            index = self._terrain.index(point)
            if index is not None and self._steps[index] >= 0:
                candidate = (self._steps[index], point[1], point[0], index)
                best = candidate if best is None else min(best, candidate)
        self._work.check()
        return best

    def blocker(self, target) -> str | None:
        found = self._nearest(target)
        self._work.check()
        return 'no_observed_approach' if found is None else None

    def distance(self, target) -> int | None:
        """Unit-weight model steps without constructing a candidate's full path."""
        found = self._nearest(target)
        self._work.check()
        return None if found is None else found[0]

    def ranking_source(self) -> dict:
        """Exact immutable model shared by every candidate in a ranked scan."""
        self._work.check()
        result = {'policy': POLICY, 'route_policy': ROUTE_POLICY, 'path_policy': PATH_POLICY,
                  'root': list(self.root), 'map_witness': self.capture.witness,
                  'map_sha256': self._terrain.digest, 'map_manifest': self.capture.manifest.json(),
                  'map_region': self.capture.region.json(),
                  'maximum_observed_temperature': MAX_TEMPERATURE}
        if self._scope_digest is not None:
            result['semantic_config_sha256'] = self._scope_digest
        self._work.check()
        return result

    def selected(self, target) -> dict:
        nearest = self._nearest(target)
        dig.require(nearest is not None, 'selected mining target has no observed approach')
        count, _, _, current = nearest
        dig.require(0 <= count < MAX_TILES, 'approach path exceeds terrain bound')
        stance = self._terrain.position(current)
        path = []
        for step in range(count + 1):
            self._work()
            dig.require(0 <= current < len(self._parents), 'approach path escaped its terrain')
            path.append(list(self._terrain.position(current)))
            if step == count:
                dig.require(current == self._root, 'approach path did not reach its root')
            else:
                dig.require(current != self._root, 'approach path ended early')
                current = self._parents[current]
        path.reverse()
        result = {'policy': POLICY, 'route_policy': ROUTE_POLICY, 'path_policy': PATH_POLICY,
                  'root': list(self.root), 'target': list(dig.region(target)),
                  'stance': list(stance), 'steps': count, 'path': path,
                  'map_witness': self.capture.witness, 'map_sha256': self._terrain.digest,
                  'map_manifest': self.capture.manifest.json(),
                  'map_region': self.capture.region.json(),
                  'native_pathfinding_proven': False, 'mining_reachability_proven': False,
                  'excavation_safety_proven': False, 'continuous_stability_proven': False}
        if self._scope_digest is not None:
            result['semantic_config_sha256'] = self._scope_digest
        self._work.check()
        result['path_witness'] = hashlib.sha256(
            b'dfmcp-mining-approach/1\0' + dig.canonical(result)).hexdigest()
        dig.require(len(dig.canonical(result)) <= MAX_OUTPUT,
                    'complete mining approach exceeds output bound')
        self._work.check()
        return result
