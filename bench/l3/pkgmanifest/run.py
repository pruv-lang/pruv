"""Verify and judge the package manifest ports against Lair 8bd72631."""
import argparse
from collections import Counter
import hashlib
import importlib.util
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
HAND = HERE / 'hand/pkgmanifest.rs'
MANIFEST = HERE / 'pruv.json'
LAIR = '/Users/spica4345/Projects/lair'
COMMIT = '8bd72631'
SOURCE = 'src/server/package-manifest.ts'
SHA256 = '93d972d16b6daae88fd1809c53652bbf9044f309f900355d666591914704b385'
DIGEST = 'a' * 64

spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
common = importlib.util.module_from_spec(spec)
spec.loader.exec_module(common)

STUB = b"""const join = (...parts: string[]) => (globalThis as any).__fixture.join(...parts);
import { isAbsolute } from 'node:path/posix';
const lstat = async (path: string) => (globalThis as any).__fixture.lstat(path);
const readdir = async (path: string) => (globalThis as any).__fixture.readdir(path);
const readFile = async (path: string, _encoding: string) => (globalThis as any).__fixture.readFile(path);
"""
HASH_BODY = b"  return (globalThis as any).__fixture.hash(path);\n"

OUT_RUST = 'fn sol_ints(v: &[i64]) -> Vec<i64> { v.to_vec() }'
OUT_LLVM = '''
type SolInts = sol::pruv_owned::PruvOwned<i64>;
fn sol_ints(v: &[i64]) -> SolInts { SolInts::from_slice(v) }
impl Codes for SolInts { fn codes(&self) -> &[i64] { self.as_slice() } }
impl Bytes for sol::pruv_owned::PruvOwned<u8> { fn bytes(&self) -> &[u8] { self.as_slice() } }
'''

MUTANTS = [
    ('allow_nul', 'if byte == 0 || byte == 92', 'if byte == 92'),
    ('allow_backslash', 'if byte == 0 || byte == 92', 'if byte == 0'),
    ('allow_trailing_slash', 'return start < i && !dot_segment(bytes, start, i, true);',
     'return !dot_segment(bytes, start, i, true);'),
    ('sha_short', 'if len(bytes) != 64', 'if len(bytes) != 63'),
    ('sha_drop_f', 'byte <= 102', 'byte <= 101'),
    ('item_mode_limit', 'vec_get::<i64>(modes, i) > 4095', 'vec_get::<i64>(modes, i) > 4094'),
    ('item_ignore_dup', 'else if !set_insert::<ref str>(inout listed, path) {',
     'else if !set_insert::<ref str>(inout listed, path) && false {'),
    ('walk_manifest_extra', '!string_eq(path, "manifest.json") && !set_contains',
     '!set_contains'),
    ('walk_cap_early', 'while i < n && len(out) <= budget', 'while i < n && len(out) < budget'),
    ('walk_full_mode', '(vec_get::<i64>(found_modes, i) & 511)', 'vec_get::<i64>(found_modes, i)'),
    ('walk_no_sum', 'total = total + size;', 'total = total + 0;'),
    ('required_order', 'return string_from("node/bin/node");', 'return string_from("bin/node");'),
    ('pty_keep_dot_slash', 'bytes[1] == 47 { offset = 2; }', 'bytes[1] == 47 { offset = 0; }'),
    ('pty_allow_dotdot', 'if dot_segment(bytes, start, i, false) { return -1; }\n    return',
     'if dot_segment(bytes, start, i, false) && false { return -1; }\n    return'),
    ('layout_allow_empty', 'else if vec_get::<i64>(sizes, i) == 0', 'else if vec_get::<i64>(sizes, i) < 0'),
    ('layout_skip_node_mode', 'else if i < 2 &&', 'else if i < 1 &&'),
]

def command(argv):
    result = subprocess.run(argv, capture_output=True, text=True, timeout=300)
    if result.returncode:
        raise RuntimeError(f'{argv[0]} exit {result.returncode}\n{result.stderr[-4000:]}')
    return result.stdout


def oracle_copy(work, lair_copy):
    if lair_copy:
        source = (lair_copy / SOURCE).read_bytes()
    else:
        source = subprocess.run(['git', '-C', LAIR, 'show', f'{COMMIT}:{SOURCE}'],
                                capture_output=True, check=True).stdout
    assert hashlib.sha256(source).hexdigest() == SHA256, 'unexpected Lair source hash'
    lines = source.splitlines(keepends=True)
    assert all(line.startswith(b'import ') for line in lines[:4])
    start = lines.index(b'function hashFile(path: string): Promise<string> {\n') + 1
    end = lines.index(b'}\n', start)
    assert lines[start].startswith(b'  return new Promise(') and lines[end-1] == b'  });\n'
    unchanged_head, unchanged_tail = b''.join(lines[4:start]), b''.join(lines[end:])
    patched = STUB + unchanged_head + HASH_BODY + unchanged_tail
    a, b = len(STUB), len(STUB) + len(unchanged_head)
    restored = b''.join(lines[:4]) + patched[a:b] + b''.join(lines[start:end]) + patched[b + len(HASH_BODY):]
    assert restored == source
    dest = work / 'oracle.ts'
    dest.write_bytes(patched)
    print(f'oracle: {COMMIT}, SHA-256 and all unchanged bytes match', flush=True)
    return dest


def hx(text):
    return text.encode('utf-8').hex() or '-'


def col(values):
    return [str(len(values)), *(hx(value) if isinstance(value, str) else str(value) for value in values)]


def gen_cases(seed, count):
    rng = random.Random(seed)
    cases = []

    def add(kind, *args):
        words = [kind]
        for arg in args:
            words.extend(col(arg) if isinstance(arg, list) else [hx(arg) if isinstance(arg, str) else str(arg)])
        cases.append(' '.join(words))

    def items(rows):
        columns = list(map(list, zip(*rows))) if rows else [[] for _ in range(5)]
        add('I', *columns)

    def good(path, size=1, digest=DIGEST, mode=0o644):
        return (15, path, size, digest, mode)

    def walk(prior, present, paths, sizes=None, facts=None):
        n = len(paths)
        sizes = [1] * n if sizes is None else sizes
        fs, fm, fh = map(list, zip(*facts)) if facts else (sizes, [0o644] * n, [DIGEST] * n)
        add('W', prior, ['manifest.json', *present], paths, sizes, [DIGEST] * n, [0o644] * n, fs, fm, fh)

    def layout(main='', changes=()):
        kinds, sizes, modes = [1] * 30, [1] * 30, [0o755] * 30
        for slot, kind, size, mode in changes:
            kinds[slot], sizes[slot], modes[slot] = kind, size, mode
        if kinds[21] != 1 or sizes[21] == 0:
            main = ''
        add('L', main, kinds, sizes, modes)

    safe = ['', '/', '//', 'x/', '/x', '.', '..', '...', 'a//b', 'a/./b', 'a/../b', 'a/.', 'a/..',
            'a/é', 'a\\b', '\x00', 'a\x00b', 'a\nb', 'manifest.json', '한글/😀', 'e\u0301/é']
    pty = ['', '.', '..', './', './.', './..', '././a', './/abs', '/', '//abs', 'a/', 'a//b', 'a/..',
           'a/../b', '..a', 'a\\..', './한글/😀', './a\x00', '././../x']
    for path in safe + [chr(i) for i in range(256)]:
        add('S', path)
    for main in pty:
        add('P', main)
    for slot in range(-1, 31):
        add('R', slot)
    items([])
    for flags in range(16):
        items([(flags, 'x', 1, DIGEST, 0o644)])
    for path in safe:
        items([good(path)])
    for size in (-2**63, -1, 0, 1, 2**53, 2**62, 2**63 - 1):
        items([good('x', size)])
    for mode in (-1, 0, 0o777, 0o1000, 4094, 4095, 4096, 2**40):
        items([good('x', mode=mode)])
    for digest in ('', DIGEST[:-1], DIGEST + '\n', 'f' * 64, 'A' * 64, 'g' * 64, '０' * 64, '0' * 64):
        items([good('x', digest=digest)])
    items([good('한글', -1), good('한글'), good('한글'), good('한글', -1), good('한글')])
    items([good('dup')] * 31)
    items([good('bad', -1)] * 25)
    add('I', [], ['x'], [1], [DIGEST], [0o644])

    walk(0, [], [])
    walk(0, [], ['missing'])
    add('W', 0, [], ['missing'], [1], [DIGEST], [0o644], [1], [0o644], [DIGEST])
    walk(0, ['a', 'b', 'c'], ['a', 'b', 'c'])
    walk(0, ['폴더/é', '폴더/😀'], ['폴더/😀', '폴더/é'])
    walk(0, ['a (prefix', 'a', 'b', 'c', 'd'], ['a', 'b', 'c', 'd', 'missing'],
         facts=[(2, 0o600, 'bad'), (1, 0o600, 'bad'), (1, 0o644, 'bad'), (1, 0o10644, DIGEST), (0, 0, '')])
    for prior in (0, 1, 2, 19, 20, 21, 30):
        walk(prior, ['good'], ['good', *[f'missing-{i}' for i in range(25)]])
        walk(prior, [f'extra-{i}' for i in range(27)] + ['good'], ['good'])
        walk(prior, ['extra', 'good'], ['good', 'missing'])
    walk(0, ['a', 'b'], ['a', 'b'], [2**62, 2**62])
    add('W', 0, ['manifest.json'], ['a'], [], [DIGEST], [0o644], [1], [0o644], [DIGEST])

    layout()
    for slot in range(30):
        for kind, size, mode in ((0, 0, 0), (2, 0, 0), (1, 0, 0), (1, 1, 0o644), (1, 1, 0o4755)):
            layout(changes=[(slot, kind, size, mode)])
    layout('./../outside', [(22, 2, 0, 0)])
    layout('./', [(22, 0, 0, 0)])
    layout(changes=[(i, 0, 0, 0) for i in range(30)])
    add('L', '', [], [], [])

    segments = ['', '.', '..', 'a', 'file.js', '😀', '한글', 'a\\b', 'a\x00b', 'a..', 'x\n']
    for _ in range(count):
        path = '/'.join(rng.choices(segments, k=rng.randint(1, 6)))
        add('S', path)
        add('P', rng.choice(['', './', '/', '../']) + path)
        add('R', rng.randrange(-5, 36))
        rows = []
        for j in range(rng.randrange(12)):
            row = list(good(rng.choice(['x', 'y', '한글/a', f'a{j}', path])))
            if rng.random() < 0.35:
                index = rng.randrange(5)
                row[index] = rng.choice([
                    [0, 1, 7, 14], ['', '..', 'manifest.json'], [-1, 0],
                    ['', 'f' * 64, 'G' * 64], [-1, 4095, 4096],
                ][index])
            rows.append(row)
        items(rows)
        paths = [f'listed-{i}-한' for i in range(rng.randrange(10))]
        present = rng.sample(paths, rng.randrange(len(paths) + 1))
        present.extend(f'extra-{i}' for i in range(rng.randrange(5)))
        rng.shuffle(present)
        facts = [rng.choice([(1, 0o644, DIGEST), (1, 0o10644, DIGEST), (2, 0o644, DIGEST),
                             (1, 0o600, DIGEST), (1, 0o644, 'b' * 64)]) for _ in paths]
        walk(rng.choice([0, 0, 1, 17, 19, 20, 23]), present, paths, facts=facts)
        changes = [(i, rng.randrange(3), rng.randrange(2), rng.choice([0o644, 0o755, 0o4755]))
                   for i in rng.sample(range(30), rng.choice([0, 1, 10, 24, 30]))]
        layout(rng.choice(['', './', './lib/alt.js', '../escape', '/absolute', '한글.js']), changes)
    return cases


def build(g, work, backend, source=ROOT):
    work.mkdir()
    manifest = MANIFEST
    if source != ROOT:
        manifest = source.with_name('pruv.json')
        manifest.write_bytes(MANIFEST.read_bytes())
    compiled = g.compile_pruv('rs', str(source), str(work), backend, ['--manifest', str(manifest)])
    if compiled['rc']:
        return None, compiled['errors'] or compiled['stderr']
    extra = []
    if compiled['ll']:
        extra, error = g.build_llvm_objects(compiled['ll'], 'pkgmanifest', str(work))
        if error:
            raise RuntimeError(error)
    harness = work / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', compiled['rs'])
                       .replace('@HAND@', str(HAND)).replace('@OUTIMPL@', OUT_LLVM if compiled['ll'] else OUT_RUST))
    runner = work / 'runner'
    command([g.RUSTC, '-O', '--edition', '2021', harness, '-o', runner, *extra])
    return runner, None


def differences(runner, cases_file, cases, answers, pruv_only=False):
    lines = command([runner, 'cases', cases_file]).splitlines()
    assert len(lines) == len(answers)
    result = []
    for case, line, answer in zip(cases, lines, answers):
        hand, pruv = line.split('\t')
        lanes = [('pruv', pruv)] if pruv_only else [('hand', hand), ('pruv', pruv)]
        for lane, got in lanes:
            if got != answer['expected']:
                result.append((lane, case[:140], answer['expected'], got))
    return result


def run_mutants(g, work, selected, cases_file, cases, answers):
    source = ROOT.read_text()
    caught = 0
    failed = False
    for name, old, new in selected:
        assert source.count(old) == 1, name
        folder = work / name
        folder.mkdir()
        mutant = folder / ROOT.name
        mutant.write_text(source.replace(old, new))
        runner, error = build(g, folder / 'build', 'rust', mutant)
        if error:
            if isinstance(error, list) and all(row.get('stage') == 'verify' for row in error):
                caught += 1
                print(f'mutant {name}: verifier rejected ({error[0]["code"]})', flush=True)
            else:
                print(f'mutant {name}: unexpected build failure {error}', flush=True)
                failed = True
        else:
            diffs = differences(runner, cases_file, cases, answers, pruv_only=True)
            caught += bool(diffs)
            print(f'mutant {name}: ' + (f'caught by {len(diffs)} cases' if diffs else 'SURVIVED'), flush=True)
    print(f'mutants: {caught}/{len(selected)} caught')
    return failed or caught != len(selected)


def structure(source):
    functions = re.split(r'^(?:pub )?fn (\w+)', source, flags=re.M)
    return [(name, re.findall(r'\b(?:if|else|while)\b', body[body.index('{'):]))
            for name, body in zip(functions[1::2], functions[2::2])]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=['cases', 'mutants', 'perf'])
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=300, help='random cases per function')
    parser.add_argument('--rounds', type=int, default=11)
    parser.add_argument('--cells', default='M,L')
    parser.add_argument('--lair-copy', type=Path)
    parser.add_argument('--mutants', default=':', help='slice a:b')
    args = parser.parse_args()
    cells = args.cells.split(',')
    if args.random < 0 or args.rounds < 1 or any(cell not in ('M', 'L') for cell in cells):
        parser.error('expected nonnegative --random, positive --rounds and cells M,L')
    try:
        start, end = (int(x) if x else None for x in args.mutants.split(':'))
    except ValueError:
        parser.error('--mutants expects a:b')
    pruv_shape = structure(ROOT.read_text())
    assert pruv_shape == structure(HAND.read_text()), 'hand/Pruv control-flow shape drift'
    print(f'structure: {len(pruv_shape)} functions, name/order/branch/loop diff 0', flush=True)
    with tempfile.TemporaryDirectory(prefix='.pkgmanifest-', dir=HERE) as tmp:
        work = Path(tmp)
        g, _ = common.configure(work)
        g.RUSTC = os.environ.get('RUSTC', g.RUSTC)
        failed = False
        if args.only != 'perf':
            cases = gen_cases(args.seed, args.random)
            oracle = oracle_copy(work, args.lair_copy)
            cases_file = work / 'cases.txt'
            cases_file.write_text('\n'.join(cases) + '\n')
            answers = [json.loads(line) for line in command(
                ['node', HERE / 'judge.mjs', oracle.as_uri(), cases_file]).splitlines()]
            assert len(answers) == len(cases)
            known = Counter(answer['known'] for answer in answers if 'known' in answer)
            print(f'judge: {len(cases)} cases, spec checks {dict(known)}', flush=True)
        if args.only in (None, 'cases', 'perf'):
            for compiler, backend in common.PAIRS:
                lane = f'{compiler}/{backend}'
                runner, error = build(g, work / backend, backend)
                if error:
                    print(f'{lane}: compile/verify failed: {error}', flush=True)
                    failed = True
                    continue
                if args.only == 'perf':
                    for cell in cells:
                        print(f'{lane} {cell}')
                        print(command([runner, 'perf', str(args.rounds), cell]), end='')
                else:
                    diffs = differences(runner, cases_file, cases, answers)
                    print(f'{lane}: {len(cases)} cases, {len(diffs)} unexplained differences', flush=True)
                    for diff in diffs[:8]:
                        print('  DIFF', diff)
                    failed |= bool(diffs)
        if args.only == 'mutants':
            runner, error = build(g, work / 'baseline', 'rust')
            if error:
                raise RuntimeError(f'mutant baseline failed to compile/verify: {error}')
            diffs = differences(runner, cases_file, cases, answers)
            if diffs:
                raise RuntimeError(f'mutant baseline differs from the judge: {diffs[:8]}')
        if args.only in (None, 'mutants') and not failed:
            failed |= run_mutants(g, work, MUTANTS[start:end], cases_file, cases, answers)
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
