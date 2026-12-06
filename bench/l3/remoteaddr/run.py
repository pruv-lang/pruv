"""Compare the remote address and OIDC port with the pinned Lair judge."""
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
MUTANTS = {
    'port_min': ('port >= 1024 &&', 'port >= 1023 &&'),
    'port_max': ('port <= 65535 {', 'port <= 65536 {'),
    'own_port_max': ('value < 65536 {', 'value <= 65536 {'),
    'loopback_typo': ('equal_bytes(bytes, "localhost")', 'equal_bytes(bytes, "localhosx")'),
    'label_length': ('if label > 63 {', 'if label > 64 {'),
    'hyphen_edge': ('(b != 45 || label == 0)', '(b != 45)'),
    'single_label': ('if dots > 0 && label > 0', 'if label > 0'),
    'host_length': ('if n > 253 {', 'if n > 254 {'),
    'issuer_length': ('if !parse_ok || issuer_units > 500', 'if !parse_ok || issuer_units > 501'),
    'packaged_http': ('protocol == 2 && !packaged && loopback_host', 'protocol == 2 && loopback_host'),
    'domain_count': ('if domain_count > 20 {', 'if domain_count > 21 {'),
    'client_length': ('if client_units < 1 || client_units > 200', 'if client_units < 1 || client_units > 201'),
    'address_count': ('return 8;', 'return 9;'),
}
CODES = {
    'max_addresses': {8}, 'address_keep': {0, 1}, 'kept_count': set(range(9)),
    'loopback_host': {0, 1}, 'domain_ok': {0, 1}, 'oidc_issuer_code': {0, 1, 2},
    'oidc_text_code': {0, 1, 2, 3}, 'oidc_domains': {0, 1, 2, 3, 4},
}


def make_cases():
    cases = [('max_addresses',)]
    ports = [0, 1, 1023, 1024, 65535, 65536, -1, 1.5, 'NaN', 'Infinity',
             '8080', '0x400', None, '', ' 1024 ', 1e30, -1e30]
    cases.extend(('valid_port', port, -123) for port in ports)
    cases.extend(('app_own_port', port) for port in ports)

    origins = ['local', 'alternate']
    for value, accepted in product(['local', '', 1, None, {}, []], [False, True]):
        if isinstance(value, str) or not accepted:
            cases.append(('address_keep', value, accepted))
    for count in range(12):
        cases.append(('kept_count', ['local', None] * count + ['bad', 8080, []], origins))

    loopbacks = ['127.0.0.1', 'localhost', '[::1]', 'LOCALHOST', 'localhost.', '::1', '127.0.0.2', '']
    cases.extend(('loopback_host', host) for host in loopbacks)
    domains = ['a.b', '1.2', 'a-b.c', '-a.b', 'a-.b', 'a.-b', 'a.b-', 'x', 'A.b', 'a..b',
               '.a.b', 'a.b.', 'a.b\n', 'a.b\r', 'é.example', 'xn--bcher-kva.example', 'a.😀', '']
    domains.extend('a' * n + '.b' for n in range(1, 65))
    domains.extend('.'.join(['a' * 63] * 3 + ['z' * n]) for n in (60, 61, 62))
    cases.extend(('domain_ok', domain) for domain in domains)

    issuers = ['bad', None, ' https://example.test ', 'file:///tmp/example', 'ftp://localhost',
               'https://example.test?', 'https://example.test#', 'http://0x7f000001']
    issuers.extend('http://' + host for host in loopbacks)
    issuers.extend(['https://example.test?q=1', 'https://example.test#x',
                    'https://user@example.test', 'https://:pass@example.test'])
    base = 'https://example.test/'
    for length, tail in product((499, 500, 501, 502), ('', '😀')):
        issuers.append(base + 'a' * (length - len(base) - (2 if tail else 0)) + tail)
    cases.extend(('oidc_issuer_code', issuer, packaged) for issuer, packaged in product(issuers, (False, True)))

    def unit_text(count):
        return '😀' * (count // 2) + 'é' * (count % 2)

    for client, label, count in product((0, 1, 40, 41, 199, 200, 201), (0, 1, 39, 40, 41), (0, 20, 21)):
        items = [f'a{i}.test' for i in range(count)]
        cases.append(('oidc_text_code', ' ' + unit_text(client) + ' ', unit_text(label), items))
    cases += [
        ('oidc_domains', None, '', ['invalid']),
        ('oidc_domains', 'id', {}, ['invalid']),
        ('oidc_domains', 'id', 'label', [f'{i}.test' for i in range(20)] + ['invalid']),
        ('oidc_domains', 'id', 'label', ['invalid']),
        ('oidc_domains', 'id', 'label', [' A.TEST ', 'a.test', '', ' K.test ', 1.5]),
        ('oidc_domains', 'id', 'label', 'invalid'),
    ]

    for length, tail in product(range(197, 203), ('x', 'é', '😀', '😀x')):
        cases.append(('log_cut_len', 'é' * length + tail))
    cases.extend(('log_cut_len', value) for value in (None, [1, 'a'], {}, '', '😀' * 100))
    cases.extend(('issuer_units', unit_text(length)) for length in (0, 1, 499, 500, 501, 502))
    for length, cap in product((0, 1, 39, 40, 41, 199, 200, 201, 499, 500, 501), (-2, -1, 0, 1, 40, 200, 500)):
        cases.append(('text_units_capped', unit_text(length), cap))

    rng = random.Random(0x330F069F)
    for _ in range(3500):
        labels = [''.join(rng.choices('abc098', k=rng.randint(1, 63)))
                  for _ in range(rng.randint(1, 5))]
        domain = '.'.join(labels)
        offset = rng.randrange(len(domain))
        changed = domain[:offset] + rng.choice('-_.Aé\n') + domain[offset + 1:]
        text = ''.join(rng.choices('xé€😀', k=rng.randrange(410)))
        cases.extend([
            ('domain_ok', rng.choice([domain, changed])),
            ('text_units_capped', text, rng.choice([0, 40, 200, 500, rng.randint(1, 510)])),
            ('issuer_units', text),
            ('log_cut_len', text),
            ('oidc_issuer_code', rng.choice(issuers), rng.choice([False, True])),
            ('valid_port', rng.randint(-2000, 68000), rng.randint(-10, 10)),
            ('app_own_port', rng.randint(-2000, 68000)),
        ])
    return cases


def execute(work, *command):
    return subprocess.run(command, cwd=work, text=True, capture_output=True,
                          timeout=240, env={**os.environ, 'TMPDIR': str(work)})


def checked(work, *command):
    result = execute(work, *command)
    if result.returncode:
        raise RuntimeError(f'{command[0]} failed ({result.returncode})\n{result.stdout}{result.stderr}')
    return result.stdout


def rust_compiler():
    stable = sorted((Path.home() / '.rustup/toolchains').glob('stable-*/bin/rustc'))
    return shutil.which('rustc') or (stable[0] if stable else 'rustc')


def build(work, compiler=None, backend='rust', mutation=None, verify=True):
    work.mkdir(exist_ok=True)
    bindings = work / 'bindings.rs'
    flags = []
    if compiler:
        root, manifest = ROOT, MANIFEST
        if mutation:
            before, after = mutation
            source = root.read_text()
            # Match the implementation site, leaving the proof obligations intact.
            body = '\n'.join(line for line in source.splitlines() if not line.lstrip().startswith('ensures '))
            if body.count(before) != 1:
                raise RuntimeError(f'Expected exactly one implementation site for {before!r}')
            lines = source.splitlines(keepends=True)
            root, manifest = work / ROOT.name, work / MANIFEST.name
            root.write_text(''.join(line if line.lstrip().startswith('ensures ') else line.replace(before, after)
                                    for line in lines))
            shutil.copyfile(MANIFEST, manifest)
        output = work / 'remoteaddr.ll' if backend == 'llvm' else bindings
        options = ['--rust-bindings', bindings] if backend == 'llvm' else []
        if not verify:
            options.append('--no-verify')
        result = execute(work, compiler, root, '--manifest', manifest, '--backend', backend, '-o', output, *options)
        if result.returncode:
            return None, result.stdout + result.stderr
        flags += ['--cfg', 'pruv']
        if backend == 'llvm':
            clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
            module, runtime = work / 'remoteaddr.o', work / 'runtime.o'
            checked(work, clang, '-O2', '-Wno-override-module', '-c', output, '-o', module)
            checked(work, clang, '-O2', '-std=c11', '-DPRUV_RUST_ALLOCATOR', '-c',
                    REPO / 'pruvc/runtime.c', '-o', runtime)
            flags += ['-C', f'link-arg={module}', '-C', f'link-arg={runtime}']
    harness = work / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text()
                       .replace('@HAND@', str(HERE / 'hand/remoteaddr.rs')).replace('@SOL@', str(bindings)))
    runner = work / 'runner'
    checked(work, rust_compiler(), '--edition', '2021', '-O', *flags, harness, '-o', runner)
    return runner, ''


def prepare(work, copy):
    cases = make_cases()
    assert len(cases) >= 20_000
    source = work / 'cases.json'
    rows = work / 'cases.txt'
    source.write_text(json.dumps(cases))
    expected = list(map(int, checked(work, 'node', HERE / 'judge.mjs', copy, source, rows).splitlines()))
    if len(expected) != len(cases):
        raise RuntimeError(f'Judge returned {len(expected)} results for {len(cases)} cases')
    coverage = {}
    for case, result in zip(cases, expected):
        coverage.setdefault(case[0], set()).add(result)
    for entry, codes in CODES.items():
        if coverage.get(entry) != codes:
            raise RuntimeError(f'{entry}: expected codes {codes}, observed {coverage.get(entry)}')
    print(f'Node judge: {len(cases)} cases', flush=True)
    return rows, cases, expected


def differences(work, runner, data):
    rows, cases, expected = data
    actual = list(map(int, checked(work, runner, 'cases', rows).splitlines()))
    if len(actual) != len(expected):
        raise RuntimeError(f'Runner returned {len(actual)} results for {len(expected)} cases')
    return [(case, want, got) for case, want, got in zip(cases, expected, actual) if want != got]


def compare(work, label, runner, data):
    mismatches = differences(work, runner, data)
    print(f'{label}: {len(data[1])} cases, {len(mismatches)} unexplained differences', flush=True)
    for case, want, got in mismatches[:5]:
        print(f'  {repr(case)[:200]}: JS={want}, port={got}', flush=True)
    return bool(mismatches)


def test_mutants(work, compiler, backend, data):
    killed = 0
    for name, mutation in MUTANTS.items():
        folder = work / f'{backend}-{name}'
        runner, diagnostics = build(folder, compiler, backend, mutation)
        if runner is None:
            errors = [json.loads(line) for line in diagnostics.splitlines() if line.startswith('{')]
            if not errors or any(error.get('stage') != 'verify' for error in errors):
                raise RuntimeError(f'{name}: {diagnostics}')
            if any(error.get('code') != 'verify_unknown' for error in errors):
                print(f'{backend} {name}: killed by verifier', flush=True)
                killed += 1
                continue
            runner, diagnostics = build(folder, compiler, backend, mutation, verify=False)
            if runner is None:
                raise RuntimeError(f'{name}: {diagnostics}')
        count = len(differences(work, runner, data))
        print(f'{backend} {name}: ' + (f'killed by judge ({count} differences)' if count else 'SURVIVED'), flush=True)
        killed += bool(count)
    print(f'{backend}: {killed}/{len(MUTANTS)} mutants killed', flush=True)
    return killed < 8


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path, default=HERE / '_lair')
    parser.add_argument('--hand-only', action='store_true')
    parser.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    parser.add_argument('--backend', choices=('rust', 'llvm', 'both'), default='both')
    parser.add_argument('--rounds', type=int, default=5)
    parser.add_argument('--pruvc', type=Path, default=os.environ.get('PRUVC_RS', REPO / 'pruvc-rs/target/release/pruvc'))
    args = parser.parse_args()
    if args.rounds < 1 or (args.hand_only and args.only not in (None, 'cases')):
        parser.error('Use positive rounds and reserve --hand-only for cases')
    with tempfile.TemporaryDirectory(prefix='work-', dir=HERE) as directory:
        work = Path(directory)
        failed = False
        if args.only != 'perf':
            data = prepare(work, args.lair_copy.resolve())
            hand, _ = build(work / 'hand')
            failed = compare(work, 'hand', hand, data)
        if args.hand_only:
            return int(failed)
        compiler = args.pruvc.resolve()
        if not compiler.is_file():
            parser.error(f'Pruv compiler missing at {compiler}; supply --pruvc or use --hand-only')
        backends = ('rust', 'llvm') if args.backend == 'both' else (args.backend,)
        for backend in backends:
            runner, diagnostics = build(work / backend, compiler, backend)
            if runner is None:
                print(f'{backend}: {diagnostics}', flush=True)
                failed = True
                continue
            if args.only in (None, 'cases'):
                failed |= compare(work, backend, runner, data)
            if args.only in (None, 'mutants'):
                failed |= test_mutants(work, compiler, backend, data)
            if args.only in (None, 'perf'):
                print(f'{backend}\n{checked(work, runner, "perf", str(args.rounds))}', end='')
        return int(failed)


if __name__ == '__main__':
    raise SystemExit(main())
