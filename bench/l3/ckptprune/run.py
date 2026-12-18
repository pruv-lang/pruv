"""LMAP-VI differential cases, mutation checks, and performance smoke."""
import argparse
from datetime import datetime, timedelta, timezone
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import random
import re
import shutil
import statistics
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
COMMIT = 'afb593333'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
# Exact Lair lines (path, first, last, sha256 of the lines joined with '\n').
RANGES = [
    ('src/backend/checkpoints.ts', 29, 29, '4e04fe570b1b5fddc20cb2b2a3d4250c8739f4b836bd8d70245268c3f966a107'),
    ('src/backend/checkpoints.ts', 31, 31, 'bf3888d74678066b830e9f88eb5756a582d965e08c5d49dddf996b805db59915'),
    ('src/backend/checkpoints.ts', 48, 53, 'cf0754ac2673e35057fda6f0762af415ae3b63ad7aff16a314382fbe5e4db57f'),
    ('src/backend/checkpoints.ts', 1211, 1212, 'ff9800b560449a6face2768d8b7a2faaf3527f8b47eb21da6a3725efeba72892'),
    ('src/backend/checkpoints.ts', 1223, 1223, '59c5251eb263bafe2653e6c15b98da04b5a16241fd6ee856f2134f0dc8044cc6'),
    ('src/backend/checkpoints.ts', 1224, 1224, '8a36ccfa8ee8287e8e6b7b7f7b26de2ea4702141abab18c92615ec1aaebfc790'),
    ('src/backend/checkpoints.ts', 1242, 1328, '5dac57551c10e0bea9de0cce623b3e4b2f6ae13c127528c1e890dcccee6c2ea9'),
]
# Glue around the exact blocks (the enforceLimit lines are statements of a larger method; doomedEntries is a class method).
GLUE = [
    '{0}\n{1}\n{2}\nexport {{ isDefaultExcluded }};',
    'export function repoOrder(byRepo, atOf) {{\n  const order = [];\n{3}\n      order.push(repo);\n    }}\n  return order;\n}}',
    'export function oldestFirst(old, atOf) {{\n{4}\n  return old;\n}}',
    'export function roundCount(old, total) {{\n{5}\n  return count;\n}}',
    'export class Store {{\n  constructor(store, dataDir, protector) {{ this.store = store; this.dataDir = dataDir; this.protector = protector; }}\n{6}\n}}',
]
PIECES = {
    'root': dict(root='root.pruv', manifest='pruv.json', harness='harness.rs', hand='hand/ckptprune.rs'),
}


def command(argv, **kwargs):
    result = subprocess.run([str(arg) for arg in argv], text=True, encoding='utf-8',
                            capture_output=True, timeout=1200, **kwargs)
    if result.returncode:
        raise RuntimeError(f'{argv[0]} exit {result.returncode}\n{result.stdout[-2000:]}{result.stderr[-2000:]}')
    return result


def source(copy, path):
    if copy:
        return (copy / path).read_text(encoding='utf-8')
    if not LAIR.is_dir():
        raise RuntimeError(f'Lair checkout missing at {LAIR}. Pass --lair-copy DIR with {path} from {COMMIT}.')
    return command(['git', '-C', LAIR, 'show', f'{COMMIT}:{path}']).stdout


def oracle(work, copy):
    files = {}
    blocks = []
    for path, first, last, digest in RANGES:
        if path not in files:
            files[path] = source(copy, path).split('\n')
        text = '\n'.join(files[path][first - 1:last])
        if hashlib.sha256(text.encode()).hexdigest() != digest:
            raise RuntimeError(f'{path}:{first}-{last} differs from Lair {COMMIT}')
        blocks.append(text)
    path = work / 'lair.ts'
    path.write_text('\n\n'.join(g.format(*blocks) for g in GLUE), encoding='utf-8')
    return path


# ---------------------------------------------------------------- cases
CUTOFF = 1_765_000_000_000
DAY = 86_400_000
HOLD = 7 * DAY
TARGET = 4_831_838_208  # STORE_TARGET_BYTES
PLACES = '/data/places'
MODES = ['age', 'size', 'unreachable']
DELTAS = [-30 * DAY, -8 * DAY, -HOLD - 1, -HOLD, -HOLD + 1, -DAY, -1, 0, 1, DAY]
SEGMENTS = ['.git', 'node_modules', '.venv', 'dist', 'build', '.lair-worktrees', 'src', 'a', '.gitx', 'git', 'dist2', '', 'xbuild',
            'node_modules2', '.lair-worktree', 'Dist', 'é', 'build.']


def iso(ms):
    t = datetime(1970, 1, 1, tzinfo=timezone.utc) + timedelta(milliseconds=ms)
    return t.strftime('%Y-%m-%dT%H:%M:%S') + f'.{ms % 1000:03d}Z'


def generate(seed, count):
    rng = random.Random(seed)
    cases = []
    pick = rng.choice

    def uuid():
        h = ''.join(rng.choice('0123456789abcdef') for _ in range(32))
        return f'{h[:8]}-{h[8:12]}-{h[12:16]}-{h[16:20]}-{h[20:]}'

    def bad_uuid():
        u = uuid()
        return pick([u.upper(), u.replace('-', '', 1) + '0', u[:-1], u + 'a', u[:8] + '_' + u[9:], u[:35] + 'g'])

    def key_of(kind, u1, u2, k):
        return {
            'place': f'{PLACES}/{u1}/{u2}',
            'slash': f'{PLACES}/{u1}/{u2}/',
            'one': f'{PLACES}/{u1}',
            'three': f'{PLACES}/{u1}/{u2}/x',
            'bad': f'{PLACES}/{bad_uuid()}/{u2}',
            'bad2': f'{PLACES}/{u1}/{bad_uuid()}',
            'dots': f'{PLACES}/./{u1}/{u2}',
            'root': PLACES,
            'repo': f'/repo/r{k}',
            'up': f'{PLACES}/../o{k}',
            'data': '/data',
            'sibling': f'/data/placesX/{u1}',
            'dotdir': f'{PLACES}/..{u1}/{u2}',
            'glued': f'{PLACES}/{u1}{pick(["x", "-", "_", "0"])}{u2}',
        }[kind]

    def world(n_entries, n_turns, n_keys, n_sessions):
        mode = pick(MODES)
        # one world in five names sessions and turns so that `session + turn` collides without the \0 separator
        glue = rng.random() < 0.2
        sessions = ['s' + '1' * i for i in range(n_sessions)] if glue else [f's{i}' for i in range(n_sessions)]
        turn_of = (lambda k: '1' * (k % 3 + 1) + 't' * (k // 3)) if glue else (lambda k: f't{k}')
        live = [s for s in sessions if rng.random() < 0.7]
        keys, tasks = [], {}
        fs = {PLACES: pick(['dir', 'dir', 'dir', 'ENOENT', 'file', 'link', 'EACCES'])}
        for k in range(n_keys):
            u1, u2 = uuid(), uuid()
            kind = pick(['place'] * 8 + ['slash', 'one', 'three', 'bad', 'bad2', 'dots', 'root', 'dotdir', 'glued'] + ['repo'] * 5 + ['up', 'data', 'sibling'])
            key = key_of(kind, u1, u2, k)
            keys.append(key)
            tasks[key] = (u1, u2)
            fs[f'{PLACES}/{u1}'] = pick(['dir', 'dir', 'ENOENT', 'ENOENT', 'file', 'link', 'EACCES'])
            fs[key] = pick(['dir', 'dir', 'ENOENT', 'ENOENT', 'ENOENT', 'file', 'link', 'EACCES'])
        entries = []
        for i in range(n_entries):
            at = pick(['iso'] * 12 + ['junk', ''])
            entries.append({'id': f'c{rng.randrange(n_entries * 2)}' if rng.random() < 0.05 else f'c{i}', 'key': pick(keys),
                            'sessionId': pick(sessions + ['gone']), 'turnId': turn_of(rng.randrange(n_turns)),
                            'at': iso(CUTOFF + pick(DELTAS) + rng.randrange(-3, 4) * (rng.random() < 0.3)) if at == 'iso' else at})
        ids = [e['id'] for e in entries] + ['c-none']
        deleg = {}
        for key, (u1, u2) in tasks.items():
            for s in sessions:
                roll = rng.random()
                if roll < 0.45:
                    continue
                if roll < 0.5:
                    deleg[f'{s}|{u1}'] = {'write': None, 'refs': []}
                    continue
                attempts = [{'id': uuid(), 'released': rng.random() < 0.5} for _ in range(rng.randrange(2))]
                if rng.random() < 0.85:
                    attempts.insert(rng.randrange(len(attempts) + 1), {'id': u2, 'released': rng.random() < 0.75})
                deleg[f'{s}|{u1}'] = {'write': {'root': key if rng.random() < 0.08 else '/w/' + u2, 'attempts': attempts},
                                      'refs': rng.sample(ids, min(len(ids), rng.randrange(3)))}
        recent = None
        if rng.random() < 0.6:
            recent = {}
            for s in sessions:
                roll = rng.random()
                if roll < 0.4:
                    recent[s] = [turn_of(rng.randrange(n_turns)) for _ in range(rng.randrange(4))]
                elif roll < 0.6:
                    recent[s] = None
        case = {'op': 'D', 'mode': mode, 'cutoff': CUTOFF, 'index': entries, 'live': live, 'fs': fs, 'deleg': deleg, 'recent': recent,
                'protect': rng.sample(ids, min(len(ids), rng.randrange(4))), 'keys': None}
        if rng.random() < 0.15 and keys:
            case['keys'] = rng.sample(sorted(set(keys)), rng.randrange(1, len(set(keys)) + 1))
        cases.append(case)

    # --- fixed
    for a in SEGMENTS:
        cases.append({'op': 'X', 'path': a})
        for b in SEGMENTS:
            cases.append({'op': 'X', 'path': f'{a}/{b}'})
            cases.append({'op': 'X', 'path': f'/{a}/{b}'})
            cases.append({'op': 'X', 'path': f'x/{a}/{b}'})
    for n in (0, 1, 2, 3, 7, 100):
        cases.append({'op': 'O', 'ats': [CUTOFF - (i % 3) for i in range(n)]})
    for old in (1, 2, 3, 4, 5, 7, 8, 100, 1000, 999_999, 1_000_000):
        for total in (TARGET + 1, TARGET + 2, 5 * 1024 ** 3, 6 * 1024 ** 3, 2 * TARGET, 10 * TARGET, 2 ** 53):
            cases.append({'op': 'C', 'old': old, 'total': total, 'target': TARGET})
    cases.append({'op': 'R', 'groups': []})
    cases.append({'op': 'R', 'groups': [[5], [5], [3, 9], [9, 3], [-1]]})
    # KEEP_REQUESTS edge: one live session with 99..101 and many distinct turns
    for turns in (99, 100, 101, 150):
        world(300, turns, 2, 1)
        cases[-1].update(mode='age', live=['s0'], recent=None)
        for e in cases[-1]['index']:
            e['sessionId'] = 's0'
    fixed = len(cases)
    # --- random
    for _ in range(count):
        roll = rng.random()
        if roll < 0.55:
            world(rng.randrange(31), rng.randrange(1, 8), rng.randrange(1, 7), rng.randrange(1, 5))
        elif roll < 0.6:
            world(rng.randrange(100, 400), rng.randrange(80, 160), rng.randrange(1, 4), rng.randrange(1, 3))
        elif roll < 0.75:
            depth = rng.randrange(6)
            path = '/'.join(pick(SEGMENTS) for _ in range(depth))
            cases.append({'op': 'X', 'path': ('/' if rng.random() < 0.3 else '') + path})
        elif roll < 0.85:
            cases.append({'op': 'O', 'ats': [CUTOFF + rng.randrange(-5, 5) * pick([1, DAY, 10 ** 15]) for _ in range(rng.randrange(40))]})
        elif roll < 0.93:
            cases.append({'op': 'R', 'groups': [[CUTOFF + rng.randrange(-6, 6) * pick([1, DAY]) for _ in range(rng.randrange(1, 6))]
                                                for _ in range(rng.randrange(30))]})
        else:
            cases.append({'op': 'C', 'old': rng.randrange(1, 2_000_000), 'total': TARGET + pick([1, rng.randrange(1, 10 ** 13)]), 'target': TARGET})
    return cases, fixed


def judge(work, args):
    pinned = oracle(work, args.lair_copy)
    cases, fixed = generate(args.seed, args.random)
    data = work / 'cases.json'
    data.write_text(json.dumps(cases), encoding='utf-8')
    result = command(['node', HERE / 'judge.mjs', pinned, data], env={**os.environ, 'TZ': 'UTC'})
    rows = [line.split('\t') for line in result.stdout.splitlines()]
    if len(rows) != len(cases) or any(len(row) != 2 for row in rows):
        raise RuntimeError(f'Node produced {len(rows)} answers for {len(cases)} cases')
    print(f'Lair oracle: {fixed} fixed + {args.random} random cases, seed={args.seed}', flush=True)
    return cases, [row[0] for row in rows], [row[1] + '\n' for row in rows]

def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def build(work, name, g2, piece, backend=None, root_path=None):
    spec = PIECES[piece]
    dest = work / f'{name}_{piece}'
    dest.mkdir()
    root_path = root_path or HERE / spec['root']
    extra = []
    solution = HERE / spec['hand']
    if not backend:
        extra = ['--cfg', 'lane_hand']
    if backend:
        result = g2.compile_pruv('rs', str(root_path), str(dest), backend, [
            '--manifest', str(root_path.with_name('pruv.json')),
            '--proof-cache', str(work / 'proof'), '--module-cache', str(work / 'modules'),
        ])
        if result['rc']:
            return None, result['errors'] or result['stderr']
        solution = Path(result['rs'])
        if backend == 'llvm':
            sys.path.insert(0, str(REPO / 'tests'))
            import llvm_lto
            extra = llvm_lto.bench_link_args(g2.CLANG, result['ll'], REPO / 'pruvc/runtime.c', 'gen', rustc=g2.RUSTC)
            extra += ['--cfg', 'lane_llvm']
    rustc = os.environ.get('RUSTC') or g2.RUSTC
    template = (HERE / spec['harness']).read_text(encoding='utf-8')
    harness = dest / 'main.rs'
    harness.write_text(template.replace('"@SOL@"', json.dumps(str(solution), ensure_ascii=False)), encoding='utf-8')
    runner = dest / 'runner'
    command([rustc, '-O', '--edition', '2021', harness, '-o', runner, *extra])
    return runner, None


def compare(exes, name, judged):
    cases, expected, wire = judged
    answers = [None] * len(cases)
    for piece, exe in exes.items():
        out = command([exe, 'cases'], input=''.join(wire)).stdout.splitlines()
        if len(out) != len(cases):
            raise RuntimeError(f'{name}/{piece}: {len(out)} output lines for {len(cases)} cases')
        answers = out
    errors = [(i, case, want, got) for i, (case, want, got) in enumerate(zip(cases, expected, answers)) if got != want]
    for i, case, want, got in errors[:3]:
        print(f'{name} case {i} {repr(case)[:240]}: expected {repr(want)[:240]}, got {repr(got)[:240]}')
    print(f'{name}: {len(cases)} cases, {len(errors)} differences', flush=True)
    return bool(errors)


MUTANTS = [
    ('hold_ms', 'root', 'fn size_recent_hold_ms() -> i64 { return 604800000; }', 'fn size_recent_hold_ms() -> i64 { return 604799999; }'),
    ('keep_requests', 'root', 'fn keep_requests() -> i64 { return 100; }', 'fn keep_requests() -> i64 { return 99; }'),
    ('exclude_word', 'root', '".venv", "dist"', '".venvx", "dist"'),
    ('exclude_last', 'root', '"build", ".lair-worktrees"]', '"build", ".lair-worktree"]'),
    ('exclude_first_len', 'root', 'if first == m && has_at(b, 0, excludes[k]) {', 'if first >= m && has_at(b, 0, excludes[k]) {'),
    ('exclude_inner_slash', 'root', '        if d == 47 {\n          return true;', '        if d != 0 {\n          return true;'),
    ('exclude_inner_lead', 'root', 'if c == 47 && has_at(b, i + 1, excludes[k]) && i + 1 + m < n {', 'if has_at(b, i + 1, excludes[k]) && i + 1 + m < n {'),
    ('exclude_first_stop', 'root', '    if c == 47 {\n      break;\n    }\n    first = first + 1;', '    if c == 46 {\n      break;\n    }\n    first = first + 1;'),
    ('hex_range', 'root', '(c >= 97 && c <= 102)', '(c >= 97 && c <= 103)'),
    ('uuid_dash', 'root', 'if q == 8 || q == 13 || q == 18 || q == 23 {', 'if q == 8 || q == 13 || q == 18 || q == 24 {'),
    ('two_uuids_len', 'root', 'if usize(len(b)) != 73 {', 'if usize(len(b)) < 73 {'),
    ('two_uuids_mid', 'root', 'return mid == 47 && is_uuid(b, 0) && is_uuid(b, 37);', 'return is_uuid(b, 0) && is_uuid(b, 37);'),
    ('alive_or', 'root', 'e.key, before || alive);', 'e.key, alive);'),
    ('outside_skip', 'root', 'if !(alive && is_age(mode)) {', 'if !alive {'),
    ('outside_retired', 'root', '            if !alive && fact.gone {', '            if fact.gone {'),
    ('outside_unreach', 'root', 'if !is_age(mode) && (!alive || fact.gone) {', 'if !is_age(mode) && !alive {'),
    ('temporary_add', 'root', '          added = set_insert::<ref str>(inout temporary, fact.key);\n', '\n'),
    ('joined_same', 'root', 'if two_uuids(fact.rel) && fact.joined_same {', 'if two_uuids(fact.rel) {'),
    ('place_dead_unreach', 'root', '            if !is_age(mode) && !alive {', '            if !is_age(mode) {'),
    ('missing_unreach', 'root', '              if !is_age(mode) {\n                added = set_insert::<ref str>(inout unreachable, fact.key);\n              }\n              let mut r', '              if is_size(mode) {\n                added = set_insert::<ref str>(inout unreachable, fact.key);\n              }\n              let mut r'),
    ('retained_skip', 'root', 'added = set_insert::<ref str>(inout protected, vec_get::<String>(fact.retained, r));', 'added = false;'),
    ('released', 'root', '              if fact.released {', '              if !fact.released {'),
    ('latest_last', 'root', '        if at == i {\n          added = set_insert::<ref str>(inout latest, e.id);', '        if at != i {\n          added = set_insert::<ref str>(inout latest, e.id);'),
    ('recent_live', 'root', '      if set_contains::<ref str>(live_set, rec.session) {', '      if true {'),
    ('given_skip', 'root', '&& !set_contains::<ref str>(given, e.session) {', '{'),
    ('walk_live', 'root', 'if set_contains::<ref str>(live_set, e.session) && !set_contains', 'if !set_contains'),
    ('walk_count', 'root', '          if count < keep_requests() {', '          if count <= keep_requests() {'),
    ('walk_distinct', 'root', '        if !set_contains::<String>(keep, buf) {\n          let mut count', '        if true {\n          let mut count'),
    ('pair_sep', 'root', 'out = string_push_str(move out, "\\0");', 'out = string_push_str(move out, "");'),
    ('cutoff_cmp', 'root', 'if at <= cutoff && !set_contains::<ref str>(protected, e.id) {', 'if at < cutoff && !set_contains::<ref str>(protected, e.id) {'),
    ('protected_skip', 'root', 'if at <= cutoff && !set_contains::<ref str>(protected, e.id) {', 'if at <= cutoff {'),
    ('unreach_retired', 'root', 'doomed = set_contains::<ref str>(retired, e.key) || set_contains::<ref str>(unreachable, e.key);', 'doomed = set_contains::<ref str>(unreachable, e.key);'),
    ('unreach_only', 'root', 'doomed = set_contains::<ref str>(retired, e.key) || set_contains::<ref str>(unreachable, e.key);', 'doomed = set_contains::<ref str>(retired, e.key);'),
    ('retired_first', 'root', '    } else if set_contains::<ref str>(retired, e.key) {\n            doomed = true;', '    } else if set_contains::<ref str>(retired, e.key) {\n            doomed = false;'),
    ('temporary_keep', 'root', 'set_contains::<ref str>(temporary, e.key) || set_contains::<ref str>(latest, e.id)', 'set_contains::<ref str>(latest, e.id)'),
    ('latest_keep', 'root', 'set_contains::<ref str>(temporary, e.key) || set_contains::<ref str>(latest, e.id)', 'set_contains::<ref str>(temporary, e.key)'),
    ('size_cmp', 'root', 'doomed = at <= size_cutoff;', 'doomed = at < size_cutoff;'),
    ('age_keep', 'root', 'doomed = !set_contains::<String>(keep, buf);', 'doomed = true;'),
    ('order_key', 'root', 'fn ranked_at(r: Ranked) -> i64 {\n  return r.at;', 'fn ranked_at(r: Ranked) -> i64 {\n  return r.at / 2;'),
    ('order_index', 'root', 'Ranked { at: vec_get::<i64>(ats, i), index: i }', 'Ranked { at: vec_get::<i64>(ats, i), index: 0 }'),
    ('repo_max', 'root', '      if at > top {\n        top = at;', '      if at < top || top == 0 - 9223372036854775807 - 1 {\n        top = at;'),
    ('count_quarter', 'root', 'f64_min(0.25, over)', 'f64_min(0.5, over)'),
    ('count_ceil', 'root', 'let count: f64 = -f64_floor(-share);', 'let count: f64 = f64_floor(share);'),
    ('count_over', 'root', 'let over: f64 = (f64(total) - f64(target)) / f64(total);', 'let over: f64 = (f64(total) - f64(target)) / f64(target);'),
]


def mutants(work, g2, judged, selected):
    failed = False
    for name, piece, before, after in MUTANTS:
        if selected and name not in selected:
            continue
        original = (HERE / PIECES[piece]['root']).read_text(encoding='utf-8')
        if original.count(before) != 1:
            raise RuntimeError(f'{name}: expected a unique mutation site')
        dest = work / ('source_' + name)
        dest.mkdir()
        root = dest / 'root.pruv'
        root.write_text(original.replace(before, after), encoding='utf-8')
        shutil.copyfile(HERE / PIECES[piece]['manifest'], dest / 'pruv.json')
        exe, error = build(work, 'mutant_' + name, g2, piece, 'rust', root)
        if error:
            killed = isinstance(error, list) and all(
                e.get('stage') in ('proof', 'verify') and e.get('code') not in ('timeout', 'verify_unknown', 'verify_resource_limit', 'verify_timeout') for e in error)
            print(f'{name}: {"killed by verifier" if killed else "build failed"} {error}', flush=True)
        else:
            killed = compare({piece: exe}, name, judged)
            print(f'{name}: {"killed by cases" if killed else "SURVIVED"}', flush=True)
        failed |= not killed
    return failed


def smoke(executables, args):
    rows = {lane: {} for lane in executables}
    rss = {lane: [] for lane in executables}
    linux = sys.platform.startswith('linux')
    mac = sys.platform == 'darwin'
    # On macOS, use a fresh parent per measurement so RUSAGE_CHILDREN is local
    # to this lane. /usr/bin/time -l needs sysctl access on this platform.
    rss_child = ('import resource,subprocess,sys; '
                 'child=subprocess.run(sys.argv[1:]); '
                 'print(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss, file=sys.stderr); '
                 'sys.exit(child.returncode)')
    clock = ['/usr/bin/time', '-v'] if linux else [sys.executable, '-c', rss_child] if mac else []
    lanes = list(executables)
    for repetition in range(args.k):
        for lane in (lanes if repetition % 2 == 0 else lanes[::-1]):
            peak = 0
            for exe in executables[lane].values():
                result = command([*clock, exe, 'smoke', args.rounds])
                for line in result.stdout.splitlines():
                    row = json.loads(line)
                    rows[lane].setdefault(row['cell'], []).append(row)
                if clock:
                    pattern = r'Maximum resident set size \(kbytes\):\s+(\d+)' if linux else r'(?m)^(\d+)$'
                    match = re.search(pattern, result.stderr)
                    if not match:
                        raise RuntimeError(f'{lane}: max RSS was unavailable')
                    peak = max(peak, int(match[1]) * (1024 if linux else 1))
            rss[lane].append(peak)

    def metrics(lane, cell):
        reps = rows[lane][cell]
        if len(reps) != args.k or len({rep['check'] for rep in reps}) != 1:
            raise RuntimeError(f'{lane}: incomplete or inconsistent {cell} results')
        return (statistics.median(rep['ns'] for rep in reps), statistics.median(rep['allocs'] for rep in reps),
                statistics.median(rep['heap'] for rep in reps), reps[0]['check'])

    if any(set(cells) != set(rows['hand']) for cells in rows.values()) or not rows['hand']:
        raise RuntimeError('missing or inconsistent smoke cells')
    print(f'Smoke K={args.k}, {args.rounds} rounds per process. Time ns / allocs / peak live heap B per round.')
    failed = False
    for cell in rows['hand']:
        hand = metrics('hand', cell)
        columns = [f'{cell:<24} hand={hand[0]:.0f}/{hand[1]:.0f}/{hand[2]:.0f}']
        for lane in lanes[1:]:
            ns, allocations, heap, check = metrics(lane, cell)
            columns.append(f'{lane}={ns:.0f}/{allocations:.0f}/{heap:.0f} ({ns/max(hand[0], 1):.3f}x)'
                           + (' GAP' if ns / max(hand[0], 1) > 1.0 else ''))
            if check != hand[3]:
                columns.append('CHECK MISMATCH')
                failed = True
        print('  '.join(columns))
    if clock:
        base = max(rss['hand'])
        print(f'Max RSS B  hand={base}  ' + '  '.join(
            f'{lane}={max(rss[lane])} ({max(rss[lane])/max(base, 1):.3f}x)' for lane in lanes[1:]))
    else:
        print('Max RSS unavailable on this platform')
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    mode.add_argument('--smoke', action='store_true', help='run only performance cells')
    parser.add_argument('--lair-copy', type=Path, help=f'Lair source folder at {COMMIT}')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=10000)
    parser.add_argument('--k', type=int, default=3)
    parser.add_argument('--rounds', type=int, default=3)
    parser.add_argument('--mutant', action='append', choices=[row[0] for row in MUTANTS])
    args = parser.parse_args()
    if args.random < 0 or args.k < 1 or args.rounds < 1:
        parser.error('--random must be nonnegative and --k/--rounds positive')
    run_cases = args.only in (None, 'cases') and not args.smoke
    run_mutants = args.only in (None, 'mutants') and not args.smoke
    run_perf = args.smoke or args.only in (None, 'perf')
    with TemporaryDirectory(dir=HERE, prefix='.ckptprune-') as directory:
        work = Path(directory)
        os.environ['TMPDIR'] = directory
        judged = judge(work, args) if run_cases or run_mutants else None
        executables = {}
        failed = False
        if run_cases or run_perf:
            g2 = load_module('g2', REPO / 'bench/g2/run.py')
            executables['hand'] = {piece: build(work, 'hand', g2, piece)[0] for piece in PIECES}
            if run_cases:
                failed |= compare(executables['hand'], 'hand', judged)
        common = load_module('common', HERE.parent / 'supervisor/common.py')
        g2, _ = common.configure(work)
        g2.RUSTC = os.environ.get('RUSTC') or g2.RUSTC
        for _, backend in common.PAIRS:
            if backend == 'llvm' and not (run_cases or run_perf):
                continue
            lane = 'rs/' + backend
            try:
                built = {}
                for piece in PIECES:
                    exe, error = build(work, backend, g2, piece, backend)
                    if error:
                        print(f'{lane}/{piece}: compile/verify failed {error}', flush=True)
                        failed = True
                        break
                    built[piece] = exe
                else:
                    executables[lane] = built
                    if run_cases or (run_mutants and backend == 'rust'):
                        failed |= compare(built, lane, judged)
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
                print(f'{lane}: {error}', file=sys.stderr, flush=True)
                failed = True
        if run_mutants and 'rs/rust' in executables and not failed:
            failed |= mutants(work, g2, judged, args.mutant)
        if run_perf and executables:
            failed |= smoke(executables, args)
        return int(failed)


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
        sys.exit(str(error))
