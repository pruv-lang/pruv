"""Compare Lair's sub-session strip decisions (src/renderer/sub-session-strip.ts) with hand Rust and both Pruv
backends; mutants of root.pruv; the structure of root.pruv against the hand; a smoke perf cell with memory."""
import argparse
from collections import Counter
import hashlib
import importlib.util
import itertools
import json
import os
from pathlib import Path
import random
import re
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand/substrip.rs'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
LAIR_COMMIT = 'dc75b4738'
SOURCE = 'src/renderer/sub-session-strip.ts'
# The judged lines at LAIR_COMMIT: (path, first, last, sha256 of the lines joined by '\n'). childIndex,
# attentionIndex, worktreeIndex, worktreeRecord, subRunning, mergeableWorktree, chipState.
RANGES = [
    (SOURCE, 25, 37, '45fdbf38f4a3a07770edd90e9c82fdbaae505483e4f5ffbcffddb26542799c4e'),
    (SOURCE, 40, 52, 'c4d11176a7064a5281b23fb2592791934f4d70d7123df3eecf33226df47746c9'),
    (SOURCE, 60, 67, '8553a49a443f06c62fa01675469a84a9eba36c26b54418ad817f200c31cd758f'),
    (SOURCE, 69, 72, 'd7d4dd20d638187948900503340f2494226322f85226474a7a0b2594989e0b8c'),
    (SOURCE, 75, 77, 'a238089be0120172510366681fa04033fdf5978ea581a834320f05d6ef05940f'),
    (SOURCE, 80, 83, 'ae9cd1eb769452930c29a3b47fbf05142446a8fbd8109cf6f396bf49a4c0dff6'),
    (SOURCE, 86, 109, 'f79896fbe5a5e226d4ed196b9fe43aacd130c884d35319e0b1aa1907cc710a88'),
]


def arm(flag, text):
    return f'''            if k.{flag} {{
                return ChipState {{ dot: Dot::Warn, text: ChipText::{text} }};
            }}
'''


MERGED_NONE = '''    match worktree {
        None => {}'''
EMPTY_ID = '''            if len(want) == 0 {
                return None;
            }
'''
EMPTY_PARENT = '''    if len(parent) == 0 {
        return move out;
    }
'''
BACKWARD = '''            let mut i: i64 = len(records);
            while i > 0
                invariant 0 <= i && i <= len(records) && len(want) > 0
                invariant forall k in i..len(records): !string_eq(records[k].id, want)
                decreases i
            {
                i = i - 1;
                let row: ref WorktreeRecord = vec_get::<WorktreeRecord>(records, i);
                if string_eq(row.id, want) {
                    return Some(usize(i));
                }
            }
'''
FORWARD = '''            let mut i: i64 = 0;
            while i < len(records)
                invariant 0 <= i && i <= len(records) && len(want) > 0
                invariant forall k in 0..i: !string_eq(records[k].id, want)
                decreases len(records) - i
            {
                let row: ref WorktreeRecord = vec_get::<WorktreeRecord>(records, i);
                if string_eq(row.id, want) {
                    return Some(usize(i));
                }
                i = i + 1;
            }
'''
MUTANTS = [
    ('question_before_plan', arm('plan', 'Plan') + arm('question', 'AskWait'),
     arm('question', 'AskWait') + arm('plan', 'Plan')),
    ('browser_guard', 'if k.browser_wait && !sub_running(summary.status, summary.compacting) {', 'if k.browser_wait {'),
    ('temporary', 'if !row.temporary {', 'if true {'),
    ('first_wins', BACKWARD, FORWARD),
    ('stage_any', 'WorktreeStage::Ready => { return true; }\n                _ => { return false; }',
     'WorktreeStage::Ready => { return true; }\n                _ => { return true; }'),
    ('copy_kind', 'WorktreeKind::Copy => { return false; }', 'WorktreeKind::Copy => {}'),
    ('empty_parent', EMPTY_PARENT, ''),
    ('empty_worktree_id', EMPTY_ID, ''),
    ('kind_swap', 'AnswerKind::Question => { question = true; }', 'AnswerKind::Question => { approval = true; }'),
    ('merged_without_record', MERGED_NONE,
     MERGED_NONE[:-2] + '{ return ChipState { dot: Dot::Success, text: ChipText::ChipMerged }; }'),
]

spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
common = importlib.util.module_from_spec(spec)
spec.loader.exec_module(common)


def execute(cmd):
    p = subprocess.run([str(a) for a in cmd], text=True, capture_output=True, timeout=1800)
    if p.returncode:
        raise RuntimeError(f'{cmd[0]} exited {p.returncode}\n{p.stdout}\n{p.stderr}')
    return p.stdout


def excerpt(directory):
    """Cut RANGES out of the pinned source, asserting each by number and hash."""
    sources, parts = {}, []
    for path, first, last, want in RANGES:
        if path not in sources:
            sources[path] = (directory / path).read_text() if directory else execute(
                ['git', '-C', LAIR, 'show', f'{LAIR_COMMIT}:{path}'])
        cut = '\n'.join(sources[path].split('\n')[first - 1:last])
        if hashlib.sha256(cut.encode()).hexdigest() != want:
            raise RuntimeError(f'{path}:{first}-{last} does not match {LAIR_COMMIT}')
        parts.append(cut)
    print(f'source: {len(RANGES)} ranges of {SOURCE} match {LAIR_COMMIT} (number, sha256)')
    out = WORK / 'excerpt.ts'
    out.write_text('\n'.join(parts) + '\n')
    return out


def generate(seed, count):
    cases = [
        ('C', [], [], ''), ('C', [None, '', '한', '한', '한', '🦀'], [0, 0, 0, 1, 0, 0], '한'),
        ('C', ['', None], [0, 0], ''),
        ('A', [], [], ''), ('A', ['', None], [0, 3], ''),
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
    ids = ['', 'x', 'é', 'é', '한글', '🦀', 'a b', 'a\x00b']
    for _ in range(count):
        n = r.randrange(36)
        seq = r.choices(ids, k=n)
        query = r.choice(ids)
        nullable = [r.choice(('', None)) if s == '' else s for s in seq]
        cases.extend([
            ('C', nullable, r.choices(range(2), k=n), query),
            ('A', nullable, r.choices(range(-1, 6), k=n), query),
            ('W', seq, r.choice(('', None)) if query == '' else query),
            ('S', r.randrange(8), *r.choices(range(2), k=6), r.randrange(16),
             *r.choices((None, -2, 0, 1, 2), k=3), r.randrange(4)),
        ])
    return cases


def fixed():
    """Inputs the random generator rarely makes (GAPS LMAPWXWY-T1)."""
    cases = []
    # Every control character in every text field: parent ids, session ids, worktree ids and the queries.
    for code in range(32):
        a, b = chr(code), 'a' + chr(code) + 'b'
        cases += [
            ('C', [a, b, a, 'a', None], [0, 0, 1, 0, 0], a), ('C', [a, b], [0, 0], b),
            ('A', [a, b, a], [0, 1, 3], a), ('A', [a, b], [2, 2], b),
            ('W', [a, b, a], a), ('W', [a, b], b),
        ]
    # Empty / absent parents, sessions and worktree ids.
    cases += [
        ('C', ['p', '', None], [0, 0, 0], ''), ('C', ['', ''], [0, 0], 'p'), ('C', [None], [0], 'p'),
        ('C', ['p'], [0], 'p'), ('C', ['p'], [1], 'p'),
        ('A', [''], [0], ''), ('A', [None], [0], 's'), ('A', ['s', None], [9, 1], 's'), ('A', ['s'], [-1], 's'),
        ('A', ['s'], [0], 's'), ('A', ['s'], [1], 's'), ('A', ['s'], [2], 's'), ('A', ['s'], [3], 's'),
        ('W', ['', 'w'], ''), ('W', ['', 'w'], None), ('W', [], None), ('W', [], ''), ('W', ['w'], 'w'),
        ('W', ['w', 'v', 'w'], 'w'), ('W', ['w', 'w', 'v'], 'w'),
        ('M', None, 0, 0),
    ]
    # Each status against each precedence arm alone: (asking, openQuestion, compacting, summarizing, mask,
    # delegating, queued, held, merged).
    arms = [(1, 0, 0, 0, 0, 0, 0, 0, 0), (0, 1, 0, 0, 0, 0, 0, 0, 0), (0, 0, 0, 0, 8, 0, 0, 0, 0),
            (0, 0, 0, 0, 1, 0, 0, 0, 0), (0, 0, 0, 0, 2, 0, 0, 0, 0), (0, 0, 0, 0, 4, 0, 0, 0, 0),
            (0, 0, 1, 1, 0, 0, 0, 0, 0), (0, 0, 1, 0, 0, 0, 0, 0, 0), (0, 0, 0, 0, 0, 1, 0, 0, 0),
            (0, 0, 0, 0, 0, 0, 1, 0, 0), (0, 0, 0, 0, 0, 0, 0, 1, 0), (0, 0, 0, 0, 0, 0, 0, 0, 1),
            (0, 0, 0, 0, 0, 0, 0, 0, 0)]
    for status, (asking, question, compacting, summarizing, mask, d, q, h, merged) in itertools.product(range(8), arms):
        cases.append(('S', status, asking, question, compacting, summarizing, 1, 1, mask, d, q, h, merged))
    # merged 0 / 1 with and without a record, with and without the attention list.
    for status, attention, record, merged in itertools.product((3,), (0, 1), (0, 1), (0, 1)):
        cases.append(('S', status, 0, 0, 0, 0, attention, record, 0, 0, 0, 0, merged))
    return cases


def words(case):
    op, *a = case

    def t(s):
        return '-' if s is None else 'x' + s.encode().hex()
    if op in ('C', 'A'):
        ids, tail, query = a
        return ' '.join([op, t(query), str(len(ids)), *map(t, ids), *map(str, tail)])
    if op == 'W':
        ids, query = a
        return ' '.join([op, t(query), str(len(ids)), *map(t, ids)])
    if op == 'M' and a[0] is None:
        return 'M -'
    return ' '.join([op, *[str(v if v is not None else 0) for v in a]])


def rust_runner(rustc, out, compiled=None, extra=()):
    out.mkdir(exist_ok=True)
    source = (HERE / 'harness.rs').read_text().replace('@HAND@', str(HAND))
    flags = []
    if compiled:
        source = source.replace('@SOL@', str(compiled))
        flags += ['--cfg', 'pruv']
    main = out / 'main.rs'
    main.write_text(source)
    exe = out / 'runner'
    execute([rustc, '-O', '--edition', '2021', *flags, main, '-o', exe, *extra])
    return exe


def build(g, backend, out, root=ROOT, flags=()):
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(root), str(out), backend,
                           ['--manifest', str(root.with_name('pruv.json')), *flags], wall=1800)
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


def structure():
    """root.pruv against the hand: the same types (with member names) and fns in file order, and per fn the same count
    of loops, ifs, matches, equality tests and pushes."""
    hand = re.sub(r'//[^\n]*', '', HAND.read_text())
    root = re.sub(r'//[^\n]*', '', ROOT.read_text())
    root = re.sub(r'(?m)^\s*(?:requires|ensures|invariant|decreases) [^\n]*\n', '', root)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            members = tuple(re.sub(r'^pub ', '', m.strip()).split(':')[0] for m in body.split(',') if m.strip())
            out.append((kind, name, members))
        return out

    def fns(src):
        return re.findall(r'^(?:pub )?fn (\w+)', src, re.M)

    def form(src, name):
        body = re.search(rf'^(?:pub )?fn {name}\b.*?^}}', src, re.M | re.S).group(0)
        return tuple(len(re.findall(p, body)) for p in
                     (r'\b(?:while|for) ', r'\bif ', r'\bmatch ', r'==|string_eq\(', r'\.push\(|vec_push::'))

    ht, rt, hf, rf = types(hand), types(root), fns(hand), fns(root)
    diffs = 0
    if ht != rt:
        diffs += 1
        print(f'types differ: hand {ht}\n  root {rt}')
    if hf != rf:
        diffs += 1
        print(f'fns differ: hand {hf}\n  root {rf}')
    for name in hf:
        if name in rf and form(hand, name) != form(root, name):
            diffs += 1
            print(f'  {name}: hand loops/ifs/matches/eq/pushes {form(hand, name)}, root {form(root, name)}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)')
    return bool(diffs)


def memory(exe, cell, lane):
    """allocations and peak heap of one sample of one lane, and the max RSS (KB) of that process"""
    p = subprocess.Popen([str(exe), 'mem', cell, lane], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    if p.returncode:
        raise RuntimeError(f'mem {cell} {lane} exited {p.returncode}')
    allocs, peak = map(int, out.split())
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return allocs, peak, rss


def perf(exe, backend, rounds):
    print(f'rs/{backend} perf, smoke (median ns per 12000 calls over {rounds} rounds; ratio = Pruv / hand; '
          f'allocs, peak heap bytes, max RSS KB as Pruv/hand)')
    for line in execute([exe, 'perf', rounds]).splitlines():
        cell, hand, pruv = line.split()
        ha, hp, hr = memory(exe, cell, 'hand')
        pa, pp, pr = memory(exe, cell, 'pruv')
        print(f'  {cell:<14} hand {hand:>10} pruv {pruv:>10} ratio {int(pruv) / max(int(hand), 1):6.3f} '
              f'allocs {pa}/{ha} heap {pp}/{hp} rss {pr}/{hr}')


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
    ap.add_argument('--lair-copy', type=Path, help=f'Folder containing {SOURCE} at {LAIR_COMMIT}')
    ap.add_argument('--rounds', type=int, default=5)
    ap.add_argument('--random', type=int, default=1000)
    ap.add_argument('--seed', type=int, default=1)
    ap.add_argument('--backend', choices=['rust', 'llvm'], help='Only this Pruv backend')
    ap.add_argument('--mutants', help='A slice a:b of MUTANTS')
    ap.add_argument('--hand-only', action='store_true', help='Only compare hand Rust to Node')
    args = ap.parse_args()
    if args.rounds < 1 or args.random < 0:
        ap.error('Use positive rounds and nonnegative random count')
    if args.hand_only and args.only not in (None, 'cases'):
        ap.error('--hand-only supports cases')
    if args.only == 'structure':
        return int(structure())
    WORK.mkdir(exist_ok=True)
    os.environ['TMPDIR'] = str(WORK)
    local = WORK / 'target/release/pruvc'
    if local.exists():
        os.environ.setdefault('PRUVC_RS', str(local))
    failed = False
    if args.only is None:
        failed |= structure()
    if args.only != 'perf':
        rare = fixed()
        cases = generate(args.seed, args.random) + rare
        (WORK / 'cases.json').write_text(json.dumps(cases))
        (WORK / 'cases.txt').write_text(''.join(words(c) + '\n' for c in cases))
        expected = execute(['node', HERE / 'judge.mjs', excerpt(args.lair_copy), WORK / 'cases.json']).splitlines()
        if len(expected) != len(cases):
            raise RuntimeError(f'Expected {len(cases)} judge results, received {len(expected)}')
        rustc = shutil.which('rustc') or Path.home() / '.cargo/bin/rustc'
        exe = rust_runner(rustc, WORK / 'hand')
        diffs = check(exe, expected)
        print(f'hand: {len(cases)} cases ({len(rare)} fixed) {dict(Counter(c[0] for c in cases))}, '
              f'{len(diffs)} differences {diffs[:5]}', flush=True)
        failed |= bool(diffs)
    if args.hand_only:
        return int(failed)
    g, _ = common.configure(WORK)
    for _, backend in common.PAIRS:
        if args.backend and backend != args.backend:
            continue
        if args.only == 'mutants' and backend != 'rust':
            continue
        try:
            if args.only != 'mutants':
                exe, error = build(g, backend, WORK / backend)
                if error:
                    raise RuntimeError(error)
            if args.only in (None, 'cases'):
                diffs = check(exe, expected, pruv=True)
                print(f'rs/{backend}: {len(cases)} Pruv cases, {len(diffs)} unexplained differences; {diffs[:5]}',
                      flush=True)
                failed |= bool(diffs)
            if args.only in (None, 'perf'):
                perf(exe, backend, args.rounds)
            if backend == 'rust' and args.only in (None, 'mutants'):
                source = ROOT.read_text()
                chosen = MUTANTS
                if args.mutants:
                    a, b = args.mutants.split(':')
                    chosen = MUTANTS[int(a or 0):int(b or len(MUTANTS))]
                for name, old, new in chosen:
                    if source.count(old) != 1:
                        raise RuntimeError(f'Expected one edit site for {name}')
                    out = WORK / f'mut_{name}'
                    out.mkdir(exist_ok=True)
                    (out / 'root.pruv').write_text(source.replace(old, new))
                    shutil.copyfile(HERE / 'pruv.json', out / 'pruv.json')
                    mutant, error = build(g, backend, out, out / 'root.pruv')
                    unknown = isinstance(error, list) and all(e.get('code') in ('verify_unknown', 'verify_resource_limit', 'verify_timeout') for e in error)
                    if unknown:
                        # the solver gave up: that is no kill, so build it unverified and let the judge decide
                        print(f'{name}: verifier answered solver undecided, running it against the judge', flush=True)
                        mutant, error = build(g, backend, out, out / 'root.pruv', ['--no-verify'])
                    if error:
                        # only verifier diagnostics kill; at least one must be a definite one
                        killed = isinstance(error, list) and all(e.get('stage') == 'verify' for e in error) and any(
                            e.get('code') not in ('verify_unknown', 'verify_resource_limit', 'verify_timeout') for e in error)
                        codes = sorted({e.get('code') for e in error}) if isinstance(error, list) else error
                        print(f'{name}: {"killed by verifier" if killed else "build failed"} {codes}', flush=True)
                    else:
                        diffs = check(mutant, expected, pruv=True, mutant=True)
                        killed = bool(diffs)
                        print(f'{name}: {"killed by judge" if killed else "SURVIVED"} ({len(diffs)} differences)',
                              flush=True)
                    failed |= not killed
        except RuntimeError as exc:
            failed = True
            print(f'rs/{backend}: {exc}', file=sys.stderr, flush=True)
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
