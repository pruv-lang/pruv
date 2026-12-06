"""Compare the Lair session-move oracle with hand Rust and Pruv."""
import argparse
import importlib.util
import itertools
import json
import random
import re
import subprocess
import sys
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
ROOT = HERE / 'root.pruv'
MANIFEST = HERE / 'pruv.json'
HAND = HERE / 'hand/sessmove.rs'
LAIR = Path('/Users/spica4345/Projects/lair')
COMMIT = 'ebf521df'

# Only the host imports are replaced. Node erases the types in these excerpts.
PRELUDE = """class WireError extends Error {
  constructor(key, message) {
    super(message);
    this.key = key;
  }
}
const wire = key => key;
"""

EXCERPTS = [
    ('src/backend/sub-sessions.ts', 337, r'''export function childrenOf(parentId: string, deps: Pick<SubSessionDeps, 'sessions'>): Session[] {
  return deps.sessions().filter(session => session.parent?.sessionId === parentId && !session.temporary);
}
'''),
    ('src/backend/session-moves.ts', 15, r'''function withDescendants(deps: Pick<SessionMoveDeps, 'sessions'>, root: Session): Session[] {
  const all = [...deps.sessions.values()];
  const found = new Map<string, Session>([[root.id, root]]);
  const queue = [root.id];
  for (let id = queue.shift(); id !== undefined; id = queue.shift()) {
    for (const child of childrenOf(id, { sessions: () => all })) {
      if (found.has(child.id)) continue;
      found.set(child.id, child);
      queue.push(child.id);
    }
  }
  return [...found.values()];
}

/** 저장에 성공한 대화부터 메모리에 반영하고, 바뀐 알림은 한 번만 보낸다. 저장이 실패하면 거기서 멈춘다. */
function applyAll(deps: SessionMoveDeps, targets: Session[], change: (session: Session) => void): void {
  try {
    for (const session of targets) {
      const next = { ...session };
      change(next);
      deps.saveHead(next);
      change(session);
    }
  } finally { deps.changed(); }
}

export function moveSessionFolder(deps: SessionMoveDeps, session: Session, folderId: string | null): void {
  if (folderId !== null && !deps.hasFolder(folderId)) throw new WireError(wire('wireRequests.service.moveFolderMissing'), '대화를 옮길 폴더를 찾을 수 없어.');
  applyAll(deps, withDescendants(deps, session), target => { if (folderId === null) delete target.folderId; else target.folderId = folderId; });
}

/** 소속만 바꾼다. 정리 폴더·작업 경로·작업트리 기록은 그대로이고 실행 중이어도 된다(docs/notes/sidebar-scope-2026-10-02.md S3·S5·S8). */
export function setSessionProject(deps: SessionMoveDeps, session: Session, projectId: string | null): void {
  if (projectId !== null && !deps.hasProject(projectId)) throw new WireError(wire('wireRequests.service.ownerProjectMissing'), '소속으로 정할 프로젝트를 찾을 수 없어.');
  applyAll(deps, withDescendants(deps, session), target => { if (projectId === null) delete target.projectId; else target.projectId = projectId; });
}
'''),
]

def copy_lair(lair_copy):
    dst = WORK / 'lair'
    dst.mkdir(exist_ok=True)
    texts = []
    for path, first, expected in EXCERPTS:
        if lair_copy:
            source = (lair_copy / path).read_text(encoding='utf-8')
        else:
            source = subprocess.check_output(
                ['git', '-C', str(LAIR), 'show', f'{COMMIT}:{path}']
            ).decode('utf-8')
        lines = expected.splitlines()
        actual = source.splitlines()[first - 1:first - 1 + len(lines)]
        if len(actual) != len(lines):
            raise ValueError(f'{path}: missing lines from {first}')
        for number, (got, want) in enumerate(zip(actual, lines), first):
            if got != want:
                raise ValueError(f'{path}:{number}: differs from {COMMIT}')
        texts.append('\n'.join(actual))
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


def harness_line(case):
    if not case['parent']:
        return f"P {case['failAt']}"
    parent, temporary = (','.join(map(str, case[key])) for key in ('parent', 'temporary'))
    return f"{parent} {temporary} {case['root']} {int(case['clear'])} {int(case['exists'])} {case['failAt']}"


def judged_cases(args):
    cases = gen_cases(args.seed, args.random)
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


def build(g, backend, out, root=ROOT):
    out.mkdir(parents=True, exist_ok=True)
    manifest = root.parent / 'pruv.json'
    if root != ROOT:
        manifest.write_bytes(MANIFEST.read_bytes())
    compiled = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest)])
    if compiled['rc']:
        return None, compiled['errors'] or compiled['stderr'] or f"exit {compiled['rc']}"
    extra = []
    if compiled['ll']:
        extra, error = g.build_llvm_objects(compiled['ll'], 'sessmove', str(out))
        if error:
            raise RuntimeError(error)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', compiled['rs'])
                       .replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra],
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
    ('temporary', ' && temporary[child] == 0', ''),
    ('seen', ' && seen[child] == 0', ''),
    ('root_first', '  return move queue;', '''  if len(queue) > 1 {
    let second: i64 = vec_get::<i64>(queue, 1);
    let old_root: i64 = replace(inout queue[0], second);
    let old_second: i64 = replace(inout queue[1], old_root);
  }
  return move queue;'''),
    ('prefix', '  return fail_at;', '  return fail_at + 1;'),
    ('verdict', '  if !target_exists {\n    return 1;\n  }\n  return 0;',
     '  if !target_exists {\n    return 0;\n  }\n  return 1;'),
]


def run_mutants(g, judged):
    source = ROOT.read_text()
    survivors = []
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise ValueError(f'{name}: expected exactly one mutation site')
        folder = WORK / 'mutants' / name
        folder.mkdir(parents=True, exist_ok=True)
        root = folder / 'root.pruv'
        root.write_text(source.replace(old, new))
        exe, error = build(g, 'rust', folder / 'build', root)
        if error:
            print(f'{name}: rejected ({str(error)[:240]})')
            continue
        diffs = differences(exe, judged, ('pruv',))
        print(f'{name}: detected by {len(diffs)} cases' if diffs else f'{name}: SURVIVED')
        if not diffs:
            survivors.append(name)
    return bool(survivors)


def run_perf(exe, args):
    failed = False
    for cell in args.cells:
        lines = subprocess.check_output([str(exe), 'perf', str(args.rounds), cell],
                                        text=True, timeout=120).splitlines()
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
                  f"{pruv['allocs_per_round']}/{hand['allocs_per_round']}"
                  + ('' if match else ' CHECK MISMATCH'))
            failed |= not match
    return failed


def check_structure():
    pattern = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    hand, pruv = (pattern.findall(path.read_text()) for path in (HAND, ROOT))
    if hand != pruv:
        raise ValueError(f'function order differs: {hand} vs {pruv}')
    print(f'structure: {len(hand)} matching functions, diff 0')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=['cases', 'mutants', 'perf'])
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=1000)
    parser.add_argument('--rounds', type=int, default=5)
    parser.add_argument('--cells', default='M,L')
    parser.add_argument('--lair-copy', type=Path)
    args = parser.parse_args()
    args.cells = args.cells.split(',')
    if args.random < 0 or args.rounds < 1 or any(cell not in ('M', 'L') for cell in args.cells):
        parser.error('expected nonnegative --random, positive --rounds, and --cells M,L')

    check_structure()
    WORK.mkdir(exist_ok=True)
    judged = judged_cases(args) if args.only != 'perf' else None
    spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    g, _ = common.configure(WORK)
    failed = False
    for _, backend in common.PAIRS:
        print(f'rs/{backend}', flush=True)
        exe, error = build(g, backend, WORK / f'rs_{backend}')
        if error:
            print(f'baseline rejected: {error}')
            failed = True
            continue
        if judged:
            diffs = differences(exe, judged, ('hand', 'pruv'))
            print(f'{len(judged[0])} cases, {len(diffs)} unexplained differences')
            for diff in diffs[:10]:
                print(diff)
            failed |= bool(diffs)
        if args.only in (None, 'mutants') and backend == 'rust' and not failed:
            failed |= run_mutants(g, judged)
        if args.only in (None, 'perf'):
            failed |= run_perf(exe, args)
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
