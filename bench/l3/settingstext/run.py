"""LMAP-WA differential cases, mutation checks, and performance smoke (Lair src/remote/phone-events.ts settingsText1 /
src/remote/phone-shapes.ts withoutNullAccounts)."""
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
COMMIT = '9a9c5b848'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
EVENTS = 'src/remote/phone-events.ts'
SHAPES = 'src/remote/phone-shapes.ts'
RANGES = [
    (SHAPES, 1713, 1715, '04d4de8d2b8c8c8acdbc17c1b0813a1dc7bf06c5699367c5a9de00c25eac3323'),
    (EVENTS, 148, 153, '5f7d422f65acfec2d8aa6d79aaf78239dd11ab01a9ee2059da4ced7e9d310a4a'),
]
EXPORTS = 'export { settingsText1 };'

PIECES = {
    'root': dict(root='root.pruv', manifest='pruv.json', harness='harness.rs', hand='hand/settingstext.rs'),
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
        lines = files.setdefault(path, source(copy, path).split('\n'))
        text = '\n'.join(lines[first - 1:last])
        if hashlib.sha256(text.encode()).hexdigest() != digest:
            raise RuntimeError(f'{path}:{first}-{last} differs from Lair {COMMIT}')
        # The pinned lines run as one module: drop `export` (the module exports settingsText1 below).
        blocks.append(re.sub(r'^export ', '', text, flags=re.M))
    blocks.append(EXPORTS)
    path = work / 'lair.ts'
    path.write_text('\n\n'.join(blocks), encoding='utf-8')
    return path


CHARS = ['a', 'z', ' ', '"', '\\', '\n', '\x01', '\u00e9', '\ud55c', '\U0001f600', '\ud800', '\udfff', '\u2028', '{', ':', ',', 'null']
NAMES = ['claude', 'codex', 'agy', 'grok', 'gemini', 'a', '0', '1', '10', '01', '-1', '__proto__', 'constructor', 'toString', 'accounts',
         'newChatDefault', 'accounts ', 'Accounts', 'newchatdefault', 'acc\u00e9', 'x"y', '\ud55c', '']
NUMBERS = [0, 1, -1, 42, 2 ** 53 + 1, 10 ** 21, 1.5, 1e-7, 0.1]


def nest(value):
    if isinstance(value, dict):
        return 1 + max([0] + [nest(v) for v in value.values()])
    if isinstance(value, list):
        return 1 + max([0] + [nest(v) for v in value])
    return 0


def generate(seed, count):
    rng = random.Random(seed)
    cases = []

    def pick(values):
        return rng.choice(values)

    def rtext(n):
        return ''.join(pick(CHARS) for _ in range(n))

    def scalar():
        r = rng.random()
        if r < 0.25:
            return pick(NUMBERS)
        if r < 0.35:
            return pick([True, False])
        if r < 0.6:
            return None
        return rtext(rng.randrange(0, 8))

    def rvalue(depth):
        r = rng.random()
        if depth <= 0 or r < 0.5:
            return scalar()
        if r < 0.65:
            return [rvalue(depth - 1) for _ in range(rng.randrange(0, 4))]
        return {pick(NAMES): rvalue(depth - 1) for _ in range(rng.randrange(0, 5))}

    def accounts():
        r = rng.random()
        if r < 0.55:
            return {pick(NAMES): pick([None, None, scalar(), rvalue(2)]) for _ in range(rng.randrange(0, 8))}
        if r < 0.75:
            return [pick([None, scalar(), rvalue(2)]) for _ in range(rng.randrange(0, 14))]
        return rvalue(2)

    def body():
        out = {}
        for _ in range(rng.randrange(0, 4)):
            out[pick(NAMES + ['theme', 'fontSize'])] = rvalue(2)
        r = rng.random()
        if r < 0.85:
            defaults = {}
            for _ in range(rng.randrange(0, 3)):
                defaults[pick(['engine', 'model', 'effort', '1', 'z'])] = rvalue(1)
            if rng.random() < 0.9:
                defaults[pick(['accounts'] * 9 + ['account'])] = accounts()
            for _ in range(rng.randrange(0, 3)):
                defaults[pick(['speed', '2', 'y'])] = rvalue(1)
            out['newChatDefault'] = defaults if rng.random() < 0.92 else rvalue(2)
        for _ in range(rng.randrange(0, 4)):
            out[pick(NAMES + ['sidebarMode', '5'])] = rvalue(2)
        return out

    def add(value):
        if value is None:
            raise RuntimeError('a null body is outside the judged range (KD-WA1)')
        cases.append({'body': value, 'deep': nest(value) > 128})

    def wrap(accounts_value, **around):
        return {'theme': 'dark', **around, 'newChatDefault': {'engine': 'codex', 'accounts': accounts_value, 'model': 'm'}, 'z': 1}

    # Roots and newChatDefault values that are not records (JS reads `.accounts` of them as undefined).
    for root in [True, False, 0, 3, '', 'newChatDefault', [], [{'newChatDefault': {'accounts': {'a': None}}}], {}, {'a': None}]:
        add(root)
    for defaults in [None, True, 0, 1, '', 'accounts', [], [None], {}, {'account': {'a': None}}, {'Accounts': {'a': None}}]:
        add({'newChatDefault': defaults, 'a': None})
        add({'x': {'newChatDefault': {'accounts': {'a': None}}}, 'newChatDefault': defaults})
    # Every accounts value kind, with and without a null.
    for value in [None, False, True, 0, 7, -1.5, '', 'abc', 'null', [], [None], [1, None, 'x'], [None, None], [[None]], [{}], [0, False, ''],
                  {}, {'a': None}, {'a': 'x'}, {'a': None, 'b': 'x', 'c': None}, {'a': {'b': None}}, {'a': [None]},
                  {'1': None, 'a': 1, '0': 'z'}, {'__proto__': None, 'k': 1}, {'__proto__': 'p', 'k': None}, {'constructor': None},
                  {'a': 'x', 'b': None}, {'b': None, 'a': 'x'}, {'\ud55c': None, '\u00e9': 'e\U0001f600'}, {'x"y\\z': None, 'q': '\ud800'},
                  {'a': 'null', 'b': None}, {'a': None, 'b': None, 'c': None},
                  [None] * 12 + [1], [i if i % 3 else None for i in range(25)], [None, {'a': None}, [None], 'x\n']]:
        add(wrap(value))
        add({'newChatDefault': {'accounts': value}})
    # Keys around newChatDefault and accounts, integer-like keys (JS orders them first), escaped and look-alike keys.
    for around in [{}, {'2': 'two', 'b': [1, {'accounts': None}]}, {'accounts': {'a': None}}, {'newChatDefault ': {'accounts': {'a': None}}},
                   {'deep': {'newChatDefault': {'accounts': {'a': None}}}}, {'\ud55c': '\U0001f600', 'e': '\u2028'}]:
        add(wrap({'claude': None, 'codex': 'acc_1', 'agy': None}, **around))
    # Nesting at the reader limit (KD-WA2 past 128 levels).
    for levels in [125, 126, 127, 128, 129, 130]:
        deep = 1
        for _ in range(levels):
            deep = [deep]
        add(wrap({'a': None, 'b': 1}, pad=deep))
        add(wrap([None, 2], pad=deep))
    fixed = len(cases)
    for _ in range(count):
        add(body())
    return cases, fixed


def judge(work, args):
    pinned = oracle(work, args.lair_copy)
    cases, fixed = generate(args.seed, args.random)
    data = work / 'cases.json'
    data.write_text(json.dumps(cases), encoding='utf-8')
    result = command(['node', HERE / 'judge.mjs', pinned, data])
    rows = result.stdout.splitlines()
    if len(rows) != len(cases):
        raise RuntimeError(f'Node produced {len(rows)} answers for {len(cases)} cases')
    tags = {}
    some = 0
    for row in rows:
        wire, spec, tag, lair = row.split('\t')
        if (tag == '-') != (spec == lair) or tag not in ('-', 'KD-WA2'):
            raise RuntimeError(f'unexplained spec / Lair difference: {row[:200]}')
        if tag != '-':
            tags[tag] = tags.get(tag, 0) + 1
        some += spec != '~'
    print(f'Lair oracle: {fixed} fixed + {args.random} random cases, seed={args.seed}; {some} defined answers; '
          f'known differences {tags}', flush=True)
    wire = [row.split('\t')[0] + '\n' for row in rows]
    expected = [row.split('\t')[1] for row in rows]
    return cases, expected, wire


def signatures(path):
    functions = {}
    for match in re.finditer(r"^(pub )?fn (\w+)(?:<[^>]*>)?\(([^)]*)\)", path.read_text(), re.M):
        public, name, params = match.groups()
        params = re.sub(r"(^|,)\s*(take|mut)\s+", r"\1", params)
        params = re.sub(r":\s*ref\s+", ":", params)
        params = re.sub(r"\s+|&", "", params)
        functions[name] = (bool(public), params)
    return functions


def structure():
    pruv = signatures(HERE / 'root.pruv')
    hand = signatures(HERE / PIECES['root']['hand'])
    public = lambda fns: [(name, params) for name, (pub, params) in fns.items() if pub]
    pruv_public, hand_public = public(pruv), public(hand)
    shared = pruv.keys() & hand.keys()
    pruv_order = [name for name in pruv if name in shared]
    hand_order = [name for name in hand if name in shared]
    private_only = sorted(pruv.keys() ^ hand.keys())
    diff = int(pruv_public != hand_public or pruv_order != hand_order)
    print(f'structure: {len(pruv_public)} public signatures, diff vs hand = {diff} (public signatures and shared function '
          f'order {pruv_order}); language-local helpers {private_only}', flush=True)
    if diff:
        print(f'Pruv {pruv_public} / {pruv_order}\nhand {hand_public} / {hand_order}')
    return not diff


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
    # Equivalent, left out: `ke - ks >= len(key)` in member_value (a raw key token ends at its closing quote, so a token
    # with `"accounts"` as a prefix is that token; the length test only keeps eq_range inside the span).
    ('none_always', 'root', 'return Some(move out);', 'return None;'),
    ('root_kind', 'root', 'if doc.tape[0] != 6 { return None; }', 'if doc.tape[0] != 6 && doc.tape[0] != 5 { return None; }'),
    ('defaults_key', 'root', '"\\"newChatDefault\\""', '"\\"newChatDefault"'),
    ('accounts_key', 'root', '"\\"accounts\\""', '"\\"account"'),
    ('defaults_kind', 'root', 'if doc.tape[6 * d] != 6 { return None; }', 'if doc.tape[6 * d] == 4 { return None; }'),
    ('obj_null', 'root', 'if doc.tape[6 * (j + 1)] == 0 { return true; }', 'if doc.tape[6 * (j + 1)] == 1 { return true; }'),
    ('arr_null', 'root', 'if doc.tape[6 * j] == 0 { return true; }', 'if doc.tape[6 * j] <= 1 { return true; }'),
    ('array_off', 'root', '} else if kind == 5 {\n        if !array_has_null(doc, a) { return None; }', '} else if kind == 5 {\n        return None;'),
    ('keep_null', 'root', 'if kind == 0 || !cut_ok(text, ks, ve) { continue; }', 'if !cut_ok(text, ks, ve) { continue; }'),
    ('member_comma', 'root', 'if !first { o = put(move o, ","); }\n        o = put(move o, subview(text, ks, ve));',
     'o = put(move o, ",");\n        o = put(move o, subview(text, ks, ve));'),
    ('member_span', 'root', 'o = put(move o, subview(text, ks, ve));', 'o = put(move o, subview(text, ks, ks));'),
    ('elem_null', 'root', 'if kind != 0 && cut_ok(text, vs, ve) {', 'if cut_ok(text, vs, ve) {'),
    ('elem_index', 'root', 'index = index + 1;', 'if kind != 0 { index = index + 1; }'),
    ('elem_digits', 'root', 'o = put_index(move o, index);', 'o = put_index(move o, index + 1);'),
    ('elem_colon', 'root', 'o = put(move o, "\\":");', 'o = put(move o, "\\":\\"");'),
    ('close_brace', 'root', 'o = put(move o, "}");\n    return move o;\n}\n\n// withoutNullAccounts on an array',
     'return move o;\n}\n\n// withoutNullAccounts on an array'),
    ('tail_copy', 'root', 'out = put(move out, subview(text, hi, len(text)));', 'out = put(move out, subview(text, hi, hi));'),
    ('head_copy', 'root', 'out = put(move out, subview(text, 0, lo));', 'out = put(move out, subview(text, lo, lo));'),
    ('put_guard', 'root', 'if len(out) + len(piece) <= 549755813872 { return', 'if len(out) + len(piece) <= 549755813888 { return'),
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
    mode.add_argument('--only', choices=('structure', 'cases', 'mutants', 'perf'))
    mode.add_argument('--smoke', action='store_true', help='run only performance cells')
    parser.add_argument('--lair-copy', type=Path, help=f'Lair source folder at {COMMIT}')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=3000)
    parser.add_argument('--k', type=int, default=3)
    parser.add_argument('--rounds', type=int, default=3)
    parser.add_argument('--mutant', action='append', choices=[row[0] for row in MUTANTS])
    args = parser.parse_args()
    if args.random < 0 or args.k < 1 or args.rounds < 1:
        parser.error('--random must be nonnegative and --k/--rounds positive')
    if args.only in (None, 'structure') and not args.smoke:
        if not structure():
            return 1
        if args.only == 'structure':
            return 0
    run_cases = args.only in (None, 'cases') and not args.smoke
    run_mutants = args.only in (None, 'mutants') and not args.smoke
    run_perf = args.smoke or args.only in (None, 'perf')
    with TemporaryDirectory(dir=HERE, prefix='.settingstext-') as directory:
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
