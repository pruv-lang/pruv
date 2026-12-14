"""Compare the hand implementation and both Pruv backends with the pinned Lair source."""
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
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
COMMIT = 'ff223ee4f'
SOURCE = 'src/backend/claude-activity.ts'
# Judge only: the key redaction the host runs before the port (bench/l3/keyredact ports it).
KEY_SOURCE = 'src/backend/provider-accounts.ts'
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand' / 'claudeact.rs'
MANIFEST = HERE / 'pruv.json'
CELLS = {'M': ['command_title', 'tool_class'], 'L': ['created_text_diff', 'patch_diff']}
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402

MUTANTS = [
    ('title_cap', 'return 300;', 'return 301;'),
    ('patch_sign', 'return patch_count(lines, 43);', 'return patch_count(lines, 45);'),
    ('web_code', 'if code_is_error { return Some(WebStatus::Failed); }', 'if !code_is_error { return Some(WebStatus::Failed); }'),
    ('todo_mark', 'out, "[>] "', 'out, "[ ] "'),
    ('drop_cap', 'if size < 200 {', 'if size <= 200 {'),
    ('drop_swapped', 'if dropped_size < 10000 { return PutAction::DropRemember; }\n    return PutAction::DropOnly;',
     'if dropped_size < 10000 { return PutAction::DropOnly; }\n    return PutAction::DropRemember;'),
    ('fetch_empty', 'if !has_code { return Some(WebStatus::Unknown); }', 'if !has_code { return Some(WebStatus::Empty); }'),
    ('ellipsis_raw_line', 'ellipsis: end < hi }', 'ellipsis: end < line }'),
    ('cut_from_title_only', 'let cut: bool = prefix_end(s, lo, hi, title_limit()) < hi || trim_start(s, line, len(s)) < len(s);',
     'let cut: bool = prefix_end(s, lo, hi, title_limit()) < hi;'),
]
# One more mutant changes the host step instead of root.pruv: the port is fed the text before redaction.
RAW_MUTANT = 'title_before_redact'


def invoke(argv, timeout=300):
    result = subprocess.run(argv, capture_output=True, text=True, timeout=timeout)
    if result.returncode:
        raise RuntimeError(f'{argv[0]} ({result.returncode})\n{result.stdout[-3000:]}{result.stderr[-3000:]}')
    return result.stdout


def check_structure():
    """Compare every type declaration, then the function code after normalizing Rust ownership, borrow and builder
    syntax and dropping proof clauses."""
    def types(source):
        found = re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', source, re.M | re.S)
        return [(kind, name, re.sub(r'\bpub |\s|,$', '', body.strip())) for kind, name, body in found]

    ours, theirs = types(HAND.read_text()), types(ROOT.read_text())
    if not ours or sorted(ours) != sorted(theirs):
        raise RuntimeError(f'type mismatch: hand only {set(ours) - set(theirs)}, Pruv only {set(theirs) - set(ours)}')
    hand = HAND.read_text().split('// BEGIN PORT\n', 1)[1] if '// BEGIN PORT\n' in HAND.read_text() else None
    if hand is None:
        raise RuntimeError('hand source has no BEGIN PORT marker')
    hand = re.sub(r'byte\((\w+), ([^()]+)\)', r'\1[\2]', hand)
    hand = re.sub(r'([\w.]+)\.len\(\)', r'len(\1)', hand)
    hand = hand.replace('append(mut out:', 'append(out:')
    hand = re.sub(r'(?<!&)&(?!&)', '', hand)
    hand = re.sub(r'([\w.]+) == ("[^"\n]*")', r'string_eq(\1, \2)', hand)
    hand = hand.replace('url != final_url', '!string_eq(url, final_url)')
    hand = hand.replace('String::new()', 'string_new()').replace('view(', 'subview(')
    hand = hand.replace('fn append(out: String, value: str) -> String { out.push_str(value); return out; }',
                        'fn append(out: String, value: str) -> String { return out.push_str(value); }')
    pruv = re.sub(r'^\s*(?:requires|ensures|invariant|decreases|assert)\b.*$', '', ROOT.read_text(), flags=re.M)
    pruv = re.sub(r'^pub pred fn .*?^\}', '', pruv, flags=re.M | re.S)
    pruv = re.sub(r'^pub (?:struct|enum) .*$', '', pruv, flags=re.M)
    pruv = re.sub(r'\b(?:take|move|ref)\s+| ! alloc', '', pruv)
    pruv = pruv.replace('return string_push_str(out, value);', 'return out.push_str(value);')
    pruv = re.sub(r'(\w+) = string_push_str\(\1, (.*?)\);', r'\1.push_str(\2);', pruv)
    pruv = re.sub(r'(\w+) = vec_push::<\w+>\(\1, (.*?)\);', r'\1.push(\2);', pruv)
    pruv = re.sub(r'vec_new::<\w+>\(\)', 'Vec::new()', pruv)
    pruv = re.sub(r'vec_get::<\w+>\(([\w.]+), (\w+)\)', r'\1[\2]', pruv)
    # Integer casts only exist on the Pruv side.
    for _ in range(2):
        pruv = re.sub(r'\b(?:i64|usize)\(((?:[^()]|\([^()]*\))*)\)', r'\1', pruv)

    def tokens(source):
        return re.findall(r'"(?:\\.|[^"\\])*"|\w+|[^\s]', re.sub(r'//[^\n]*', '', source))

    a, b = tokens(hand), tokens(pruv)
    if a != b:
        delta = list(difflib.unified_diff(a, b, 'hand', 'Pruv', n=5, lineterm=''))
        raise RuntimeError('structure mismatch\n' + ' '.join(delta[:150]))
    print(f'structure: 0 differences in {len(ours)} types and in normalized signatures and bodies', flush=True)


def case_wire(args, work):
    sources = []
    for path in (SOURCE, KEY_SOURCE):
        if args.lair_copy:
            source = args.lair_copy / path
            if not source.is_file():
                raise RuntimeError(f'missing pinned source: {source}')
        else:
            source = work / Path(path).name
            archive = subprocess.check_output(['git', '-C', LAIR, 'archive', COMMIT, path], timeout=30)
            source.write_bytes(subprocess.check_output(['tar', '-xOf', '-', path], input=archive))
        sources.append(source)
    wire = work / 'cases.txt'
    print(invoke(['node', HERE / 'judge.mjs', *sources, wire, str(args.random), str(args.seed)]), end='', flush=True)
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
        flags = ['--cfg', 'llvm_lane',
                 *llvm_lto.bench_link_args(g.CLANG, generated['ll'], REPO / 'pruvc/runtime.c', rustc=g.RUSTC)]
    invoke([g.RUSTC, '-O', '--edition', '2021', harness, '-o', exe, *flags])
    return exe, None


def differences(exe, wire, rows, mutant=False):
    output = invoke([exe, 'cases', wire]).splitlines()
    if len(output) != len(rows):
        raise RuntimeError(f'{len(output)} answers for {len(rows)} cases')
    bad = []
    for i, ((entry, expected, kd), result) in enumerate(zip(rows, output), 1):
        hand, pruv = result.split('\t')
        # A mutant run may feed both lanes other inputs, so only the Pruv answer counts there.
        if hand != expected and not mutant:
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
    n = differences(work / backend / 'runner', wire.with_name(wire.name + '.raw'), rows, mutant=True)
    killed += int(n > 0)
    print(f'rs/{backend} mutant {RAW_MUTANT}: ' + (f'{n} differing cases' if n else 'survived'), flush=True)
    print(f'rs/{backend} mutants: {killed}/{len(MUTANTS) + 1} killed', flush=True)
    return killed == len(MUTANTS) + 1


def max_rss_kib(exe, cell, lane):
    """Max RSS of a process that builds and runs one lane only: its VmHWM on Linux, else wait4 (bytes on Darwin)."""
    p = subprocess.Popen([str(exe), 'perf', '3', cell, lane], stdout=subprocess.PIPE, text=True)
    output = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    if p.returncode:
        raise RuntimeError(f'rss run {cell} {lane} exited {p.returncode}')
    for line in output.splitlines():
        if line.startswith('hwm\t'):
            return int(line.split('\t')[1])
    return usage.ru_maxrss / (1024 if sys.platform == 'darwin' else 1)


def run_perf(args, backend, exe):
    print(f'rs/{backend} perf smoke, load {os.getloadavg()[0]:.2f}, median of {args.rounds} rounds (Pruv / hand)', flush=True)
    for size in args.cells.split(','):
        for cell in CELLS[size]:
            rows = {x.split('\t')[0]: [int(v) for v in x.split('\t')[1:]]
                    for x in invoke([exe, 'perf', str(args.rounds), cell]).splitlines() if not x.startswith('hwm\t')}
            h, s = rows['hand'], rows['pruv']
            hr, sr = max_rss_kib(exe, cell, 'hand'), max_rss_kib(exe, cell, 'pruv')
            print(f'rs/{backend} {size} {cell}: time {s[0]}/{h[0]} ns {s[0] / max(1, h[0]):.3f}x, allocs {s[1]}/{h[1]}, '
                  f'peak heap {s[2]}/{h[2]} B, max RSS {sr:.0f}/{hr:.0f} KiB {sr / hr:.3f}x'
                  f"{'' if s[3] == h[3] else '  CHECK MISMATCH'}", flush=True)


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
                run_perf(args, backend, exe)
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
    if sys.argv[1:3] == ['--only', 'streams']:
        sys.exit(subprocess.call([sys.executable, HERE/'streams.py', *sys.argv[3:]]))
    sys.exit(main())
