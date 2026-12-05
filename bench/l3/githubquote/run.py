#!/usr/bin/env python3
"""Compare GitHub quote ports with the pinned Lair TypeScript."""
import argparse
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
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand/githubquote.rs'
MANIFEST = HERE / 'pruv.json'
COMMIT = '8bd72631'
SOURCE = 'src/renderer/github-issues.ts'
STATES = ['APPROVED', 'CHANGES_REQUESTED', 'COMMENTED', 'DISMISSED', 'PENDING']
SPACES = '\t\n\v\f\r \u00a0\u1680\u2028\u2029\u202f\u205f\u3000\ufeff' + ''.join(map(chr, range(0x2000, 0x200b)))
CONTROLS = ''.join(chr(c) for c in [*range(9), *range(10, 32), 127, 133, 8232, 8233])
NEAR = '\u180e\u200b\u2060\ufefe\u3001\u00a1\u1681\u2027\u202a\u205e\u2081'
HEAD = [('[Imported from ', ' · ', ' · ', ']'), ('[', ' 에서 가져온 글 · ', ' · ', ']')]
DROP = [('(First ', ' characters trimmed)'), ('(앞부분 ', '자는 줄였습니다)')]


def fields(*values):
    return [s.encode().hex() or '-' if isinstance(s, str) else str(int(s)) for s in values]


def case(op, *values):
    return ' '.join([op, *fields(*values)])


def quote(locale, source, author, url, title, body):
    return case('Q', *HEAD[locale], source, author, '?', url, 'no URL',
                'Reference material', title, 'Review', body)


def fit(locale, existing, text):
    return case('F', existing, text, *DROP[locale])


def review(locale, pr_url, threads, comments, reviews):
    words = [*HEAD[locale], '?', 'no URL', 'Reference material', 'Review',
             ' (outdated)', ' (truncated)', 'Review (', ')', 'Apply',
             'Approved', 'Changes requested', 'Commented', 'Dismissed', 'Pending']
    columns = [','.join(fields(*words)), *fields(pr_url)]
    columns += [','.join(':'.join(fields(*row)) for row in group) or '-'
                for group in (threads, comments, reviews)]
    return ' '.join(['R', *columns])


def gen_cases(seed, count):
    yield 'M'
    for s in ['', 'x', SPACES, CONTROLS, '\x01 \x01', *dict.fromkeys(SPACES + CONTROLS + NEAR)]:
        for text in (s, 'x' + s + 'y', s + 'x' + s, 'x \x01' + s + '\x02 y'):
            yield case('O', text)
    for s in ('', 'x', '😀', 'a😀b', 'é한😀', '\ufeff\x08', 'a\n b'):
        for limit in (0, 1, 2, 3, 4, 5, 2**63 - 1):
            yield case('C', s, limit)
    for a, b in (
        ('', ''), ('', '/'), ('/', '//'), ('\\\\', '/'), ('C:', 'c:\\'),
        ('C:/Dir\\한//\\', 'c:\\dir/한'), ('//HOST/Share/', '\\\\host\\share'),
        ('C:/Σ/İ', 'c:/σ/i\u0307'), ('1:/A', '1:/a'), ('é:/A', 'é:/a'),
        ('/private/tmp/', '/tmp'), ('/private/var/log', '/var/log'),
        ('/private/etc', '/etc'), ('/private/etcx', '/etcx'),
        ('/private/etc\\', '/etc\\'), ('/private//tmp', '/tmp'),
        ('/tmp\\', '/tmp'), ('/a/\n', '/a\n'), ('c:/A', 'C:/A/'),
    ):
        yield case('P', a, b)
    for locale in range(2):
        yield quote(locale, 'GitHub', '', '\x01', '', '')
        yield quote(locale, 'Linear', '\r A\x01 B\t', 'URL\u2028 ok', '\x01',
                    'x \r\ny\t\r\u0085\u2028b\u2029\xa0\n')
        yield quote(locale, '', '\u180e', 'u', 'title', '  body\u200b\ufeff')
        for length in (49999, 50000, 50001):
            yield fit(locale, SPACES, 'a' * length)
        for room in (39, 40, 199, 200, 201):
            existing = 'a' * (50000 - 2 - len('head\nnotice') - 40 - room) + '\u3000'
            yield fit(locale, existing, 'head\nnotice\n' + 'b' * 210 + '😀' + 'c' * 199)
        for suffix in ('c' * 49959, 'a\n' + 'c' * 49959, '\n' + 'c' * 49957 + '\n'):
            yield fit(locale, '', 'head\nnotice\n' + 'b' * 100 + '😀' + suffix)
        yield fit(locale, '', 'b' * 100 + '😀' + 'c' * 49959)
        yield fit(locale, '', '\n\n' + 'b' * 50000)
        yield fit(locale, '', 'b' * 50000 + '\n')
        yield fit(locale, '😀', '')
        yield fit(locale, '', '')
        yield review(locale, '', [], [], [])
        yield review(locale, 'pr', [('skip', 1, 2, False, 1, False),
                                    ('empty', -1, -1, False, 1, True),
                                    ('file', -1, 42, True, 3, True),
                                    ('another', 0, 50, False, 4, True)],
                     [('ignore', '', '', False), ('a', 'CR\r', '', False),
                      ('b', ' LF', 'comment', True), ('c', '', 'direct', False)],
                     [('u', '', s, 'body\r\n', bool(i % 2), True)
                      for i, s in enumerate(STATES + ['UNKNOWN', ''])] +
                     [('skip', 'url', 'APPROVED', 'unused', False, False)])
    for s in ['', *STATES, 'UNKNOWN', 'approved', ' APPROVED']:
        yield case('S', s)

    rng = random.Random(seed)
    pool = SPACES + CONTROLS + NEAR + 'abcXYZ/\\ éΣİ한😀'

    def sample():
        return ''.join(rng.choices(pool, k=rng.randrange(32)))

    for i in range(count):
        mode = i % 7
        locale = i % 2
        s = sample()
        if mode == 0:
            yield case('O', s)
        elif mode == 1:
            yield case('C', s, rng.randrange(40))
        elif mode == 2:
            prefix = rng.choice(['', 'C:', '//', '/private/tmp', '/tmp'])
            path = prefix + s
            other = rng.choice([path, path + '/', path.lower(), prefix + sample()])
            yield case('P', path, other)
        elif mode == 3:
            yield quote(locale, rng.choice(['GitHub', 'Jira', s]), sample(), sample(), sample(), s)
        elif mode == 4:
            text = s
            existing = sample()
            if i % 29 == 0:
                text += '😀' * rng.randrange(24_880, 25_050)
                existing = 'a' * rng.randrange(100, 300)
            yield fit(locale, existing, text)
        elif mode == 5:
            yield case('S', rng.choice(STATES + [s]))
        else:
            comments = [(sample(), sample(), sample(), rng.randrange(2)) for _ in range(rng.randrange(6))]
            ends = sorted(rng.choices(range(len(comments) + 1), k=rng.randrange(5)))
            numbers = [-1, 0, 1, 5, 100]
            threads = [(sample() or 'file', rng.choice(numbers), rng.choice(numbers),
                        rng.randrange(2), end, rng.randrange(2)) for end in ends]
            reviews = [(sample(), sample(), rng.choice(STATES + [s]), sample(), rng.randrange(2),
                        rng.randrange(2)) for _ in range(rng.randrange(5))]
            yield review(locale, sample(), threads, comments, reviews)


def source_tree(path, work):
    if path:
        return Path(path).resolve()
    for directory in (HERE / 'work/lair-copy', HERE.parents[2] / 'work/lair-copy'):
        if (directory / SOURCE).is_file():
            return directory
    repo = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
    dst = work / 'pinned' / SOURCE
    dst.parent.mkdir(parents=True)
    dst.write_bytes(subprocess.check_output(['git', '-C', repo, 'show', f'{COMMIT}:{SOURCE}']))
    return work / 'pinned'


def command(args, timeout=300):
    return subprocess.run(args, capture_output=True, text=True, timeout=timeout)


def require_success(result):
    if result.returncode:
        raise RuntimeError(result.stderr or result.stdout)
    return result.stdout


def write_cases(path, cases):
    path.write_text('\n'.join(cases) + '\n', encoding='utf-8')


def judge(args, work):
    cases = list(gen_cases(args.seed, args.random))
    raw = work / 'cases.txt'
    write_cases(raw, cases)
    want = require_success(command(['node', HERE / 'judge.mjs', source_tree(args.lair_copy, work), raw])).splitlines()
    if len(want) != len(cases):
        raise RuntimeError('judge output count differs from case count')
    return raw, cases, want


def rustc_path():
    return os.environ.get('RUSTC') or shutil.which('rustc') or str(Path.home() / '.cargo/bin/rustc')


def harness(directory, sol=None, llvm=False, extra=()):
    src = (HERE / 'harness.rs').read_text(encoding='utf-8')
    borrow = ('impl Bytes for sol::pruv_owned::PruvOwned<u8> {'
              ' fn bytes(&self) -> &[u8] { self.as_slice() } }') if llvm else ''
    main = directory / 'main.rs'
    main.write_text(src.replace('@HAND@', json.dumps(str(HAND), ensure_ascii=False)[1:-1])
                    .replace('@SOL@', json.dumps(str(sol or ''), ensure_ascii=False)[1:-1])
                    .replace('@OUTIMPL@', borrow), encoding='utf-8')
    binary = directory / 'runner'
    flags = ['--cfg', 'pruv'] if sol else []
    require_success(command([rustc_path(), '-O', '--edition', '2021', *flags, main, '-o', binary, *extra]))
    return binary


def build(compiler, backend, directory, root=ROOT):
    directory.mkdir(parents=True, exist_ok=True)
    manifest = MANIFEST
    if root != ROOT:
        manifest = root.with_name('pruv.json')
        manifest.write_bytes(MANIFEST.read_bytes())
    sol = compiler.compile_pruv('rs', str(root), str(directory), backend, ['--manifest', str(manifest)])
    if sol['rc']:
        diagnostics = sol['errors']
        if diagnostics:
            return None, diagnostics
        raise RuntimeError(sol['stderr'])
    extra = []
    if sol['ll']:
        extra, error = compiler.build_llvm_objects(sol['ll'], 'githubquote', str(directory))
        if error:
            raise RuntimeError(error)
    return harness(directory, sol['rs'], bool(sol['ll']), extra), []


def compare(binary, judged, lane, dual=False):
    raw, inputs, want = judged
    outputs = require_success(command([binary, 'cases', raw])).splitlines()
    if len(outputs) != len(inputs):
        raise RuntimeError('harness output count differs from case count')
    count = 0
    for index, (case_text, output, expected) in enumerate(zip(inputs, outputs, want), 1):
        parts = output.split('\t')
        if parts != [expected] * (2 if dual else 1):
            count += 1
            if count <= 8:
                print(f'{lane} case {index}: {case_text[:100]} expected {expected[:100]} got {output[:100]}')
    print(f'{lane}: {len(inputs)} cases, {count} differences', flush=True)
    return count


MUTANTS = [
    ('composer_max', 'return 50000;', 'return 49999;'),
    ('control_limit', 'c <= 8 ||', 'c <= 7 ||'),
    ('control_nel', 's[i + 1] == 133 { return 2;', 's[i + 1] == 134 { return 2;'),
    ('clip_edge', 'if units + w > max', 'if units + w >= max'),
    ('windows_case', 'return c + 32;', 'return c;'),
    ('private_root', 'has_prefix(path, "/private/etc")', 'has_prefix(path, "/private/etx")'),
    ('crlf', 's[i + 1] == 10 { return 2;', 's[i + 1] == 10 { return 1;'),
    ('quote_empty_title', 'if len(title) == 0 { out = quote_line', 'if len(title) > 0 { out = quote_line'),
    ('room_min', 'if room < 200', 'if room <= 200'),
    ('room_reserve', 'base - keep_units - 40;', 'base - keep_units - 39;'),
    ('state_default', 'return -1;', 'return 0;'),
    ('line_fallback', 'line[i] == -1', 'line[i] == 0'),
    ('thread_empty', 'picked[i] && lo < hi', 'picked[i] && lo + 1 < hi'),
    ('apply', 'move out, apply);', 'move out, "");'),
]


def mutants(compiler, judged, work):
    original = ROOT.read_text(encoding='utf-8')
    passed = True
    for name, before, after in MUTANTS:
        if original.count(before) != 1:
            raise RuntimeError(f'missing or ambiguous mutant anchor: {name}')
        directory = work / 'mutants' / name
        directory.mkdir(parents=True)
        root = directory / ROOT.name
        root.write_text(original.replace(before, after), encoding='utf-8')
        exe, errors = build(compiler, 'rust', directory, root)
        if errors:
            rejected = all(error.get('stage') == 'verify' for error in errors)
            print(f'{name}: {"rejected" if rejected else "compile error"} ({errors[0]})')
            passed &= rejected
        else:
            differences = compare(exe, judged, name, dual=True)
            passed &= differences > 0
            if not differences:
                print(f'{name}: SURVIVED')
    return passed


def perf(binary, args, work, dual):
    for cell in args.cells.split(','):
        samples = ([case('O', 'mixed\t words\x01 \x01 next😀\r\n' * 256)] if cell == 'M' else [
            quote(0, 'GitHub', 'author', 'url', 'title', 'mixed😀\r\ncontent ' * 4096),
            fit(0, 'existing', 'head\nnotice\n' + 'mixed😀 content\n' * 4096),
        ])
        path = work / 'perf.txt'
        write_cases(path, samples)
        output = require_success(command([binary, 'perf', path, str(args.rounds)]))
        for op, label in [('O', 'one_line'), ('Q', 'quote_block'), ('F', 'fit_to_composer')]:
            rows = [list(map(int, row.split()[1:])) for row in output.splitlines() if row.startswith(op)]
            if not rows:
                continue
            medians = [statistics.median(col) for col in zip(*rows)]
            print(f'{cell} {label} hand: {medians[0]:g} ns, {medians[1]:g} alloc/realloc', end='')
            if dual:
                print(f' / Pruv: {medians[2]:g} ns, {medians[3]:g} alloc/realloc', end='')
            print()


def structure():
    pattern = r'^(?:pub )?fn (\w+)'
    hand, pruv = [re.findall(pattern, path.read_text(encoding='utf-8'), re.M) for path in (HAND, ROOT)]
    if not hand or hand != pruv:
        raise RuntimeError(f'function names or order differ: {hand} / {pruv}')
    print(f'structure: {len(hand)} functions in the same order', flush=True)
    original = ROOT.read_text(encoding='utf-8')
    for name, before, _ in MUTANTS:
        if original.count(before) != 1:
            raise RuntimeError(f'missing or ambiguous mutant anchor: {name}')


def run(args, work):
    os.environ['TMPDIR'] = str(work)
    os.environ.setdefault('RUSTC', rustc_path())
    judged = judge(args, work) if args.only != 'perf' else None
    passed = True
    if judged:
        passed = compare(harness(work), judged, 'hand Rust vs Node') == 0
    if args.hand_only:
        if args.only == 'perf':
            perf(harness(work), args, work, False)
        return passed

    spec = importlib.util.spec_from_file_location('common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    try:
        compiler, _ = common.configure(work)
    except RuntimeError as error:
        print(f'Pruv: {error}', file=sys.stderr)
        return False

    rust_ok = False
    for _, backend in common.PAIRS:
        exe, errors = build(compiler, backend, work / backend)
        if errors:
            print(f'rs/{backend}: compile/verify failed: {errors}', flush=True)
            passed = False
            continue
        print(f'rs/{backend}: compiled', flush=True)
        same = not judged or compare(exe, judged, f'rs/{backend}', dual=True) == 0
        passed &= same
        rust_ok |= backend == 'rust' and same
        if args.only in (None, 'perf'):
            perf(exe, args, work, True)
    if args.only in (None, 'mutants') and rust_ok:
        passed &= mutants(compiler, judged, work)
    return passed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    parser.add_argument('--hand-only', action='store_true')
    parser.add_argument('--lair-copy')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=6000)
    parser.add_argument('--rounds', type=int, default=11)
    parser.add_argument('--cells', default='M,L')
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0 or set(args.cells.split(',')) - {'M', 'L'}:
        parser.error('expected positive rounds, nonnegative random count and cells M,L')
    if args.hand_only and args.only == 'mutants':
        parser.error('mutants require the Pruv compiler')
    structure()
    with tempfile.TemporaryDirectory(prefix='run-', dir=HERE) as work:
        return 0 if run(args, Path(work)) else 1


if __name__ == '__main__':
    sys.exit(main())
