"""LMAP-VO differential cases, mutation checks, and performance smoke (Lair src/backend/coedit.ts peers / roles / behind / scope cache)."""
import argparse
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
COMMIT = 'b62841135'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
BACKEND = 'src/backend/coedit.ts'
RANGES = [
    (BACKEND, 23, 23, '7bb4cf81dd6fc5fac7a6cf5913c2a91c1edf8f76697d2694a0c50c6e9806caa8'),
    (BACKEND, 278, 280, 'a018a81929c0bef0cdb3b8d99ff28cbe4f78437ab236539d47c770b05fde25c1'),
    (BACKEND, 283, 290, 'a7d1db0f0f68c959aa05330557d48fc8f940b172a3bbd05c950ef077d563834e'),
    (BACKEND, 292, 297, '697b7a5e76b7de39191568a872bc0f3f2d7120d5f07515cc0c76a4eb00bce88e'),
    (BACKEND, 300, 308, 'e8ccffa9fe9bccc33dfde1b111100b127f0e675941dd774766df1d1458d2ff18'),
    (BACKEND, 310, 313, '6779f6591dca06916d114a6b2b3bb6fadfd9a6fb80d086aa6185497c3b4707ec'),
    (BACKEND, 316, 320, '0b0e9a5f6e225a702a5a4a4add332a72fc5a52728de7866ebd5b160e5806a891'),
    (BACKEND, 323, 327, 'c213f3c0ab1b89b4df31ba290cd1c1aab739ff36c0bed55bd61985b36cd192b8'),
    (BACKEND, 566, 572, 'dd7b6a7122e88c6d4be09b7ddda06c953c411446099be7163e7154718004d73d'),
    (BACKEND, 737, 755, 'c353da754e24e37e48eba7df1a745551f6abc7d9b63818b5cec5d3183ae0924a'),
]
# Line 23 (SCOPE_CACHE_MS) stays a top-level const; the method lines go into one class with the fields scopeRole reads.
CLASS_OPEN = 'class Coedit {\n  constructor(deps) { this.deps = deps; this.scopeGen = 0; this.scopeCache = new Map(); }'
CLASS_CLOSE = '}'

PIECES = {
    'root': dict(root='root.pruv', manifest='pruv.json', harness='harness.rs', hand='hand/coedpeer.rs'),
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
    lines = source(copy, BACKEND).split('\n')

    def block(first, last, digest):
        text = '\n'.join(lines[first - 1:last])
        if hashlib.sha256(text.encode()).hexdigest() != digest:
            raise RuntimeError(f'{BACKEND}:{first}-{last} differs from Lair {COMMIT}')
        return text

    blocks = [block(*r[1:]) for r in RANGES]
    blocks = [blocks[0], CLASS_OPEN, *blocks[1:], CLASS_CLOSE]
    path = work / 'lair.ts'
    path.write_text('\n\n'.join(blocks), encoding='utf-8')
    return path


def judge(work, args):
    pinned = oracle(work, args.lair_copy)
    result = command(['node', HERE / 'judge.mjs', pinned, args.seed, args.random], env={**os.environ, 'TZ': 'UTC'})
    cases = json.loads(result.stdout)
    counts = {}
    for case in cases:
        counts[case['input'][0]] = counts.get(case['input'][0], 0) + 1
    print(f'Lair oracle: {len(cases)} cases {dict(sorted(counts.items()))} ({args.random} random rounds, seed={args.seed})', flush=True)
    return [c['label'] for c in cases], [c['expected'] for c in cases], [c['input'] + '\n' for c in cases]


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
    extra = ['--cfg', 'lane_hand']
    solution = HERE / spec['hand']
    if backend:
        result = g2.compile_pruv('rs', str(root_path), str(dest), backend, [
            '--manifest', str(root_path.with_name('pruv.json')),
            '--proof-cache', str(work / 'proof'), '--module-cache', str(work / 'modules'),
        ])
        if result['rc']:
            return None, result['errors'] or result['stderr']
        solution = Path(result['rs'])
        extra = []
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
    command([rustc, '-O', '--edition', '2021', '--check-cfg', 'cfg(lane_hand,lane_llvm)', harness, '-o', runner, *extra])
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
    ('color_mod', 'root', 'return hash0 % (coedit_colors() - 1) + 1;', 'return hash0 % (coedit_colors() - 2) + 1;'),
    ('owner_read_only', 'root', 'can_edit: !read_only', 'can_edit: true'),
    ('viewer_edit', 'root', 'role: Role::Viewer, can_edit: false', 'role: Role::Viewer, can_edit: true'),
    ('scope_role_missing', 'root', 'None => { return Err(Refuse::SharedProjectOnly); }', 'None => { return Ok(RoleOf { role: Role::Viewer, can_edit: false }); }'),
    ('refuse_order', 'root', 'if !r.can_edit {', 'if !r.can_edit && !mixed {'),
    ('refuse_kind', 'root', 'return Err(Refuse::ViewOnlyDevice);', 'return Err(Refuse::NoEditPermission);'),
    ('same_person', 'root', 'return string_eq(a, b) && string_eq(p, q);', 'return string_eq(a, b);'),
    ('same_owner_key', 'root', 'Actor::Owner(b, pb, rb) => { return string_eq(a, b); }', 'Actor::Owner(b, pb, rb) => { return true; }'),
    ('name_place', 'root', 'out = string_push_str(move out, place);', 'out = string_push_str(move out, key);'),
    ('wire_window', 'root', 'string_eq(key, "window")', 'string_eq(place, "window")'),
    ('wire_receiver', 'root', 'return Some(Wire { key: WireKey::Owner,', 'return Some(Wire { key: WireKey::OwnerWindow,'),
    ('peer_anchor', 'root', 'anchor: peer.anchor, head: peer.head', 'anchor: peer.head, head: peer.anchor'),
    ('behind_base', 'root', 'version < buf_version && version >= history_base', 'version < buf_version && version > history_base'),
    ('behind_from', 'root', 'Behind::Updates(version - history_base)', 'Behind::Updates(buf_version - version)'),
    ('lookup_window', 'root', 'if at >= now - scope_cache_ms() { return ScopeStep::Hit; }', 'if at > now - scope_cache_ms() { return ScopeStep::Hit; }'),
    ('fetched_order', 'root', '  if gen_before != gen_now {\n    return ScopeStep::Retry;', '  if gen_before != gen_now && registered {\n    return ScopeStep::Retry;'),
    ('prune_threshold', 'root', 'if usize(len(ats)) <= scope_cache_max() {', 'if usize(len(ats)) < scope_cache_max() {'),
    ('prune_cmp', 'root', 'if at < now - scope_cache_ms() {', 'if at <= now - scope_cache_ms() {'),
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
        columns = [f'{cell:<20} hand={hand[0]:.0f}/{hand[1]:.0f}/{hand[2]:.0f}']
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
    parser.add_argument('--random', type=int, default=2000)
    parser.add_argument('--k', type=int, default=3)
    parser.add_argument('--rounds', type=int, default=3)
    parser.add_argument('--mutant', action='append', choices=[row[0] for row in MUTANTS])
    args = parser.parse_args()
    if args.random < 0 or args.k < 1 or args.rounds < 1:
        parser.error('--random must be nonnegative and --k/--rounds positive')
    run_cases = args.only in (None, 'cases') and not args.smoke
    run_mutants = args.only in (None, 'mutants') and not args.smoke
    run_perf = args.smoke or args.only in (None, 'perf')
    with TemporaryDirectory(dir=HERE, prefix='.coedpeer-') as directory:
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
