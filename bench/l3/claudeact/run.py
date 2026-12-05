"""Compare the hand implementation and both Pruv backends with Lair 50cca85c."""
import argparse
from collections import Counter
import difflib
import importlib.util
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
LAIR = Path('/Users/spica4345/Projects/lair')
COMMIT = '50cca85c'
SOURCE = 'src/backend/claude-activity.ts'
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand' / 'claudeact.rs'
MANIFEST = HERE / 'pruv.json'

MUTANTS = [
    ('title_cap', 'return 300;', 'return 301;'),
    ('patch_sign', 'return patch_count(lines, 43);', 'return patch_count(lines, 45);'),
    ('web_code', 'if code_is_error { return 1; }', 'if !code_is_error { return 1; }'),
    ('todo_mark', 'out, "[>] "', 'out, "[ ] "'),
    ('drop_cap', 'if size < 200 {', 'if size <= 200 {'),
]


def invoke(argv, timeout=300):
    result = subprocess.run(argv, capture_output=True, text=True, timeout=timeout)
    if result.returncode:
        raise RuntimeError(f'{argv[0]} ({result.returncode})\n{result.stdout[-3000:]}{result.stderr[-3000:]}')
    return result.stdout


def check_structure():
    """Normalize Rust ownership, borrow and builder syntax and drop proof clauses."""
    hand = HAND.read_text().split('// BEGIN PORT\n', 1)[1]
    hand = re.sub(r'(\w+)\.len\(\) as i64', r'len(\1)', hand)
    hand = re.sub(r'size\(&?(\w+)\)', r'len(\1)', hand)
    hand = re.sub(r'&(\w+)\[(?:\(([^)]+)\)|(\w+)) as usize\]',
                  lambda m: f'vec_get::<String>({m[1]}, {m[2] or m[3]})', hand)
    hand = re.sub(r'(\w+)\[(\w+) as usize\]', r'\1[\2]', hand)
    hand = re.sub(r'byte\((\w+), ([^()]+)\)', r'\1[\2]', hand)
    hand = hand.replace('append(mut out:', 'append(out:')
    hand = hand.replace('&Vec<String>', 'Vec<String>').replace('&[i64]', '[i64]')
    hand = re.sub(r'let (\w+): &str', r'let \1: ref str', hand).replace('&str', 'str')
    hand = re.sub(r'(\w+) == ("[^"\n]*")', r'string_eq(\1, \2)', hand)
    hand = hand.replace('url != final_url', '!string_eq(url, final_url)')
    hand = hand.replace('String::new()', 'string_new()').replace('Vec::new()', 'vec_new::<i64>()').replace('view(', 'subview(')
    hand = re.sub(r'out\.push_str\(([^;\n]+)\);', r'out = string_push_str(out, \1);', hand)
    hand = re.sub(r'out\.push\(([^;\n]+)\);', r'out = vec_push::<i64>(out, \1);', hand)
    hand = hand.replace('fn append(out: String, value: str) -> String { out = string_push_str(out, value); return out; }',
                        'fn append(out: String, value: str) -> String { return string_push_str(out, value); }')
    pruv = re.sub(r'^\s*(?:requires|ensures|invariant|decreases|assert)\b.*$', '', ROOT.read_text(), flags=re.M)
    pruv = re.sub(r'^pub pred fn .*?^\}', '', pruv, flags=re.M | re.S)
    pruv = re.sub(r'\b(?:take|move)\s+| ! alloc', '', pruv)

    def tokens(source):
        return re.findall(r'"(?:\\.|[^"\\])*"|\w+|[^\s]', re.sub(r'//[^\n]*', '', source))

    a, b = tokens(hand), tokens(pruv)
    if a != b:
        delta = list(difflib.unified_diff(a, b, 'hand', 'Pruv', n=5))
        raise RuntimeError('structure mismatch\n' + '\n'.join(delta[:100]))
    print('structure: 0 differences in normalized signatures and bodies', flush=True)


def case_wire(args, work):
    source = (args.lair_copy or REPO / 'work/lmaphd/lair') / SOURCE
    if not source.is_file():
        if args.lair_copy:
            raise RuntimeError(f'missing pinned source: {source}')
        source = work / 'claude-activity.ts'
        source.write_text(invoke(['git', '-C', LAIR, 'show', f'{COMMIT}:{SOURCE}']), encoding='utf-8')
    wire = work / 'cases.txt'
    print(invoke(['node', HERE / 'judge.mjs', source, wire, str(args.random), str(args.seed)]), end='', flush=True)
    rows = [line.split('\t', 3)[:3] for line in wire.read_text().splitlines()]
    covered = {entry for entry, _, _ in rows}
    entries = set(re.findall(r'^pub fn (\w+)\(', ROOT.read_text(), re.M))
    if covered != entries:
        raise RuntimeError(f'judge coverage missing {entries - covered}, unexpected {covered - entries}')
    print(f'coverage: {len(entries)} entries; KD {dict(Counter(kd for _, _, kd in rows if kd != "-"))}', flush=True)
    return wire, rows


def compile_lane(g, backend, folder, mutant=None):
    folder.mkdir()
    root = ROOT
    manifest = MANIFEST
    if mutant:
        root = folder / 'root.pruv'
        root.write_text(mutant)
        manifest = folder / 'pruv.json'
        manifest.write_bytes(MANIFEST.read_bytes())
    generated = g.compile_pruv('rs', str(root), str(folder), backend, ('--manifest', str(manifest)))
    if generated['rc']:
        return None, generated['errors'] or generated['stderr']
    harness = folder / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text()
                       .replace('@SOL@', generated['rs']).replace('@HAND@', str(HAND)))
    exe = folder / 'runner'
    flags = []
    if generated['ll']:
        objects, error = g.build_llvm_objects(generated['ll'], 'claudeact', str(folder))
        if error:
            raise RuntimeError(error)
        flags = ['--cfg', 'llvm_lane', *objects]
    invoke([g.RUSTC, '-O', '--edition', '2021', harness, '-o', exe, *flags])
    return exe, None


def differences(exe, wire, rows, mutant=False):
    output = invoke([exe, 'cases', wire]).splitlines()
    if len(output) != len(rows):
        raise RuntimeError(f'{len(output)} answers for {len(rows)} cases')
    bad = []
    for i, ((entry, expected, kd), result) in enumerate(zip(rows, output), 1):
        hand, pruv = result.split('\t')
        if hand != expected:
            raise RuntimeError(f'hand row {i} ({entry}, {kd}): expected {expected[:90]}, got {hand[:90]}')
        if pruv != expected:
            bad.append((i, entry, kd, expected[:90], pruv[:90]))
    if not mutant:
        for mismatch in bad[:10]:
            print('row {} {} ({}): expected {}, got {}'.format(*mismatch), flush=True)
    return len(bad)


def run_mutants(g, backend, work, wire, rows):
    original = ROOT.read_text()
    killed = 0
    for name, old, new in MUTANTS:
        if original.count(old) != 1:
            raise RuntimeError(f'mutant anchor must be unique: {name}')
        exe, errors = compile_lane(g, backend, work / (backend + '_' + name), original.replace(old, new))
        if isinstance(errors, list) and errors and all(e.get('stage') == 'verify' for e in errors):
            killed += 1
            outcome = 'proof rejected'
        elif errors:
            outcome = f'unverified ({errors})'
        else:
            n = differences(exe, wire, rows, mutant=True)
            killed += int(n > 0)
            outcome = f'{n} differing cases' if n else 'survived'
        print(f'rs/{backend} mutant {name}: {outcome}', flush=True)
    print(f'rs/{backend} mutants: {killed}/{len(MUTANTS)} killed', flush=True)
    return killed == len(MUTANTS)


def run(args, work):
    os.environ['TMPDIR'] = str(work)
    check_structure()
    if args.only != 'perf':
        wire, rows = case_wire(args, work)
    spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    g, _ = common.configure(work)
    passed = True
    for _, backend in common.PAIRS:
        try:
            exe, errors = compile_lane(g, backend, work / backend)
            if errors:
                raise RuntimeError(str(errors))
            if args.only in (None, 'cases'):
                n = differences(exe, wire, rows)
                print(f'rs/{backend}: {len(rows)} cases, {n} unexplained differences', flush=True)
                passed &= n == 0
            if args.only in (None, 'mutants'):
                passed &= run_mutants(g, backend, work, wire, rows)
            if args.only in (None, 'perf'):
                for cell in args.cells.split(','):
                    for line in invoke([exe, 'perf', str(args.rounds), cell]).splitlines():
                        entry, hand, pruv = line.split('\t')
                        print(f'rs/{backend} {cell} {entry} smoke only: hand {hand} ns, Pruv {pruv} ns, '
                              f'{int(pruv) / max(1, int(hand)):.3f}x', flush=True)
        except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
            passed = False
            print(f'rs/{backend}: {error}', file=sys.stderr, flush=True)
    return int(not passed)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=['cases', 'mutants', 'perf'])
    parser.add_argument('--lair-copy', type=Path)
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=3000)
    parser.add_argument('--rounds', type=int, default=7)
    parser.add_argument('--cells', default='M,L')
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0 or set(args.cells.split(',')) - {'M', 'L'}:
        parser.error('expected --rounds >= 1, --random >= 0 and --cells M,L or a single cell')
    with tempfile.TemporaryDirectory(dir=HERE, prefix='claudeact-') as folder:
        return run(args, Path(folder))


if __name__ == '__main__':
    sys.exit(main())
