#!/usr/bin/env python3
"""Judge and time the brandmark kernels on both Pruv back ends."""

import argparse
from collections import Counter
import difflib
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
HAND = HERE / 'hand/brandmark.rs'
MANIFEST = HERE / 'pruv.json'
SOURCE = 'src/renderer/brand.ts'
COMMIT = '8bd72631'
IDS = 'codex claude grok kiro opencode agy qwen gemini copilot cursor'.split()
PROTOTYPE = ('constructor toString toLocaleString valueOf hasOwnProperty isPrototypeOf '
             'propertyIsEnumerable __proto__ __defineGetter__ __defineSetter__ '
             '__lookupGetter__ __lookupSetter__').split()
MUTANTS = [
    ('codex_code', 'if string_eq(engine, "codex") { return 0; }',
     'if string_eq(engine, "codex") { return 1; }'),
    ('light_uri_uses_dark', 'push_img(move out, light, " is-light-only", size)',
     'push_img(move out, dark, " is-light-only", size)'),
    ('label_dropped', 'string_push_str(move out, label)', 'string_push_str(move out, "")'),
    ('drag_enabled', 'draggable=\\"false\\">', 'draggable=\\"true \\">'),
    ('fallback_letter', '>G</text></svg>', '>C</text></svg>'),
]


def checked(argv, payload=None):
    result = subprocess.run(argv, input=payload, capture_output=True, text=True, timeout=300)
    if result.returncode:
        raise RuntimeError(f'{argv[0]} exited {result.returncode}\n{result.stdout}\n{result.stderr}')
    return result


def check_structure():
    pruv = re.sub(r'^\s*(?:requires|ensures) [^\n]*\n', '\n', ROOT.read_text(), flags=re.M)
    pruv = re.sub(r'\b(?:take|move) ', '', pruv).replace(' ! alloc', '')
    pruv = re.sub(r'(\b(?:let (?:mut )?\w+)): \w+ =', r'\1 =', pruv)
    hand = HAND.read_text().replace('&str', 'str').replace('usize', 'i64')
    hand = re.sub(r'\b(\w+)\.len\(\)', r'len(\1)', hand)
    hand = re.sub(r'engine == "(\w+)"', r'string_eq(engine, "\1")', hand)
    hand = hand.replace('light != dark', '!string_eq(light, dark)')
    hand = hand.replace('String::with_capacity', 'string_with_capacity')
    hand = hand.replace('out.push_str(itoa::Buffer::new().format(size));', 'out = string_push_int(out, size);')
    hand = re.sub(r'out\.push_str\((.*)\);', r'out = string_push_str(out, \1);', hand)
    tokens = r'"(?:\\.|[^"\\])*"|\w+|[^\w\s]'
    a, b = re.findall(tokens, hand), re.findall(tokens, pruv)
    if a != b:
        diff = ' '.join(difflib.unified_diff(a, b, fromfile='hand', tofile='pruv', n=5))
        raise RuntimeError(f'Structure differs: {diff}')
    print('Structure diff: 0 (normalized implementation tokens)', flush=True)


def judge(args, work):
    if args.lair_copy:
        source = args.lair_copy / SOURCE
    else:
        source = work / 'brand.ts'
        source.write_text(checked(['git', '-C', os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')), 'show',
                                   f'{COMMIT}:{SOURCE}']).stdout)
    rng = random.Random(args.seed)
    engines = IDS + PROTOTYPE + ['unknown', 'Codex', 'codex ', '', '엔진😀', 'codex\x00']
    cases = [[engine, light, dark, label, size]
             for engine in engines
             for light, dark in [('', ''), ('a', 'a'), ('a', ''), ('', 'a'),
                                 ('a' * 256 + 'é', 'a' * 256 + 'ê'), ('😀', '한')]
             for label in ['', '<b>이름😀</b>']
             for size in [0, 13, 1_000_000]]
    for power in range(1, 7):
        for size in [10**power - 1, 10**power]:
            cases.extend([[engine, 'l', 'd', 'label', size] for engine in ['codex', '?']])

    def random_text():
        return ''.join(rng.choices('a0"\n\x00한é😀<>', k=rng.randrange(48)))

    for _ in range(args.random):
        engine = rng.choice(engines) if rng.randrange(4) else random_text()
        light = random_text()
        dark = rng.choice([light, light + 'x', random_text()])
        cases.append([engine, light, dark, random_text(), rng.randrange(1_000_001)])
    case_file = work / 'cases.json'
    case_file.write_text(json.dumps(cases))
    result = checked(['node', HERE / 'judge.mjs', source, case_file])
    print(result.stderr.strip(), flush=True)
    expected = [line.split('\t') for line in result.stdout.splitlines()]
    assert len(expected) == len(cases)
    payload = ''.join(f'{size} ' + ' '.join(s.encode().hex() or '-' for s in fields) + '\n'
                      for *fields, size in cases)
    return payload, expected


def compare(exe, payload, expected):
    actual = checked([exe, 'cases'], payload).stdout.splitlines()
    if len(actual) != len(expected):
        raise RuntimeError(f'Expected {len(expected)} rows, got {len(actual)}')
    counts = Counter()
    for index, (row, want) in enumerate(zip(actual, expected)):
        fields = row.split('\t')
        assert len(fields) == 8 and len(want) == 4
        for lane, group in [('hand', fields[:4]), ('Pruv', fields[4:])]:
            if group != want:
                counts[lane] += 1
                if counts[lane] <= 2:
                    entries = ('engine_code', 'engine_brand', 'engine_mark_color', 'engine_label_html')
                    for entry, expected_field, actual_field in zip(entries, want, group):
                        if expected_field != actual_field:
                            first = next((i for i, (a, b) in enumerate(zip(expected_field, actual_field))
                                          if a != b), min(len(expected_field), len(actual_field)))
                            start = first - first % 2 if entry != 'engine_code' else 0
                            print(f'  {lane} case {index} {entry}, field offset {first}: '
                                  f'expected {expected_field[start:start + 32]!r}, '
                                  f'got {actual_field[start:start + 32]!r}')
    return counts


def configure(work):
    spec = importlib.util.spec_from_file_location('common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    compiler, _ = common.configure(work)
    cargo = Path(os.environ.get('CARGO_HOME', Path.home() / '.cargo'))
    itoa = os.environ.get('ITOA_SRC')
    if itoa is None:
        sources = sorted(cargo.glob('registry/src/*/itoa-1.*/src/lib.rs'))
        if not sources:
            raise RuntimeError('itoa 1.x source missing from Cargo cache; set ITOA_SRC to its src/lib.rs')
        itoa = sources[-1]
    library = work / 'libitoa.rlib'
    checked([compiler.RUSTC, '--crate-name', 'itoa', '--crate-type', 'rlib',
             '--edition', '2021', '-O', itoa, '-o', library])
    return compiler, library


def build(compiler, itoa, backend, directory, root):
    directory.mkdir()
    manifest = root.parent / MANIFEST.name
    result = compiler.compile_pruv('rs', str(root), str(directory), backend,
                                   ['--manifest', str(manifest)], wall=120)
    if result['rc']:
        return None, result['errors'] or result['stderr']
    extra = []
    glue = ''
    if result['ll']:
        extra, error = compiler.build_llvm_objects(result['ll'], 'brandmark', str(directory))
        if error:
            raise RuntimeError(error)
        glue = ('impl Text for sol::pruv_owned::PruvText { '
                'fn bytes(&self) -> &[u8] { self.as_slice() } }')
    harness = directory / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', result['rs'])
                       .replace('@HAND@', str(HAND)).replace('@SOLGLUE@', glue))
    exe = directory / 'runner'
    checked([compiler.RUSTC, '--edition', '2021', '-O', str(harness), '-o', str(exe),
             '--extern', f'itoa={itoa}', *extra])
    return exe, None


def run(args, work):
    check_structure()
    if args.only != 'perf':
        payload, expected = judge(args, work)
    compiler, itoa = configure(work)
    failed = False
    source = ROOT.read_text()
    mutants = {}
    if args.only in (None, 'mutants'):
        for name, old, new in MUTANTS:
            assert old in source, name
            root = work / name / ROOT.name
            root.parent.mkdir()
            # Change one site per mutant.
            root.write_text(source.replace(old, new, 1))
            (root.parent / MANIFEST.name).write_bytes(MANIFEST.read_bytes())
            mutants[name] = root
    for backend in ('rust', 'llvm'):
        lane = f'rs/{backend}'
        try:
            exe, error = build(compiler, itoa, backend, work / backend, ROOT)
            if error:
                raise RuntimeError(f'baseline compilation failed: {error}')
            if args.only != 'perf':
                counts = compare(exe, payload, expected)
                print(f'{lane}: {len(expected)} cases, {sum(counts.values())} unexplained lane differences '
                      f'(hand {counts["hand"]}, Pruv {counts["Pruv"]})', flush=True)
                if counts:
                    failed = True
                    continue
            if args.only in (None, 'perf'):
                result = checked([exe, 'perf', str(args.rounds), str(args.size)])
                print(f'{lane}: median over {args.rounds} rounds, M = {args.size} bytes per URI')
                print(result.stdout, end='', flush=True)
            for name, root in mutants.items():
                exe, error = build(compiler, itoa, backend, root.parent / backend, root)
                if error:
                    if not isinstance(error, list) or not all(
                        e.get('stage') == 'verify' and e.get('code') not in ('verify_unknown', 'verify_resource_limit', 'verify_timeout') for e in error
                    ):
                        raise RuntimeError(f'{name}: unexpected compilation failure: {error}')
                    status = 'killed by proof (' + ', '.join(sorted({e['code'] for e in error})) + ')'
                else:
                    counts = compare(exe, payload, expected)
                    assert not counts['hand']
                    status = f'killed by {counts["Pruv"]} cases' if counts['Pruv'] else 'SURVIVED'
                    failed |= not counts['Pruv']
                print(f'{lane} mutant {name}: {status}', flush=True)
        except RuntimeError as exc:
            failed = True
            print(f'{lane}: {exc}', file=sys.stderr, flush=True)
    return int(failed)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
    ap.add_argument('--lair-copy', type=Path)
    ap.add_argument('--seed', type=int, default=1)
    ap.add_argument('--random', type=int, default=3000)
    ap.add_argument('--rounds', type=int, default=9)
    ap.add_argument('--size', type=int, default=65536, help='bytes per URI in the M cells')
    args = ap.parse_args()
    if args.random < 0 or args.rounds < 1 or not 1 <= args.size <= 16777216:
        ap.error('require --random >= 0, --rounds >= 1, and 1 <= --size <= 16777216')
    with tempfile.TemporaryDirectory(prefix='brandmark-', dir=HERE) as tmp:
        return run(args, Path(tmp))


if __name__ == '__main__':
    sys.exit(main())
