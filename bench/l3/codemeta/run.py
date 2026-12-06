"""Compare the code-meta ports with the pinned Lair TypeScript."""
import argparse
import json
import math
import os
from pathlib import Path
import random
import shutil
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
HAND = HERE / 'hand/codemeta.rs'
ROOT = HERE / 'root.pruv'
MANIFEST = HERE / 'pruv.json'
MUTANTS = {
    'signature_100001': ('return 100000;', 'return 100001;'),
    'count_exclusive': ('if count <= fill_fields_limit()', 'if count < fill_fields_limit()'),
    'group_min_1': ('if is_array && 2 <= len', 'if is_array && 1 <= len'),
    'group_max_9': ('&& len <= 8 {', '&& len <= 9 {'),
    'drop_unlimited': ('(single_max < 0 || single_max >= digits) {', 'single_max >= digits {'),
    'digits_exclusive': ('single_max >= digits) {', 'single_max > digits) {'),
    'accept_ambiguous': ('if matches == 1 {', 'if matches >= 1 {'),
    'no_line2': ('return 3072;', 'return 1024;'),
    'skip_e_check': ('&& e == expect && sig_is_string && units <= signature_limit() {',
                     '&& sig_is_string && units <= signature_limit() {'),
    'emoji_width_1': ('if b >= 240 { return 2;', 'if b >= 240 { return 1;'),
}
CODES = {
    'signature_limit': {100000},
    'fill_fields_limit': {30},
    'max_length_known': {0, 1},
    'option_count': set(range(13)),
    'pick_code_fields': set(range(14)),
    'need_kinds_mask': {1 << i for i in range(12)} | {3072},
    'sig_units': {0, 1, 2, 99999, 100000, 100001},
}


def field(e, sig='[]'):
    return {'e': e, 'sig': sig}


def raw_meta(lengths, single=False):
    count = int(single)
    groups = []
    for length in lengths:
        groups.append([field(e) for e in range(count, count + length)])
        count += length
    return {'single': field(0) if single else None, 'groups': groups}


def sig_with_max(value):
    return json.dumps([None] * 5 + [value])


def make_cases():
    cases = [('signature_limit',), ('fill_fields_limit',)]

    def meta(raw):
        cases.append(('meta', json.dumps(raw, ensure_ascii=False)))

    for value in [None, [], 'x', 1, False, {}, {'groups': []}, {'single': None, 'groups': {}},
                  {'single': None, 'groups': []}, {'single': None, 'groups': ['xx']}]:
        meta(value)
    cases.append(('meta', '{'))
    for lengths in ([1], [2], [8], [9], [2] * 29, [2] * 30, [2] * 31, [8, 8, 8, 6]):
        for single in (False, True):
            meta(raw_meta(lengths, single))
    for single in [field(0), field(1), field(0.5), field('0'), field(False), field(0.0),
                   field(0, 7), {'e': 0}, {'sig': ''}, 'bad', [], False]:
        meta({'single': single, 'groups': []})
    late_bad = raw_meta([2, 2], True)
    late_bad['groups'][1][1]['e'] += 1
    meta(late_bad)

    for sig in ('', 'a', 'é', '€', '😀', 'e\u0301', 'x' * 99999, 'x' * 100000,
                'x' * 100001, 'x' * 99997 + '😀', 'x' * 99998 + '😀', 'x' * 99999 + '😀',
                '😀' * 50001):
        cases.append(('sig_units', sig))
        meta({'single': field(0, sig), 'groups': []})

    sigs = ['[', 'null', '{}', 'true', '"string"', '[]', '[null,null,null,null,null,1e309]']
    sigs += [sig_with_max(v) for v in (-1, 0, 5, 5.0, 1.5, '5', True, None)]
    sigs += [json.dumps([None] * 6 + [v]) for v in (0, 'x', {}, None, *([None] * k for k in range(13)))]
    for sig in sigs:
        cases.extend([('max_length_known', sig), ('option_count', sig)])

    for group_index in range(12):
        lens = [1] * 12
        lens[group_index] = 2
        cases.append(('pick_code_fields', None, 2, lens))
    for sig in [None, '[]', '[', *(sig_with_max(v) for v in (-1, 0, 3, 4, 5))]:
        for lens in ([], [3], [4], [4, 4], [3, 4]):
            cases.append(('pick_code_fields', sig, 4, lens))

    cases.extend(('need_kinds_mask', conv, kind) for conv in range(5) for kind in range(12))

    rng = random.Random(0x330F069F)
    for i in range(20_000):
        digits = rng.randint(1, 9)
        maximum = rng.choice((-1, 0, digits - 1, digits, digits + 1))
        sig = rng.choice((None, '[]', sig_with_max(maximum), sig_with_max(maximum)))
        lens = [rng.randint(1, 9) for _ in range(rng.randint(1, 12))]
        cases.append(('pick_code_fields', sig, digits, lens))
        if i % 10 == 0:
            single = rng.choice((False, True))
            lengths = [rng.randint(1, 9) for _ in range(rng.randrange(7))]
            meta(raw_meta(lengths, single))
            cases.append(('sig_units', ''.join(rng.choices('aé€😀\0', k=rng.randrange(80)))))
            sig = rng.choice(sigs)
            cases.extend([('max_length_known', sig), ('option_count', sig)])
    return cases


def parse(text):
    try:
        return json.loads(text, parse_int=float)
    except (TypeError, ValueError):
        return None


def is_number(value):
    return type(value) is float


def is_integer(value):
    return is_number(value) and math.isfinite(value) and value.is_integer()


def probe_item(array, index):
    return array[index] if isinstance(array, list) and len(array) > index else None


def hex_text(text):
    return 's' + text.encode('utf-8').hex()


def meta_tokens(raw):
    is_object = isinstance(raw, (dict, list))
    groups = raw.get('groups') if isinstance(raw, dict) else None
    is_array = isinstance(groups, list)
    yield from (is_object, is_array, len(groups) if is_array else 0)
    if not is_array:
        return

    def field_tokens(value):
        obj = value if isinstance(value, dict) else {}
        e, sig = obj.get('e'), obj.get('sig')
        integer = is_integer(e)
        # Values outside i64 cannot equal any running count in these cases.
        yield from (isinstance(value, (dict, list)), integer,
                    int(e) if integer and -(2**63) <= e < 2**63 else -1,
                    hex_text(sig) if isinstance(sig, str) else '-')

    missing = object()
    single = raw.get('single', missing)
    yield single is not None
    if single is not None:
        yield from field_tokens(single)
    for group in groups:
        is_array = isinstance(group, list)
        yield from (is_array, len(group) if is_array else 0)
        if is_array:
            for item in group:
                yield from field_tokens(item)


def harness_row(case):
    entry, *args = case
    if entry == 'meta':
        args = meta_tokens(parse(args[0]))
    elif entry == 'sig_units':
        args = [hex_text(args[0])]
    elif entry in ('max_length_known', 'option_count'):
        parsed = parse(args[0])
        array = isinstance(parsed, list)
        if entry == 'max_length_known':
            value = probe_item(parsed, 5)
            args = [array, is_number(value), is_integer(value)]
        else:
            options = probe_item(parsed, 6)
            values = isinstance(options, list)
            args = [array, values, len(options) if values else 0]
    elif entry == 'pick_code_fields':
        sig, digits, lens = args
        maximum = probe_item(parse(sig), 5)
        known = is_integer(maximum)
        # Normalize an integer outside i64 to an equivalent bound for judged digits.
        limit = max(-(2**63), min(2**63 - 1, int(maximum))) if known else 0
        args = [sig is not None, known, limit, digits, *lens]
    return ' '.join([entry, *(str(int(arg)) if isinstance(arg, bool) else str(arg) for arg in args)]) + '\n'


def execute(work, *command):
    return subprocess.run(
        [str(arg) for arg in command], cwd=work, text=True, capture_output=True,
        timeout=240, env={**os.environ, 'TMPDIR': str(work)},
    )


def checked(work, *command):
    proc = execute(work, *command)
    if proc.returncode:
        raise RuntimeError(f'{command[0]} exited {proc.returncode}\n{proc.stdout}{proc.stderr}')
    return proc.stdout


def rustc():
    stable = sorted(Path.home().glob('.rustup/toolchains/stable-*/bin/rustc'))
    return shutil.which('rustc') or (stable[0] if stable else 'rustc')


def build(out, compiler=None, backend='rust', mutation=None, verify=True):
    out.mkdir(exist_ok=True)
    binding = out / 'binding.rs'
    source = ROOT if compiler else HAND
    manifest = MANIFEST
    if mutation:
        before, after = mutation
        original = source.read_text()
        if original.count(before) != 1:
            raise RuntimeError(f'Expected one mutation site for {before!r}')
        source = out / source.name
        source.write_text(original.replace(before, after))
        if compiler:
            manifest = out / MANIFEST.name
            shutil.copyfile(MANIFEST, manifest)

    flags = []
    if compiler:
        ir = out / 'codemeta.ll'
        output = ir if backend == 'llvm' else binding
        options = ['--rust-bindings', binding] if backend == 'llvm' else []
        if not verify:
            options.append('--no-verify')
        proc = execute(out, compiler, source, '--manifest', manifest, '--backend', backend, '-o', output, *options)
        if proc.returncode:
            return None, proc.stdout + proc.stderr
        flags = ['--cfg', 'pruv']
        if backend == 'llvm':
            clang = os.environ.get('PRUV_CLANG', 'clang')
            for path, options in ((ir, ['-Wno-override-module']),
                                  (REPO / 'pruvc/runtime.c', ['-std=c11', '-DPRUV_RUST_ALLOCATOR'])):
                obj = out / (path.stem + '.o')
                checked(out, clang, '-O2', *options, '-c', path, '-o', obj)
                flags.extend(['-C', f'link-arg={obj}'])

    harness = out / 'main.rs'
    hand = HAND if compiler else source
    harness.write_text((HERE / 'harness.rs').read_text().replace('@HAND@', str(hand)).replace('@SOL@', str(binding)))
    runner = out / 'runner'
    checked(out, rustc(), '-O', '--edition', '2021', *flags, harness, '-o', runner)
    return runner, ''


def prepare(work, copy):
    cases = make_cases()
    assert len(cases) >= 20_000
    case_file = work / 'cases.txt'
    case_file.write_text(''.join(map(harness_row, cases)))
    json_file = work / 'cases.json'
    json_file.write_text(json.dumps(cases, ensure_ascii=False), encoding='utf-8')
    expected = checked(work, 'node', HERE / 'judge.mjs', copy, json_file).splitlines()
    if len(expected) != len(cases):
        raise RuntimeError(f'Node emitted {len(expected)} rows for {len(cases)} cases')
    coverage = {}
    for (entry, *_), code in zip(cases, expected):
        if entry == 'meta':
            continue
        coverage.setdefault(entry, set()).add(int(code))
    for entry, codes in CODES.items():
        missing = codes - coverage.get(entry, set())
        if missing:
            raise RuntimeError(f'{entry}: missing result codes {sorted(missing)}')
    print(f'Node judge: {len(cases)} cases', flush=True)
    return case_file, cases, expected


def compare(work, label, runner, data, mutant=False):
    case_file, cases, expected = data
    actual = checked(work, runner, 'cases', case_file).splitlines()
    if len(actual) != len(expected):
        raise RuntimeError(f'{label}: got {len(actual)} rows, expected {len(expected)}')
    mismatches = [i for i, (want, got) in enumerate(zip(expected, actual)) if want != got]
    if not mutant:
        print(f'{label}: {len(cases)} cases, {len(mismatches)} unexplained differences', flush=True)
        for i in mismatches[:5]:
            print(f'  {repr(cases[i])[:140]}: JS={expected[i]}, port={actual[i]}')
    return bool(mismatches)


def test_mutants(work, compiler, backend, data):
    survived = []
    for name, mutation in MUTANTS.items():
        out = work / f'{backend}-{name}'
        runner, diagnostics = build(out, compiler, backend, mutation)
        if runner is None:
            errors = [json.loads(line) for line in diagnostics.splitlines() if line.startswith('{')]
            if not errors or any(item.get('stage') != 'verify' for item in errors):
                raise RuntimeError(f'{name}\n{diagnostics}')
            if any(item.get('code') != 'verify_unknown' for item in errors):
                print(f'{backend} {name}: killed by verifier', flush=True)
                continue
            runner, diagnostics = build(out, compiler, backend, mutation, verify=False)
            if runner is None:
                raise RuntimeError(f'{name}\n{diagnostics}')
        killed = compare(work, name, runner, data, mutant=True)
        print(f'{backend} {name}: {"killed by judge" if killed else "SURVIVED"}', flush=True)
        if not killed:
            survived.append(name)
    return bool(survived)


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
    if args.rounds < 1 or (args.hand_only and args.only == 'perf'):
        parser.error('Provide positive rounds and use a Pruv backend for perf')

    failed = False
    with tempfile.TemporaryDirectory(prefix='work-', dir=HERE) as directory:
        work = Path(directory)
        if args.only != 'perf':
            data = prepare(work, args.lair_copy.resolve())
            hand, _ = build(work / 'hand')
            failed = compare(work, 'hand', hand, data)
        if args.hand_only:
            if args.only == 'mutants':
                failed |= test_mutants(work, None, 'hand', data)
            return int(failed)
        compiler = args.pruvc.resolve()
        backends = ('rust', 'llvm') if args.backend == 'both' else (args.backend,)
        for backend in backends:
            try:
                runner, diagnostics = build(work / backend, compiler, backend)
                if runner is None:
                    raise RuntimeError(diagnostics)
                if args.only in (None, 'cases'):
                    failed |= compare(work, f'rs/{backend}', runner, data)
                if args.only in (None, 'mutants'):
                    failed |= test_mutants(work, compiler, backend, data)
                if args.only in (None, 'perf'):
                    print(checked(work, runner, 'perf', args.rounds), end='')
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
                print(f'{backend}: {error}', flush=True)
                failed = True
    return int(failed)


if __name__ == '__main__':
    raise SystemExit(main())
