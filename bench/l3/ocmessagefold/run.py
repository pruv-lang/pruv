#!/usr/bin/env python3
"""Compare OpenCode message-fold ports with the pinned Lair source."""
import argparse
import importlib.util
import os
from pathlib import Path
import random
import re
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand/ocmessagefold.rs'
MANIFEST = HERE / 'pruv.json'
COMMIT = '8bd72631'
spec = importlib.util.spec_from_file_location('common', HERE.parent / 'supervisor/common.py')
common = importlib.util.module_from_spec(spec)
spec.loader.exec_module(common)

SPACES = '\t\n\v\f\r \u00a0\u1680\u2028\u2029\u202f\u205f\u3000\ufeff' + ''.join(map(chr, range(0x2000, 0x200b)))
NEAR = '\u0085\u180e\u200b\u2060\ufefe\u3001\u00a1\u1681\u2027\u202a\u205e\u2081\b\x0e\x1f\x7f\0'
LIMIT = 9007199254740991


def hex_text(value):
    return '!' if value is None else value.encode('utf-8').hex() or '-'


def rows(values):
    return ','.join(':'.join(map(str, fields)) for fields in values) or '-'


def parts(values):
    return rows((kind, hex_text(body), syn, ignored) for kind, body, syn, ignored in values)


def fold(messages, values):
    return 'F ' + rows((role, summary, hex_text(provider), hex_text(model), end)
                       for role, summary, provider, model, end in messages) + ' ' + parts(values)


def gen_cases(seed, count):
    rng = random.Random(seed)
    yield 'W'
    for updated, now in [(0, 0), (-1, LIMIT), (-9223372036854775808, LIMIT), (1, 0),
                         (1, 120000), (1, 120001), (1, 120002), (LIMIT, LIMIT), (LIMIT, 0),
                         (LIMIT - 119999, LIMIT), (LIMIT - 120000, LIMIT)]:
        yield f'O {updated} {now}'
    for folder in ('', '/', '////', '\\', '\\\\', '/\\/\\', 'C:/Dir\\한//\\', '//HOST/Share/', '/a\\/',
                   'C:////', '/Σ/ΟΣ/İ//', '/😀//', 'a/\n', 'a/\n//'):
        for win in (0, 1):
            yield f'K {win} {hex_text(folder)}'
    for prefix in ('New session - ', 'Child session - '):
        for size in range(len(prefix) + 1):
            yield 'C ' + hex_text(prefix[:size])
        yield 'C ' + hex_text(prefix + 'default')
        yield 'C ' + hex_text(' ' + prefix + 'default')
    for title in (None, '', 'x', 'A' * 120, 'A' * 121, 'a' * 119 + '😀z', 'a' * 118 + '😀z',
                  'a' * 119 + ' 😀', SPACES, ' ' + SPACES + '세션\t 제목  '):
        yield 'C ' + hex_text(title)
    for body in ['', SPACES, *SPACES, *NEAR]:
        yield 'B ' + hex_text(body)
        yield 'B ' + hex_text(SPACES + body + SPACES)
        for skip in (0, 1):
            yield f'T {skip} 0 1 {parts([(1, body, 0, 0)])}'
    values = [(1, 'a', 0, 0), (2, 'tool', 0, 0), (1, 's', 1, 0), (1, 'i', 0, 1),
              (1, 'b', 2, 2), (1, None, 0, 0), (0, 'other', 0, 0), (1, '\ufeff', 0, 0), (1, 'c', 0, 0)]
    for skip in (0, 1):
        for lo, hi in [(0, 0), (0, 1), (1, 1), (1, 2), (2, 4), (3, 6), (0, len(values))]:
            yield f'T {skip} {lo} {hi} {parts(values)}'
    yield fold([], [])
    yield fold([(2, 0, 'p', 'm', 0)], [])
    # Summary, empty metadata, other roles, marked prompt, closed model update and clamped offsets.
    yield fold([(2, 0, 'p', 'old', -1), (1, 0, '', '', 1), (0, 0, '', '', 1),
                (2, 1, 'p', 'summary', 1), (2, 0, '', 'm', 2),
                (2, 2, 'p', None, 4), (1, 0, '', '', 3), (1, 0, '', '', 5),
                (2, 0, 'p', '', 6), (1, 0, '', '', 8), (2, 0, 'p', 'closed', 100),
                (2, 1, 'p', 'ignored', 100)], values)
    yield fold([(1, 0, '', '', 1), (2, 0, 'p', 'm', 4), (2, 0, 'p', 'm', 4)],
               [(1, 'prompt', 0, 0), (2, '', 1, 1), (2, '', 0, 0), (1, 'answer', 1, 1)])

    pool = SPACES + NEAR + 'abcXYZ/\\ éΣİ한😀'
    def sample():
        return ''.join(rng.choices(pool, k=rng.randrange(32)))

    for i in range(count):
        mode = i % 6
        if mode == 0:
            yield f'O {rng.choice([0, -1, rng.randrange(1, LIMIT)])} {rng.randrange(LIMIT + 1)}'
        elif mode == 1:
            folder = sample() + rng.choice(["", "/\\//", "////"])
            yield f'K {rng.randrange(2)} {hex_text(folder)}'
        elif mode == 2:
            yield 'C ' + hex_text(rng.choice(['', '', 'New session - ', 'Child session - ']) + sample() * rng.randrange(12))
        elif mode == 3:
            yield 'B ' + hex_text(rng.choice([sample(), ''.join(rng.choices(SPACES, k=rng.randrange(32)))]))
        else:
            batch = [(rng.randrange(3), rng.choice([sample(), '', None, SPACES]), rng.randrange(3), rng.randrange(3))
                     for _ in range(rng.randrange(20))]
            if mode == 4:
                lo, hi = sorted(rng.choices(range(len(batch) + 1), k=2))
                yield f'T {rng.randrange(2)} {lo} {hi} {parts(batch)}'
            else:
                ends = sorted(rng.choices(range(len(batch) + 1), k=rng.randrange(14)))
                if ends and rng.randrange(4) == 0:
                    ends[rng.randrange(len(ends))] = rng.choice([-4, len(batch) + 5])
                yield fold([(rng.randrange(3), rng.randrange(3), rng.choice(['p', '', None]),
                             rng.choice(['m', '', None]), end) for end in ends], batch)


def command(args, timeout=300):
    return subprocess.run(args, capture_output=True, text=True, timeout=timeout)


def source_tree(path):
    if path:
        return Path(path).resolve()
    for source in (WORK / 'lair-copy', HERE.parents[2] / 'work/lair-copy'):
        if source.is_dir():
            return source
    repo = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
    dst = WORK / 'pinned'
    for file in ('opencode.ts', 'tail.ts'):
        relative = f'src/backend/engine-import/{file}'
        p = subprocess.run(['git', '-C', str(repo), 'show', f'{COMMIT}:{relative}'], capture_output=True, check=True)
        out = dst / relative
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_bytes(p.stdout)
    return dst


def judge(args):
    cases = list(gen_cases(args.seed, args.random))
    raw = WORK / 'cases.txt'
    raw.write_text('\n'.join(cases) + '\n', encoding='utf-8')
    process = command(['node', HERE / 'judge.mjs', source_tree(args.lair_copy), raw])
    if process.returncode:
        raise RuntimeError(process.stderr)
    outputs = process.stdout.splitlines()
    if len(outputs) != len(cases):
        raise RuntimeError('judge output count differs from case count')
    host = WORK / 'host.txt'
    expected = []
    with host.open('w', encoding='utf-8') as file:
        for case, line in zip(cases, outputs):
            result, tab, lower = line.partition('\t')
            if tab:
                case += ' ' + lower
            file.write(case + '\n')
            expected.append(result)
    print(f'judge: {len(cases)} cases from Lair {COMMIT}')
    return cases, host, expected


def build(compiler, backend, directory, root=ROOT):
    directory.mkdir(parents=True, exist_ok=True)
    manifest = MANIFEST
    if root != ROOT:
        manifest = root.with_name('pruv.json')
        manifest.write_bytes(MANIFEST.read_bytes())
    sol = compiler.compile_pruv('rs', str(root), str(directory), backend, ['--manifest', str(manifest)])
    if sol['rc']:
        diagnostics = sol['errors']
        if diagnostics and all(error.get('code') and not error.get('code', '').startswith('internal')
                               for error in diagnostics):
            return None, diagnostics
        raise RuntimeError(sol['stderr'] or diagnostics)
    extra = []
    implementation = ''
    if sol['ll']:
        extra, error = compiler.build_llvm_objects(sol['ll'], 'ocmessagefold', str(directory))
        if error:
            raise RuntimeError(error)
        implementation = 'impl Bytes for sol::pruv_owned::PruvOwned<u8> { fn bytes(&self) -> &[u8] { self.as_slice() } }'
    harness = directory / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs'])
                       .replace('@HAND@', str(HAND)).replace('@OUTIMPL@', implementation))
    binary = directory / 'runner'
    p = command([compiler.RUSTC, '-O', '--edition', '2021', harness, '-o', binary, *extra])
    if p.returncode:
        raise RuntimeError(p.stderr)
    return binary, None


def compare(binary, judged, mutant=False):
    cases, host, expected = judged
    p = command([binary, 'cases', host])
    if p.returncode:
        if mutant:
            return [('pruv', 'runner failed', '', p.stderr[-500:])]
        raise RuntimeError(p.stderr)
    outputs = p.stdout.splitlines()
    if len(outputs) != len(cases):
        raise RuntimeError('harness output count differs from case count')
    differences = []
    for case, line, want in zip(cases, outputs, expected):
        hand, pruv = line.split('\t')
        if not mutant and hand != want:
            differences.append(('hand', case[:120], want[:120], hand[:120]))
        if pruv != want:
            differences.append(('pruv', case[:120], want[:120], pruv[:120]))
    return differences


MUTANTS = [
    ('window', 'return 120000;', 'return 119999;'),
    ('open_edge', 'now - updated_ms < open_window_ms()', 'now - updated_ms <= open_window_ms()'),
    ('folder_empty', 'return string_from(subview(folder, 0, end));', 'return string_new();'),
    ('folder_slash', 'out = string_push_char(move out, 92);', 'out = string_push_char(move out, 47);'),
    ('title_empty', 'return one_line(title, 120);', 'return string_new();'),
    ('title_prefix', '"Child session - "', '"Child session -"'),
    ('nbsp', 's[i + 1] == 160 {', 's[i + 1] == 161 {'),
    ('ignore_marks', 'skip_marked && (synthetic[i] == 1 || ignored[i] == 1)', 'skip_marked && synthetic[i] == 1'),
    ('join_gap', 'move out, "\\n\\n"); }', 'move out, "  "); }'),
    ('text_empty', 'out = string_push_str(move out, text);', 'out = string_push_str(move out, "");'),
    ('summary', 'roles[i] == 2 && summary[i] != 1 {', 'roles[i] == 2 {'),
    ('model_closed', 'if len(provider) > 0 && len(name) > 0', 'if open && len(provider) > 0 && len(name) > 0'),
    ('tools', 'if types[j] == 2 {', 'if types[j] == 1 {'),
    ('fold_empty', 'return Fold { kinds: move kinds, msgs: move msgs, counts: move counts, texts: move output, model: model };',
     'return Fold { kinds: vec_new::<i64>(), msgs: vec_new::<i64>(), counts: vec_new::<i64>(), texts: vec_new::<String>(), model: -1 };'),
]


def run_mutants(compiler, judged):
    original = ROOT.read_text()
    passed = True
    for name, before, after in MUTANTS:
        if original.count(before) != 1:
            raise RuntimeError(f'mutant anchor is missing or ambiguous: {name}')
        directory = WORK / 'mutants' / name
        directory.mkdir(parents=True, exist_ok=True)
        root = directory / ROOT.name
        root.write_text(original.replace(before, after))
        binary, errors = build(compiler, 'rust', directory, root)
        if errors:
            status = 'rejected (' + errors[0]['code'] + ')'
        else:
            differences = compare(binary, judged, mutant=True)
            status = f'detected ({len(differences)})' if differences else 'SURVIVED'
            passed &= bool(differences)
        print(f'{name}: {status}', flush=True)
    return passed


def check_structure():
    pattern = r'^(?:pub )?fn (\w+)'
    names = [re.findall(pattern, path.read_text(), re.M) for path in (ROOT, HAND)]
    if not names[0] or names[0] != names[1]:
        raise RuntimeError(f'function names or order differ: {names}')
    print(f'structure: {len(names[0])} functions in the same order')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    parser.add_argument('--lair-copy')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=6000)
    parser.add_argument('--rounds', type=int, default=11)
    parser.add_argument('--cells', default='M,L')
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0 or set(args.cells.split(',')) - {'M', 'L'}:
        parser.error('expected positive rounds, nonnegative random count and cells M,L')

    check_structure()
    WORK.mkdir(exist_ok=True)
    compiler, _ = common.configure(WORK)
    judged = judge(args) if args.only != 'perf' else None
    passed = True
    baseline_rust = False
    for _, backend in common.PAIRS:
        binary, errors = build(compiler, backend, WORK / backend)
        if errors:
            print(f'rs/{backend}: compile/verify failed: {errors}')
            passed = False
            continue
        baseline_rust |= backend == 'rust'
        if args.only != 'perf':
            differences = compare(binary, judged)
            print(f'rs/{backend}: {len(judged[0])} cases, {len(differences)} differences', flush=True)
            for difference in differences[:8]:
                print(difference)
            passed &= not differences
        if args.only in (None, 'perf'):
            lane = 'PC Linux' if sys.platform == 'linux' else sys.platform
            print(f'rs/{backend} perf, smoke, {lane}', flush=True)
            for cell in args.cells.split(','):
                p = command([binary, 'perf', str(args.rounds), cell], timeout=1800)
                if p.returncode:
                    raise RuntimeError(p.stderr)
                print(f'cell {cell}\n{p.stdout}', end='')
    if args.only in (None, 'mutants') and baseline_rust and passed:
        passed &= run_mutants(compiler, judged)
    return 0 if passed else 1


if __name__ == '__main__':
    sys.exit(main())
