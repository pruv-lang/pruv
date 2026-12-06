"""Cross-check the refusal and owner ports against pinned Lair."""
import argparse
import itertools
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
ROOT = HERE / 'root.pruv'
MUTANTS = {
    'long_e_tail': ('3 <= n && n <= 21', '3 <= n && n <= 22'),
    'short_err_tail': ('6 <= n && n <= 64', '5 <= n && n <= 64'),
    'drop_enotdir': (
        'if string_eq(code, "ENOENT") || string_eq(code, "ENOTDIR") {',
        'if string_eq(code, "ENOENT") {',
    ),
    'lower_contract_2': ('if contract < 2 &&', 'if contract <= 2 &&'),
    'tags_before_running': (
        '    if !running { return 3; }\n    if tagged { return 4; }',
        '    if tagged { return 4; }\n    if !running { return 3; }',
    ),
    'trim_left_only': ('let hi: usize = trim_right(text, lo);', 'let hi: usize = len(text);'),
    'skip_z': ('if 65 <= byte && byte <= 90 {', 'if 65 <= byte && byte < 90 {'),
}
SPACE = ' \t\n\v\f\r'
OWNER_FLAGS = (1, 1, 1, 0, 1, 1)


def generate(seed, count):
    rng = random.Random(seed)
    codes = ['', 'E', 'ENOENT', 'ENOTDIR', 'ERR_AB', 'ERRAB', 'EAB\n', 'é', 'EéB', 'ERR_A🙂',
             'rules-conflict', 'rules-revision-required', 'rejected', 'screen-off']
    codes += ['E' + 'A' * n for n in (1, 2, 3, 19, 20, 21, 22)]
    codes += ['ERR_' + 'A' * n for n in (0, 1, 2, 59, 60, 61)]
    for template in ('EAB', 'ERR_AB_'):
        for position, byte in itertools.product(range(len(template)), 'azZ09_!\n\0é'):
            codes.append(template[:position] + byte + template[position + 1:])
    codes = list(dict.fromkeys(codes))
    for code in codes:
        yield ('system_code_shape', code)
        yield ('code_missing', code)
        for has_code, known in itertools.product(range(2), repeat=2):
            yield ('refusal_kind', has_code, known, code)
    for code, contract in itertools.product(
        ('rules-conflict', 'rules-revision-required', 'rules-unknown', 'screen-off', 'rejected', ''),
        (-1, 0, 1, 2, 3),
    ):
        yield ('lower_rules', code, contract)
        for screen, phone in itertools.product(range(2), repeat=2):
            yield ('phone_lower', code, screen, phone, contract)
    for flags in itertools.product(range(2), repeat=6):
        for login in ('', ' ', 'A', ' Foo@Bar.com ', '\t\n x', 'x\v'):
            yield ('owner_verdict', *flags, login)
    for login in ('', SPACE, 'Z', ' AZ ', '\r\nAZ\f\v', 'a\0Z', ' ' * 524287 + 'AZ' + '\t' * 524287):
        yield ('owner_login', login)
    for _ in range(count):
        prefix = rng.choice(('', 'E', 'ERR_'))
        alphabet = rng.choice(('AZ09_', 'ZAaz19_!é🙂\n', 'ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789'))
        code = prefix + ''.join(rng.choices(alphabet, k=rng.randrange(66)))
        yield ('system_code_shape', code)
        body = ''.join(rng.choices('AZaz09@._\0' + SPACE, k=rng.randrange(80)))
        left, right = (''.join(rng.choices(SPACE, k=rng.randrange(8))) for _ in range(2))
        yield ('owner_login', left + body + right)


def encoded(text):
    return 'S' + text.encode().hex()


# Exact expected values for both implementations, with JS results still obtained by VM.
KD = [
    ('KD-NBSP', ('owner_login', '\u00a0AZ\u00a0'), encoded('az'), encoded('\u00a0az\u00a0')),
    ('KD-EM-SPACE', ('owner_login', '\u2003AZ\u2003'), encoded('az'), encoded('\u2003az\u2003')),
    ('KD-BOM', ('owner_login', '\ufeffAZ\ufeff'), encoded('az'), encoded('\ufeffaz\ufeff')),
    ('KD-E-ACUTE', ('owner_login', ' ÉZ '), encoded('éz'), encoded('Éz')),
    ('KD-DOTTED-I', ('owner_login', 'İZ'), encoded('i\u0307z'), encoded('İz')),
    ('KD-BLANK', ('owner_verdict', *OWNER_FLAGS, '\u00a0\u2003\ufeff'), '5', '0'),
]


def execute(work, *command):
    return subprocess.run(
        [str(arg) for arg in command], cwd=work, text=True, capture_output=True, timeout=240,
        env={**os.environ, 'TMPDIR': str(work)},
    )


def checked(work, *command):
    result = execute(work, *command)
    if result.returncode:
        raise RuntimeError(f'{command[0]} exited {result.returncode}\n{result.stdout}{result.stderr}')
    return result.stdout


def rust_compiler():
    installed = shutil.which('rustc')
    if installed:
        return installed
    # An explicit toolchain also works in workspaces where rustup cannot update its state.
    toolchains = Path.home() / '.rustup/toolchains'
    stable = sorted(toolchains.glob('stable-*/bin/rustc'))
    return stable[0] if stable else Path.home() / '.cargo/bin/rustc'


def build(out, rustc, compiler=None, backend='rust', mutation=None, verify=True):
    out.mkdir(exist_ok=True)
    bindings = out / 'binding.rs'
    link = []
    if compiler:
        root, manifest = ROOT, HERE / 'pruv.json'
        if mutation:
            old, new = mutation
            source = ROOT.read_text()
            assert source.count(old) == 1, old
            root = out / ROOT.name
            root.write_text(source.replace(old, new))
            manifest = out / manifest.name
            shutil.copyfile(HERE / manifest.name, manifest)
        output, options = bindings, []
        if backend == 'llvm':
            output = out / 'tsrefuse.ll'
            options = ['--rust-bindings', bindings]
        if not verify:
            options.append('--no-verify')
        result = execute(out, compiler, root, '--manifest', manifest, '--backend', backend, '-o', output, *options)
        if result.returncode:
            return None, result.stdout + result.stderr
        if backend == 'llvm':
            clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
            for source, flags in (
                (output, ['-Wno-override-module']),
                (REPO / 'pruvc/runtime.c', ['-std=c11', '-DPRUV_RUST_ALLOCATOR']),
            ):
                obj = out / (source.stem + '.o')
                checked(out, clang, '-O2', *flags, '-c', source, '-o', obj)
                link += ['-C', 'link-arg=' + str(obj)]
    harness = out / 'main.rs'
    source = (HERE / 'harness.rs').read_text()
    harness.write_text(source.replace('@HAND@', str(HERE / 'hand/tsrefuse.rs')).replace('@SOL@', str(bindings)))
    runner = out / 'runner'
    config = (['--cfg', 'pruv'] if compiler else []) + (['--cfg', 'llvm'] if backend == 'llvm' else [])
    checked(out, rustc, '-O', '--edition', '2021', *config, harness, '-o', runner, *link)
    return runner, ''


def prepare(work, seed, count, copy):
    cases = list(generate(seed, count))
    all_cases = cases + [case for _, case, _, _ in KD]
    case_input = work / 'cases.txt'
    with case_input.open('w') as stream:
        for entry, *args in all_cases:
            tokens = ['x' + arg.encode().hex() if isinstance(arg, str) else str(arg) for arg in args]
            stream.write(' '.join([entry, *tokens]) + '\n')
    case_json = work / 'cases.json'
    case_json.write_text(json.dumps(all_cases))
    oracle = checked(work, 'node', HERE / 'judge.mjs', copy, case_json).splitlines()
    if len(oracle) != len(all_cases):
        raise RuntimeError(f'Node returned {len(oracle)} rows for {len(all_cases)} cases')
    print(f'Node judge: {len(cases)} cases across {len({case[0] for case in cases})} entries, {len(KD)} KD cases', flush=True)
    return case_input, cases, oracle


def compare(work, label, runner, data, compiled=False, report_kd=False):
    case_input, cases, oracle = data
    rows = checked(work, runner, 'cases', case_input).splitlines()
    if len(rows) != len(oracle):
        raise RuntimeError(f'Runner returned {len(rows)} rows, expected {len(oracle)}')
    differences = []
    for index, (actual, js) in enumerate(zip(rows, oracle)):
        columns = actual.split('|')
        if len(columns) != 1 + compiled:
            raise RuntimeError(f'Invalid result columns on row {index}')
        if index < len(cases):
            entry = cases[index][0]
            expected_js = expected_port = js
        else:
            entry, _, expected_js, expected_port = KD[index - len(cases)]
            if report_kd:
                print(f'{entry}: JS={js}, port={actual}', flush=True)
        if js != expected_js or any(column != expected_port for column in columns):
            differences.append((index, entry, expected_js, expected_port))
    print(f'{label}: {len(cases)} cases, {len(differences)} unexplained differences', flush=True)
    for difference in differences[:5]:
        index, entry, expected_js, expected_port = difference
        print(f'  {index} {entry}: expected JS={expected_js[:100]}, port={expected_port[:100]}, '
              f'got JS={oracle[index][:100]}, port={rows[index][:100]}', flush=True)
    return len(differences)


def test_mutants(work, rustc, compiler, backend, data):
    survived = False
    for name, mutation in MUTANTS.items():
        dest = work / f'{backend}-{name}'
        runner, error = build(dest, rustc, compiler, backend, mutation)
        if error:
            diagnostics = [json.loads(line) for line in error.splitlines() if line.startswith('{')]
            if not diagnostics or any(row.get('stage') != 'verify' for row in diagnostics):
                raise RuntimeError(f'{name}: {error}')
            if any(row.get('code') != 'verify_unknown' for row in diagnostics):
                print(f'{name}: killed by verifier', flush=True)
                continue
            runner, error = build(dest, rustc, compiler, backend, mutation, verify=False)
            if error:
                raise RuntimeError(f'{name}: {error}')
        killed = compare(work, name, runner, data, compiled=True)
        print(f'{name}: {"killed by judge" if killed else "SURVIVED"}', flush=True)
        survived |= not killed
    return survived


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path, default=HERE / '_lair')
    parser.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    parser.add_argument('--backend', choices=('rust', 'llvm', 'both'), default='both')
    parser.add_argument('--hand-only', action='store_true')
    parser.add_argument('--random', type=int, default=1000)
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--rounds', type=int, default=5)
    parser.add_argument('--pruvc', type=Path, default=os.environ.get('PRUVC_RS', REPO / 'pruvc-rs/target/release/pruvc'))
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1 or (args.hand_only and args.only not in (None, 'cases')):
        parser.error('Use a nonnegative random count, positive rounds, and hand-only for cases')
    rustc = rust_compiler()
    with tempfile.TemporaryDirectory(prefix='work-', dir=HERE) as directory:
        work = Path(directory)
        failed = False
        if args.only != 'perf':
            data = prepare(work, args.seed, args.random, args.lair_copy.resolve())
            runner, _ = build(work / 'hand', rustc)
            failed = bool(compare(work, 'hand', runner, data, report_kd=True))
        if args.hand_only:
            return int(failed)
        backends = ('rust', 'llvm') if args.backend == 'both' else (args.backend,)
        compiler = args.pruvc.resolve()
        for backend in backends:
            try:
                runner, error = build(work / backend, rustc, compiler, backend)
                if error:
                    raise RuntimeError(error)
                if args.only in (None, 'cases'):
                    failed |= bool(compare(work, backend, runner, data, compiled=True))
                if args.only in (None, 'mutants'):
                    failed |= test_mutants(work, rustc, compiler, backend, data)
                if args.only in (None, 'perf'):
                    print(f'{backend} perf (smoke)\n{checked(work, runner, "perf", args.rounds)}', end='')
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
                print(f'{backend}: {error}', flush=True)
                failed = True
        return int(failed)


if __name__ == '__main__':
    raise SystemExit(main())
