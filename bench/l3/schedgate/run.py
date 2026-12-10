"""Compare schedule gates with the TypeScript in Lair dc75b4738."""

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
HAND = HERE / 'hand/schedgate.rs'
MANIFEST = HERE / 'pruv.json'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
COMMIT = 'dc75b4738'

# File, line count, inclusive source ranges and SHA-256 prefixes.
SOURCES = [
    ('src/backend/schedule-limit-gate.ts', 31, [(1, 31, '064089b28948b2c5')]),
    ('src/backend/automation/action-setup.ts', 203, [
        (26, 29, '48673feb763b0536'),
        (32, 36, 'ba2516e300059fd6'),
        (39, 43, '662c703bf415aeb1'),
    ]),
]

MUTANTS = [
    ('poll_interval', 'return 1000;', 'return 1001;'),
    ('recovery_interval', 'return 5000;', 'return 4999;'),
    ('allow_github', ' || facts.repeat == RepeatKind::Github {', ' {'),
    ('ignore_done_reason',
     'return Some(!facts.paused && (!facts.done || (facts.repeat == RepeatKind::Once && facts.done_reason_once)));',
     'return Some(!facts.paused && (!facts.done || facts.repeat == RepeatKind::Once));'),
    ('done_reason_for_other',
     'return Some(!facts.paused && (!facts.done || (facts.repeat == RepeatKind::Once && facts.done_reason_once)));',
     'return Some(!facts.paused && (!facts.done || facts.done_reason_once));'),
    ('ingest_disabled', 'if found.wake == Wake::NoScript || found.wake == Wake::NoOn { return None; }',
     'if found.wake == Wake::NoScript || found.wake == Wake::NoOn { return Some(false); }'),
    ('ingest_accepts_no_on', 'if found.wake == Wake::NoScript || found.wake == Wake::NoOn {',
     'if found.wake == Wake::NoScript {'),
    ('allow_other_source', 'if spec.wake != Wake::Connector {', 'if spec.wake == Wake::NoScript {'),
    ('connector_accepts_webhook', 'if spec.wake != Wake::Connector {',
     'if spec.wake != Wake::Connector && spec.wake != Wake::Webhook {'),
    ('ignore_empty_cwd', 'if len(cwd) > 0 { return cwd; }', 'if len(cwd) >= 0 { return cwd; }'),
    ('late_settle', 'polls >= undecided_max_polls()', 'polls > undecided_max_polls()'),
    ('poll_when_closing', 'closing || polls >= undecided_max_polls()', 'polls >= undecided_max_polls()'),
    ('early_recovery_forget', 'polls > recovery_undecided_max()', 'polls >= recovery_undecided_max()'),
    ('wrong_recovery_count', 'return Some(polls);', 'return Some(polls - 1);'),
]


def run(command, timeout=120):
    result = subprocess.run(command, capture_output=True, text=True, encoding='utf-8', timeout=timeout)
    if result.returncode:
        raise RuntimeError(f'{command[0]} exited with {result.returncode}\n{result.stdout}{result.stderr}')
    return result.stdout


def lair_copy(source_dir, work):
    dst = work / 'lair'
    dst.mkdir()
    parts = []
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
    parts.append(b'export { ingestTask, connectorSpec, RECOVERY_UNDECIDED_MAX, recoveryPolls };\n')
    (dst / 'lair.ts').write_bytes(b'\n'.join(parts))
    print(f'source: four ranges match {COMMIT} by line number and hash', flush=True)
    return dst


def cwd_token(value):
    return value.encode('utf-8').hex() or '-'


WAKES = ('noscript', 'noon', 'webhook', 'connector')
REPEATS = ('once', 'github', 'other')
STATES = ('spends', 'clear', 'undecided')
PROJECT = '/project'


def fixed_cases():
    # LMAPWXWY-T1: control and quoting characters in the connector cwd, alone, appended and prepended.
    marks = [chr(i) for i in range(32)] + ['"', '\\', '\u2028', '\u2029', '\ufeff']
    for mark in marks:
        for cwd in (mark, '/connector' + mark, mark + '/connector'):
            yield 'D ' + cwd_token(cwd)
    yield 'D ' + cwd_token('')
    yield 'D absent'


def gen_cases(seed, count):
    flags = (0, 1)
    facts = [('-',), *product(WAKES, REPEATS, flags, flags, flags)]
    fields = {
        'A': (facts,),
        'I': (facts,),
        'C': (facts,),
        'D': (['absent', *map(cwd_token, ['', '/connector', PROJECT, '한글/é/😀'])],),
        'S': (STATES, flags, (0, 1, 28, 29, 30, 31, 32, 2**63 - 1, 2**64 - 1)),
        'R': (STATES, ('-', 1, 2, 3, 4, 5, 6)),
    }

    def line(tag, values):
        words = []
        for value in values:
            words.extend(value if isinstance(value, tuple) else (value,))
        return ' '.join([tag, *map(str, words)])

    yield 'T'
    for tag, choices in fields.items():
        for values in product(*choices):
            yield line(tag, values)
    yield from fixed_cases()

    rng = random.Random(seed)
    for _ in range(count):
        tag = rng.choice(tuple(fields))
        if tag == 'D':
            values = (cwd_token(''.join(rng.choices('abc /한é😀\n\0', k=rng.randrange(20)))),)
        elif tag == 'S':
            values = (rng.choice(STATES), rng.randrange(2), rng.randrange(65))
        else:
            values = [rng.choice(options) for options in fields[tag]]
        yield line(tag, values)


def judge(args, work):
    dst = lair_copy(args.lair_copy, work)
    cases = list(gen_cases(args.seed, args.random))
    path = work / 'cases.txt'
    path.write_text('\n'.join(cases) + '\n', encoding='utf-8')
    expected = run(['node', HERE / 'judge.mjs', dst, path]).splitlines()
    if len(expected) != len(cases):
        raise RuntimeError(f'Node produced {len(expected)} results for {len(cases)} cases')
    print(f'Node: {len(cases)} cases, fixed {len(list(fixed_cases()))}', flush=True)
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
        extra, error = compiler.build_llvm_objects(result['ll'], 'schedgate', str(out))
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
        name, lane, ns, lo, hi, peak = line.split()
        rows.setdefault(name, {})[lane] = (int(ns), f'{lo}..{hi}', int(peak))
    for name in ('action_task', 'recovery_step', 'settle_step'):
        hand, hand_alloc, hand_peak = rows[name]['hand']
        pruv, pruv_alloc, pruv_peak = rows[name]['pruv']
        print(f'rs/{backend} {name} {cell}: median ns hand={hand} pruv={pruv} '
              f'ratio={pruv / max(hand, 1):.3f} allocations/round '
              f'hand={hand_alloc} pruv={pruv_alloc} peak heap bytes '
              f'hand={hand_peak} pruv={pruv_peak}', flush=True)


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
