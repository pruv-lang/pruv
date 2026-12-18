"""LMAP-VP differential cases, mutation checks, and performance smoke (Lair src/backend/app-actions.ts clipBytes / limited /
keepResult / KEY_FIELD / keyFields)."""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import random
import re
import statistics
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
COMMIT = 'edf5b7659'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
BACKEND = 'src/backend/app-actions.ts'
RANGES = [
    (BACKEND, 299, 299, '087de5c8a6de64fcff5913d8fea87de4befb739f42125ba122098b41d46a5cd7'),
    (BACKEND, 756, 760, '76a11640b908301d83bf87d6782ec4e3e29433a7def54109ff5eee9a35d2aadc'),
    (BACKEND, 766, 777, 'c6601b274c0227a85e348fcb789f380cab10963d96cd31e897b041d368c9017c'),
    (BACKEND, 994, 1002, 'fd483ac9f9c4343f670129d6012f51fb743d17929f6fbfb46bf5d451c0ee70bb'),
    (BACKEND, 1005, 1005, '9e8183bd546c16f0e32d6c8aab199072b79562bb8909bfdf8010a0cf72badf10'),
    (BACKEND, 1017, 1028, '97e42e9e59bcf63400da5506c15fa2a2c34c4f08ec304d761abb8e673d39795e'),
]
EXPORTS = 'export { clipBytes, limited, keepResult, keyFields };'

PIECES = {
    'root': dict(root='root.pruv', manifest='pruv.json', harness='harness.rs', hand='hand/jsonkeep.rs'),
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
    blocks.append(EXPORTS)
    path = work / 'lair.ts'
    path.write_text('\n\n'.join(blocks), encoding='utf-8')
    return path


CHARS = ['a', 'b', 'z', ' ', '/', '"', '\\', '\n', '\t', '\r', '\b', '\f', '\x01', '\x1f', '\x7f', '\u00e9', '\ud55c', '\U0001f600',
         '\ufffd', '\u2028', '{', '}', ':', ',']
NAMES = ['id', 'kind', 'path', 'from', 'to', 'name', 'version', 'revision', 'outcome', 'status', 'accepted', 'conflict', 'failed',
         'moved', 'count', 'total', 'workFolder', 'workFolderPending', 'sessionId', 'baseVersion', 'noteRevision', 'rowCount',
         'indexLines', 'Id', 'Lines', 'ids', 'xid', 'ID', 'Name', 'names', 'idx', 'counts', 'workfolder', 'id ', 'path\n', 'nameId\u00e9',
         '\u00e9Id', 'a"Id', 'b\\Count', 'preview', 'truncated', 'ok', 'keys', 'data', 'items', '0', '7', '12', '01', '-1', '']
EXTRA_KEYS = ['outcome', 'count', 'name', 'step', 'note', 'a"b', '\u00e9']   # KD-4: never ok / truncated / preview / integer-like
NUMBERS = [0, 1, -1, 42, 2 ** 31, 2 ** 53 + 1, 10 ** 21, 1.5, -0.0, 1e-7, 0.1, 123456.789]


def generate(seed, count):
    rng = random.Random(seed)
    cases = []

    def pick(values):
        return rng.choice(values)

    def rtext(n):
        return ''.join(pick(CHARS) for _ in range(n))

    def scalar():
        r = rng.random()
        if r < 0.3:
            return pick(NUMBERS)
        if r < 0.4:
            return pick([True, False])
        if r < 0.5:
            return None
        if r < 0.6:
            return rtext(pick([0, 1, 5, 150, 299, 300, 301, 400]))
        return rtext(rng.randrange(0, 12))

    def rvalue(depth):
        r = rng.random()
        if depth <= 0 or r < 0.45:
            return scalar()
        if r < 0.6:
            return [rvalue(depth - 1) for _ in range(rng.randrange(0, 4))]
        return {pick(NAMES): rvalue(depth - 1) for _ in range(rng.randrange(0, 7))}

    def nest(value):
        if isinstance(value, dict):
            return 1 + max([0] + [nest(v) for v in value.values()])
        if isinstance(value, list):
            return 1 + max([0] + [nest(v) for v in value])
        return 0

    def add(op, **fields):
        value = fields.get('value')
        cases.append({'op': op, **fields, 'kd': value is not None and nest(value) > 128})

    def size(value):
        return len(json.dumps(value, ensure_ascii=False, separators=(',', ':')).encode())

    # clipBytes: every cut point of texts ending in multi-byte characters and real U+FFFD.
    for text in ['', 'abc', 'a\u00e9', '\ud55c\uae00', '\U0001f600\U0001f600x', 'ab\ufffd', '\ufffd\ufffd', 'x\ufffd\u00e9\ufffd',
                 'a\ufffdb', '\ufffd\U0001f600', '\u00e9' * 5 + '\ufffd' + '\ud55c']:
        for b in range(len(text.encode()) + 2):
            add('C', text=text, bytes=b)
    # keyFields: each name, string lengths at the 300-unit limit, depths 0..5, non-record roots, budget sweeps.
    for name in NAMES:
        for v in [1, True, 'v', None, [], {}, {'id': 2}, 'x' * 300, 'x' * 301]:
            add('F', value={name: v, 'pad': 1}, bytes=512)
    for body in ['x' * 300, 'x' * 301, '\U0001f600' * 150, '\U0001f600' * 150 + 'x', 'x' * 299 + '\U0001f600', '\n' * 300, '\n' * 301,
                 '\x01' * 300, '\x01' * 301, '\u00e9' * 300, '\u00e9' * 301, '\ud55c' * 300, '"' * 300, '\\' * 301]:
        add('F', value={'name': body}, bytes=4096)
    deep = {'id': 0}
    for d in range(1, 7):
        deep = {'id': d, 'kindCount': d * 10, 'child': deep, 'list': [deep]}
        for b in [0, 8, 9, 10, 20, 40, 80, 200, 1000]:
            add('F', value=deep, bytes=b)
    for root in [None, True, 3, 'id', [], [{'id': 1}], {}, {'a': {}}, {'a': {'b': 1}}]:
        add('F', value=root, bytes=100)
        add('K', value=root, bytes=0, keyBytes=100)
    sample = {'7': {'id': 'x'}, 'name': 'n\u00e9\n', 'status': 'ok', 'count': 3, 'path': '/a/b', 'deep': {'revision': 9, 'x': {'y': {'z': {'id': 1}}}},
              'items': [1, 2], 'total': 1.5, 'failed': False, '2': 'two', 'version': '1.0'}
    for b in range(0, size(sample) + 3):
        add('F', value=sample, bytes=b)
    for levels in [126, 127, 128, 129, 130]:
        value = {'id': 1, 'v': 1}
        node = value
        for _ in range(levels - 1):
            node['v'] = {'id': 2, 'v': 1}
            node = node['v']
        add('F', value=value, bytes=200)
        add('K', value=value, bytes=50, keyBytes=200)
        add('K', value=value, bytes=0, keyBytes=200)
    # limited: budget sweeps over escaped and multi-byte texts, with and without extra members.
    for value in [{'text': 'a"b\\c\n' * 30}, ['\ud55c\U0001f600\ufffd' * 40], 'x' * 200, {'id': 1, 'log': '\x01\x1f' * 50}]:
        n = size(value)
        for extra in [{}, {'outcome': 'done'}, {'count': 3, 'name': '\u00e9\n"'}]:
            for b in list(range(0, 80)) + list(range(80, n + 3, 7)) + [n - 1, n, n + 1]:
                add('L', value=value, bytes=b, extra=extra)
    # keepResult: the Lair callers' budgets and sweeps.
    for value in [sample, {'conflict': True, 'files': ['a"b', '\ud55c'] * 20, 'backupId': 'b' * 50}, 'plain text \u00e9', [1, {'id': 2}]]:
        n = size(value)
        for b in [-1, 0, 1, 2, 10, 50, 256, 2048] + list(range(max(0, n - 40), n + 2)):
            for kb in [0, 10, 160, 384, 512]:
                add('K', value=value, bytes=b, keyBytes=kb)
    fixed = len(cases)
    for _ in range(count):
        op = pick('CLFK')
        if op == 'C':
            text = rtext(rng.randrange(0, 30))
            add('C', text=text, bytes=rng.randrange(0, len(text.encode()) + 3))
            continue
        value = rvalue(rng.randrange(0, 6))
        n = size(value)
        if op == 'L':
            extra = {pick(EXTRA_KEYS): scalar() for _ in range(rng.randrange(0, 3))}
            add('L', value=value, bytes=rng.randrange(0, n + 5), extra=extra)
        elif op == 'F':
            add('F', value=value, bytes=pick([0, 50, 160, 384, 512, rng.randrange(0, n + 5)]))
        else:
            add('K', value=value, bytes=pick([-3, 0, 256, 2048, rng.randrange(0, n + 5)]), keyBytes=pick([0, 160, 384, 512, rng.randrange(0, n + 5)]))
    return cases, fixed


def judge(work, args):
    pinned = oracle(work, args.lair_copy)
    cases, fixed = generate(args.seed, args.random)
    data = work / 'cases.json'
    data.write_text(json.dumps(cases), encoding='utf-8')
    result = command(['node', HERE / 'judge.mjs', pinned, data, '--count'])
    rows = result.stdout.splitlines()
    if len(rows) != len(cases):
        raise RuntimeError(f'Node produced {len(rows)} answers for {len(cases)} cases')
    print(f'Lair oracle: {fixed} fixed + {args.random} random cases, seed={args.seed}; {result.stderr.strip()} '
          f'(cases where JS and the KD spec disagree)', flush=True)
    wire = [row.split('\t')[0] + '\n' for row in rows]
    expected = [row.split('\t')[1] for row in rows]
    return cases, expected, wire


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
    ('fffd_strip', 'root', 'while replacement_before(text, end)\n', 'while false && replacement_before(text, end)\n'),
    ('fffd_byte', 'root', 'u8(text[end - 1]) == 189', 'u8(text[end - 1]) == 190'),
    ('clip_fits', 'root', 'if usize(len(text)) <= bytes { return text; }', 'if usize(len(text)) < bytes { return text; }'),
    # The text is JSON.stringify output, so it holds no raw control byte: the control branches of the writer are
    # unreachable from the entries and their mutants (escape_tab, control_hex, escaped_len_ctrl) are equivalent (NOTES).
    ('escape_backslash', 'root', 'if c < 32 || c == 34 || c == 92 {', 'if c < 32 || c == 34 {'),
    ('escaped_len_quote', 'root', 'if c == 34 || c == 92 || c == 8', 'if c == 92 || c == 8'),
    ('head_extra', 'root', 'head = head + usize(len(extra)) + 1;', 'head = head + usize(len(extra));'),
    ('budget_40', 'root', 'if budget > 40 { budget = budget - 40; }', 'if budget > 30 { budget = budget - 30; }'),
    ('fits_limit', 'root', 'if size <= bytes { break; }', 'if size < bytes { break; }'),
    ('budget_step', 'root', 'budget = four_fifths(budget);', 'budget = budget / 2;'),
    ('depth_max', 'root', 'depth > 3', 'depth > 2'),
    ('key_suffix', 'root', 'ends_with(name, "Lines")', 'ends_with(name, "Line")'),
    ('key_to', 'root', 'string_eq(name, "to")', 'string_eq(name, "too")'),
    ('units_max', 'root', 'if units > 300 { return false; }', 'if units > 301 { return false; }'),
    ('astral_units', 'root', 'if c >= 240 { units = units + 2; }', 'if c >= 240 { units = units + 1; }'),
    ('u_escape', 'root', '== 117 { k = k + 6; }', '== 117 { k = k + 2; }'),
    ('full_continue', 'root', 'usize(len(raw)) + 3 > bytes { break; }', 'usize(len(raw)) + 3 > bytes { continue; }'),
    ('number_kind', 'root', 'kind == 1 || kind == 2 || kind == 3 ||', 'kind == 1 || kind == 2 ||'),
    ('nested_kind', 'root', 'if kind == 6 {', 'if kind == 5 {'),
    ('keep_zero', 'root', 'if bytes <= 0 {', 'if bytes < 0 {'),
    ('keys_dropped', 'root', 'Some(keys) => { return Kept::Keys(move keys); }', 'Some(keys) => { return Kept::Absent; }'),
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
        # The mutant lives in the work folder: the package paths are relative again from there (absolute paths are refused).
        manifest = json.loads((HERE / PIECES[piece]['manifest']).read_text(encoding='utf-8'))
        for dep in manifest['dependencies'].values():
            dep['path'] = os.path.relpath((HERE / dep['path']).resolve(), dest.resolve())
        (dest / 'pruv.json').write_text(json.dumps(manifest), encoding='utf-8')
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
    with TemporaryDirectory(dir=HERE, prefix='.jsonkeep-') as directory:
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
