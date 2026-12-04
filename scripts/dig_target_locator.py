"""Locate one reviewable mining target across bounded dig/1.16 terrain reads."""
from __future__ import annotations

import dig_designation_client as dig


def window_grid(domain, target_width, target_height, levels, max_windows, start_window):
    """Validate the full request before connecting. Each possible origin has one window."""
    dig.require(isinstance(domain, dict) and set(domain) == set(dig.REGION_KEYS),
                'invalid locator domain')
    x, y, z, width, height = (dig.integer(domain[k], 1, 32767) for k in dig.REGION_KEYS)
    dig.integer(target_width, 1, min(8, width))
    dig.integer(target_height, 1, min(8, height))
    dig.integer(levels, 1, 32766)
    dig.require(x + width <= 32767 and y + height <= 32767 and z + levels <= 32767,
                'search domain or its halo exceeds coordinate bounds')
    dig.integer(max_windows, 1, 256)
    x_step, y_step = 9 - target_width, 9 - target_height
    columns = (width - target_width) // x_step + 1
    rows = (height - target_height) // y_step + 1
    dig.integer(start_window, 0, columns * rows * levels - 1)
    return columns, rows, x_step, y_step


def _source(reply):
    o = reply['observation']
    dig.require(o['paused'], 'target discovery requires a paused fortress')
    return {**reply['manifest'], 'folder': o['folder'], 'site': o['site'],
            'dimensions': o['dimensions'], 'sequence': o['sequence'], 'tick': o['tick']}


def _verify_target(window, exact, target):
    """Compare the narrow native witness with its enclosing capture by coordinate."""
    dig.require(exact['region'] == target and not dig.blockers(exact, False),
                'selected mining target is no longer eligible')
    wide_cells = {tuple(cell['coordinate']): cell for cell in window['cells']}
    left, top, level, width, height = dig.region(target)
    for cell in exact['cells']:
        x, y, z = cell['coordinate']
        projected = dict(wide_cells[x, y, z])
        projected.pop('offset')
        # Native jobs_in() records jobs only within the requested target, so
        # a job in the wider selection becomes unreported in the narrower halo.
        if projected['presence'] == 2 and not (
                z == level and left <= x < left + width and top <= y < top + height):
            projected['flags'] &= ~8
        dig.require(projected == {key: value for key, value in cell.items() if key != 'offset'},
                    'mining target or its halo changed between native reads')


def search(client, domain, target_width=2, target_height=2, levels=1,
           max_windows=64, start_window=0, *, scope=None, approach=None):
    columns, rows, x_step, y_step = window_grid(
        domain, target_width, target_height, levels, max_windows, start_window)
    if scope is not None:
        scope.domain(domain, levels, client.address)
        scope.manifest(client.manifest)
    total = columns * rows * levels
    end = min(start_window + max_windows, total)
    source = None
    origins = 0
    windows = 0
    blockers = {}
    result = {'ok': True, 'profile': 'dig/1.16', 'read_only': True,
              'domain': dict(domain), 'levels': levels, 'target_width': target_width,
              'target_height': target_height, 'start_window': start_window, 'total_windows': total,
              'next_window': None, 'target': None, 'allow_hidden_neighbors': False,
              'game_mutation_dispatched': False, 'excavation_safety_proven': False}
    if scope is not None:
        result.update(semantic_config_sha256=scope.digest, endpoint=scope.address, mcp_target=None,
                      spatial_observation_acquired=False)
    for index in range(start_window, end):
        level, within_level = divmod(index, rows * columns)
        row, column = divmod(within_level, columns)
        dx, dy = column * x_step, row * y_step
        window = {'x': domain['x'] + dx, 'y': domain['y'] + dy, 'z': domain['z'] + level,
                  'width': min(8, domain['width'] - dx), 'height': min(8, domain['height'] - dy)}
        client.remaining()
        reply = client.observe(window)
        current = _source(reply)
        if source is None:
            if scope is not None:
                scope.verify_source(current)
            if approach is not None:
                approach.verify_source(current)
            source = current
            sx, sy, sz = source['dimensions']
            dig.require(domain['x'] + domain['width'] < sx and domain['y'] + domain['height'] < sy
                        and domain['z'] + levels < sz, 'requested search halo exceeds the observed map')
        dig.require(current == source, 'fortress or clock changed during target discovery')
        if approach is not None:
            approach.verify_observation(reply)
        survey = dig.survey_result(reply, target_width, target_height)
        windows += 1
        origins += survey['origins_examined']
        for reason, count in survey['rejected_origin_counts_by_blocker'].items():
            blockers[reason] = blockers.get(reason, 0) + count
        target = None
        for candidate in survey['candidates']:
            reason = scope.blocker(candidate) if scope is not None else None
            if reason is None and approach is not None:
                reason = approach.blocker(candidate)
            if reason is None:
                target = candidate
                break
            blockers[reason] = blockers.get(reason, 0) + 1
        if target is not None:
            exact = client.observe(target)
            dig.require(_source(exact) == source, 'fortress or clock changed before target review')
            if approach is not None:
                approach.verify_observation(exact)
            obs = exact['observation']
            _verify_target(reply['observation'], obs, target)
            result.update(status='target_found', target=target, selected_window=index,
                          window_witness=survey['window_witness'])
            if scope is None:
                result.update(expected_witness=obs['witness'],
                              confirm_plan=dig.plan_for(target, False, bytes.fromhex(obs['witness'])).hex())
            else:
                result.update(mcp_target=list(dig.region(target)), native_dig_witness=obs['witness'])
            if approach is not None:
                result['approach'] = approach.selected(target)
            break
    else:
        result.update(status='no_eligible_target_observed' if end == total else 'window_budget_exhausted',
                      next_window=end if end < total else None)
    client.remaining()
    result.update(source=source, windows_read=windows, origins_examined=origins,
                  rejected_origin_counts_by_blocker=blockers,
                  entire_domain_examined=start_window == 0 and windows == total)
    return result
