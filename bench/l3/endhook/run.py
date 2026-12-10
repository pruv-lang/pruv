"""LMAP-OU: compare the Claude SessionEnd hook verdicts with the TypeScript in Lair ebf521df."""

import argparse
import hashlib
import importlib.util
from itertools import product
import os
from pathlib import Path
import random
import re
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand/endhook.rs'
MANIFEST = HERE / 'pruv.json'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
COMMIT = 'ebf521df'

# File, line count, inclusive source ranges and SHA-256 prefixes.
SOURCES = [
    ('src/backend/claude-session-end-hooks.ts', 81, [(9, 81, '5381cdcf1ebbb456')]),
]

# Stand-ins for the imports of the pinned file (Electron / node imports are not loaded).
HEADER = b'''import { posix, win32 } from 'node:path';
const readFile = async (path) => globalThis.__fs(path);
const homedir = () => '/h';
const join = posix.join;
const isAbsolute = (path) => globalThis.__win32 ? win32.isAbsolute(path) : posix.isAbsolute(path);
const process = { platform: globalThis.__platform };
'''
FOOTER = b'''
export { declaresSessionEnd, enabledPluginPaths, MANAGED_SETTINGS };
'''

MUTANTS = [
    ('declares_ignore_hooks_obj', 'let len: i64 = if hooks_is_obj { hooks_len } else { body_len };', 'let len: i64 = if hooks_is_obj && hooks_len >= 0 { hooks_len } else { body_len };'),
    ('declares_empty_ok', 'return len >= 1;', 'return len >= 0;'),
    ('order_ignore_off', 'if on == 1 || on == 0 {', 'if on == 1 {'),
    ('order_delete_first_kept', '} else if at >= 0 {', '} else if at >= 1 {'),
    ('order_other_deletes', 'if on == 1 || on == 0 {', 'if on >= 0 {'),
    ('path_posix_backslash', 'if !win32 { return first == 47; }', 'if !win32 { return first == 47 || first == 92; }'),
    ('path_win_drive_slash', 'second == 58 && (third == 47 || third == 92)', 'second == 58'),
    ('path_win_drive_len', 'if len(path) <= 2 { return false; }', 'if len(path) <= 1 { return false; }'),
    ('verdict_disable_last', 'if disable_all { return false; }', 'if disable_all && !any_declares { return false; }'),
    ('verdict_error_last', 'if settings_errored { return true; }', 'if settings_errored && !disable_all { return true; }'),
    ('managed_win_other', 'if platform == 1 { return 1; }', 'if platform == 1 { return 2; }'),
]


def run(command, timeout=120):
    result = subprocess.run(command, capture_output=True, text=True, encoding='utf-8', timeout=timeout)
    if result.returncode:
        raise RuntimeError(f'{command[0]} exited with {result.returncode}\n{result.stdout}{result.stderr}')
    return result.stdout


def lair_copy(source_dir, work):
    dst = work / 'lair'
    dst.mkdir()
    parts = [HEADER]
    for path, count, ranges in SOURCES:
        if source_dir is None:
            source = run(['git', '-C', LAIR, 'show', f'{COMMIT}:{path}']).encode('utf-8')
        else:
            source = (source_dir / path).read_bytes()
        lines = source.splitlines(keepends=True)
        for first, last, digest in ranges:
            snippet = b''.join(lines[first - 1:last])
            if len(lines) != count or hashlib.sha256(snippet).hexdigest()[:16] != digest:
                raise ValueError(f'{path}:{first}-{last} does not match {COMMIT}')
            parts.append(snippet)
    # Node strips the type annotations. Exports expose private declarations
    # and the map for fixture setup and observation.
    parts.append(FOOTER)
    (dst / 'lair.ts').write_bytes(b'\n'.join(parts))
    print(f'source: lines match {COMMIT} by line number and hash', flush=True)
    return dst


def gen_cases(seed, count):
    flags = (0, 1)

    def line(tag, values):
        return ' '.join([tag, *map(str, values)])

    # H body shape (undefined null array number object), hooks shape (absent null array text object), SessionEnd shapes
    for values in product(range(5), range(5), range(5), range(5)):
        yield line('H', values)
    for platform in range(5):
        yield line('M', (platform,))
    # V settings_err, disable_all, any_declares, plugin scenario 0..11
    for values in product(flags, flags, flags, range(12)):
        yield line('V', values)
    # P win32, hex of the path: classic shapes first
    tokens = ['', '/', '\\', 'C:', 'C:/', 'C:\\', 'c:\\x', 'C:x', ':/', '1:/', '/a', 'a/b', '\\\\srv\\sh', './x', 'rel', '//x', '\u00e9:/', 'Z:/p', 'zz:/', '~/x']

    def hexed(text):
        return text.encode('utf-8').hex() or '-'
    for win32, token in product(flags, tokens):
        yield line('P', (win32, hexed(token)))
    # E every (id, on) sequence up to length 3 over three ids and on 0/1/2, then the full id range
    symbols = list(product(range(3), range(3)))
    for length in range(4):
        for seq in product(symbols, repeat=length):
            yield line('E', [x for pair in seq for x in pair])

    rng = random.Random(seed)
    alphabet = ['/', '\\', ':', 'C', 'c', '1', 'a', '.', ' ', '\u00e9']
    for _ in range(count):
        kind = rng.random()
        if kind < 0.5:
            length = rng.randrange(0, 13)
            yield line('E', [x for _ in range(length) for x in (rng.randrange(6), rng.randrange(3))])
        else:
            text = ''.join(rng.choice(alphabet) for _ in range(rng.randrange(0, 6)))
            yield line('P', (rng.randrange(2), hexed(text)))


def judge(args, work):
    dst = lair_copy(args.lair_copy, work)
    cases = list(gen_cases(args.seed, args.random))
    path = work / 'cases.txt'
    path.write_text('\n'.join(cases) + '\n', encoding='utf-8')
    expected = run(['node', HERE / 'judge.mjs', dst, path]).splitlines()
    if len(expected) != len(cases):
        raise RuntimeError(f'Node produced {len(expected)} results for {len(cases)} cases')
    print(f'Node: {len(cases)} cases', flush=True)
    return path, cases, expected


def configure(work):
    spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    return common.configure(work)[0], common.PAIRS


def build_harness(rustc, out, generated=None, extra=()):
    source = out / 'main.rs'
    template = (HERE / 'harness.rs').read_text(encoding='utf-8')
    source.write_text(template.replace('@HAND@', str(HAND)).replace('@SOL@', generated or ''),
                      encoding='utf-8')
    exe = out / 'runner'
    cfg = ['--cfg', 'hand_only'] if generated is None else []
    run([rustc, '-O', '--edition', '2021', *cfg, source, '-o', exe, *extra], timeout=600)
    return exe


def build(compiler, backend, out, root=ROOT, manifest=MANIFEST):
    out.mkdir()
    result = compiler.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest)])
    if result['rc']:
        if result['rc'] < 0 or not result['errors']:
            raise RuntimeError(f'rs/{backend} compiler failed: {result["stderr"]}')
        return None, result['errors']

    extra = []
    if result['ll']:
        extra, error = compiler.build_llvm_objects(result['ll'], 'endhook', str(out))
        if error:
            raise RuntimeError(error)
    return build_harness(compiler.RUSTC, out, result['rs'], extra), None


def compare(exe, fixture, lanes):
    path, cases, expected = fixture
    lines = run([exe, 'cases', path]).splitlines()
    if len(lines) != len(expected):
        raise RuntimeError(f'Runner produced {len(lines)} results for {len(expected)} cases')
    differences = []
    for case, want, line in zip(cases, expected, lines):
        values = line.split('\t')
        if len(values) != len(lanes):
            raise RuntimeError(f'Unexpected runner output for {case}: {line}')
        for lane, got in zip(lanes, values):
            if lane and got != want:
                differences.append((lane, case, want, got))
    return differences


def check_cases(exe, fixture, label, lanes):
    differences = compare(exe, fixture, lanes)
    print(f'{label}: {len(fixture[1])} cases, {len(differences)} differences', flush=True)
    for difference in differences[:6]:
        print('  DIFF', difference)
    return bool(differences)


def run_mutants(compiler, work, fixture):
    source = ROOT.read_text(encoding='utf-8')
    survivors = []
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise ValueError(f'{name}: mutation target is not unique')
        variant = work / name
        variant.mkdir()
        root = variant / 'root.pruv'
        manifest = variant / 'pruv.json'
        root.write_text(source.replace(old, new), encoding='utf-8')
        shutil.copyfile(MANIFEST, manifest)
        exe, errors = build(compiler, 'rust', variant / 'build', root, manifest)
        if errors:
            if any(error.get('stage') not in ('parse', 'type', 'verify', 'proof') for error in errors):
                raise RuntimeError(f'{name}: unexpected compiler failure: {errors}')
            reasons = ', '.join(f'{error["stage"]}/{error["code"]}' for error in errors)
            print(f'{name}: rejected ({reasons})', flush=True)
        else:
            differences = compare(exe, fixture, (None, 'pruv'))
            if not differences:
                survivors.append(name)
            status = 'detected' if differences else 'SURVIVED'
            print(f'{name}: {status} ({len(differences)} differences)', flush=True)
    return bool(survivors)


def run_perf(exe, backend, rounds, cell):
    rows = {}
    for line in run([exe, 'perf', str(rounds), cell], timeout=1800).splitlines():
        name, lane, ns, lo, hi = line.split()
        rows.setdefault(name, {})[lane] = (int(ns), f'{lo}..{hi}')
    for name in ('path_long', 'order_m', 'verdict_tiny'):
        hand, hand_alloc = rows[name]['hand']
        pruv, pruv_alloc = rows[name]['pruv']
        print(f'rs/{backend} {name} {cell}: median ns hand={hand} pruv={pruv} '
              f'ratio={pruv / max(hand, 1):.3f} allocations/round '
              f'hand={hand_alloc} pruv={pruv_alloc}', flush=True)


def check_structure():
    pattern = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    hand, pruv = [pattern.findall(path.read_text(encoding='utf-8')) for path in (HAND, ROOT)]
    if not hand or hand != pruv:
        raise ValueError(f'Function order differs: {hand} != {pruv}')
    print(f'structure: {len(hand)} functions with identical names and order', flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=['cases', 'mutants', 'perf'])
    parser.add_argument('--lair-copy', type=Path)
    parser.add_argument('--random', type=int, default=3000)
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--rounds', type=int, default=11)
    parser.add_argument('--cells', choices=['M'], default='M')
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error('expected positive rounds and nonnegative random count')

    check_structure()
    with TemporaryDirectory(prefix='work-', dir=HERE) as temp:
        work = Path(temp)
        os.environ['TMPDIR'] = temp
        fixture = None
        if args.only != 'perf':
            fixture = judge(args, work)
            rustc = shutil.which('rustc') or Path.home() / '.cargo/bin/rustc'
            hand_dir = work / 'hand'
            hand_dir.mkdir()
            hand = build_harness(rustc, hand_dir)
            if check_cases(hand, fixture, 'hand', ('hand',)):
                return 1

        compiler, pairs = configure(work)
        failed = False
        rust_baseline_ok = False
        for _, backend in pairs:
            if args.only == 'mutants' and backend != 'rust':
                continue
            label = f'rs/{backend}'
            try:
                exe, errors = build(compiler, backend, work / backend)
                if errors:
                    raise RuntimeError(str(errors))
                differs = fixture is not None and check_cases(exe, fixture, label, ('hand', 'pruv'))
                failed |= differs
                if backend == 'rust':
                    rust_baseline_ok = not differs
                if args.only in (None, 'perf') and not differs:
                    run_perf(exe, backend, args.rounds, args.cells)
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
                print(f'{label}: {error}', file=sys.stderr, flush=True)
                failed = True
        if args.only in (None, 'mutants') and rust_baseline_ok:
            failed |= run_mutants(compiler, work, fixture)
        return int(failed)


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (ValueError, RuntimeError, OSError, subprocess.TimeoutExpired) as error:
        sys.exit(str(error))
