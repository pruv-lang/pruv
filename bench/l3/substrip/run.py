"""Compare the pinned TypeScript, hand Rust, and both Pruv backends."""
import argparse
from collections import Counter
import importlib.util
import itertools
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
ROOT = HERE / 'root.pruv'
LAIR = Path('/Users/spica4345/Projects/lair')
COMMIT = '8bd72631'
SOURCE = 'src/renderer/sub-session-strip.ts'
SPANS = [(25, 37), (40, 52), (60, 67), (75, 77), (80, 83), (86, 109)]
COLLECTIONS = {'C', 'A', 'W'}
PLAN = """    if has_attention && (kinds & attention_plan()) != 0 {
        return dot_warn() * 100 + text_plan();
    }
"""
QUESTION = """    if has_attention && (kinds & attention_question()) != 0 {
        return dot_warn() * 100 + text_ask_wait();
    }
"""
MUTANTS = [
    ('question_before_plan', PLAN + QUESTION, QUESTION + PLAN),
    ('browser_guard', '    if has_attention && (kinds & attention_browser_wait()) != 0 && status != status_running() && status != status_stopping() && !compacting {',
     '    if has_attention && (kinds & attention_browser_wait()) != 0 {'),
    ('temporary', ' && !temporary[i] {', ' {'),
    ('first_wins', '''    let mut i: i64 = len(record_ids);
    while i > 0
        invariant 0 <= i && i <= len(record_ids)
        invariant forall k in i..len(record_ids): !string_eq(record_ids[k], id)
        decreases i
    {
        i = i - 1;
        if string_eq(vec_get::<String>(record_ids, i), id) {
            return i;
        }
    }''', '''    let mut i: i64 = 0;
    while i < len(record_ids)
        invariant 0 <= i && i <= len(record_ids)
        invariant forall k in 0..i: !string_eq(record_ids[k], id)
        decreases len(record_ids) - i
    {
        if string_eq(vec_get::<String>(record_ids, i), id) {
            return i;
        }
        i = i + 1;
    }'''),
]

spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
common = importlib.util.module_from_spec(spec)
spec.loader.exec_module(common)


def execute(cmd):
    p = subprocess.run([str(a) for a in cmd], text=True, capture_output=True, timeout=600)
    if p.returncode:
        raise RuntimeError(f'{cmd[0]} exited {p.returncode}\n{p.stdout}\n{p.stderr}')
    return p.stdout


def lair_copy(directory):
    source = (directory / SOURCE).read_text() if directory else execute(
        ['git', '-C', LAIR, 'show', f'{COMMIT}:{SOURCE}'])
    lines = source.splitlines()
    dst = WORK / 'lair'
    dst.mkdir(exist_ok=True)
    excerpt = [line for start, end in SPANS for line in lines[start - 1:end]]
    (dst / 'sub-session-strip.ts').write_text('\n'.join(excerpt) + '\n')
    return dst


def generate(seed, count):
    cases = [
        ('C', [], [], ''), ('C', [None, '', '한', '한', '한', '🦀'], [0, 0, 0, 1, 0, 0], '한'),
        ('C', ['', None], [0, 0], ''), ('C', ['x'], [], 'x'), ('C', [], [0], 'x'),
        ('A', [], [], ''), ('A', ['', None], [0, 3], ''), ('A', ['x'], [], 'x'),
        ('A', ['한'] * 6, [0, 1, 2, 3, 9, 0], '한'), ('A', ['x', 'y'], [3, 0], 'y'),
        ('W', [], 'x'), ('W', ['🦀', 'x', '🦀'], '🦀'), ('W', ['', 'x', ''], ''),
    ]
    cases += [('R', s, c) for s, c in itertools.product(range(8), range(2))]
    cases += [('M', k, o, s) for k, o, s in itertools.product(range(2), range(2), range(8))]
    # Complete status, flags, mask grid, followed by a grid for counter precedence.
    for status, flags, mask in itertools.product(range(8), range(64), range(16)):
        bits = [(flags >> i) & 1 for i in range(6)]
        cases.append(('S', status, *bits, mask, None, 0, 0, 1))
    for d, q, h, length in itertools.product((None, 0, 2, -1), repeat=4):
        if length is not None and length >= 0:
            cases.append(('S', 3, 0, 0, 0, 0, 0, 1, 15, d, q, h, length))
    r = random.Random(seed)
    ids = ['', 'x', 'é', 'e\u0301', '한글', '🦀', 'a b', 'a\x00b']
    for _ in range(count):
        n = r.randrange(36)
        seq = r.choices(ids, k=n)
        query = r.choice(ids)
        nullable = [r.choice(('', None)) if s == '' else s for s in seq]
        cases.extend([
            ('C', nullable, r.choices(range(2), k=n), query),
            ('A', nullable, r.choices(range(-1, 6), k=n), query),
            ('W', seq, query),
            ('S', r.randrange(8), *r.choices(range(2), k=6), r.randrange(16),
             *r.choices((None, -2, 0, 1, 2), k=3), r.randrange(4)),
        ])
    return cases


def words(case):
    op, *a = case
    def encode(s):
        return 'x' + (s or '').encode().hex()
    if op in COLLECTIONS:
        ids, query = a[0], a[-1]
        tail = a[1] if op != 'W' else []
        return ' '.join([op, encode(query), str(len(ids)), *map(encode, ids), *map(str, tail)])
    return ' '.join([op, *[str(v if v is not None else 0) for v in a]])


def rust_runner(rustc, out, compiled=None, extra=()):
    out.mkdir(exist_ok=True)
    source = (HERE / 'harness.rs').read_text().replace('@HAND@', str(HERE / 'hand/substrip.rs'))
    flags = []
    if compiled:
        source = source.replace('@SOL@', str(compiled))
        flags += ['--cfg', 'pruv']
    main = out / 'main.rs'
    main.write_text(source)
    exe = out / 'runner'
    execute([rustc, '-O', '--edition', '2021', *flags, main, '-o', exe, *extra])
    return exe


def compile_root(g, backend, out, root):
    out.mkdir(exist_ok=True)
    return g.compile_pruv('rs', str(root), str(out), backend,
                          ['--manifest', str(root.with_name('pruv.json'))])


def variant(out, source):
    out.mkdir(exist_ok=True)
    root = out / 'root.pruv'
    root.write_text(source)
    shutil.copyfile(HERE / 'pruv.json', out / 'pruv.json')
    return root


def build(g, backend, out, root=ROOT):
    built = compile_root(g, backend, out, root)
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built.get('ll'):
        extra, error = g.build_llvm_objects(built['ll'], out.name, str(out))
        if error:
            raise RuntimeError(error)
    return rust_runner(g.RUSTC, out, built['rs'], extra), None


def check(exe, expected, pruv=False, mutant=False):
    got = execute([exe, 'cases', WORK / 'cases.txt']).splitlines()
    if len(got) != len(expected):
        raise RuntimeError(f'Expected {len(expected)} results, received {len(got)}')
    diffs = []
    for i, (line, want) in enumerate(zip(got, expected)):
        columns = line.split('|')
        if len(columns) != 1 + pruv:
            raise RuntimeError(f'Unexpected result format: {line!r}')
        if not mutant and columns[0] != want:
            diffs.append((i, 'hand', want, columns[0]))
        if pruv and columns[1] != want:
            diffs.append((i, 'pruv', want, columns[1]))
    return diffs


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
    ap.add_argument('--lair-copy', type=Path, help=f'Folder containing {SOURCE} at {COMMIT}')
    ap.add_argument('--rounds', type=int, default=5)
    ap.add_argument('--random', type=int, default=1000)
    ap.add_argument('--seed', type=int, default=1)
    ap.add_argument('--hand-only', action='store_true', help='Only compare hand Rust to Node')
    args = ap.parse_args()
    if args.rounds < 1 or args.random < 0:
        ap.error('Use positive rounds and nonnegative random count')
    if args.hand_only and args.only not in (None, 'cases'):
        ap.error('--hand-only supports cases')
    WORK.mkdir(exist_ok=True)
    os.environ['TMPDIR'] = str(WORK)
    local = WORK / 'target/release/pruvc'
    if local.exists():
        os.environ.setdefault('PRUVC_RS', str(local))
    failed = False
    if args.only != 'perf':
        cases = generate(args.seed, args.random)
        (WORK / 'cases.json').write_text(json.dumps(cases))
        (WORK / 'cases.txt').write_text(''.join(words(c) + '\n' for c in cases))
        expected = execute(['node', HERE / 'judge.mjs', lair_copy(args.lair_copy),
                            WORK / 'cases.json']).splitlines()
        if len(expected) != len(cases):
            raise RuntimeError(f'Expected {len(cases)} judge results, received {len(expected)}')
        rustc = shutil.which('rustc') or Path.home() / '.cargo/bin/rustc'
        exe = rust_runner(rustc, WORK / 'hand')
        diffs = check(exe, expected)
        print(f'hand: {len(cases)} cases {dict(Counter(c[0] for c in cases))}, {len(diffs)} differences {diffs[:5]}', flush=True)
        failed |= bool(diffs)
    if args.hand_only:
        return int(failed)
    g, _ = common.configure(WORK)
    for _, backend in common.PAIRS:
        if args.only == 'mutants' and backend != 'rust':
            continue
        try:
            exe, error = build(g, backend, WORK / backend)
            if error:
                raise RuntimeError(error)
            if args.only in (None, 'cases'):
                diffs = check(exe, expected, pruv=True)
                print(f'rs/{backend}: {len(cases)} Pruv cases, '
                      f'{len(diffs)} unexplained differences; {diffs[:5]}')
                failed |= bool(diffs)
            if args.only in (None, 'perf'):
                print(f'rs/{backend} perf\n{execute([exe, "perf", args.rounds])}', end='')
            if backend == 'rust' and args.only in (None, 'mutants'):
                source = ROOT.read_text()
                for name, old, new in MUTANTS:
                    if source.count(old) != 1:
                        raise RuntimeError(f'Expected one edit site for {name}')
                    out = WORK / f'mut_{name}'
                    root = variant(out, source.replace(old, new))
                    exe, error = build(g, backend, out, root)
                    if error:
                        killed = isinstance(error, list) and all(
                            e.get('stage') == 'verify' and e.get('code') != 'verify_unknown' for e in error)
                        print(f'{name}: {"killed by verifier" if killed else "build failed"} {error}')
                    else:
                        diffs = check(exe, expected, pruv=True, mutant=True)
                        killed = bool(diffs)
                        print(f'{name}: {"killed by judge" if killed else "SURVIVED"} ({len(diffs)} differences)')
                    failed |= not killed
        except RuntimeError as exc:
            failed = True
            print(f'rs/{backend}: {exc}', file=sys.stderr, flush=True)
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
