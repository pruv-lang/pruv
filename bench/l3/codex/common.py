"""Shared helpers of the Codex import tests: fake binary, case compilation, runners, comparison."""
import sys
sys.dont_write_bytecode = True
import json
import os
import shutil
import stat
import subprocess
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
NODE = os.environ.get('CODEX_NODE', os.environ.get('MCP_NODE', shutil.which('node') or '/opt/homebrew/bin/node'))
sys.path.insert(0, str(HERE))
from q_server import expand  # noqa: E402  (macro expansion shared with the fake server)
from oracle import classify  # noqa: E402  (the spec policies, shared with q.py)

DEFAULT_META = {'id': 't-1', 'cwd': '/work/proj'}


def fake_binary():
    """Executable wrapper that runs q_server.py (argv after `app-server --stdio` is [scenario, log])."""
    WORK.mkdir(parents=True, exist_ok=True)
    p = WORK / 'fakecodex'
    p.write_text("#!/bin/sh\nexec '%s' -B '%s' \"$@\"\n" % (sys.executable, HERE / 'q_server.py'))
    p.chmod(p.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
    return str(p)


def compile_case(c):
    """Scenario of a case (see fixtures/README in README.md): explicit `scenario`, else built from list/meta/pages."""
    if 'scenario' in c:
        return c['scenario']
    m = {}
    if 'init' in c:
        m['initialize'] = c['init']
    if c['mode'] == 'list':
        m['thread/list'] = c['list_actions'] if 'list_actions' in c else [{'result': c.get('list', {})}]
    else:
        m['thread/read'] = c['read_actions'] if 'read_actions' in c else [{'result': {'thread': c.get('meta', DEFAULT_META)}}]
        if 'pages_actions' in c:
            m['thread/turns/list'] = c['pages_actions']
        elif 'pages' in c:
            m['thread/turns/list'] = [{'result': p} for p in c['pages']]
    return {'methods': m}


def request_for(case, side, index, binary):
    """JSON request for the TS driver / the Pruv runner; `side` keeps the logs apart."""
    d = WORK / 'cases' / side
    d.mkdir(parents=True, exist_ok=True)
    scenario = d / f'{index}.scenario.json'
    log = d / f'{index}.log'
    if log.exists():
        log.unlink()
    scenario.write_text(json.dumps(compile_case(case)))
    return {
        'mode': case['mode'], 'binary': case.get('binary') or binary, 'args': [str(scenario), str(log)],
        'cwd': str(HERE), 'folder': expand(case.get('folder', '/work/proj')), 'thread': expand(case.get('thread', 't-1')),
        'timeout': case.get('timeout', 20000),
    }


def read_log(index, side):
    p = WORK / 'cases' / side / f'{index}.log'
    if not p.exists():
        return None
    return [json.loads(x) for x in p.read_text(encoding='utf-8').split('\n') if x.strip()]


def run_lines(cmd, requests, cwd=HERE, timeout=None, raw_lines=None):
    """One request per stdin line, one JSON result per stdout line."""
    p = subprocess.run([str(x) for x in cmd], input=''.join(json.dumps(r) + '\n' for r in requests), text=True,
                       capture_output=True, cwd=cwd, timeout=timeout or max(120, len(requests) * 8))
    if p.returncode:
        raise RuntimeError(f'{cmd[0]}: exit {p.returncode}\n{p.stderr[-4000:]}')
    # split on newline only: str.splitlines also breaks at U+2028/U+2029/U+0085, which JSON leaves unescaped
    lines = [s for s in p.stdout.split("\n") if s]
    if raw_lines is not None:
        raw_lines.extend(lines)
    rows = [json.loads(s) for s in lines]
    if len(rows) != len(requests):
        raise RuntimeError(f'{len(rows)} results for {len(requests)} requests\n{p.stderr[-2000:]}')
    return rows


def node_command():
    return [NODE, '--experimental-strip-types', '--import', HERE / 'reference/hooks.mjs', HERE / 'reference.mjs']


def calls_of(log):
    """The non-handshake requests the client sent, as (method, params)."""
    out = []
    for r in log or []:
        m = r.get('recv')
        if isinstance(m, dict) and 'method' in m and 'id' in m and m['method'] != 'initialize':
            out.append((m['method'], m.get('params')))
    return out


def violations_of(log):
    return [r['violation'] for r in log or [] if 'violation' in r]


def subset(want, got):
    if isinstance(want, dict):
        return isinstance(got, dict) and all(k in got and subset(v, got[k]) for k, v in want.items())
    if isinstance(want, list):
        return isinstance(got, list) and len(want) == len(got) and all(subset(a, b) for a, b in zip(want, got))
    return want == got


def check_case(case, result, log, other_result=None, other_log=None, side='pruv', policies=None):
    """Problems of one case on one side; empty when it passes. `other_*` is the TS side for comparison.

    side 'pruv' (default): a result that differs from the expected JSON or from TS passes only when oracle.classify
    names spec policies (docs/CODEX_IMPORT_SPEC.md P1-P8) that the case lists in `policies`; each policy explains only
    its own field/form and every other byte is compared (oracle.py). The names are added to the `policies` set.
    side 'ts': exact. side 'hand': exact, against `hand_expected` instead of the TS result when the case pins the hand
    baseline's own known output (a policy difference the hand does not share; RESHAPE.md)."""
    problems = []
    if side == 'hand' and 'hand_expected' in case:
        refs = [('hand_expected', expand(case['hand_expected']))]
    else:
        refs = ([('expected', expand(case['expected']))] if 'expected' in case else []) + \
               ([('TS', other_result)] if other_result is not None else [])
    for name, want in refs:
        if result == want:
            continue
        why = classify('test', result, want, case) if side == 'pruv' else 'unexplained'
        if why != 'unexplained' and set(why.split('+')) <= set(case.get('policies', [])):
            if policies is not None:
                policies.add(why)
            continue
        problems.append(f'result {json.dumps(result)[:300]} != {name} {json.dumps(want)[:300]}'
                        + (f' (policy {why} not listed in the case)' if why != 'unexplained' else ''))
    if case.get('expect_no_spawn'):
        if log is not None:
            problems.append('child was spawned')
        return problems
    if not case.get('allow_violations'):
        v = violations_of(log)
        if v:
            problems.append('protocol violations: ' + '; '.join(v[:3]))
    if other_log is not None and log != other_log:
        problems.append('request log differs from TS')
    calls = calls_of(log)
    if 'expect_calls' in case:
        want = case['expect_calls']
        if len(calls) != len(want) or not all(m == w['method'] and subset(w.get('params', {}), p) for (m, p), w in zip(calls, want)):
            problems.append(f'calls {json.dumps(calls)[:300]} != {json.dumps(want)[:300]}')
    for method, n in case.get('expect_count', {}).items():
        got = sum(1 for m, _ in calls if m == method)
        if got != n:
            problems.append(f'{got} {method} calls, expected {n}')
    for msg in case.get('expect_recv', []):
        if not any(r.get('recv') == msg for r in log or []):
            problems.append(f'client never sent {json.dumps(msg)}')
    return problems


def load_cases():
    return json.loads((HERE / 'fixtures/cases.json').read_text(encoding='utf-8'))['cases']
