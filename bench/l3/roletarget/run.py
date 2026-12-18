"""LMAP-TF differential cases, mutation checks, and performance smoke."""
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
ENGINES = ('codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor')
STATES = ('ready', 'login-required', 'missing', 'unsupported-version', 'other')
MODES = ('research', 'generate', 'write', 'check')
RESOLVE = 'src/backend/role-policy-resolve.ts'
COMPARE = 'src/backend/path-compare.ts'
RANGES = [
    (RESOLVE, 20, 29, '23b1e2c9b66c7b6eabf545aa2c204e8830666e250d7dbea83809570f85e37006'),
    (RESOLVE, 43, 48, '40e7ff38263393182092e339510b876c95f1fb65a414843425bfdb5158471d87'),
    (RESOLVE, 94, 108, '029327a2130ae6e0657dad9cc5a12870aeb0ea98ea61071f12847ba68b528d49'),
    (RESOLVE, 137, 137, '0fe530cf5294b4bb354bc0e5cb8cec974312f5656beb8f837257224cd3ce27e0'),
    (RESOLVE, 143, 150, 'd9564f16bc7b8f78b52197c35e72ef7c2101f7c4b7d5fc38eaf4249b2542104b'),
    (RESOLVE, 153, 183, '1f575d0be3421c8881a6476807d178bd82a185ccca0858eab401143f0c92ff11'),
    (RESOLVE, 186, 192, '3b65e28e8a507b9c87d7535f32fb0394d559b04fe131560656fbccdb5bc2a0d8'),
    (RESOLVE, 199, 236, '8c8acfb857d7b5f8f7cb2cbd73a2ab6791ffe9a19f1e3b3505cc5c58f5e2d657'),
    (RESOLVE, 239, 241, 'd4a38453108a4a810812a4416cf20982e36d790b24975bc0a4b91cdf0a4d9c20'),
    (RESOLVE, 247, 258, '886267ba74243c12ebd722e692a6fc5f4a799623c384fc0cd106319faad06287'),
    (RESOLVE, 261, 263, '25b5d59749b760c9da6cad24433cab83a6f9b255e2dffa37f63d67e3b29a691e'),
    (RESOLVE, 265, 293, 'fb9b74dbc9c595f7027cb782493a253217b6cefa016bed0552a53c08628c793d'),
    (RESOLVE, 296, 303, 'a1b5cef1a51d2fd72733e346537b71ae6921fd686215cbef5bc57d8b3fae0028'),
    (RESOLVE, 306, 316, '423cf1dee8ade9f789fcbd7a216435e8189b7ffe7082677aff0339d26adc9be3'),
    (COMPARE, 98, 102, 'af7e87e539ba65858212bd5de441552bb54110dca6fb9939fa19ac71b4106ce4'),
]


def command(argv, **kwargs):
    result = subprocess.run([str(arg) for arg in argv], text=True, encoding='utf-8',
                            capture_output=True, timeout=600, **kwargs)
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
        lines = files.setdefault(path, source(copy, path).split('\n'))
        block = '\n'.join(lines[first - 1:last])
        if hashlib.sha256(block.encode()).hexdigest() != digest:
            raise RuntimeError(f'{path}:{first}-{last} differs from Lair {COMMIT}')
        blocks.append(block)
    blocks.append('export { containingProject };')
    path = work / 'lair.ts'
    path.write_text('\n\n'.join(blocks), encoding='utf-8')
    return path


def generate(seed, count):
    rng = random.Random(seed)
    cases = []

    def add(op, *args):
        cases.append({'input': [op, *args]})

    def maybe(values):
        return rng.choice(values)

    MODELS = ['default', 'opus', 'gpt-5', 'claude-sonnet-5-5', 'm2', 'grok-4.7', 'x0', 'y9']
    EFFORTS = [None, None, '', 'high', 'low']
    SPEEDS = [None, None, '', 'fast']

    def slots(n, skip_rate=0.2, allow_skip=True):
        running = {}
        rows = []
        # Half the lists are one pinned model on several accounts, the shape spread and assigned exist for.
        grouped = rng.random() < 0.5
        group = (maybe([0, 1]), maybe(['gpt-5', 'claude-sonnet-5-5', 'x0', 'y9', 'opus']), maybe(EFFORTS), maybe(SPEEDS))
        for i in range(n):
            if grouped and rng.random() < 0.8:
                engine, model, effort, speed = group
            else:
                engine, model, effort, speed = maybe([0, 0, 0, 1, 1, 2]), maybe(MODELS), maybe(EFFORTS), maybe(SPEEDS)
            usable = rng.random() < (0.85 if grouped else 0.65)
            account = ['default', f'e{engine}a', f'e{engine}b', f'e{engine}c'][rng.randrange(4)] if usable else f'x{i}'
            key = (engine, account)
            count_running = running.setdefault(key, rng.randrange(4))
            rows.append([usable, allow_skip and rng.random() < skip_rate, engine, model, effort, speed, account,
                         count_running])
        return rows

    def accounts_pool(rows):
        return ['default', 'e0a', 'e0b', 'e1a', 'e1b', 'zz', ''] + [r[6] for r in rows]

    # W containing_project: fixed
    paths = ['/a', '/a/b', '/a/b/c', '/ab', '/', '/a/', 'C:\\a', 'C:\\a\\b', 'c:\\a\\b\\', 'C:\\', '/a/b/']
    roots_pool = ['/a', '/a/b', '/a/b/', '/ab', '/', '/a/', 'C:\\a', 'C:\\a\\', 'C:\\', 'C:\\a\\b', '/a/b/c', '/x']
    for path in [None, *paths]:
        for win in (False, True):
            add('W', path, [], win)
            add('W', path, [[True, r] for r in roots_pool], win)
            add('W', path, [[True, r] for r in reversed(roots_pool)], win)
            add('W', path, [[False, r] for r in roots_pool[:4]], win)
            add('W', path, [[True, '/a'], [False, '/a/b'], [True, '/a/b/'], [True, '/a/b']], win)
    # A
    opts = [None, 'default', 'work', '']
    for a in opts:
        for r in opts:
            for same in (False, True):
                for m in opts:
                    add('A', a, r, same, m)
    # R exhaustive over valid bit patterns
    for bits in range(1 << 12):
        flags = [bool(bits >> i & 1) for i in range(12)]
        models_known, model_listed, has_speed, speed_listed = flags[8], flags[9], flags[10], flags[11]
        if speed_listed and not (models_known and model_listed):
            continue
        for state in STATES:
            for effort_listed in (False, True):
                if effort_listed and not (models_known and model_listed):
                    continue
                for has_effort in (False, True):
                    add('R', flags, state, effort_listed, has_effort)
    for mode in MODES:
        add('P', mode)
    # F
    folders = [None, '#', '', ' ', '/a', ' /a ', '/b', '\u3000/a\u3000', '😀', '\n/a\t', '/a ']
    for a in folders:
        for b in folders:
            add('F', a, b)
    # T hand-built
    texts = ['', ' ', 'codex', ' claude\n', 'Codex', 'nope', 'gpt-5', 'x' * 199, 'x' * 200, 'x' * 201, '😀' * 100,
             '😀' * 100 + 'a', '\u3000a\u3000', '\ufeffa', 'high', 'é' * 200, 'a\u00a0', '\u2028b']
    names = ['engine', 'model', 'effort', 'account', 'speed']
    add('T', [], [])
    add('T', [], [True] * 10)
    for name in names + ['x0']:
        for kind in ('u', 'n', 't'):
            for text in texts:
                add('T', [[name, kind, text]], [])
    for engine in ENGINES:
        for off in range(10):
            add('T', [['engine', 't', engine]], [i != off for i in range(10)])
    # M / Q fixed grids
    pool_models = ['m1', 'm2']
    pool_effort = [None, '', 'high']
    pool_account = [None, 'default', 'a']
    for engine in (0, 1):
        for em in (0, 1):
            for model in [None, 'm1', 'm2']:
                for eff in pool_effort:
                    for acc in pool_account:
                        for teff in pool_effort:
                            for tacc in pool_account:
                                add('M', [em, model, eff, acc], engine, 'm1', teff, tacc)
    fixed = len(cases)

    def word():
        return maybe(['', ' ', 'a', 'é', '😀', 'a b', 'a\n\x00b', '/x', 'x' * 150])

    for _ in range(count):
        op = rng.choice('WARLSTFQM' + 'LS' * 3 + 'T' * 2)
        if op == 'W':
            n = rng.randrange(9)
            pool = roots_pool + ['/q', '/a/b/c/d', '/é', 'C:\\a\\b\\c']
            roots = [[rng.random() < 0.8, maybe(pool)] for _ in range(n)]
            path = maybe([None, *paths, '/a/b/c/d', '/é/x', 'C:\\a\\b\\c\\d'])
            add('W', path, roots, rng.random() < 0.4)
        elif op == 'A':
            add('A', maybe(opts), maybe(opts), rng.random() < 0.5, maybe(opts))
        elif op == 'R':
            flags = [rng.random() < 0.5 for _ in range(12)]
            if not (flags[8] and flags[9]):
                flags[11] = False
            listed = bool(flags[8] and flags[9] and rng.random() < 0.6)
            add('R', flags, maybe(STATES), listed, rng.random() < 0.5)
        elif op == 'L':
            rows = slots(rng.randrange(1, 10))
            pool = accounts_pool(rows)
            add('L', rows, [maybe(pool) for _ in range(rng.randrange(5))])
        elif op == 'S':
            rows = slots(rng.randrange(1, 10), allow_skip=False)
            usable = [i for i, r in enumerate(rows) if r[0]]
            if not usable:
                continue
            add('S', rows, maybe(usable), rng.randrange(0, 7))
        elif op == 'T':
            keys = rng.sample(names + ['x0', 'x1'], rng.randrange(0, 7))
            entries = []
            for key in keys:
                kind = maybe(['t', 't', 't', 'u', 'n'])
                text = maybe([*ENGINES, ' codex ', 'nope', '', *texts]) if key == 'engine' else maybe(texts)
                entries.append([key, kind, text])
            add('T', entries, maybe([[], [], [bool(rng.getrandbits(1)) for _ in range(10)]]))
        elif op == 'F':
            add('F', maybe(folders), maybe(folders))
        elif op == 'Q':
            ms = [[rng.randrange(3), maybe([None, 'm1', 'm2']), maybe(pool_effort), maybe(pool_account)]
                  for _ in range(rng.randrange(6))]
            add('Q', rng.random() < 0.15, ms, rng.randrange(3), maybe(['m1', 'm2']), maybe(pool_effort),
                maybe(pool_account))
        else:
            add('M', [rng.randrange(3), maybe([None, 'm1', 'm2']), maybe(pool_effort), maybe(pool_account)],
                rng.randrange(3), maybe(['m1', 'm2']), maybe(pool_effort), maybe(pool_account))
    return cases, fixed


def harness_line(case):
    def text(value):
        return value.encode().hex() or '-'

    def opt(value):
        return '~' if value is None else text(value)

    op, *args = case['input']
    if op == 'W':
        path, roots, win = args
        fields = [int(path is not None), text(path or ''), len(roots)]
        for ok, key in roots:
            fields += [int(ok), text(key)]
        fields.append(int(win))
    elif op == 'A':
        account, rep, same, main = args
        fields = [opt(account), opt(rep), int(same), opt(main)]
    elif op == 'R':
        flags, state, effort_listed, has_effort = args
        fields = [*map(int, flags), STATES.index(state), int(effort_listed), int(has_effort)]
    elif op in ('L', 'S'):
        rows = args[0]
        fields = [len(rows)]
        for usable, skip, engine, model, effort, speed, account, running in rows:
            fields += [int(usable), int(skip), engine, text(model), opt(effort), opt(speed), text(account), running]
        if op == 'L':
            fields += [len(args[1]), *map(text, args[1])]
        else:
            fields += [args[1], args[2]]
    elif op == 'P':
        fields = [args[0]]
    elif op == 'T':
        entries, enabled = args
        fields = [len(entries)]
        for name, kind, value in entries:
            fields += [name if name in ('engine', 'model', 'effort', 'account', 'speed') else 'unknown', kind, text(value)]
        fields += [len(enabled), *map(int, enabled)]
    elif op == 'F':
        fields = []
        for value in args:
            fields += ['~' if value in (None, '#') else text(value), int(value == '#')]
    elif op == 'Q':
        all_, matchers, engine, model, effort, account = args
        fields = [int(all_), len(matchers)]
        for engine_of, m, e, a in matchers:
            fields += [engine_of, opt(m), opt(e), opt(a)]
        fields += [engine, text(model), opt(effort), opt(account)]
    elif op == 'M':
        (engine_of, m, e, a), engine, model, effort, account = args
        fields = [engine_of, opt(m), opt(e), opt(a), engine, text(model), opt(effort), opt(account)]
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
    solution = HERE / 'hand/roletarget.rs'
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
    ('within_sep', 'if win { sep = 92; }', 'if !win { sep = 92; }'),
    ('within_ends', 'ends = tail == sep;', 'ends = tail != sep;'),
    ('contain_deeper', ' && !within(root.ok, root.key, cur.ok, cur.key, win) {', ' {'),
    ('account_default_rep', 'if is_default_account(r) { return None; }', ''),
    ('account_main_same', 'if main_same {', 'if !main_same {'),
    ('ready_usage_account', 'if input.has_account_id { return refuse(Ready::UsageAccount); }', ''),
    ('ready_speed_known', 'if input.has_speed && !input.speed_listed {', 'if input.has_speed && !input.speed_listed && input.models_known {'),
    ('ready_keep_effort', 'has_effort && effort_listed', 'has_effort'),
    ('pinned_zero', '48 <= b[i]', '49 <= b[i]'),
    ('pinned_nine', 'b[i] <= 57', 'b[i] <= 56'),
    ('pick_tie', 'slot.running < best_running', 'slot.running <= best_running'),
    ('pick_taken', 'if taken < best_taken || !found', 'if !found'),
    ('pick_fallback_lead', ' && !vec_get::<Slot>(slots, lead).usable', ''),
    ('spread_same_target', ' && same_target(vec_get::<Slot>(slots, next.best), vec_get::<Slot>(slots, first))', ''),
    ('mode_check', 'Mode::Check => Role::Verify,', 'Mode::Check => Role::Chores,'),
    ('units_astral', 'if c >= 240 { units = units + 2; }', 'if c >= 240 { units = units + 1; }'),
    ('units_cap', 'units_over(entry.text, 200)', 'units_over(entry.text, 201)'),
    ('trim_end_skipped', 'let end: usize = trim_end(text, start, n);', 'let end: usize = n;'),
    ('engine_off', 'len(enabled) != 0 && !vec_get', 'len(enabled) != 0 && vec_get'),
    ('unknown_key_late', 'if entry.key == TKey::Unknown {', 'if entry.key == TKey::Unknown && entry.val != TVal::Undefined {'),
    ('empty_speed', ' && !opt_set(out.account) && !opt_set(out.speed) {', ' && !opt_set(out.account) {'),
    ('folder_mismatch', '!string_eq(a, b) { return Folder::Mismatch; }', 'string_eq(a, b) { return Folder::Mismatch; }'),
    ('folder_first', 'if len(a) != 0 { return Folder::Good(move a); }', ''),
    ('matcher_default', 'None => { if !is_default_account(v) { return false; } }', 'None => { return false; }'),
    ('matcher_effort', 'Some(e) => { if !string_eq(v, e) { return false; } },', 'Some(e) => { if string_eq(v, e) { return false; } },'),
    ('allowed_all', 'if all { return true; }', ''),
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
    with TemporaryDirectory(dir=HERE, prefix='.roletarget-') as directory:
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

