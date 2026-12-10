"""Compare the Lair session-move oracle with hand Rust and Pruv.

Judged Lair code at LAIR_COMMIT (RANGES holds line numbers and sha256 only, no Lair text):
- src/backend/sub-sessions.ts: `childrenOf` (its deps are a Pick of `SubSessionDeps`)
- src/backend/session-moves.ts: `withDescendants`, `applyAll`, `moveSessionFolder`, `setSessionProject`
  (their deps are `SessionMoveDeps`)
"""
import argparse
import hashlib
import importlib.util
import itertools
import json
import os
import random
import re
import subprocess
import sys
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
WORK = HERE / 'work'
ROOT = HERE / 'root.pruv'
MANIFEST = HERE / 'pruv.json'
HAND = HERE / 'hand/sessmove.rs'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'

# (path, first line, last line, sha256 of those lines joined by '\n' with no final newline)
RANGES = [
    ('src/backend/sub-sessions.ts', 341, 343,
     'b98ec0f1a37bf0a44fd013a9b97fea3cabc536067e076467c7cffa661dc21809'),
    ('src/backend/session-moves.ts', 15, 50,
     'a4396e03afa8f5d3a6a6f89929c17c6b6439bc07d1dcfb9086edd345c1568519'),
]

# Host glue in place of the imports. Node erases the types in the cut lines.
PRELUDE = """class WireError extends Error {
  constructor(key, message) {
    super(message);
    this.key = key;
  }
}
const wire = key => key;
"""


def copy_lair(lair_copy):
    dst = WORK / 'lair'
    dst.mkdir(exist_ok=True)
    texts, count = [], 0
    for path, first, last, digest in RANGES:
        if lair_copy:
            source = (lair_copy / path).read_text(encoding='utf-8')
        else:
            source = subprocess.check_output(
                ['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}']
            ).decode('utf-8')
        lines = source.split('\n')[first - 1:last]
        text = '\n'.join(lines)
        if len(lines) != last - first + 1 or hashlib.sha256(text.encode('utf-8')).hexdigest() != digest:
            raise ValueError(f'{path}:{first}-{last}: differs from {LAIR_COMMIT}')
        texts.append(text)
        count += len(lines)
    print(f'source: {count} lines in {len(RANGES)} ranges match {LAIR_COMMIT} (number, sha256)')
    (dst / 'lair.ts').write_text(
        PRELUDE + '\n'.join(texts) + '\nexport { WireError, withDescendants, applyAll };\n',
        encoding='utf-8',
    )
    (dst / 'package.json').write_text('{"type":"module"}\n')
    return dst


def gen_cases(seed, count):
    rng = random.Random(seed)
    cases = [dict(parent=[], failAt=k) for k in (-3, 0, 1)]

    def add(parent, temporary, root, fail_at, project, clear, exists):
        cases.append(dict(parent=parent, temporary=temporary, root=root, failAt=fail_at,
                          project=project, clear=clear, exists=exists))

    shapes = [
        ([-1], [0], 0),
        ([0], [1], 0),
        ([0], [0], 0),
        ([1, 0], [0, 0], 0),
        ([-1, 0, 1, 2], [0, 0, 0, 0], 0),
        ([-1, 0, 0, 0, 0], [0] * 5, 0),
        ([4, 2, 4, 2, -1, 99], [0] * 6, 4),
        ([-1, 0, 0, 1, 2], [1, 1, 0, 0, 0], 0),
        ([-1, 0, 0, 0, 0], [0, 0, 0, 0, 1], 0),
    ]
    for parent, temporary, root in shapes:
        for k in range(-1, len(parent) + 2):
            for project, clear, exists in itertools.product((False, True), repeat=3):
                add(parent, temporary, root, k, project, clear, exists)
    for _ in range(count):
        n = rng.randint(1, 60)
        # Shuffle topological order so a parent can have a higher or lower index.
        order = list(range(n))
        rng.shuffle(order)
        parent = [-1] * n
        for pos, node in enumerate(order):
            if pos and rng.random() < 0.85:
                parent[node] = rng.choice(order[:pos])
            elif rng.random() < 0.5:
                parent[node] = n
        add(parent, [int(rng.random() < 0.15) for _ in parent], rng.randrange(n),
            rng.choice([-3, -1, 0, 1, rng.randrange(n + 2)]),
            *(bool(rng.getrandbits(1)) for _ in range(3)))
    return cases


def fixed_cases():
    """Inputs the random generator rarely makes (LMAPWXWY-T1), counted apart."""
    cases = [dict(parent=[], failAt=k) for k in (-1, 0)]
    shapes = [
        ([0], [0], 0),                              # the root is its own parent
        ([-1, 1], [0, 0], 0),                       # a non-root is its own parent
        ([-1, 0, 0], [1, 0, 0], 0),                 # temporary root, normal children
        ([-1, 2, 1], [0, 0, 0], 0),                 # a two-node cycle the root cannot reach
        ([-1, 0, 1, 0], [0, 1, 1, 1], 0),           # everything but the root is temporary
        ([5, 0, 7], [0, 0, 0], 0),                  # unresolvable parents on the root and on a child
        ([-1, -1, -1], [0, 0, 0], 1),               # parentless sessions are not children of the root
    ]
    for parent, temporary, root in shapes:
        for fail_at, clear, exists in itertools.product((-1, 0, 1), (False, True), (False, True)):
            cases.append(dict(parent=parent, temporary=temporary, root=root, failAt=fail_at,
                              project=False, clear=clear, exists=exists))
    # one session: no failing save, the only save fails, a failing index past the end
    for fail_at, clear, exists in itertools.product((-1, 0, 1), (False, True), (False, True)):
        cases.append(dict(parent=[-1], temporary=[0], root=0, failAt=fail_at,
                          project=True, clear=clear, exists=exists))
    return cases


def harness_line(case):
    fail_at = '-' if case['failAt'] < 0 else str(case['failAt'])
    if not case['parent']:
        return f"P {fail_at}"
    parent = ','.join('-' if p < 0 else str(p) for p in case['parent'])
    temporary = ','.join(map(str, case['temporary']))
    return f"{parent} {temporary} {case['root']} {int(case['clear'])} {int(case['exists'])} {fail_at}"


def judged_cases(args):
    generated, fixed = gen_cases(args.seed, args.random), fixed_cases()
    print(f'cases: {len(generated)} generated + {len(fixed)} fixed')
    cases = generated + fixed
    files = WORK / 'cases.json'
    files.write_text(json.dumps(cases))
    path = WORK / 'cases.txt'
    path.write_text(''.join(harness_line(case) + '\n' for case in cases))
    result = subprocess.check_output(
        ['node', str(HERE / 'judge.mjs'), str(copy_lair(args.lair_copy)), str(files)],
        text=True, timeout=60,
    ).splitlines()
    if len(result) != len(cases):
        raise ValueError(f'judge returned {len(result)} answers for {len(cases)} cases')
    return cases, path, result


def build(g, backend, out, root=ROOT, verify=True):
    out.mkdir(parents=True, exist_ok=True)
    manifest = root.parent / 'pruv.json'
    if root != ROOT:
        manifest.write_bytes(MANIFEST.read_bytes())
    flags = ['--manifest', str(manifest)] + ([] if verify else ['--no-verify'])
    compiled = g.compile_pruv('rs', str(root), str(out), backend, flags)
    if compiled['rc']:
        return None, compiled['errors'] or compiled['stderr'] or f"exit {compiled['rc']}"
    extra = []
    if compiled['ll']:
        spec = importlib.util.spec_from_file_location('llvm_lto', REPO / 'tests/llvm_lto.py')
        llvm_lto = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(llvm_lto)
        extra = llvm_lto.bench_link_args(g.CLANG, compiled['ll'], REPO / 'pruvc/runtime.c', 'gen', rustc=g.RUSTC)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', compiled['rs'])
                       .replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    subprocess.run([g.RUSTC, '-C', 'opt-level=3', '--edition', '2021', str(harness), '-o', str(exe), *extra],
                   check=True)
    return exe, None


def differences(exe, judged, lanes):
    cases, path, expected = judged
    lines = subprocess.check_output([str(exe), 'cases', str(path)], text=True, timeout=60).splitlines()
    if len(lines) != len(expected):
        raise RuntimeError(f'runner returned {len(lines)} answers for {len(expected)} cases')
    diffs = []
    for index, (line, want) in enumerate(zip(lines, expected)):
        hand, pruv = line.split('\t')
        for lane, got in (('hand', hand), ('pruv', pruv)):
            if lane in lanes and got != want:
                diffs.append((lane, index, cases[index], want, got))
    return diffs


MUTANTS = [
    ('temporary', ' && !node.temporary', ''),
    ('seen', ' && !s {', ' {'),
    ('root_first', '  return move queue;', '''  if len(queue) > 1 {
    let second: usize = vec_get::<usize>(queue, 1);
    let old_root: usize = replace(inout queue[0], second);
    let old_second: usize = replace(inout queue[1], old_root);
  }
  return move queue;'''),
    ('prefix', '        return k;\n', '        return k + 1;\n'),
    ('verdict', '    return MoveVerdict::Missing;\n  }\n  return MoveVerdict::Apply;',
     '    return MoveVerdict::Apply;\n  }\n  return MoveVerdict::Missing;'),
    ('none-is-root-child', 'None => { }', 'None => { hit = id == root; }'),
    ('clear-checks-target', '''  if is_null {
    return MoveVerdict::Clear;
  }
  if !target_exists {
    return MoveVerdict::Missing;
  }
''', '''  if !target_exists {
    return MoveVerdict::Missing;
  }
  if is_null {
    return MoveVerdict::Clear;
  }
'''),
]


def run_mutants(g, judged, verify):
    source = ROOT.read_text()
    survivors, rejected = [], 0
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise ValueError(f'{name}: expected exactly one mutation site')
        folder = WORK / ('mutants' if verify else 'mutants_noverify') / name
        folder.mkdir(parents=True, exist_ok=True)
        root = folder / 'root.pruv'
        root.write_text(source.replace(old, new))
        exe, error = build(g, 'rust', folder / 'build', root, verify)
        if error:
            rejected += 1
            print(f'{name}: rejected ({str(error)[:240]})', flush=True)
            continue
        try:
            diffs = differences(exe, judged, ('pruv',))
        except subprocess.CalledProcessError as crash:
            print(f'{name}: detected by a runtime stop (exit {crash.returncode})', flush=True)
            continue
        print(f'{name}: detected by {len(diffs)} cases' if diffs else f'{name}: SURVIVED', flush=True)
        if not diffs:
            survivors.append(name)
    print(f'mutants ({"verified" if verify else "--no-verify"}): {len(MUTANTS)} total, {rejected} rejected by pruvc, '
          f'{len(MUTANTS) - rejected - len(survivors)} killed by cases, {len(survivors)} survived {survivors}')
    return bool(survivors)


def memory(exe, cell, shape, lane):
    """Max RSS (KB) of a process that runs one lane of one cell once."""
    process = subprocess.Popen([str(exe), 'mem', cell, shape, lane], stdout=subprocess.DEVNULL)
    _, status, usage = os.wait4(process.pid, 0)
    process.returncode = os.waitstatus_to_exitcode(status)
    if process.returncode:
        raise RuntimeError(f'mem {cell} {shape} {lane}: exit {process.returncode}')
    return usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss


def run_perf(exe, args):
    failed = False
    for cell in args.cells:
        lines = subprocess.check_output([str(exe), 'perf', str(args.rounds), cell],
                                        text=True, timeout=600).splitlines()
        shapes = ['chain', 'wide', 'cycle', 'tiny']
        if len(lines) != 3 * len(shapes):
            raise RuntimeError(f'{cell}: expected three output rows per shape')
        for index, shape in enumerate(shapes):
            tag, hand, pruv = map(json.loads, lines[3 * index:3 * index + 3])
            if tag['shape'] != shape or hand['n'] != cell or pruv['n'] != cell:
                raise RuntimeError(f'{cell}: unexpected perf rows for {shape}')
            ratio = pruv['median_ns'] / max(1, hand['median_ns'])
            match = hand['check'] == pruv['check']
            print(f"{cell} {shape}: {pruv['per_call_ns']:.2f}/{hand['per_call_ns']:.2f} ns/call "
                  f"(Pruv/hand {ratio:.3f}), allocations/round "
                  f"{pruv['allocs_per_round']}/{hand['allocs_per_round']}, peak heap bytes "
                  f"{pruv['peak_bytes']}/{hand['peak_bytes']}, max RSS KB "
                  f"{memory(exe, cell, shape, 'sol')}/{memory(exe, cell, shape, 'hand')}"
                  + ('' if match else ' CHECK MISMATCH'), flush=True)
            failed |= not match
    return failed


def check_structure():
    """root.pruv against the hand: the same fns and types (with member names) in file order, and per fn the same count
    of loops, ifs, matches, `==` comparisons and pushes."""
    def clean(path):
        return re.sub(r'//[^\n]*', '', path.read_text())

    hand, pruv = clean(HAND), clean(ROOT)
    fn = r'^(?:pub )?fn (\w+)'

    def types(src):
        found = re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S)
        return [(kind, name, tuple(m.strip().removeprefix('pub ').split(':')[0] for m in body.split(',') if m.strip()))
                for kind, name, body in found]

    def form(src, name, push, is_pruv):
        start = re.search(rf'^(?:pub )?fn {name}\b', src, re.M).start()
        body = src[start:src.index('\n}\n', start)]
        if is_pruv:
            # contracts, invariants and proof statements have no hand counterpart
            body = body[body.index('\n{\n'):]
            body = re.sub(r'(?m)^\s*(?:invariant|decreases|assert|ghost)\b.*$', '', body)
        return tuple(len(re.findall(p, body)) for p in (r'\bwhile ', r'\bif ', r'\bmatch ', r' == ', push))

    diffs = 0
    hand_fns, pruv_fns = re.findall(fn, hand, re.M), re.findall(fn, pruv, re.M)
    if hand_fns != pruv_fns:
        diffs += 1
        print(f'fns differ: hand {hand_fns}, root {pruv_fns}')
    if types(hand) != types(pruv):
        diffs += 1
        print(f'types differ: hand {types(hand)}\n  root {types(pruv)}')
    for name in hand_fns:
        if name not in pruv_fns:
            continue
        h, p = form(hand, name, r'\.push\(', False), form(pruv, name, r'vec_push::', True)
        if h != p:
            diffs += 1
            print(f'  {name}: hand while/if/match/==/push {h}, root {p}')
    print(f'structure diff vs hand: {diffs} ({len(hand_fns)} fns, {len(types(hand))} types)')
    return bool(diffs)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=['cases', 'mutants', 'perf', 'structure'])
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=1000)
    parser.add_argument('--rounds', type=int, default=5)
    parser.add_argument('--cells', default='M,L')
    parser.add_argument('--lair-copy', type=Path)
    parser.add_argument('--no-verify', action='store_true', help='mutants: pass --no-verify to pruvc')
    args = parser.parse_args()
    args.cells = args.cells.split(',')
    if args.random < 0 or args.rounds < 1 or any(cell not in ('M', 'L') for cell in args.cells):
        parser.error('expected nonnegative --random, positive --rounds, and --cells M,L')

    failed = check_structure()
    if args.only == 'structure':
        return int(failed)
    WORK.mkdir(exist_ok=True)
    judged = judged_cases(args) if args.only != 'perf' else None
    spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    g, _ = common.configure(WORK)
    for _, backend in common.PAIRS:
        print(f'rs/{backend}', flush=True)
        exe, error = build(g, backend, WORK / f'rs_{backend}')
        if error:
            print(f'baseline rejected: {error}')
            failed = True
            continue
        if args.only in (None, 'cases'):
            diffs = differences(exe, judged, ('hand', 'pruv'))
            print(f'{len(judged[0])} cases, {len(diffs)} unexplained differences')
            for diff in diffs[:10]:
                print(diff)
            failed |= bool(diffs)
        if args.only in (None, 'mutants') and backend == 'rust' and not failed:
            failed |= run_mutants(g, judged, not args.no_verify)
        if args.only in (None, 'perf'):
            failed |= run_perf(exe, args)
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
