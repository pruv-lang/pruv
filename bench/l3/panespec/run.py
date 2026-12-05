"""Compare panespec against the pinned Lair oracle and run performance smoke cells."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import random
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
LAIR = Path('/Users/spica4345/Projects/lair')
COMMIT = '85998d42'
SOURCES = ('src/renderer/pane-layout-spec.ts', 'src/renderer/pane-tree.ts', 'src/shared/session-run.ts')
ROOT = HERE / 'root.pruv'
MANIFEST = HERE / 'pruv.json'
HAND = HERE / 'hand/panespec.rs'
MUTANTS = (
    ('space', 'return byte == 32 || (9 <= byte && byte <= 13);',
     'return byte == 32 || (9 <= byte && byte <= 12);'),
    ('share-zero', '1 <= share && share < saturation()', '0 <= share && share < saturation()'),
    ('duplicate', '(seen & bit) != 0', '(seen & bit) < 0'),
    ('max', 'if leaves > 16', 'if leaves > 17'),
    ('ratio', 'let lo: i64 = 499 * q', 'let lo: i64 = 498 * q'),
    ('one-child', 'missing(vec_get::<i64>(children, group)) > 0', 'missing(vec_get::<i64>(children, group)) > 1'),
)

spec = importlib.util.spec_from_file_location('common', HERE.parent / 'supervisor/common.py')
common = importlib.util.module_from_spec(spec)
spec.loader.exec_module(common)


def command(args, timeout=120):
    p = subprocess.run([str(a) for a in args], capture_output=True, text=True,
                       encoding='utf-8', timeout=timeout)
    if p.returncode:
        raise RuntimeError(f'{args[0]} exit {p.returncode}\n{p.stdout}{p.stderr}')
    return p.stdout


def generate(seed, count):
    cases = []

    def add(text, count=0, expected=None, kd=None, lair=None, code=None):
        cases.append(dict(text=text, count=count, expected=expected, kd=kd, lair=lair, code=code))

    def group(parts):
        return 'h[' + ','.join(parts) + ']'

    numbered16 = list(map(str, range(1, 17)))
    for text, panes, code in [
        ('', 0, 1), ('+', 0, 0), ('1', 0, 2), ('+', 1, 2), ('01', 1, 0),
        ('0', 1, 2), ('9007199254740992', 1, 2), ('9' * 500, 1, 2),
        ('h[1,2]', 2, 0), ('v[h[1,+],2]', 2, 0), ('h[1,1]', 2, 2),
        ('h[2,1]', 2, 0), ('v[2:+,2:1]', 1, 0), ('h[0:+,1:+]', 0, 1),
        ('h[0000000000000001:+,01:+]', 0, 0), ('h[1:+,+]', 0, 1), ('h[+,1:+]', 0, 1),
        ('h[+]', 0, 1), ('h[]', 0, 1), ('h[+,+,]', 0, 1), ('h[+,+] junk', 0, 1),
        ('h[+,+', 0, 1), ('h[1 2,+]', 1, 1), ('h[-1,+]', 1, 1),
        ('h[١,+]', 1, 1), ('h[1,🚀]', 1, 1), ('h[1:\x00,+]', 0, 1),
        ('h[9007199254740991:+,9007199254740991:+]', 0, 0),
        ('h[9007199254740992:+,9007199254740992:+]', 0, 1),
        ('h[9007199254740993:+,1:+]', 0, 1),
        ('h[1:+,999:+]', 0, 4), ('h[999:+,1:+]', 0, 4),
        ('h[499:+,9501:+]', 0, 0), ('h[9501:+,499:+]', 0, 0),
        ('h[498:+,9502:+]', 0, 4), ('h[9502:+,498:+]', 0, 4),
        ('h[1:+,1:+,300:+]', 0, 4), ('h[1:h[99:+,1:+],1:+]', 0, 4),
        ('h[1:2,999:+]', 1, 2), (group(numbered16), 16, 0),
        (group(numbered16 + ['+']), 16, 3), (group(['+'] * 16), 0, 0),
        (group(['+'] * 17), 0, 3), (group(['1'] + ['+'] * 16), 0, 2),
        (group(['999:+'] + ['1:+'] * 16), 0, 3),
        (group(['999:1'] + ['1:+'] * 16), 0, 2),
        (group(['0:1'] + ['1:+'] * 16), 0, 1),
    ]:
        add(text, panes, code=code)

    for space in (' ', '\t', '\n', '\v', '\f', '\r', ' \t\n\v\f\r'):
        add(space + space.join(('h', '[', '01', ':', '+', ',', '1', ':', '1', ']')) + space, 1)
        add(space + space.join(('h', '[', '1', ',', '+', ']')) + space, 1)
        add(space, expected=[1])

    plus = [0, 1, 0, 0, 0]
    for space in ('\u00a0', '\u2028', '\u3000', '\ufeff'):
        add(space + '+' + space, expected=[1], kd='KD-1', lair=plus)
    add('h[473065196096806:+,9007199254740991:+]', expected=[4],
        kd='KD-2', lair=[0, 2, 0, 0, 2, 1, 0, 473065196096806, 0, 1, 0, 9007199254740991, 0])
    add('h[9007199254740990:+,473065196096807:+]',
        expected=[0, 2, 0, 0, 2, 1, 0, 9007199254740990, 0, 1, 0, 473065196096807, 0],
        kd='KD-2', lair=[4])
    add('h[' * 15 + '+' + ',+]' * 15, code=0)
    depth = 12000
    add('h[' * depth + '+' + ',+]' * depth, expected=[3], kd='KD-3', lair='RangeError')
    add('v[' * depth + '+', expected=[1], kd='KD-3', lair='RangeError')

    rng = random.Random(seed)
    spaces = ('', '', ' ', '\t', '\r\n', '\v', '\f')

    def render(leaves):
        if len(leaves) == 1:
            leaf = leaves[0]
            return ('0' * rng.randrange(4) + leaf) if leaf != '+' else leaf
        cuts = [0] + sorted(rng.sample(range(1, len(leaves)), rng.randint(1, min(4, len(leaves) - 1)))) + [len(leaves)]
        items = [render(leaves[a:b]) for a, b in zip(cuts, cuts[1:])]
        if rng.randrange(2):
            share = str(rng.choice((1, 2, 100, 9007199254740991)))
            items = [share + rng.choice(spaces) + ':' + rng.choice(spaces) + item for item in items]
        comma = rng.choice(spaces) + ',' + rng.choice(spaces)
        return (rng.choice('hv') + rng.choice(spaces) + '[' + rng.choice(spaces)
                + comma.join(items) + rng.choice(spaces) + ']')

    for index in range(count):
        panes = rng.randrange(17)
        leaves = list(map(str, range(1, panes + 1)))
        leaves += ['+'] * rng.randint(int(panes == 0), 16 - panes)
        rng.shuffle(leaves)
        text = rng.choice(spaces) + render(leaves) + rng.choice(spaces)
        if index % 2:
            for _ in range(rng.randint(1, 4)):
                pos = rng.randrange(len(text) + 1)
                text = text[:pos] + rng.choice(('', '+', 'h', ':', '0', '17', '?', 'é', ']')) + text[pos + rng.randrange(2):]
            if rng.randrange(3) == 0:
                panes = rng.randrange(17)
        add(text, panes, code=0 if index % 2 == 0 else None)
    return cases


def judge(work, args):
    copy = work / 'lair'
    for path in SOURCES:
        source = ((Path(args.lair_copy) / path).read_text(encoding='utf-8') if args.lair_copy
                  else command(['git', '-C', LAIR, 'show', f'{COMMIT}:{path}']))
        destination = copy / path
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.write_text(source, encoding='utf-8')
    cases = generate(args.seed, args.random)
    inputs = work / 'cases.json'
    inputs.write_text(json.dumps(cases), encoding='utf-8')
    rows = [line.split('\t', 1) for line in command(['node', HERE / 'judge.mjs', copy, inputs]).splitlines()]
    assert len(rows) == len(cases)
    path = work / 'cases.txt'
    path.write_text(''.join(wire + '\n' for _, wire in rows), encoding='utf-8')
    print(f'Lair {COMMIT}: {len(cases)} cases, {sum(case["kd"] is not None for case in cases)} specified differences', flush=True)
    return cases, [want for want, _ in rows], path


def build(g, dest, backend=None, root=ROOT, *, verify=True):
    dest.mkdir()
    extra = []
    outimpl = ''
    solution = 'use hand as sol;'
    if backend:
        flags = ['--manifest', str(root.with_name('pruv.json'))]
        if verify:
            flags += ['--proof-cache', str(Path(os.environ['TMPDIR']) / 'proof-cache')]
        else:
            flags += ['--no-verify']
        compiled = g.compile_pruv('rs', str(root), str(dest), backend, flags)
        if compiled['rc']:
            return None, compiled['errors'] or compiled['stderr']
        solution = f'#[path = {json.dumps(compiled["rs"], ensure_ascii=False)}]\nmod sol;'
        if compiled['ll']:
            extra, error = g.build_llvm_objects(compiled['ll'], 'panespec', str(dest))
            if error:
                raise RuntimeError(error)
            outimpl = 'impl Output for sol::pruv_owned::PruvOwned<i64> { fn values(&self) -> &[i64] { self.as_slice() } }'
    harness = (HERE / 'harness.rs').read_text(encoding='utf-8')
    harness = (harness.replace('"@HAND@"', json.dumps(str(HAND), ensure_ascii=False))
              .replace('@SOLUTION@', solution).replace('@OUTIMPL@', outimpl))
    main = dest / 'main.rs'
    main.write_text(harness, encoding='utf-8')
    exe = dest / 'runner'
    command([g.RUSTC, '-O', '--edition', '2021', main, '-o', exe, *extra])
    return exe, None


def compare(exe, judged, label, lanes):
    cases, expected, path = judged
    rows = [line.split('\t') for line in command([exe, 'cases', path]).splitlines()]
    assert len(rows) == len(cases)
    differences = 0
    for case, want, row in zip(cases, expected, rows):
        assert len(row) == 2
        for lane in lanes:
            if row[lane] != want:
                differences += 1
                if differences <= 3:
                    print(f'{label} {"hand" if lane == 0 else "Pruv"} {str(case)[:300]}: expected {want}, got {row[lane]}')
    print(f'{label}: {len(cases)} cases, {differences} differences')
    return differences


def mutants(g, work, judged, backend):
    work.mkdir()
    source = ROOT.read_text(encoding='utf-8')
    survivors = 0
    build_failures = 0
    for name, original, replacement in MUTANTS:
        assert source.count(original) == 1, name
        dest = work / name
        dest.mkdir()
        root = dest / 'root.pruv'
        root.write_text(source.replace(original, replacement, 1), encoding='utf-8')
        (dest / 'pruv.json').write_bytes(MANIFEST.read_bytes())
        # Test the oracle's sensitivity to every mutation after verifying the baseline.
        exe, error = build(g, dest / 'build', backend, root, verify=False)
        if error:
            print(f'{name}: build failed {error}')
            build_failures += 1
            continue
        detected = compare(exe, judged, name, (1,))
        print(f'{name}: {"killed by cases" if detected else "SURVIVED"}')
        survivors += not detected
    print(f'rs/{backend}: {len(MUTANTS)} mutants, {survivors} survivors, {build_failures} build failures')
    return survivors + build_failures


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', help=f'folder holding the three pinned src files from {COMMIT}')
    parser.add_argument('--only', choices=('cases', 'hand', 'mutants', 'perf'))
    parser.add_argument('--smoke', action='store_const', const='perf', dest='only',
                        help='run only performance smoke cells')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=4000)
    parser.add_argument('--rounds', type=int, default=3)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error('rounds must be positive and random must be non-negative')

    names = r'^(?:pub )?fn (\w+)'
    assert re.findall(names, ROOT.read_text(), re.M) == re.findall(names, HAND.read_text(), re.M)
    with TemporaryDirectory(prefix='.panespec-', dir=HERE) as directory:
        work = Path(directory)
        if args.only == 'hand':
            spec = importlib.util.spec_from_file_location('g2', HERE.parents[1] / 'g2/run.py')
            g = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(g)
            os.environ['TMPDIR'] = str(work)
        else:
            g, _ = common.configure(work)
        judged = judge(work, args) if args.only != 'perf' else None
        failed = False
        if args.only in (None, 'hand', 'cases'):
            hand, _ = build(g, work / 'hand')
            failed |= bool(compare(hand, judged, 'hand/Node', (0,)))
        if args.only == 'hand':
            return failed

        for _, backend in common.PAIRS:
            try:
                exe, error = build(g, work / backend, backend)
                if error:
                    print(f'rs/{backend}: compile/verify failed: {error}')
                    if args.only in (None, 'mutants'):
                        print(f'rs/{backend}: 0/{len(MUTANTS)} mutants evaluated')
                    failed = True
                    continue
                if args.only in (None, 'cases', 'mutants'):
                    failed |= bool(compare(exe, judged, f'rs/{backend}', (0, 1)))
                if args.only in (None, 'mutants'):
                    failed |= bool(mutants(g, work / (backend + '-mutants'), judged, backend))
                if args.only in (None, 'perf'):
                    print(f'rs/{backend}\n' + command([exe, 'perf', args.rounds]), end='')
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as e:
                print(f'rs/{backend}: {e}')
                failed = True
        return failed


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as e:
        sys.exit(str(e))
