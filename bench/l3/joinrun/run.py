"""Judge the pinned Lair rules against hand Rust and both Pruv back ends."""
import argparse
import importlib.util
from itertools import product
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
COMMIT = '8bd72631'
SOURCES = ('src/renderer/participant-run-ui.ts', 'src/shared/contracts.ts')
MUTANTS = [
    ('policy_default_off', 'allowed == 2;', 'allowed != 1;'),
    ('ignores_empty_project', 'has_view && len(project_id) != 0 && listed;', 'has_view && listed;'),
    ('accepts_wrong_person', '|| !string_eq(run_as_person, view_person) {', '{'),
    ('skips_digits', 'if ascii_alnum(byte) {', 'if ascii_alnum(byte) && byte >= 65 {'),
    ('does_not_trim_leading_space', 'let lo: usize = skip_space(model);', 'let lo: usize = 0;'),
]


def execute(cmd, *, binary=False):
    result = subprocess.run([str(arg) for arg in cmd], capture_output=True, timeout=600)
    if result.returncode:
        detail = (result.stdout + result.stderr).decode('utf-8', errors='replace')
        raise RuntimeError(f'{cmd[0]} exited {result.returncode}\n{detail}')
    return result.stdout if binary else result.stdout.decode('utf-8')


def source_dir(directory, work):
    if directory:
        return directory.resolve()
    repo = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
    for source in SOURCES:
        path = work / 'lair' / source
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(execute(['git', '-C', repo, 'show', f'{COMMIT}:{source}'], binary=True))
    return work / 'lair'


def generate(seed, count):
    flags = (False, True)
    ids = ('', 'person', ' ', '\0', 'é', 'e\u0301', '🦀')
    tails = (None, '', '.', '-----', 'a', '0', 'Z', '9', '/', ':', '@', '[', '\x60', '{',
             '🌱é…A🌟', '...é', '\0!0', '.' * 16384 + 'a', '.' * 16384)
    engines = (-1, 0, 1, 2, -(2**53), 2**53)
    for op in ('boundary_code', 'keys_line_mask', 'owner_sees', 'project_id_source', 'run_open'):
        for args in product(flags, repeat=2):
            yield op, *args
    for args in product(flags, flags, range(3), flags, flags):
        yield 'run_allow_state', *args
    for flag in flags:
        yield 'toggle_needs_confirm', flag
    for args in product(ids, flags):
        yield 'run_view_present', *args
    for args in product(flags, (*ids, None), flags):
        yield 'may_run', *args
    for n in range(4):
        for roles in product((0, 1), repeat=n):
            yield 'is_editor', list(roles)
    for engine in engines:
        yield 'participant_run_provider', engine
    for args in product(flags, flags, ids, ids[1:], flags, engines):
        yield 'run_session_provider', *args
    for tail in tails:
        yield 'key_tail_start', tail
        yield 'has_key_tail', tail
        for busy in flags:
            yield 'remove_disabled', tail, busy

    spaces = ('', '\t', '\n', '\v', '\f', '\r', ' ', ' \t\r ', '\0', '\u0085',
              '\u00a0', '\u3000', '\ufeff')
    for space in spaces:
        for model, engine in product(('sonnet', 'gpt-5.6-luna'), engines):
            yield 'default_model_swap', space + model + space, engine
        for busy in flags:
            yield 'input_blocked', space, busy
            yield 'input_blocked', space + 'a', busy

    rng = random.Random(seed)
    samples = ('a', '9', 'Z', '.', '🌟', '\0', '\t', '\v', ' ', 'é', '\u00a0', 'sonnet', 'gpt-5.6-luna')
    for _ in range(count):
        value = ''.join(rng.choices(samples, k=rng.randrange(20)))
        person = rng.choice(ids[1:])
        yield 'key_tail_start', value
        yield 'remove_disabled', value, rng.choice(flags)
        yield 'input_blocked', value, rng.choice(flags)
        yield 'has_key_tail', value
        yield 'default_model_swap', value, rng.choice(engines)
        yield 'is_editor', rng.choices((0, 1), weights=(10, 1), k=rng.randrange(30))
        yield 'run_session_provider', *rng.choices(flags, k=2), rng.choice((person, value)), person, rng.choice(flags), rng.choice(engines)
        yield 'may_run', rng.choice(flags), value, rng.choice(flags)


def encode(value):
    if value is None or isinstance(value, str):
        return 'x' + (value or '').encode('utf-8').hex()
    if isinstance(value, list):
        return 'a' + ','.join(map(str, value))
    return str(int(value))


def rust_runner(rustc, out, bindings=None, extra=()):
    out.mkdir(parents=True, exist_ok=True)
    source = (HERE / 'harness.rs').read_text().replace('@HAND@', str(HERE / 'hand/joinrun.rs'))
    flags = []
    if bindings:
        source = source.replace('@SOL@', str(bindings))
        flags += ['--cfg', 'pruv']
    main = out / 'main.rs'
    main.write_text(source, encoding='utf-8')
    exe = out / 'runner'
    execute([rustc, '-O', '--edition', '2021', '-C', 'target-cpu=native', *flags, main, '-o', exe, *extra])
    return exe


def build(g2, backend, out, root):
    out.mkdir(parents=True, exist_ok=True)
    result = g2.compile_pruv('rs', str(root), str(out), backend,
                             ['--manifest', str(root.with_name('pruv.json'))])
    if result['rc']:
        return None, result['errors'] or result['stderr'] or result['rc']
    extra = []
    if result['ll']:
        extra, error = g2.llvm_lto.host_objects(
            g2.RUSTC, g2.CLANG, result['ll'], Path(g2.ROOT) / "pruvc/runtime.c", str(out), 'joinrun', native=True)
        if error:
            raise RuntimeError(error)
    return rust_runner(g2.RUSTC, out, result['rs'], extra), None


def check(exe, case_path, cases, expected, paired=False):
    rows = execute([exe, 'cases', case_path]).splitlines()
    if len(rows) != len(expected):
        raise RuntimeError(f'Expected {len(expected)} answers, received {len(rows)}')
    differences = []
    for case, row, want in zip(cases, rows, expected):
        columns = list(map(int, row.split('|')))
        if len(columns) != 1 + paired or (paired and columns[0] != want):
            raise RuntimeError(f'Invalid paired result for {case!r}: {row}')
        if columns[-1] != want:
            differences.append((case, want, columns[-1]))
    return differences


def mutants(g2, backend, out, case_path, cases, expected):
    source = (HERE / 'root.pruv').read_text()
    killed = 0
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f'Expected one edit site for {name}')
        mutant = out / name
        mutant.mkdir(parents=True)
        root = mutant / 'root.pruv'
        root.write_text(source.replace(old, new), encoding='utf-8')
        shutil.copyfile(HERE / 'pruv.json', mutant / 'pruv.json')
        exe, error = build(g2, backend, mutant, root)
        if error:
            if not isinstance(error, list) or not all(
                item.get('stage') == 'verify' and item.get('code') not in ('verify_unknown', 'verify_resource_limit', 'verify_timeout') for item in error
            ):
                raise RuntimeError(f'{name}: build failed: {error}')
            detail = 'verifier killed'
            killed += 1
        else:
            differences = check(exe, case_path, cases, expected, paired=True)
            detail = f'judge killed ({len(differences)} differences)' if differences else 'SURVIVED'
            killed += bool(differences)
        print(f'rs/{backend} {name}: {detail}', flush=True)
    print(f'rs/{backend}: {killed}/{len(MUTANTS)} mutants killed', flush=True)
    return killed == len(MUTANTS)


def run(args, work):
    os.environ['TMPDIR'] = str(work)
    failed = False
    if args.only != 'perf':
        cases = list(generate(args.seed, args.random))
        case_path = work / 'cases.txt'
        case_path.write_text(''.join(
            op + ' ' + ' '.join(map(encode, fields)) + '\n' for op, *fields in cases), encoding='utf-8')
        json_path = work / 'cases.json'
        json_path.write_text(json.dumps(cases), encoding='utf-8')
        oracle = json.loads(execute(['node', HERE / 'judge.mjs', source_dir(args.lair_copy, work), json_path]))
        expected = oracle['observed']
        if len(expected) != len(cases):
            raise RuntimeError('Judge returned the wrong number of answers')
        by_rule = {}
        for case, verdict in sorted(oracle['kd'].items()):
            by_rule.setdefault(case.split(' ', 1)[0], []).append((case, verdict))
        for rule, rows in by_rule.items():
            case, verdict = rows[0]
            print(f'KD {rule}: {len(rows)} cases, e.g. {case}: Lair={verdict["lair"]}, '
                  f'ASCII spec={verdict["spec"]}', flush=True)

    if args.only in (None, 'cases', 'hand'):
        rustc = os.environ.get('RUSTC') or shutil.which('rustc') or Path.home() / '.cargo/bin/rustc'
        differences = check(rust_runner(rustc, work / 'hand'), case_path, cases, expected)
        print(f'hand: {len(cases)} cases, {len(differences)} unexplained differences', flush=True)
        for row in differences[:3]:
            print(repr(row))
        failed |= bool(differences)
        if args.only == 'hand':
            return failed

    spec = importlib.util.spec_from_file_location('common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    g2, _ = common.configure(work)
    for _, backend in common.PAIRS:
        try:
            out = work / backend
            if args.only != 'mutants':
                exe, error = build(g2, backend, out, HERE / 'root.pruv')
                if error:
                    raise RuntimeError(error)
            if args.only in (None, 'cases'):
                differences = check(exe, case_path, cases, expected, paired=True)
                print(f'rs/{backend}: {len(cases)} cases, {len(differences)} unexplained differences', flush=True)
                for row in differences[:3]:
                    print(repr(row))
                failed |= bool(differences)
            if args.only in (None, 'mutants'):
                failed |= not mutants(g2, backend, out / 'mutants', case_path, cases, expected)
            if args.only in (None, 'perf'):
                print(f'rs/{backend} smoke\n{execute([exe, "perf", args.rounds])}', end='', flush=True)
        except (OSError, RuntimeError, subprocess.TimeoutExpired) as exc:
            failed = True
            print(f'rs/{backend}: {exc}', file=sys.stderr, flush=True)
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=['hand', 'cases', 'mutants', 'perf'])
    parser.add_argument('--lair-copy', type=Path)
    parser.add_argument('--rounds', type=int, default=5)
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=1000)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error('Use positive rounds and a nonnegative random count')
    with tempfile.TemporaryDirectory(prefix='.run-', dir=HERE) as temporary:
        try:
            return int(run(args, Path(temporary)))
        except (OSError, RuntimeError, subprocess.TimeoutExpired) as exc:
            print(exc, file=sys.stderr)
            return 1


if __name__ == '__main__':
    sys.exit(main())
