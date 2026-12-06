"""고정된 Lair TypeScript 판정과 Rust·Pruv 포트를 비교한다."""
import argparse
from itertools import product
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
MANIFEST = HERE / 'pruv.json'
NAMES = (
    'status shutdown pair password-create devices device-rename device-permission device-revoke '
    'address-list address-add address-remove address-via backup restore job-status terminal-forget '
    'maintenance-start maintenance-status maintenance-cancel update-restart'
).split()
MUTANTS = {
    'path_exclusive': ('if len(socket) <= max_sock_path(darwin)', 'if len(socket) < max_sock_path(darwin)'),
    'line_exclusive': ('if len(line) <= max_line()', 'if len(line) < max_line()'),
    'skip_nonce': ('    if nonce_ok(has_boot_nonce, nonce, boot) == 0 { return 3; }\n', ''),
    'action_typo': ('equal_bytes(bytes, "shutdown")', 'equal_bytes(bytes, "shutdovvn")'),
    'reason_199': ('if u + width > 200', 'if u + width > 199'),
    'address_301': ('every_string && max_units <= 300 {', 'every_string && max_units <= 301 {'),
    'count_17': ('count <= 16 && every_string && max_units <= 300 {',
                 'count <= 17 && every_string && max_units <= 300 {'),
    'directory_755': ('if (mode & 511) != 448', 'if (mode & 511) != 493'),
    'socket_as_regular': ('if (mode & 61440) != 49152', 'if (mode & 61440) != 32768'),
    'skip_socket_owner': ('    if has_uid && !uid_match { return 4; }\n', ''),
    'darwin_108': ('if darwin { return 104; }', 'if darwin { return 108; }'),
}
CODES = {
    'max_sock_path': {104, 108}, 'max_line': {131072}, 'action_code': set(range(21)),
    'manage_dir_code': set(range(4)), 'socket_file_code': set(range(5)),
    'request_field_ok': {0, 2, 3}, 'forget_code': {0, 1, 2},
    'address_units': set(range(302)),
}
CODES.update(dict.fromkeys((
    'request_line_ok', 'sock_path_ok', 'nonce_ok', 'reason_cut_split', 'addresses_ok',
), {0, 1}))


def make_cases():
    cases = [('max_sock_path', False), ('max_sock_path', True), ('max_line',)]
    valid = json.dumps({'action': 'status', 'bootNonce': ''}, separators=(',', ':'))
    padded = valid[:-1] + ',"pad":"'
    for length in (0, 1, 131071, 131072, 131073):
        for char in ('x', 'é', '😀'):
            size = len(char.encode())
            if length >= len(padded) + 2:
                # JSON permits UTF-8 in the field and spaces after the value.
                n, rest = divmod(length - len(padded) - 2, size)
                line = padded + char * n + '"}' + ' ' * rest
            else:
                line = ' ' * length
            assert len(line.encode()) == length
            cases.append(('request_line_ok', line))
    cases.append(('request_line_ok', 'x' * 131072))

    suffix = '/private/manage.sock'
    for mac, length, char in product((False, True), (103, 104, 105, 107, 108, 109), ('x', 'é', '😀')):
        n, rest = divmod(length - len(suffix) - 1, len(char.encode()))
        cases.append(('sock_path_ok', '/' + char * n + 'x' * rest, mac))

    for name in NAMES:
        cases.append(('action_code', name))
        cases.append(('request_field_ok', name, '부팅', '부팅', False, False))
        for index in range(len(name)):
            cases.append(('action_code', name[:index] + '_' + name[index + 1:]))
        cases.extend([('action_code', name[:-1]), ('action_code', name + 'x')])
    for value in ('', '상태', 'STATUS', 'status\0', 1, None):
        cases.append(('action_code', value))

    nonces = ('', 'é', 'e\u0301', '🔑', 'a\0b', 1, None)
    for nonce, boot, missing in product(nonces, ('', 'é', '🔑', 'a\0b', '1'), (False, True)):
        cases.append(('nonce_ok', nonce, boot, missing))
    for action, nonce, missing_action, missing_nonce in product(
        ('status', 'bad', 1, None), ('', 'bad', 1, None), (False, True), (False, True),
    ):
        cases.append(('request_field_ok', action, nonce, '', missing_action, missing_nonce))
    cases.extend(('forget_code', value) for value in (
        'terminal-helper', 'last-cleanup', 'terminal-helpeR', 'last-cleanupx', '', 1, None,
    ))

    for prefix, char, tail in product(range(197, 203), ('x', 'é', '한'), ('', '😀', '😀a', '😀😀', '한😀')):
        reason = char * prefix + tail
        cases.extend((entry, reason) for entry in ('reason_cut_len', 'reason_cut_split'))
    for text in ('', '😀' * 100, '😀' * 101, 'x' * 65536):
        cases.extend((entry, text) for entry in ('reason_cut_len', 'reason_cut_split'))

    for length in range(302):
        cases.append(('address_units', '😀' * (length // 2) + 'é' * (length % 2)))
        cases.append(('address_units', 'a' * length))
    cases.append(('address_units', '한' * (253 * 1024 // 3)))
    for count, length, non_string in product((0, 1, 15, 16, 17), (0, 299, 300, 301), (False, True)):
        addresses = [''] * count
        if count:
            addresses[-1] = 1 if non_string else '😀' * (length // 2) + '한' * (length % 2)
        cases.append(('addresses_ok', addresses))
    cases.extend(('addresses_ok', value) for value in (None, 'addresses', {'0': '', 'length': 1}))

    modes = (0, 0o600, 0o700, 0o755, 0o40700, 0o44700, 0o100600,
             0o140577, 0o140600, 0o140601, 0o144600, 0o140700, -1, 2**32 + 0o140600)
    for mode, symlink, uid, matched in product(modes, (False, True), (False, True), (False, True)):
        cases.append(('socket_file_code', symlink, mode, uid, matched))
        for directory in (False, True):
            cases.append(('manage_dir_code', symlink, directory, mode, uid, matched))

    rng = random.Random(0x330F069F)
    for _ in range(4300):
        text = ''.join(rng.choices('aé한😀\0', k=rng.randrange(250)))
        cases.extend((entry, text) for entry in ('reason_cut_len', 'reason_cut_split', 'address_units'))
        name = rng.choice(NAMES)
        index = rng.randrange(len(name))
        cases.append(('action_code', rng.choice((name, name[:index] + rng.choice('Xé😀') + name[index + 1:]))))
        nonce = rng.choice((text, text + 'x', len(text)))
        cases.append(('nonce_ok', nonce, text, rng.random() < 0.1))
    return cases


def harness_row(case):
    entry, *args = case
    if entry == 'sock_path_ok':
        directory, mac = args
        args = [directory + '/private/manage.sock', mac]
    elif entry == 'nonce_ok':
        nonce, boot, missing = args
        args = [isinstance(nonce, str) and not missing, nonce if isinstance(nonce, str) else '', boot]
    elif entry == 'request_field_ok':
        action, nonce, boot, missing_action, missing_nonce = args
        args = [isinstance(action, str) and not missing_action, action if isinstance(action, str) else '',
                isinstance(nonce, str) and not missing_nonce, nonce if isinstance(nonce, str) else '', boot]
    elif entry == 'forget_code':
        value, = args
        args = [isinstance(value, str), value if isinstance(value, str) else '']
    elif entry == 'action_code':
        args = [args[0] if isinstance(args[0], str) else '']
    elif entry == 'addresses_ok':
        values, = args
        is_array = isinstance(values, list)
        items = values if is_array else []
        units = (min(301, len(item.encode('utf-16-le')) // 2) for item in items if isinstance(item, str))
        args = [is_array, len(items), all(isinstance(item, str) for item in items), max(units, default=0)]
    tokens = ((value.encode().hex() or '-') if isinstance(value, str) else str(int(value)) for value in args)
    return ' '.join([entry, *tokens]) + '\n'


def execute(work, *command):
    return subprocess.run(
        [str(arg) for arg in command], cwd=work, text=True, capture_output=True,
        timeout=240, env={**os.environ, 'TMPDIR': str(work)},
    )


def checked(work, *command):
    result = execute(work, *command)
    if result.returncode:
        raise RuntimeError(f'{command[0]} exited {result.returncode}\n{result.stdout}{result.stderr}')
    return result.stdout


def rust_compiler():
    stable = sorted((Path.home() / '.rustup/toolchains').glob('stable-*/bin/rustc'))
    return shutil.which('rustc') or (stable[0] if stable else Path.home() / '.cargo/bin/rustc')


def build(out, compiler=None, backend='rust', mutation=None, verify=True):
    out.mkdir(exist_ok=True)
    bindings = out / 'binding.rs'
    flags = []
    if compiler:
        root, manifest = ROOT, MANIFEST
        if mutation:
            before, after = mutation
            source = ROOT.read_text()
            if source.count(before) != 1:
                raise RuntimeError(f'Expected one mutation site for {before!r}')
            root, manifest = out / ROOT.name, out / MANIFEST.name
            root.write_text(source.replace(before, after))
            shutil.copyfile(MANIFEST, manifest)
        output = out / 'lifereq.ll' if backend == 'llvm' else bindings
        options = ['--rust-bindings', bindings] if backend == 'llvm' else []
        if not verify:
            options.append('--no-verify')
        result = execute(out, compiler, root, '--manifest', manifest, '--backend', backend, '-o', output, *options)
        if result.returncode:
            return None, result.stdout + result.stderr
        flags.extend(['--cfg', 'pruv'])
        if backend == 'llvm':
            clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
            for source, options in (
                (output, ['-Wno-override-module']),
                (REPO / 'pruvc/runtime.c', ['-std=c11', '-DPRUV_RUST_ALLOCATOR']),
            ):
                obj = out / f'{source.stem}.o'
                checked(out, clang, '-O2', *options, '-c', source, '-o', obj)
                flags.extend(['-C', f'link-arg={obj}'])
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text()
                       .replace('@HAND@', str(HERE / 'hand/lifereq.rs')).replace('@SOL@', str(bindings)))
    runner = out / 'runner'
    checked(out, rust_compiler(), '-O', '--edition', '2021', *flags, harness, '-o', runner)
    return runner, ''


def prepare(work, copy):
    cases = make_cases()
    assert len(cases) >= 20_000
    case_file = work / 'cases.txt'
    case_file.write_text(''.join(map(harness_row, cases)))
    json_file = work / 'cases.json'
    json_file.write_text(json.dumps(cases))
    expected = list(map(int, checked(work, 'node', HERE / 'judge.mjs', copy, json_file).splitlines()))
    if len(expected) != len(cases):
        raise RuntimeError(f'Node judge returned {len(expected)} rows for {len(cases)} cases')
    coverage = {}
    for case, code in zip(cases, expected):
        coverage.setdefault(case[0], set()).add(code)
    for entry, codes in CODES.items():
        if coverage.get(entry) != codes:
            raise RuntimeError(f'Unexpected result coverage for {entry}: {coverage.get(entry)}')
    print(f'Node judge: {len(cases)} cases', flush=True)
    return case_file, cases, expected


def compare(work, label, runner, data):
    case_file, cases, expected = data
    actual = list(map(int, checked(work, runner, 'cases', case_file).splitlines()))
    if len(actual) != len(expected):
        raise RuntimeError(f'{label}: got {len(actual)} rows, expected {len(expected)}')
    differences = [(case, want, got) for case, want, got in zip(cases, expected, actual) if want != got]
    print(f'{label}: {len(cases)} cases, {len(differences)} unexplained differences', flush=True)
    for case, want, got in differences[:5]:
        print(f'  {repr(case)[:200]}: JS={want}, port={got}', flush=True)
    return bool(differences)


def test_mutants(work, compiler, backend, data):
    survived = False
    for name, mutation in MUTANTS.items():
        out = work / f'{backend}-{name}'
        runner, diagnostics = build(out, compiler, backend, mutation)
        if runner is None:
            errors = [json.loads(line) for line in diagnostics.splitlines() if line.startswith('{')]
            if not errors or any(item.get('stage') != 'verify' for item in errors):
                raise RuntimeError(f'{name}:\n{diagnostics}')
            if any(item.get('code') != 'verify_unknown' for item in errors):
                print(f'{name}: killed by verifier', flush=True)
                continue
            runner, diagnostics = build(out, compiler, backend, mutation, verify=False)
            if runner is None:
                raise RuntimeError(f'{name}:\n{diagnostics}')
        killed = compare(work, name, runner, data)
        print(f'{name}: {"killed by judge" if killed else "SURVIVED"}', flush=True)
        survived |= not killed
    return survived


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path, default=HERE / '_lair')
    parser.add_argument('--hand-only', action='store_true')
    parser.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    parser.add_argument('--backend', choices=('rust', 'llvm', 'both'), default='both')
    parser.add_argument('--rounds', type=int, default=5)
    parser.add_argument('--pruvc', type=Path, default=os.environ.get(
        'PRUVC_RS', REPO / 'pruvc-rs/target/release/pruvc',
    ))
    args = parser.parse_args()
    if args.rounds < 1 or (args.hand_only and args.only not in (None, 'cases')):
        parser.error('Use positive rounds and hand-only for cases')
    with tempfile.TemporaryDirectory(prefix='work-', dir=HERE) as directory:
        work = Path(directory)
        failed = False
        if args.only != 'perf':
            data = prepare(work, args.lair_copy.resolve())
            runner, _ = build(work / 'hand')
            failed = compare(work, 'hand', runner, data)
        if args.hand_only:
            return int(failed)
        compiler = args.pruvc.resolve()
        backends = ('rust', 'llvm') if args.backend == 'both' else (args.backend,)
        for backend in backends:
            try:
                runner, error = build(work / backend, compiler, backend)
                if runner is None:
                    raise RuntimeError(error)
                if args.only in (None, 'cases'):
                    failed |= compare(work, backend, runner, data)
                if args.only in (None, 'mutants'):
                    failed |= test_mutants(work, compiler, backend, data)
                if args.only in (None, 'perf'):
                    print(f'{backend} {checked(work, runner, "perf", args.rounds)}', end='')
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
                print(f'{backend}: {error}', flush=True)
                failed = True
    return int(failed)


if __name__ == '__main__':
    raise SystemExit(main())
