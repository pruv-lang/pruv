
"""LMAP-HC differential cases, proof mutants and local smoke measurements."""
import argparse
from collections import Counter
import hashlib
import importlib.util
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
HAND = HERE / 'hand/deliverytext.rs'
ROOT = HERE / 'root.pruv'
COMMIT = '50cca85c'
SOURCES = (
    ('src/shared/delivery-text.ts', 5, '53444f853917757dbc843e3f57f76b535c18389b29d9f4f2f3fa1a69fe44c0ff'),
    ('src/backend/delegation/direct-request.ts', 6, '983bbfbc30652f961c8ac630443b956d9e83e8a4209467a980ffddd5119d5d55'),
)
MUTANTS = (
    ('result-threshold', 'units_len > 8000 { return 6000;', 'units_len > 8001 { return 6000;'),
    ('retry-priority', 'if !requested && direct && direct_kept { return 2; }',
     'if direct && direct_kept { return 2; }'),
    ('tag-prefix', 'string_push_str(move out, "<\\\\/")', 'string_push_str(move out, "</")'),
)

FAKES = r'''
const ENGINE_LABELS = {test: 'Engine'};
const NO_TRANSLATE = {deliveryTag: 'delivery'};
const T = {
  head: 'head', steerTail: 'steer-tail',
  attrId: 'id', attrTarget: 'target', attrMode: 'mode', attrState: 'state', attrTurn: 'turn',
  modeCommand: 'mode1', modeResearch: 'mode2', modeWrite: 'mode3', modeCheck: 'mode4', modeGenerate: 'mode5',
  status: Object.fromEntries(['completed', 'stopped', 'interrupted', 'unknown', 'failed', 'timeout', 'running']
    .map((s, i) => [s, 'status' + (i + 1)])),
  turnDirect: x => 'direct(' + x + ')', turnNth: x => 'nth(' + x + ')', turnUnknown: 'unknown-turn',
  targetShell: 'shell', exitTimeout: x => 'timeout(' + x + ')', exitStopped: 'stopped',
  exitUnknown: 'unknown', exitSignal: 'signal', exitCode: x => 'code(' + x + ')',
  commandLine: (x, over) => 'command(' + x + ',' + over + ')',
  outputFile: (x, truncated) => 'file(' + x + ',' + truncated + ')',
  outputFileError: x => 'file-error(' + x + ')', note: x => 'note(' + x + ')',
  restartNotice: 'restart', unknownBody: x => 'unknown(' + x + ')',
  outputTail: x => 'tail(' + x + ')', noOutput: 'no-output',
  resultHead: (...x) => 'head(' + x.join(',') + ')', resultTruncated: 'truncated',
  stoppedBody: 'stopped-body', failedBody: x => 'failed(' + x + ')',
  failuresLine: x => 'failures(' + x + ')', partialBody: x => 'partial(' + x + ')',
  taskFirstLine: x => 'task(' + x + ')',
};
const ENGINE_TEXT = {delivery: T};
const engineText = table => table;
const wire = value => value;
class WireError extends Error {}
'''


def invoke(argv):
    result = subprocess.run(list(map(str, argv)), capture_output=True, text=True, timeout=180)
    if result.returncode:
        raise RuntimeError(result.stdout[-2400:] + result.stderr[-6500:])
    return result.stdout


def oracle(work, copy):
    chunks = [FAKES]
    for name, first, digest in SOURCES:
        data = (copy / name).read_bytes() if copy else invoke(
            ['git', '-C', LAIR, 'show', f'{COMMIT}:{name}']).encode()
        # An exact digest checks every original line before copying the contiguous excerpt verbatim.
        data = data.replace(b'\r\n', b'\n')
        if hashlib.sha256(data).hexdigest() != digest:
            raise RuntimeError(f'Lair {COMMIT}: source mismatch: {name}')
        chunks.append(''.join(data.decode().splitlines(keepends=True)[first - 1:]))
    source = work / 'lair.ts'
    source.write_text('\n'.join(chunks), encoding='utf-8')
    return source


def normalize(s):
 s=re.sub(r'&(\w+)\[([\w+() ]+?)(?: as usize)?\.\.([\w+() ]+?) as usize\]',r'subview(\1, \2, \3)',s)
 s=re.sub(r'(\w+)\.as_bytes\(\)\[(?:\(([^)]+)\)|(\w+)) as usize\](?: as i64)?',lambda m:f'{m[1]}[{m[2] or m[3]}]',s)
 s=re.sub(r'(\w+)\.is_char_boundary\((?:\(([^)]+)\)|(\w+)) as usize\)',lambda m:f'is_char_boundary({m[1]}, {m[2] or m[3]})',s)
 s=re.sub(r'&(\w+)\[(\w+) as usize\]',r'vec_get::<String>(\1, \2)',s)
 s=re.sub(r'(\w+)\.len\(\) as i64',r'len(\1)',s)
 s=s.replace('&Vec<String>','Vec<String>').replace(': &str =',': ref str =').replace('&str','str')
 s=s.replace('String::new()','string_new()')
 s=re.sub(r'out.push_str\((.*)\);',r'out = string_push_str(move out, \1);',s)
 s=s.replace('std::fmt::Write::write_fmt(&mut out, format_args!("{}", extra)).unwrap();','out = string_push_int(move out, extra);')
 s=s.replace('return out;', 'return move out;')
 s=s.replace('return a == b;', 'return string_eq(a, b);')
 return s


def structure():
    pruv = re.sub(r'^[ \t]*(?:requires|ensures|invariant|decreases) .*\n', '', ROOT.read_text(), flags=re.M)
    pruv = pruv.replace(' ! alloc', '')
    if pruv.split() != normalize(HAND.read_text()).split():
        raise RuntimeError('hand/Pruv structure differs')
    print('structure: 0 differences after syntax and proof annotations are normalized', flush=True)


def lane(g, work, backend, tag, root):
    out = work / tag
    out.mkdir(exist_ok=True)
    compiled = g.compile_pruv('rs', str(root), str(out), backend,
                              ('--manifest', str(root.with_name('pruv.json'))), wall=150)
    if compiled['rc']:
        return None, compiled['errors'] or compiled['stderr']
    extra = []
    if compiled['ll']:
        extra, error = g.build_llvm_objects(compiled['ll'], 'deliverytext', str(out))
        if error:
            raise RuntimeError(error)
    driver = out / 'main.rs'
    driver.write_text((HERE / 'harness.rs').read_text().replace('@HAND@', str(HAND)).replace('@SOL@', compiled['rs']))
    exe = out / 'runner'
    invoke([g.RUSTC, '-O', '--edition', '2021', driver, '-o', exe, *extra])
    return exe, None


def compare(exe, wire, expected, *, mutant=False):
    received = invoke([exe, 'cases', wire]).splitlines()
    if len(received) != len(expected):
        raise RuntimeError(f'{len(received)} answers for {len(expected)} fixtures')
    differences = []
    for i, (want, got) in enumerate(zip(expected, received), 1):
        hand, pruv = got.split('\t')
        if pruv != want or (not mutant and hand != want):
            differences.append((i, want, got))
    return differences


def run_lane(g, work, backend, args, wire, expected):
    exe, error = lane(g, work, backend, backend, ROOT)
    if error:
        raise RuntimeError(str(error))
    failed = False
    if args.only in (None, 'cases'):
        differences = compare(exe, wire, expected)
        print(f'rs/{backend}: {len(expected)} cases, {len(differences)} unexplained differences', flush=True)
        for i, want, got in differences[:8]:
            position = next((j for j, (a, b) in enumerate(zip(want, got.split('\t')[-1])) if a != b), 0)
            print(f'  case {i} at {position}: wanted {want[position:position+100]} got {got[position:position+100]}')
        failed |= bool(differences)
    if args.only in (None, 'mutants'):
        baseline = ROOT.read_text()
        for name, old, new in MUTANTS:
            if baseline.count(old) != 1:
                raise RuntimeError(f'non-unique mutant anchor: {name}')
            tag = f'{backend}-{name}'
            folder = work / tag
            folder.mkdir()
            root = folder / 'root.pruv'
            root.write_text(baseline.replace(old, new))
            root.with_name('pruv.json').write_bytes(ROOT.with_name('pruv.json').read_bytes())
            mutant, error = lane(g, work, backend, tag, root)
            if error:
                killed = isinstance(error, list) and all(e.get('stage') == 'verify' for e in error)
                detail = ', '.join(e['code'] for e in error) if killed else str(error)
            else:
                differences = compare(mutant, wire, expected, mutant=True)
                killed = bool(differences)
                detail = f'{len(differences)} differing cases'
            print(f'rs/{backend} mutant {name}: {"killed" if killed else "unverified or survived"} ({detail})', flush=True)
            failed |= not killed
    if args.only in (None, 'perf'):
        for cell in args.cells.split(','):
            hand, pruv = map(int, invoke([exe, 'perf', args.rounds, cell]).split())
            print(f'rs/{backend} {cell} local smoke: {pruv / hand:.3f}x ({hand} ns hand, {pruv} ns Pruv)', flush=True)
    return failed


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    ap.add_argument('--seed', type=int, default=1)
    ap.add_argument('--random', type=int, default=500)
    ap.add_argument('--rounds', type=int, default=3)
    ap.add_argument('--cells', default='M,L')
    ap.add_argument('--lair-copy', type=Path)
    args = ap.parse_args()
    if args.rounds < 1 or args.random < 0 or set(args.cells.split(',')) - {'M', 'L'}:
        ap.error('expected --rounds >= 1, --random >= 0 and --cells M,L or a single cell')
    structure()
    spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    with tempfile.TemporaryDirectory(prefix='.run-', dir=HERE) as scratch:
        work = Path(scratch)
        g, _ = common.configure(work)
        wire = work / 'cases.txt'
        expected = []
        if args.only != 'perf':
            invoke(['node', HERE / 'judge.mjs', oracle(work, args.lair_copy), wire, args.seed, args.random])
            cases = [line.split('\t') for line in wire.read_text().splitlines()]
            expected = [want for _, want, _ in cases]
            print(f'Node judge {COMMIT}: {len(cases)} cases, seed {args.seed}, '
                  f'{dict(Counter(kd for _, _, kd in cases if kd != "-"))}', flush=True)
        failed = False
        for _, backend in common.PAIRS:
            try:
                failed |= run_lane(g, work, backend, args, wire, expected)
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
                print(f'rs/{backend}: {error}', file=sys.stderr, flush=True)
                failed = True
        return int(failed)


if __name__ == '__main__':
    sys.exit(main())
