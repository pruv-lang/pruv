#!/usr/bin/env python3
"""Judge and time the keyglyph kernels on both Pruv back ends."""

import os
import argparse
from collections import Counter
import difflib
import importlib.util
import json
from pathlib import Path
import random
import re
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand/keyglyph.rs'
MANIFEST = HERE / 'pruv.json'
SOURCE = 'src/renderer/accelerator.ts'
COMMIT = '8bd72631'
MUTANTS = [
    ('wrong_platform', 'string_eq(platform, "darwin")', 'string_eq(platform, "Darwin")'),
    ('wrong_control', 'out, "Ctrl+"', 'out, "Control+"'),
    ('wrong_enter_glyph', 'out, "↩"', 'out, "↑"'),
    ('wrong_separator', 'out, " / "', 'out, " | "'),
    ('shift_not_recognized', 'lo, hi, "shift", true', 'lo, hi, "SHIFT", true'),
]


def checked(argv, payload=None):
    result = subprocess.run(argv, input=payload, capture_output=True, text=True, timeout=300)
    if result.returncode:
        raise RuntimeError(f'{argv[0]} exited {result.returncode}\n{result.stdout}\n{result.stderr}')
    return result


def check_structure():
    pruv = re.sub(r'^\s*(?:requires|ensures|invariant|decreases|assert) [^\n]*\n', '\n',
                  ROOT.read_text(), flags=re.M)
    pruv = re.sub(r'\b(?:take|move) ', '', pruv).replace(' ! alloc', '')
    pruv = re.sub(r': (?:ref \[u8\]|ref str|usize|u8|bool|String) =', ' =', pruv)
    pruv = pruv.replace('usize(len(expected))', 'len(expected)').replace('usize(len(keys))', 'len(keys)')
    pruv = pruv.replace('usize(len(bytes))', 'len(bytes)')
    pruv = re.sub(r'u8\(((?:bytes|expected)\[[^\]]+\])\)', r'\1', pruv)
    pruv = pruv.replace('i64(c) - 32', 'c - 32')
    pruv = pruv.replace('vec_get::<String>(keys, i64(i))', 'keys[i].as_str()')
    pruv = pruv.replace('subview(accelerator, i64(key_lo), i64(key_hi))', '&accelerator[key_lo..key_hi]')
    pruv = re.sub(r'string_eq\((\w+), ("[^"]*")\)', r'\1 == \2', pruv)
    hand = HAND.read_text().replace('&str', 'str').replace('&[String]', 'Vec<String>')
    hand = re.sub(r'\b(\w+)\.as_bytes\(\)', r'str_bytes(\1)', hand)
    hand = re.sub(r'\b(\w+)\.len\(\)', r'len(\1)', hand)
    hand = hand.replace('String::with_capacity', 'string_with_capacity')
    hand = re.sub(r'out\.push_str\((.*?)\);', r'out = string_push_str(out, \1);', hand)
    hand = hand.replace('out.push((c - 32) as char);', 'out = string_push_char(out, c - 32);')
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
        source = work / 'accelerator.ts'
        source.write_text(checked(['git', '-C', os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')), 'show',
                                   f'{COMMIT}:{SOURCE}']).stdout)
    spaces = ''.join(map(chr, [
        *range(9, 14), 0x20, 0xA0, 0x1680, *range(0x2000, 0x200B),
        0x2028, 0x2029, 0x202F, 0x205F, 0x3000, 0xFEFF,
    ]))
    aliases = ('CommandOrControl CommandOrCtrl CmdOrCtrl CmdOrControl Command Cmd Super Meta '
               'Control Ctrl Alt Option Shift').split()
    glyphs = 'Return Enter Up Down Left Right Tab Backspace Delete Escape'.split()
    prototype = ('constructor toString toLocaleString valueOf hasOwnProperty isPrototypeOf '
                 'propertyIsEnumerable __proto__ __defineGetter__ __defineSetter__ '
                 '__lookupGetter__ __lookupSetter__').split()
    atoms = ['', 'a', 'Z', '9', 'ß', 'é', 'İ', 'δ', '한', '😀', '𐐨', 'e\u0301', '\x00',
             'shİft', '\u0085', '\u180e', *glyphs, *[g.swapcase() for g in glyphs], *prototype]
    mixed = [''.join(c.upper() if i % 2 == 0 else c.lower() for i, c in enumerate(alias))
             for alias in aliases]
    texts = [*atoms, '+', '+++', 'x+', '+x', 'Ctrl+', 'Ctrl+Ctrl+ctrl+',
             'Meta+Shift+Option+Ctrl+x+y+', 'x+Ctrl+y+Shift', spaces, spaces + 'Return' + spaces]
    texts += mixed + [f'{alias}+Tab' for alias in mixed]
    for c in spaces + '\u0085\u180e':
        texts.extend([c, f'{c}Ctrl{c}+{c}x{c}', f'{c}Return{c}'])
    lists = [[], [''], ['', ''], ['Ctrl+x', 'CmdOrCtrl+Return', '', 'ß', 'constructor'], *[[t] for t in texts]]
    cases = []

    def add(text, keys):
        cases.extend(('formatKey', text, mac) for mac in (False, True))
        cases.extend(('formatAccelerator', text, p) for p in ('darwin', 'Darwin', 'win32', ''))
        cases.extend(('formatKeys', keys, mac) for mac in (False, True))

    for t in texts:
        cases.extend(('formatKey', t, mac) for mac in (False, True))
        cases.extend(('formatAccelerator', t, p) for p in ('darwin', 'Darwin', 'win32', ''))
    for keys in lists:
        cases.extend(('formatKeys', keys, mac) for mac in (False, True))
    rng = random.Random(args.seed)

    def random_text():
        return '+'.join(rng.choice(['', spaces, rng.choice(spaces)]) + rng.choice(atoms + mixed)
                        + rng.choice(['', rng.choice(spaces)]) for _ in range(rng.randrange(9)))

    for _ in range(args.random):
        add(random_text(), [random_text() for _ in range(rng.randrange(7))])

    case_file = work / 'cases.json'
    case_file.write_text(json.dumps(cases))
    result = checked(['node', HERE / 'judge.mjs', source, case_file])
    print(result.stderr.strip(), flush=True)
    expected = result.stdout.splitlines()
    if len(expected) != len(cases):
        raise RuntimeError(f'Oracle returned {len(expected)} rows for {len(cases)} cases')

    def encode(value):
        return value.encode().hex() or '-'

    def row(entry, arg, mode):
        fields = [entry, encode(mode) if isinstance(mode, str) else str(int(mode))]
        fields.extend(map(encode, arg if isinstance(arg, list) else [arg]))
        return ' '.join(fields) + '\n'

    return ''.join(row(*case) for case in cases), expected


def compare(exe, payload, expected):
    actual = checked([exe, 'cases'], payload).stdout.splitlines()
    if len(actual) != len(expected):
        raise RuntimeError(f'Expected {len(expected)} rows, got {len(actual)}')
    counts = Counter()
    for index, (row, want) in enumerate(zip(actual, expected)):
        hand, pruv = row.split('\t')
        for lane, got in [('hand', hand), ('Pruv', pruv)]:
            if got != want:
                counts[lane] += 1
                if counts[lane] <= 2:
                    start = next((i for i, (a, b) in enumerate(zip(want, got)) if a != b),
                                 min(len(want), len(got)))
                    start -= start % 2
                    print(f'  {lane} case {index}, hex offset {start}: '
                          f'expected {want[start:start + 48]!r}, got {got[start:start + 48]!r}')
    return counts


def configure(work):
    spec = importlib.util.spec_from_file_location('common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    compiler, _ = common.configure(work)
    return compiler


def build(compiler, backend, directory, root, proof_cache):
    directory.mkdir()
    manifest = root.parent / MANIFEST.name
    result = compiler.compile_pruv('rs', str(root), str(directory), backend,
                                   ['--manifest', str(manifest), '--proof-cache', str(proof_cache)], wall=180)
    if result['rc']:
        return None, result['errors'] or result['stderr']
    extra = []
    glue = ''
    if result['ll']:
        extra, error = compiler.build_llvm_objects(result['ll'], 'keyglyph', str(directory))
        if error:
            raise RuntimeError(error)
        glue = ('impl Text for sol::pruv_owned::PruvText { '
                'fn bytes(&self) -> &[u8] { self.as_slice() } }')
    harness = directory / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', result['rs'])
                       .replace('@HAND@', str(HAND)).replace('@SOLGLUE@', glue))
    exe = directory / 'runner'
    checked([compiler.RUSTC, '--edition', '2021', '-O', str(harness), '-o', str(exe),
             *extra])
    return exe, None


def run(args, work):
    check_structure()
    if args.only != 'perf':
        payload, expected = judge(args, work)
    compiler = configure(work)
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
            exe, error = build(compiler, backend, work / backend, ROOT, work / "proofs")
            if error:
                raise RuntimeError(f'baseline compilation failed: {error}')
            if args.only != 'perf':
                counts = compare(exe, payload, expected)
                print(f'{lane}: {len(expected)} cases, {sum(counts.values())} unexplained lane differences '
                      f'(hand {counts["hand"]}, Pruv {counts["Pruv"]})', flush=True)
                if counts:
                    failed = True
                    continue
            if args.only == 'perf':
                result = checked([exe, 'perf', str(args.rounds), str(args.size)])
                print(f'{lane}: median over {args.rounds} rounds, M about {args.size} bytes, L {args.size} keys')
                print(result.stdout, end='', flush=True)
            for name, root in mutants.items():
                exe, error = build(compiler, backend, root.parent / backend, root, work / "proofs")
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
    ap.add_argument('--size', type=int, default=65536, help='approximate M bytes and L key count')
    args = ap.parse_args()
    if args.random < 0 or args.rounds < 1 or not 1 <= args.size <= 262144:
        ap.error('require --random >= 0, --rounds >= 1, and 1 <= --size <= 262144')
    with tempfile.TemporaryDirectory(prefix='keyglyph-', dir=HERE) as tmp:
        return run(args, Path(tmp))


if __name__ == '__main__':
    sys.exit(main())
