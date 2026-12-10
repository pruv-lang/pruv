"""LMAP-OS: compare the update batch verdicts with the TypeScript in Lair ebf521df."""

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
HAND = HERE / 'hand/updbatch.rs'
MANIFEST = HERE / 'pruv.json'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
COMMIT = 'ebf521df'

# File, line count, inclusive source ranges and SHA-256 prefixes.
SOURCES = [
    ('src/backend/engine-update-batch.ts', 126, [(10, 124, '85da95c8c96ac7b2')]),
]

# Stand-ins for the imports of the pinned file (Electron / node imports are not loaded).
HEADER = b'''import { randomUUID } from 'node:crypto';
export const ENGINE_IDS = ['codex', 'claude', 'grok', 'agy', 'opencode', 'kiro', 'gemini', 'qwen', 'copilot', 'cursor'];
class WireError extends Error {}
const wire = (key) => key;
const wireOf = (error) => error instanceof WireError ? error.message : undefined;
const isEngineOn = (id, enabled) => enabled[id];
'''

MUTANTS = [
    ('gate_closing_code', 'if closing { return 1; }', 'if closing { return 2; }'),
    ('gate_ignore_off', 'if !engine_on { return 2; }', 'if engine_on { return 2; }'),
    ('final_range_low', 'if code >= 2 && code <= 6 { return code; }', 'if code >= 3 && code <= 6 { return code; }'),
    ('final_failed_last', 'if failed { return FAILED; }', 'if failed && code == 0 { return FAILED; }'),
    ('start_active_needs_targets', 'if active { return 1; }', 'if active && n_targets > 0 { return 1; }'),
    ('start_busy_needs_targets', 'if any_busy { return 2; }', 'if any_busy && n_targets > 0 { return 2; }'),
    ('target_ignore_app', 'if on[i] != 0 && app[i] != 0 && want {', 'if on[i] != 0 && want {'),
    ('target_list_or_newer', 'want = listed[i] != 0;', 'want = listed[i] != 0 || newer[i] != 0;'),
    ('view_ignore_busy', 'if by_code == 2 && newer && !busy { return 2; }', 'if by_code == 2 && newer { return 2; }'),
    ('cancel_keeps_queued', 'out = vec_push::<i64>(move out, CANCELLED);', 'out = vec_push::<i64>(move out, states[i]);'),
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
    (dst / 'lair.ts').write_bytes(b'\n'.join(parts))
    print(f'source: lines match {COMMIT} by line number and hash', flush=True)
    return dst


def gen_cases(seed, count):
    flags = (0, 1)

    def line(tag, values):
        return ' '.join([tag, *map(str, values)])

    # G closing, engine_on; F failed, note code (0 none, 2..6 result codes, 7 any other); V on, by, newer, busy, spelling
    for values in product(flags, flags):
        yield line('G', values)
    for values in product(flags, (0, 2, 3, 4, 5, 6, 7)):
        yield line('F', values)
    for values in product(flags, range(3), flags, flags, flags):
        yield line('V', values)
    # S active, busy mask, has_list, on, app, listed, newer: exhaustive over engines 0 and 1, busy on one engine or none
    for active, busy, has_list in product(flags, (0, 1, 2, 512), flags):
        for on, app, listed, newer in product(range(4), repeat=4):
            yield line('S', (active, busy, has_list, on, app, listed, newer))
    # C running, queued, finished prefix states: every reachable shape up to three finished items
    for prefix_len in range(4):
        for prefix in product((2, 3, 4, 5, 6), repeat=prefix_len):
            for running, queued in ((0, 0), (1, 0), (1, 1), (1, 3)):
                if prefix_len == 0 and not running:
                    continue
                yield line('C', (running, queued, *prefix))

    rng = random.Random(seed)
    top = (1 << 10) - 1
    for _ in range(count):
        kind = rng.random()
        if kind < 0.7:
            busy = 0 if rng.random() < 0.6 else 1 << rng.randrange(10)
            yield line('S', (rng.randrange(2), busy, rng.randrange(2), rng.randrange(top + 1),
                             rng.randrange(top + 1), rng.randrange(top + 1), rng.randrange(top + 1)))
        else:
            length = rng.randrange(0, 6)
            running = rng.randrange(2) if length < 9 else 0
            queued = rng.randrange(0, 4) if running else 0
            if length + running + queued == 0:
                length = 1
            prefix = [rng.choice((2, 3, 4, 5, 6)) for _ in range(length)]
            yield line('C', (running, queued, *prefix))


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
        extra, error = compiler.build_llvm_objects(result['ll'], 'updbatch', str(out))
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
    for name in ('item_tiny', 'batch_targets', 'cancel_marks'):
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
