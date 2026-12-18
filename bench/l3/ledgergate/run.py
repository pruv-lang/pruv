"""Compare ledger decisions with TemporaryLedger from Lair 16373fdf."""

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
HAND = HERE / 'hand/ledgergate.rs'
MANIFEST = HERE / 'pruv.json'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
COMMIT = '16373fdf'
SOURCE = 'src/backend/temp-ledger.ts'
SHA256 = '55633516718ac6c92dad9cf9c40b3e7903a670210749140719bd9af6147c6c35'
MAX_SAFE = 9007199254740991

MUTANTS = [
    ('wrong_separator', 'return b == 45;', 'return b == 46;'),
    ('reject_upper_hex', '(65 <= b && b <= 70) || (97 <= b && b <= 102);',
     '(97 <= b && b <= 102);'),
    ('draft_limit', 'text_units > 50000', 'text_units >= 50000'),
    ('ignore_resend_text', 'current_rev == expected + 1 && same_text {',
     'current_rev == expected + 1 {'),
    ('clear_wrong_revision', 'if has_rev && current_rev == rev && same_text {',
     'if has_rev && current_rev != rev && same_text {'),
    ('dispatch_skip_missing', 'dispatch_step(state != -1, state) == 2 {',
     'dispatch_step(state != -1, state) == 2 && state != -1 {'),
    ('rebind_empty', 'state == 1 && rebind && len(exec_id) > 0 {',
     'state == 1 && rebind {'),
    ('complete_queued', 'if found && (state == 3 || state == 4 || state == 1) {',
     'if found && (state == 3 || state == 4 || state == 1 || state == 2) {'),
]


def run(command, timeout=120, **kwargs):
    result = subprocess.run(command, capture_output=True, text=True, encoding='utf-8',
                            timeout=timeout, **kwargs)
    if result.returncode:
        raise RuntimeError(f'{command[0]} exited with {result.returncode}\n{result.stdout}{result.stderr}')
    return result.stdout


def lair_copy(source_dir, work):
    if source_dir is None:
        source = subprocess.run(['git', '-C', LAIR, 'show', f'{COMMIT}:{SOURCE}'],
                                check=True, capture_output=True, timeout=120).stdout
    else:
        source = (source_dir / SOURCE).read_bytes()
    if len(source.splitlines()) != 196 or hashlib.sha256(source).hexdigest() != SHA256:
        raise ValueError(f'{SOURCE} does not match {COMMIT} by line count and SHA-256')

    dst = work / 'lair'
    dst.mkdir()
    import_path = b"from '../shared/i18n/wire';"
    if source.count(import_path) != 1:
        raise ValueError('unexpected wire import')
    (dst / 'lair.ts').write_bytes(source.replace(import_path, b"from './wire.mjs';"))
    (dst / 'wire.mjs').write_text(
        'export const wire = key => key;\n'
        'export class WireError extends Error {\n'
        '  constructor(key, message) { super(message); this.wire = key; }\n'
        '}\n', encoding='utf-8')
    print(f'source: {COMMIT}, 196 lines, SHA-256 {SHA256}', flush=True)
    return dst


def token(value):
    return value.encode('utf-8').hex() or '-'


def gen_cases(seed, count):
    host = 'abcdef00-0000-0000-0000-000000000001'
    request = host[:-1] + '2'
    session = host[:-1] + '3'
    h, r, s = map(token, (host, request, session))
    digest = token('ab' * 32)
    counts = (-1, 0, 1, MAX_SAFE - 1, MAX_SAFE, MAX_SAFE + 1, 'f', '#', '~')
    ids = [h, token(host.upper()), '-', '#', '~', *(token(x) for x in (
        host[:-1], host + '1', host + '\n', host + '\0', host[:-1] + 'g',
        host[:-1] + '１', host[:-1] + 'é', host.replace('-', '_'),
        '01234567-89aB-cDeF-aBcD-1234567890aB',
    ))]
    for position in (8, 13, 18, 23):
        ids.append(token(host[:position] + '0' + host[position + 1:]))
    hashes = [token(x) for x in ('', 'a' * 63, 'a' * 64, 'F' * 64, '0' * 64, 'a' * 65,
              'a' * 63 + 'g', 'a' * 62 + 'é', 'a' * 64 + '\n', 'a' * 63 + '\0')]
    flags = (0, 1)
    states = range(9)
    execs = ('~', '-', token('run'), token('RUN'), token('다른 실행'))
    fields = {
        'N': (counts,), 'I': (ids,), 'H': (hashes,), 'V': ((0, 1, MAX_SAFE - 1),),
        'S': ((-1, 0, 1, 49999, 50000, 50001), counts, (0, 1, 2, MAX_SAFE - 1, MAX_SAFE), flags),
        'C': (flags, counts, (0, 1, MAX_SAFE), flags),
        'L': (ids, ids), 'B': (ids,), 'R': (ids, ids),
        'F': ((h, r, token(host.upper())), (s, r, token(session.upper())), (h,), (s,), states, flags),
        'G': ((h, r, token(host.upper())), (s, r), (h,), (s,), states, flags),
        'D': (flags, states, flags), 'W': (flags, states, flags),
        'M': (flags, states, flags, flags), 'T': (flags, states),
        'A': (flags, flags, states, flags, execs, execs),
        'E': (flags, states, tuple((int(x != '~'), x) for x in execs), execs[1:]),
    }

    def line(tag, values):
        if tag == 'E':
            found, state, (present, row_exec), exec_id = values
            values = (found, state, present, row_exec, exec_id)
        return ' '.join([tag, *map(str, values)])

    for tag, choices in fields.items():
        for values in product(*choices):
            yield line(tag, values)

    baseline = (h, r, s, 1, digest, 0, 0, 0, 1, 0, 0, 0, 0, '-')
    prepare_fields = (ids, ids, ids, flags, hashes, (-1, 0, 199999, 200000, 200001),
                      counts, states, flags, flags, counts[:-1], (0, 1, MAX_SAFE),
                      flags, (digest, token('AB' * 32), token('cd' * 32)))
    yield line('P', baseline)
    for index, choices in enumerate(prepare_fields):
        for value in choices:
            variant = list(baseline)
            variant[index] = value
            if index in (10, 11):
                variant[9] = 1
            if index == 13:
                variant[12] = 1
            yield line('P', variant)
    for payload, boot, draft, current, existing in product(
            (200000, 200001), (0, MAX_SAFE), (0, 1, MAX_SAFE, MAX_SAFE + 1),
            (0, 1, MAX_SAFE), (0, 1)):
        yield line('P', (h, r, s, 1, digest, payload, boot, 0, 1, 1, draft, current, existing, digest))
    for host_id, boot in product(ids, counts):
        for tail in ((), (r,), (r, r), (r, s), (r, '-'), ('#', r), ('~', r)):
            yield line('J', (host_id, boot, 0, *tail))
        for request_id in [x for x in ids if x not in ('~', '#')]:
            yield line('J', (host_id, boot, 1, request_id))

    yield 'U'
    for length in (1, 2, 3):
        for rows in product(range(-1, 9), repeat=length):
            yield line('U', rows)

    rng = random.Random(seed)
    for _ in range(count):
        tag = rng.choice((*fields, 'P', 'J', 'U'))
        if tag == 'U':
            values = [rng.randrange(-1, 9) for _ in range(rng.randrange(20))]
        elif tag == 'J':
            values = (rng.choice(ids), rng.choice(counts), 0,
                      *rng.choices(ids, k=rng.randrange(10)))
        elif tag == 'P':
            values = [rng.choice(options) if rng.random() < 0.25 else default
                      for options, default in zip(prepare_fields, baseline)]
        elif tag in ('I', 'H'):
            sample = list(host if tag == 'I' else 'ab' * 32)
            for _ in range(rng.randrange(5)):
                sample[rng.randrange(len(sample))] = rng.choice('0269aAfFg-한😀\n\0')
            values = (token(''.join(sample)),)
        else:
            values = [rng.choice(options) for options in fields[tag]]
        yield line(tag, values)


def judge(args, work):
    dst = lair_copy(args.lair_copy, work)
    cases = list(gen_cases(args.seed, args.random))
    path = work / 'cases.txt'
    path.write_text('\n'.join(cases) + '\n', encoding='utf-8')
    expected = run(['node', HERE / 'judge.mjs', dst, path]).splitlines()
    if len(expected) != len(cases) or any(not re.fullmatch(r'-?\d+', s) for s in expected):
        raise RuntimeError(f'Node output invalid: {len(expected)} results for {len(cases)} cases')
    print(f'Node: {len(cases)} cases and oracle results', flush=True)
    return path, cases, expected


def configure(work):
    spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    compiler = common.configure(work)[0]
    compiler.RUSTC = os.environ.get('RUSTC', compiler.RUSTC)
    return compiler, common.PAIRS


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
        extra, error = compiler.build_llvm_objects(result['ll'], 'ledgergate', str(out))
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
            if any(error.get('stage') not in ('verify', 'proof') for error in errors):
                raise RuntimeError(f'{name}: unexpected compiler failure: {errors}')
            if all(error.get('code') in ('verify_unknown', 'verify_resource_limit', 'verify_timeout') for error in errors):
                raise RuntimeError(f'{name}: proof inconclusive')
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
    for name in ('accept_code', 'identifier_ok'):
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
    parser.add_argument('--oracle-only', action='store_true', help='run fixture generation and Node only')
    parser.add_argument('--lair-copy', type=Path)
    parser.add_argument('--random', type=int, default=3000)
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--rounds', type=int, default=11)
    parser.add_argument('--cells', choices=['M'], default='M')
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error('expected positive rounds and nonnegative random count')

    if args.oracle_only and args.only not in (None, 'cases'):
        parser.error('--oracle-only requires cases')
    check_structure()
    with TemporaryDirectory(prefix='work-', dir=HERE) as temp:
        work = Path(temp)
        os.environ['TMPDIR'] = temp
        fixture = None
        if args.only != 'perf':
            fixture = judge(args, work)
            if args.oracle_only:
                return 0
            rustc = os.environ.get('RUSTC') or shutil.which('rustc') or Path.home() / '.cargo/bin/rustc'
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
        if args.only in (None, 'mutants'):
            if rust_baseline_ok:
                failed |= run_mutants(compiler, work, fixture)
            else:
                print('mutants: rs/rust baseline failed', file=sys.stderr)
                failed = True
        return int(failed)


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (ValueError, RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
