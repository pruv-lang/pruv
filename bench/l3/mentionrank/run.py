"""LMAP-SX differential cases, mutation checks, and performance smoke."""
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
COMMIT = '6fc47362c'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
KINDS = ('chat', 'file', 'tab', 'mcp', 'terminal', 'changes', 'note')
AUTH = (None, 'signed-out', 'signing-in', 'signed-in', 'needs-login')
RANGES = [
    (54, 54, 'e61d07fb590344e7866517a844cc0f5443554aec0a0cac2be1eef692b0272f99'),
    (57, 59, '1c588f0ff60239ca2d712fafaa9ffabaee80d8abbe11cf67b71d9f09bbf31f31'),
    (67, 71, 'cc4303448f0e86d0b6c81a48c3f4196cf4a4867e2c61943d9381d784ef3d9a1c'),
    (74, 80, '5fed84dcfbd31eb3854bc8dcd71172f4c3795567c83537ebe49a548c7a08b6e9'),
    (86, 101, '3e6be09e1311225c298fb9c4c1841b5bc7011a7a0525d18599ef7877ea78b249'),
    (104, 111, 'a0414ba914207fce68c18a32f26eb69d8a8d0d42f957327fe177a7e9dc409dd7'),
    (181, 185, '9449c127b3ce35fab3a4feaa745d377f108b75f22018d22a454c57c9074efe34'),
]


def command(argv, **kwargs):
    result = subprocess.run([str(arg) for arg in argv], text=True, encoding='utf-8',
                            capture_output=True, timeout=180, **kwargs)
    if result.returncode:
        raise RuntimeError(f'{argv[0]} exit {result.returncode}\n{result.stdout}{result.stderr}')
    return result


def source(copy, name):
    path = f'src/renderer/{name}'
    if copy:
        return (copy / path).read_text(encoding='utf-8')
    if not LAIR.is_dir():
        raise RuntimeError(f'Lair checkout missing at {LAIR}. Pass --lair-copy DIR with {path} from {COMMIT}.')
    return command(['git', '-C', LAIR, 'show', f'{COMMIT}:{path}']).stdout


def oracle(work, copy):
    lines = source(copy, 'mention.ts').split('\n')
    blocks = []
    for first, last, digest in RANGES:
        block = '\n'.join(lines[first - 1:last])
        if hashlib.sha256(block.encode()).hexdigest() != digest:
            raise RuntimeError(f'mention.ts:{first}-{last} differs from Lair {COMMIT}')
        blocks.append(block)
    blocks.append('export { chatItems, tabItems, mcpItems, itemKind, availablePicks };')
    path = work / 'lair.ts'
    path.write_text('\n\n'.join(blocks), encoding='utf-8')
    return path


def generate(seed, count):
    rng = random.Random(seed)
    cases = []

    def add(op, *args):
        cases.append({'input': [op, *args]})

    chats = [[str(i), '' if i == 0 else f'제목 {i}', i % 3, i % 2] for i in range(14)]
    chats += [['miss', 'no', 3, None], ['bad', 'bad', 4, -1], ['', 'empty id', 0, 3]]
    tabs = [[str(i), ['', '탭'][i % 2], ['', '호스트'][i % 3 != 0], f'url/{i}',
             i % 3 == 0, i % 4, [None, -2, 0, 1, 2][i % 5]] for i in range(24)]
    servers = [[str(i), f'MCP {i}', i % 3, AUTH[i % len(AUTH)]] for i in range(15)]
    servers += [['miss', '', None, None], ['bad', '', -1, 'needs-login']]
    for tokens in (False, True):
        for limit in (None, 0, 1, 40, -1, -100, 2**53 - 1, -(2**53 - 1)):
            add('C', chats, '13', tokens, limit, '제목 없음')
            add('T', tabs, True, tokens, limit)
        add('C', [], None, tokens, None, '')
        add('C', chats, '', tokens, None, 'untitled')
        add('C', chats, None, tokens, None, 'untitled')
        add('T', tabs, False, tokens, None)
        add('T', [], True, tokens, None)
        add('M', servers, tokens)
        add('M', [], tokens)
    for source in (None, *KINDS):
        for more in (None, *KINDS):
            for bits in range(8):
                add('K', source, more, *(bool(bits & (1 << i)) for i in range(3)))
    for bits in range(1 << 10):
        add('P', *(bool(bits & (1 << i)) for i in range(10)))
    fixed = len(cases)

    def score():
        return rng.choice([None, -17, -1, 0, 0, 1, 1, 2, 2**53 - 1])

    def stamp():
        return rng.choice([-8640000000000000, -1, 0, 0, 100, 8640000000000000])

    def title():
        return rng.choice(['', '같은 제목', '😀', 'a b', 'a\n\x00b'])

    for _ in range(count):
        op = rng.choice('CTMKP')
        tokens = rng.choice([False, True])
        limit = rng.choice([None, None, 0, 1, 40, -1, -6, -65])
        n = rng.randrange(65)
        if op == 'C':
            rows = [[str(i), title(), stamp(), score()] for i in range(n)]
            add(op, rows, rng.choice([None, '0', str(n // 2), 'absent']), tokens, limit, title())
        elif op == 'T':
            rows = [[str(i), title(), title(), title(), i % 3 == 0, stamp(), score()] for i in range(n)]
            add(op, rows, rng.randrange(5) != 0, tokens, limit)
        elif op == 'M':
            add(op, [[str(i), title(), score(), rng.choice(AUTH)] for i in range(n)], tokens)
        elif op == 'K':
            add(op, rng.choice((None, *KINDS)), rng.choice((None, *KINDS)),
                *(bool(rng.getrandbits(1)) for _ in range(3)))
        else:
            add(op, *(bool(rng.getrandbits(1)) for _ in range(10)))
    return cases, fixed


def harness_line(case):
    def text(value):
        return value.encode().hex() or '-'

    def opt(value):
        return '-' if value is None else str(value)

    op, *args = case['input']
    if op == 'C':
        rows, current, tokens, limit, untitled = args
        fields = [int(current is not None), text(current or ''), int(tokens), opt(limit), text(untitled), len(rows)]
        for row_id, title, stamp, score in rows:
            fields.extend([text(row_id), text(title), stamp, opt(score)])
    elif op == 'T':
        rows, current, tokens, limit = args
        fields = [int(current), int(tokens), opt(limit), len(rows)]
        for row_id, title, host, url, shown, stamp, score in rows:
            fields.extend([text(row_id), text(title), text(host), text(url), int(shown), stamp, opt(score)])
    elif op == 'M':
        rows, tokens = args
        fields = [int(tokens), len(rows)]
        for row_id, label, score, auth in rows:
            fields.extend([text(row_id), text(label), opt(score), opt(auth)])
    elif op == 'K':
        source_kind, more_kind, *flags = args
        fields = [opt(source_kind), opt(more_kind), *map(int, flags)]
    else:
        fields = list(map(int, args))
    return ' '.join(map(str, [op, *fields])) + '\n'


def judge(work, args):
    pinned = oracle(work, args.lair_copy)
    cases, fixed = generate(args.seed, args.random)
    data = work / 'cases.json'
    data.write_text(json.dumps(cases), encoding='utf-8')
    expected = command(['node', HERE / 'judge.mjs', pinned, data]).stdout.splitlines()
    if len(expected) != len(cases):
        raise RuntimeError(f'Node produced {len(expected)} answers for {len(cases)} cases')
    print(f'Lair oracle: {fixed} fixed + {args.random} random cases, seed={args.seed}', flush=True)
    return cases, expected, ''.join(map(harness_line, cases))


def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def build(work, name, g2, backend=None, source_path=HERE / 'root.pruv'):
    dest = work / name
    dest.mkdir()
    extra = []
    solution = HERE / 'hand/mentionrank.rs'
    if backend:
        result = g2.compile_pruv('rs', str(source_path), str(dest), backend, [
            '--manifest', str(source_path.with_name('pruv.json')),
            '--proof-cache', str(work / 'proof'), '--module-cache', str(work / 'modules'),
        ])
        if result['rc']:
            return None, result['errors'] or result['stderr']
        solution = Path(result['rs'])
        if backend == 'llvm':
            sys.path.insert(0, str(REPO / 'tests'))
            import llvm_lto
            extra = llvm_lto.bench_link_args(g2.CLANG, result['ll'], REPO / 'pruvc/runtime.c', 'gen',
                                            rustc=g2.RUSTC)
            extra += ['--cfg', 'lane_llvm']
    rustc = os.environ.get('RUSTC') or g2.RUSTC
    template = (HERE / 'harness.rs').read_text(encoding='utf-8')
    harness = dest / 'main.rs'
    harness.write_text(template.replace('"@SOL@"', json.dumps(str(solution), ensure_ascii=False)), encoding='utf-8')
    runner = dest / 'runner'
    command([rustc, '-O', '--edition', '2021', harness, '-o', runner, *extra])
    return runner, None


def compare(exe, name, judged):
    cases, expected, wire = judged
    answers = command([exe, 'cases'], input=wire).stdout.splitlines()
    if len(answers) != len(cases):
        raise RuntimeError(f'{name}: {len(answers)} output lines for {len(cases)} cases')
    errors = [(i, case['input'], want, got)
              for i, (case, want, got) in enumerate(zip(cases, expected, answers)) if got != want]
    for i, case, want, got in errors[:3]:
        print(f'{name} case {i} {repr(case)[:240]}: expected {repr(want)[:240]}, got {repr(got)[:240]}')
    print(f'{name}: {len(cases)} cases, {len(errors)} differences', flush=True)
    return bool(errors)



MUTANTS = [
    ('chat_keep_current', ' && !(has_current && string_eq(row.id, current))', ''),
    ('chat_keep_negative', 'Some(value) => value >= 0', 'Some(value) => value >= -1'),
    ('chat_reverse_recent', 'descending(a.updated_ms, b.updated_ms)', 'descending(b.updated_ms, a.updated_ms)'),
    ('chat_reverse_score', 'descending(left, right)', 'descending(right, left)'),
    ('chat_default_six', 'let mut fallback: i64 = 5;', 'let mut fallback: i64 = 6;'),
    ('chat_empty_path', 'return string_from(untitled);', 'return string_from("");'),
    ('tab_missing_current', 'if !has_current { return move out; }', 'if len(rows) == 0 { return move out; }'),
    ('tab_reorder_shown', 'if b.shown { return 0; }', 'if b.shown { return descending(a.last_used, b.last_used); }'),
    ('tab_skip_host', 'if len(host) != 0 { return own(host); }', ''),
    ('mcp_short', 'if tokens && len(out) >= 8', 'if tokens && len(out) >= 7'),
    ('mcp_signing_in_login', 'AuthState::SigningIn => { return false; }', 'AuthState::SigningIn => { return true; }'),
    ('kind_ignore_source', 'if item.has_source { return item.source; }', ''),
    ('picks_ignore_folder', '!hidden.file && has_folder', '!hidden.file'),
]


def mutants(work, g2, judged, selected):
    original = (HERE / 'root.pruv').read_text(encoding='utf-8')
    failed = False
    for name, before, after in MUTANTS:
        if selected and name not in selected:
            continue
        if original.count(before) != 1:
            raise RuntimeError(f'{name}: expected a unique mutation site')
        dest = work / ('source_' + name)
        dest.mkdir()
        root = dest / 'root.pruv'
        root.write_text(original.replace(before, after), encoding='utf-8')
        shutil.copyfile(HERE / 'pruv.json', dest / 'pruv.json')
        exe, error = build(work, 'mutant_' + name, g2, 'rust', root)
        if error:
            killed = isinstance(error, list) and all(
                e.get('stage') in ('proof', 'verify') and e.get('code') not in ('timeout', 'verify_unknown', 'verify_resource_limit', 'verify_timeout') for e in error)
            print(f'{name}: {"killed by verifier" if killed else "build failed"} {error}', flush=True)
        else:
            killed = compare(exe, name, judged)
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
            result = command([*clock, executables[lane], 'smoke', args.rounds])
            for line in result.stdout.splitlines():
                row = json.loads(line)
                rows[lane].setdefault(row['cell'], []).append(row)
            if clock:
                pattern = r'Maximum resident set size \(kbytes\):\s+(\d+)' if linux else r'(?m)^(\d+)$'
                match = re.search(pattern, result.stderr)
                if not match:
                    raise RuntimeError(f'{lane}: max RSS was unavailable')
                rss[lane].append(int(match[1]) * (1024 if linux else 1))

    def metrics(lane, cell):
        reps = rows[lane][cell]
        if len(reps) != args.k or len({rep['check'] for rep in reps}) != 1:
            raise RuntimeError(f'{lane}: incomplete or inconsistent {cell} results')
        return (statistics.median(rep['ns'] for rep in reps),
                statistics.median(rep['allocs'] for rep in reps),
                statistics.median(rep['heap'] for rep in reps), reps[0]['check'])

    if any(set(cells) != set(rows['hand']) for cells in rows.values()) or not rows['hand']:
        raise RuntimeError('missing or inconsistent smoke cells')
    print(f'Smoke K={args.k}, {args.rounds} rounds per process. Time ns / allocs / peak live heap B per round.')
    failed = False
    for cell in rows['hand']:
        hand = metrics('hand', cell)
        columns = [f'{cell:<18} hand={hand[0]:.0f}/{hand[1]:.0f}/{hand[2]:.0f}']
        for lane in lanes[1:]:
            ns, allocations, heap, check = metrics(lane, cell)
            off_gate = lane == 'rs/llvm' and cell.startswith(('chat_items ', 'tab_items '))
            columns.append(f'{lane}={ns:.0f}/{allocations:.0f}/{heap:.0f} ({ns/max(hand[0], 1):.3f}x)'
                           + (' off-gate LMAPRV-P1/GAPFIX3C-N1' if off_gate else ''))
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
    with TemporaryDirectory(dir=HERE, prefix='.mentionrank-') as directory:
        work = Path(directory)
        os.environ['TMPDIR'] = directory
        judged = judge(work, args) if run_cases or run_mutants else None
        executables = {}
        failed = False
        if run_cases or run_perf:
            g2 = load_module('g2', REPO / 'bench/g2/run.py')
            executables['hand'], _ = build(work, 'hand', g2)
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
                exe, error = build(work, backend, g2, backend)
                if error:
                    print(f'{lane}: compile/verify failed {error}', flush=True)
                    failed = True
                    continue
                executables[lane] = exe
                if run_cases or (run_mutants and backend == 'rust'):
                    failed |= compare(exe, lane, judged)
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

