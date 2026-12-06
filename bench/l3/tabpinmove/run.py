"""Compare the tab planning port with the pinned Lair source."""
import argparse
import importlib.util
import os
from pathlib import Path
import random
import re
import statistics
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand/tabpinmove.rs'
SOURCE = Path('src/desktop/browser/tab-store.ts')
COMMIT = '8bd72631'
BACKENDS = ('rust', 'llvm')
CELLS = ('move_plan-M', 'project_order-L', 'same_saved-M')
MUTANTS = (
    ('unstable_tie', 'orders[previous] <= orders[i]', 'orders[previous] < orders[i]'),
    ('project_threshold', 'total >= max_tabs_per_project()', 'total > max_tabs_per_project()'),
    ('include_moving_tab', 'if i != tab && pinned[i]', 'if pinned[i]'),
    ('pin_source_position', 'move out, kept', 'move out, i'),
    ('skip_new_urls', 'if !has_url(next, vec_get::<String>(left, i))',
     'if has_url(next, vec_get::<String>(left, i))'),
)


def run(command):
    return subprocess.run(command, text=True, capture_output=True, check=True, timeout=120).stdout


def vector(values):
    words = [value.encode('utf-8').hex() or '-' if isinstance(value, str) else str(int(value))
             for value in values]
    return ' '.join([str(len(words)), *words])


def case(kind, *fields):
    return ' '.join([kind, *(vector(v) if isinstance(v, list) else str(int(v)) for v in fields)])


def gen_cases(seed, count):
    rng = random.Random(seed)
    wanted = [-2**63, -99, -1, 0, 1, 3, 99, 2**63 - 1]
    urls = ['https://a.test', 'https://a.test/장면', 'https://b.test/🧪', '', 'https://e.test/é']
    yield 'C'
    yield case('L', [], [], 0)
    yield case('L', [0, 1, 0, 0, 0], [2, -99, -7, -7, 2], 0)
    yield case('A', [], 0)
    for n in (0, 7, 8, 9, 23, 24, 25):
        for matching in {0, min(n, 7), min(n, 8), n}:
            projects = [0] * matching + [1] * (n - matching)
            for agent in ([False] * n, [i == 0 for i in range(n)], [True] * n):
                for restoring in (False, True):
                    yield case('T', projects, agent, 0, restoring)
    for pinned in (False, True):
        for target in wanted:
            for boundary, others in [(0, 0), (1, 3), (3, 3), (5, 1), (-1, 0), (2, -1)]:
                yield case('S', pinned, target, boundary, others)
    for flags in ([0], [1], [1, 1, 0, 0], [0, 1, 0, 1], [0, 0, 0], [1, 1, 1]):
        for tab in range(len(flags)):
            for on in (False, True):
                yield case('I', flags, tab, on)
            for target in wanted:
                yield case('M', flags, tab, target)
    for disposed in (False, True):
        for force in (-1, 0, 1, 2, 3, 4):
            yield case('P', [0, -1, 4, 3, -2], [0, 0, 1, 1, 0], force, disposed)
    yield case('P', [], [], -1, False)
    yield case('V', [], [], [], [], [], [], [], True)
    yield case('V', [], [], [], [], [], [], [], False)
    first, second, third, *_ = urls
    for saved, pins, missing in (
        ([second, third, third], [0], False),
        ([second, third, third], [1], False),
        ([second, third, second], [0], False),
        ([second, third, third], [], True),
        ([], [0], False),
    ):
        yield case('V', [1, 0, 0], [1, 1, 0], [1, 1, 1], [first, second, third],
                   [second, third, third], saved, pins, missing)

    for _ in range(count):
        n = rng.randrange(30)
        projects = rng.choices([-3, 0, 2], k=n)
        flags = lambda: rng.choices([0, 1], k=n)
        project = rng.choice([-3, 0, 2, 9])
        yield case('L', projects, rng.choices(range(-4, 7), k=n), project)
        yield case('A', projects, project)
        yield case('T', projects, flags(), project, rng.randrange(2))
        yield case('P', rng.choices(range(-3, n + 1), k=n), flags(), rng.randrange(-1, n + 1), rng.randrange(2))
        if n:
            pinned, tab = flags(), rng.randrange(n)
            yield case('I', pinned, tab, rng.randrange(2))
            yield case('M', pinned, tab, rng.choice(wanted + list(range(n))))
        agent, pinned = flags(), flags()
        current = rng.choices(urls, k=n)
        web_by_url = {url: rng.randrange(2) for url in urls}
        web = [web_by_url[url] for url in current]
        left = rng.choices(urls, k=rng.randrange(8))
        if rng.randrange(2):
            # Generate likely equal saved records. The Node judge still supplies every answer.
            kept = [i for i in range(n) if not agent[i] and web[i]]
            saved = [current[i] for i in kept]
            saved += [url for url in left if url not in saved]
            pins = [position for position, i in enumerate(kept) if pinned[i]]
        else:
            saved = rng.choices(urls, k=rng.randrange(12))
            pins = rng.choices(range(12), k=rng.randrange(5))
        yield case('V', agent, web, pinned, current, left, saved, pins, rng.randrange(2))


def judge(args, work):
    source = work / SOURCE.name
    if args.lair_copy:
        source.write_bytes((args.lair_copy / SOURCE).read_bytes())
    else:
        repo = os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair'))
        source.write_text(run(['git', '-C', repo, 'show', f'{COMMIT}:{SOURCE}']), encoding='utf-8')
    cases = list(gen_cases(args.seed, args.random))
    inputs = work / 'cases.txt'
    inputs.write_text('\n'.join(cases) + '\n', encoding='utf-8')
    expected = run(['node', HERE / 'judge.mjs', source, inputs]).splitlines()
    assert len(expected) == len(cases)
    print(f'judge: {len(cases)} cases, pinned Lair lines and NaN spec check passed', flush=True)
    return inputs, cases, expected


def build(work, tag, compiler=None, backend=None, root=ROOT):
    out = work / tag
    out.mkdir()
    generated = out / 'unused.rs'
    cfg = ['--cfg', 'hand_only']
    links = []
    rustc = os.environ.get('RUSTC', str(Path.home() / '.cargo/bin/rustc'))
    if compiler:
        rustc = compiler.RUSTC
        cfg = []
        manifest = root.with_name('pruv.json')
        result = compiler.compile_pruv('rs', str(root), str(out), backend,
                                       ['--manifest', str(manifest)], wall=90)
        if result['rc']:
            return None, result['errors'] or result['stderr']
        generated = Path(result['rs'])
        if result['ll']:
            cfg = ['--cfg', 'llvm']
            links, error = compiler.build_llvm_objects(result['ll'], 'tabpinmove', str(out))
            if error:
                raise RuntimeError(error)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text(encoding='utf-8')
                       .replace('@HAND@', HAND.as_posix()).replace('@SOL@', generated.as_posix()),
                       encoding='utf-8')
    exe = out / 'runner'
    run([rustc, '-O', '--edition', '2021', *cfg, harness, '-o', exe, *links])
    return exe, None


def differences(exe, judged, lanes, width):
    inputs, cases, expected = judged
    observed = run([exe, 'cases', inputs]).splitlines()
    assert len(observed) == len(expected)
    mismatches = []
    for fixture, want, line in zip(cases, expected, observed):
        columns = line.split('|')
        assert len(columns) == width
        for lane in lanes:
            got = columns[lane == 'pruv']
            if got != want:
                mismatches.append((lane, fixture[:200], want[:180], got[:180]))
    return mismatches


def mutants(compiler, backend, work, judged):
    source = ROOT.read_text(encoding='utf-8')
    failed = False
    for name, original, replacement in MUTANTS:
        assert source.count(original) == 1, name
        fixture = work / f'{backend}_{name}'
        fixture.mkdir()
        root = fixture / ROOT.name
        root.write_text(source.replace(original, replacement), encoding='utf-8')
        (fixture / 'pruv.json').write_bytes((HERE / 'pruv.json').read_bytes())
        exe, error = build(work, f'build_{fixture.name}', compiler, backend, root)
        if error:
            rejected = isinstance(error, list) and all(e.get('stage') == 'verify' for e in error)
            status = 'rejected by verifier' if rejected else f'build failed: {error}'
            failed |= not rejected
        else:
            mismatches = differences(exe, judged, ('pruv',), 2)
            status = f'detected ({len(mismatches)} cases)' if mismatches else 'SURVIVED'
            failed |= not mismatches
        print(f'rs/{backend} mutant {name}: {status}', flush=True)
    return failed


def check(args, work):
    os.environ['TMPDIR'] = str(work)
    judged = judge(args, work) if args.only != 'perf' else None
    if args.only == 'hand':
        exe, _ = build(work, 'hand')
        mismatches = differences(exe, judged, ('hand',), 1)
        print(f'hand: {len(mismatches)} unexplained differences', *mismatches[:8], sep='\n')
        return bool(mismatches)

    spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    compiler, _ = common.configure(work)
    failed = False
    for backend in BACKENDS:
        try:
            exe, error = build(work, backend, compiler, backend)
            if error:
                raise RuntimeError(error)
            if args.only in (None, 'cases'):
                mismatches = differences(exe, judged, ('hand', 'pruv'), 2)
                print(f'rs/{backend}: {len(mismatches)} unexplained differences',
                      *mismatches[:8], sep='\n', flush=True)
                failed |= bool(mismatches)
            if args.only in (None, 'mutants'):
                failed |= mutants(compiler, backend, work, judged)
            if args.only in (None, 'perf'):
                for cell in CELLS:
                    rows = run([exe, 'perf', str(args.rounds), cell]).splitlines()
                    hand, pruv = map(statistics.median, zip(*(map(float, row.split()) for row in rows)))
                    print(f'rs/{backend} smoke {cell}: {hand:.1f} hand, {pruv:.1f} Pruv ns/call '
                          f'({pruv / hand:.2f}x)', flush=True)
        except (RuntimeError, subprocess.SubprocessError) as error:
            print(f'rs/{backend}: {getattr(error, "stderr", None) or error}', file=sys.stderr)
            failed = True
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=('hand', 'cases', 'mutants', 'perf'))
    parser.add_argument('--lair-copy', type=Path, help=f'directory containing {SOURCE} at {COMMIT}')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=1000)
    parser.add_argument('--rounds', type=int, default=4)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error('--rounds must be positive and --random must be nonnegative')
    functions = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    assert functions.findall(ROOT.read_text()) == functions.findall(HAND.read_text())
    try:
        with tempfile.TemporaryDirectory(prefix='work-', dir=HERE) as work:
            return check(args, Path(work))
    except (RuntimeError, subprocess.SubprocessError) as error:
        print(getattr(error, 'stderr', None) or error, file=sys.stderr)
        return 1


if __name__ == '__main__':
    sys.exit(main())
