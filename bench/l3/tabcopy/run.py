"""LMAP-B / LMAP-O differential cases, mutants, structure and smoke benchmarks."""
import argparse
import hashlib
import importlib.util
import itertools
import json
import os
from pathlib import Path
import random
import re
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand/tabcopy.rs'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
COMMIT = '8bd72631'
SOURCE = 'src/desktop/browser/tab-copy.ts'
FILES = {
    SOURCE: '3a1d273d405ffe6c68a2daf58c5c61133d0d5a46d70830ac516d8ab104479af8',
    'src/desktop/browser/read-limits.ts': 'aa1cb18d652adc4bbcb382dd651ff90146b2aefe5a299cb5e2b8199ec18fefef',
    'src/shared/session-run.ts': 'e8e982eda4eabe3b2d8f01847e929f7af4c0f3a30b64a55bf7ee29aedce8de20',
    'src/shared/no-folder-names.ts': 'a0468e5a567f10d5a5aba9b71ca4ff9c304fb6f913196d4af456834ae8cc0683',
}
RANGES = [(77, 86), (111, 119), (152, 156), (159, 175), (186, 186),
          (192, 192), (196, 206), (212, 220), (222, 227), (229, 256)]


def command(args, timeout=180):
    p = subprocess.run([str(arg) for arg in args], text=True, capture_output=True, timeout=timeout)
    if p.returncode:
        raise RuntimeError(f'{args[0]} exited {p.returncode}\n{p.stdout[-4000:]}\n{p.stderr[-4000:]}')
    return p.stdout


def lair_copy(work, supplied):
    dst = work / 'lair'
    for name, digest in FILES.items():
        if supplied:
            data = (supplied / name).read_bytes()
        else:
            data = subprocess.check_output(['git', '-C', LAIR, 'show', f'{COMMIT}:{name}'])
        if hashlib.sha256(data).hexdigest() != digest:
            raise RuntimeError(f'{name} differs from Lair {COMMIT}')
        path = dst / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    cuts = json.loads(judge(dst, '-', '--print-cuts'))
    lines = (dst / SOURCE).read_text().split('\n')
    if len(cuts) != len(RANGES):
        raise RuntimeError('unexpected number of judge cuts')
    for cut, (start, end) in zip(cuts, RANGES):
        if cut.split('\n') != lines[start - 1:end]:
            raise RuntimeError(f'judge cut differs at {SOURCE}:{start}')
    print(f'cuts: {len(cuts)} line-checked pieces from Lair {COMMIT}', flush=True)
    return dst


def judge(src, cases, *args):
    return command(['node', HERE / 'judge.mjs', src, cases, *args])


def generate(seed, random_count):
    r = random.Random(seed)
    cases = [['K']]
    cases += [['B', lines, cut] for lines in ([], [''], ['', '한', '', '�', ''], ['�\n'], ['a', 'b'])
              for cut in (False, True)]
    for size in (65535, 65536, 65537):
        for tail in ('é', '한', '🙂', '�', '��', '�é', '�🙂', '\0'):
            cases.append(['B', ['x' * (size - len(tail.encode())) + tail], False])
    for remaining in (0, 1, 2, 3, 4, 5, 6):
        prefix = 'x' * (65536 - 3 - remaining) + '�'
        for suffix in ('z', '�é', '🙂', '��x', '�\n'):
            cases += [['B', [prefix, '', suffix], False], ['B', [prefix + suffix, 'tail'], True]]
    cases += [['B', ['�' * 22000], False]]
    paths = ['', '/', r'\\', '/normal/', 'no-folder-chats', '/no-folder-cwd',
             r'C:\한\no-folder-chats\\s/', '/no-folder-chats//no-folder-cwd\\',
             '/no-folder-chats/x/y/', '/no-folder-cwd/child']
    for path, opt in itertools.product(paths, (-1, 0, 1)):
        cases += [['P', path, opt, pool] for pool in ([], ['other', path.rstrip('/\\') + '\\/'])]
    cases += [['A', closed, owner, project] for closed, owner, project
              in itertools.product(range(2), ('', 's', 'other'), range(2))]
    for kind, n in [('E', 3), ('V', 6), ('U', 2)]:
        cases += [[kind, *bits] for bits in itertools.product(range(2), repeat=n)]
    cases += [['G', attempt, done] for attempt, done in itertools.product((-1, 0, 1, 2, 3), range(2))]
    cases += [['T', mode, cut, body, *['한', 'tab', 'usable', 'readonly', 'url', 'page', 'at',
                                       'note', 'empty', 'cut']]
              for mode, cut, body in itertools.product(range(2), range(2), ('', '�\n\nbody'))]
    for n, m in itertools.product((31, 32, 33), (49, 50, 51)):
        entries = [f'a{i}' for i in range(n)]
        sessions = [f's{i}' for i in range(m)]
        cases += [['M', aid, entries, sessions[2], sessions] for aid in (entries[0], entries[-1], 'new')]
        cases += [['M', 'new', [], 'new', sessions], ['D', entries, entries[::2]], ['D', entries, []]]
    cases += [['D', [], []], ['D', ['a', 'b'], ['a', 'b', 'b', 'other']]]
    steps = [[f'a{i}', 'focus'] for i in range(33)] + [['a1', 'focus']]
    steps += [[f'a{i}', f's{i}'] for i in range(49)] + [['a2', 'focus'], ['a50', 's50'], ['a51', 's51']]
    steps += [[f'a{r.randrange(60)}', r.choice(['focus'] + [f's{i}' for i in range(55)])] for _ in range(250)]
    cases += [['R', steps], ['R', [['a', ''], ['b', ''], ['a', ''], ['', '']]]]
    cases += [['I', flags, hashed] for flags, hashed in itertools.product(range(256), (0, 4, 5, 6))]
    cases += [['S', i] for i in range(4)]
    for n in (0, 1, 15, 16, 17, 25):
        cases += [['C', [1] * n, [i % 4 for i in range(n)]],
                  ['C', ([0, 3, 9, 1] * n)[:n], [1] * n]]
    words = ('', 'a', '한', '🙂', '�', '\n', '\0')
    for i in range(random_count):
        n = r.randrange(25)
        kind = i % 4
        if kind == 0:
            scale = r.choice((10, 150, 65510))
            cases.append(['B', [r.choice(words) * r.randrange(scale) for _ in range(r.randrange(1, 8))], bool(i % 3)])
        elif kind == 1:
            cases.append(['C', [r.choice((1, 1, 1, 0, r.randrange(256))) for _ in range(n)],
                          [r.randrange(4) for _ in range(n)]])
        elif kind == 2:
            path = r.choice(paths)
            cases.append(['P', path, r.randrange(-1, 2), r.choices(paths, k=r.randrange(8))])
        else:
            cases.append(['D', list(map(str, range(n))), [str(r.randrange(30)) for _ in range(n)]])
    return cases


def structure():
    names = r'^(?:pub )?fn (\w+)'
    def shape(path):
        source = path.read_text()
        blocks = re.split(r'(?=^(?:pub )?fn )', source, flags=re.M)[1:]
        return {re.match(names, block)[1]: tuple(
            len(re.findall(pattern, re.sub(r'//[^\n]*', '', block)))
            for pattern in (r'\bwhile\b', r'\bif\b', r'String::with_capacity\(|string_with_capacity\(',
                            r'Vec::with_capacity\(|vec_new::'))
                for block in blocks}

    hand, pruv = shape(HAND), shape(ROOT)
    mismatches = [name for name in hand.keys() & pruv.keys() if hand[name] != pruv[name]]
    if list(hand) != list(pruv) or mismatches:
        raise RuntimeError(f'structure mismatch: {mismatches}, functions {list(hand)} / {list(pruv)}')
    print(f'structure: {len(hand)} functions in order, matching loop, branch and builder counts')


def build(g, work, backend, tag, src):
    dest = work / tag
    dest.mkdir()
    compiled = g.compile_pruv('rs', str(src), str(dest), backend,
                              ['--manifest', str(src.with_name('pruv.json'))], wall=180)
    if compiled['rc']:
        return None, compiled
    extra = []
    if compiled['ll']:
        extra, error = g.build_llvm_objects(compiled['ll'], 'tabcopy', str(dest))
        extra += ['--cfg', 'tabcopy_llvm']
        if error:
            raise RuntimeError(error)
    harness = dest / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', compiled['rs']).replace('@HAND@', str(HAND)))
    exe = dest / 'runner'
    command([g.RUSTC, '-O', '--edition', '2021', harness, '-o', exe, *extra])
    return exe, None


def judged(work, args):
    cases = generate(args.seed, args.random)
    path = work / 'cases.json'
    path.write_text(json.dumps(cases))
    lair = lair_copy(work, args.lair_copy)
    rows = [line.split('\t') for line in judge(lair, path).splitlines()]
    if len(rows) != len(cases) or any(ts != spec for ts, spec, _ in rows):
        raise RuntimeError('unexpected Lair/spec divergence')
    inputs = work / 'cases.txt'
    inputs.write_text('\n'.join(row[2] for row in rows) + '\n')
    return cases, rows, lair, path, inputs


def compare(exe, batch, only_pruv=False):
    cases, rows, _, _, inputs = batch
    output = [line.split('\t') for line in command([exe, 'cases', inputs]).splitlines()]
    if len(output) != len(rows) or any(len(lanes) != 2 for lanes in output):
        raise RuntimeError('missing hand/Pruv case results')
    diffs = [(i, cases[i][0], lane, value, want)
             for i, (lanes, (_, want, _)) in enumerate(zip(output, rows))
             for lane, value in zip(('hand', 'pruv'), lanes)
             if (not only_pruv or lane == 'pruv') and value != want]
    return diffs, output


MUTANTS = [
    ('replacement_byte', 'bytes[end - 1] == 189', 'bytes[end - 1] == 188'),
    ('header', 'move out, "# "', 'move out, "! "'),
    ('hash_budget', 'return 5;', 'return 6;'),
]


def mutants(g, work, batch):
    failed = False
    source = ROOT.read_text()
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f'mutant edit must match once: {name}')
        src = work / name / 'root.pruv'
        src.parent.mkdir()
        src.write_text(source.replace(old, new))
        src.with_name('pruv.json').write_bytes(ROOT.with_name('pruv.json').read_bytes())
        exe, error = build(g, work, 'rust', f'mut_{name}', src)
        if error:
            diagnostics = error['errors']
            codes = [e.get('code', '') for e in diagnostics]
            killed = bool(codes) and all(e.get('stage') == 'verify' and 'unknown' not in code
                                         for e, code in zip(diagnostics, codes))
            status = f'proof rejected {codes}' if killed else f'build failed {error}'
        else:
            diffs, _ = compare(exe, batch, only_pruv=True)
            killed = bool(diffs)
            status = f'judge detected {len(diffs)} differences' if killed else 'SURVIVED'
        print(f'mutant {name}: {status}', flush=True)
        failed |= not killed
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
    parser.add_argument('--lair-copy', type=Path)
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=400)
    parser.add_argument('--rounds', type=int, default=7)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error('--rounds must be positive and --random nonnegative')
    if args.only in (None, 'structure'):
        structure()
    if args.only == 'structure':
        return False

    spec = importlib.util.spec_from_file_location('tabcopy_common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    with tempfile.TemporaryDirectory(prefix='work-', dir=HERE) as temp:
        work = Path(temp)
        os.environ['TMPDIR'] = temp
        batch = judged(work, args) if args.only != 'perf' else None
        g, _ = common.configure(work)
        failed = False
        if args.only != 'mutants':
            for compiler, backend in common.PAIRS:
                key = f'{compiler}/{backend}'
                try:
                    exe, err = build(g, work, backend, backend, ROOT)
                    if err:
                        raise RuntimeError(err)
                    if args.only != 'perf':
                        diffs, output = compare(exe, batch)
                        print(f'{key}: {len(output)} cases, {len(diffs)} unexplained differences', flush=True)
                        for i, kind, lane, got, want in diffs[:8]:
                            print(f'  {i} {kind} {lane}: {got[:120]} != {want[:120]}')
                        failed |= bool(diffs)
                        replay = work / 'replay.json'
                        replay.write_text(json.dumps([out if case[0] == 'R' else []
                                                       for case, out in zip(batch[0], output)]))
                        judge(batch[2], batch[3], replay)
                        print(f'{key}: remember shadow table order matches Lair')
                    if args.only in (None, 'perf'):
                        print(f'{key} ' + command([exe, 'perf', args.rounds]).strip().replace('\n', f'\n{key} '))
                except (RuntimeError, OSError, subprocess.SubprocessError) as exc:
                    print(f'{key}: {exc}', file=sys.stderr, flush=True)
                    failed = True
        if args.only in (None, 'mutants'):
            failed |= mutants(g, work, batch)
        return failed


if __name__ == '__main__':
    sys.exit(int(main()))
