"""Read-only projection of the host semantic-dig configuration for native discovery."""
from __future__ import annotations

import hashlib
import json
import math
import os
import stat
import unicodedata
from dataclasses import dataclass

from dig_designation_client import endpoint, integer, require, unique_object

U64 = (1 << 64) - 1
MAX_BYTES = 16 * 1024


def _fields(value, required, optional=()):
    require(type(value) is dict and set(required) <= value.keys() <= set(required) | set(optional),
            'invalid semantic dig config fields')


def _text(value, size):
    require(type(value) is str and 0 < len(value.encode('utf-8')) <= size
            and all(unicodedata.category(ch) != 'Cc' for ch in value), 'invalid semantic source text')


def _cuboid(raw, dimensions):
    require(type(raw) is list and len(raw) == 6, 'invalid semantic cuboid')
    for i, dimension in enumerate(dimensions):
        integer(raw[i], 0, dimension - 1)
        integer(raw[i + 3], raw[i], dimension - 1)
    return tuple(raw)


def _contains(outer, inner):
    return all(outer[i] <= inner[i] <= inner[i + 3] <= outer[i + 3] for i in range(3))


@dataclass(frozen=True)
class LocatorScope:
    address: str
    sources: dict
    bounds: tuple
    protected: tuple
    digest: str

    @classmethod
    def decode(cls, raw):
        require(0 < len(raw) <= MAX_BYTES, 'semantic config exceeds 16 KiB')
        config = json.loads(raw.decode('utf-8'), object_pairs_hook=unique_object)
        # The host owns journals, clock authority and recovery. This read-only
        # projection consumes only the fields that restrict native observations.
        _fields(config, ('schema', 'endpoint', 'sources', 'scope'),
                ('protected', 'directory', 'initialize', 'checkpoint', 'journal_id', 'recovery', 'clock'))
        require(config['schema'] == 'dfmcp.semantic-dig-development/1', 'incorrect semantic config schema')
        endpoint(config['endpoint'])
        sources = config['sources']
        _fields(sources, ('kind', 'world_folder', 'site_id', 'df_version', 'dfhack_version',
                          'spatial_generation', 'dig_generation', 'map_dimensions'))
        require(sources['kind'] == 'operator-development-source-acceptance/1', 'incorrect semantic source kind')
        _text(sources['world_folder'], 512)
        for key in ('df_version', 'dfhack_version'):
            _text(sources[key], 128)
        for key in ('dig_generation', 'spatial_generation'):
            integer(sources[key], 1, U64 - 1)
        integer(sources['site_id'], 0, (1 << 31) - 1)
        dimensions = sources['map_dimensions']
        require(type(dimensions) is list and len(dimensions) == 3, 'invalid semantic map dimensions')
        for dimension in dimensions:
            integer(dimension, 1, 32768)
        scope = _cuboid(config['scope'], dimensions)
        sides = [scope[i + 3] - scope[i] + 1 for i in range(3)]
        require(max(sides) <= 128 and math.prod(sides) <= 16384, 'semantic spatial region exceeds limit')
        protected = config.get('protected', [])
        require(type(protected) is list and len(protected) <= 32, 'invalid protected cuboids')
        return cls(config['endpoint'], sources, scope, tuple(_cuboid(p, dimensions) for p in protected),
                   hashlib.sha256(raw).hexdigest())

    def domain(self, domain, levels, address):
        require(address == self.address, 'locator and semantic config endpoints differ')
        x, y, z, w, h = (domain[k] for k in ('x', 'y', 'z', 'width', 'height'))
        # Every native window observes one extra cell on each of its six faces.
        require(_contains(self.bounds, (x-1, y-1, z-1, x+w, y+h, z+levels)),
                'requested native read halo leaves semantic observation scope')

    def manifest(self, manifest):
        require(manifest == {'generation': self.sources['dig_generation'],
                             'df_version': self.sources['df_version'],
                             'dfhack_version': self.sources['dfhack_version']},
                'semantic dig manifest differs from source pins')

    def verify_source(self, source):
        self.manifest({k: source[k] for k in ('generation', 'df_version', 'dfhack_version')})
        require(source['folder'] == self.sources['world_folder'] and source['site'] == self.sources['site_id']
                and source['dimensions'] == self.sources['map_dimensions'], 'semantic dig fortress or map differs')

    def blocker(self, target):
        x, y, z, w, h = (target[k] for k in ('x', 'y', 'z', 'width', 'height'))
        writes = (x//16*16, y//16*16, z, (x+w-1)//16*16+15, (y+h-1)//16*16+15, z)
        if not _contains(self.bounds, writes):
            return 'scheduling_blocks_outside_scope'
        if any(all(p[i] <= writes[i+3] and writes[i] <= p[i+3] for i in range(3)) for p in self.protected):
            return 'protected_scheduling_blocks'
        return None


def read_config(path):
    fd = os.open(path, os.O_RDONLY | os.O_NONBLOCK | os.O_NOFOLLOW | os.O_CLOEXEC)
    with os.fdopen(fd, 'rb') as stream:
        info = os.fstat(fd)
        require(stat.S_ISREG(info.st_mode) and 0 < info.st_size <= MAX_BYTES, 'invalid semantic config file')
        raw = stream.read(MAX_BYTES + 1)
        require(len(raw) == info.st_size, 'semantic config length changed')
    return LocatorScope.decode(raw)
