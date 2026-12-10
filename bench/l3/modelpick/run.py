"""Compare model and request selection with Lair dc75b4738."""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import random
import re
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand/modelpick.rs'
MANIFEST = HERE / 'pruv.json'
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402

LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'

# File, split-line count, inclusive range, hash prefix, first line, import lines to omit.
SOURCES = [
    ('src/shared/engine-model.ts', 83, 35, 35, 'c33b14932c23f7dd',
     'export const STORED_MODEL_FALLBACKS:', ()),
    ('src/backend/requests/common.ts', 79, 71, 71, 'ca935de1282472c4',
     'export const identifier = ', ()),
    ('src/logic/listed-model.ts', 30, 1, 29, '837f7cc9ea6a303f',
     'import type { EngineId }', (1, 2)),
    ('src/backend/find-requests.ts', 22, 1, 21, '851376cdd23f8c5f',
     '// service.ts remoteFindRequests', (2, 3, 4)),
]

STUB = '''type EngineId = string;
type EngineModel = { id: string; label: string; labelI18n?: unknown; note?: string; noteI18n?: unknown };
type Session = any;
const wire = (key: string) => key;
export class WireError extends Error {
  detail: string;
  constructor(detail: string, message: string) {
    super(message);
    this.detail = detail;
  }
}
'''


def lair_copy(source_dir):
    parts = []
    for path, count, first, last, digest, prefix, imports in SOURCES:
        if source_dir:
            source = (source_dir / path).read_text()
        else:
            source = subprocess.run(
                ['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'],
                capture_output=True, text=True, check=True,
            ).stdout
        lines = source.split('\n')
        pinned = '\n'.join(lines[first - 1:last]) + '\n'
        if (len(lines) != count or not pinned.startswith(prefix)
                or hashlib.sha256(pinned.encode()).hexdigest()[:16] != digest):
            raise ValueError(f'{path}:{first}-{last} does not match {LAIR_COMMIT}')
        parts.extend(lines[n - 1] for n in range(first, last + 1) if n not in imports)
        parts.append('')
    dst = WORK / 'lair'
    dst.mkdir(parents=True, exist_ok=True)
    (dst / 'lair.ts').write_text(STUB + '\n' + '\n'.join(parts), encoding='utf-8')
    print(f'source: four ranges match {LAIR_COMMIT} by line number, first line and hash', flush=True)
    return dst


FROM, TO = 'claude-sonnet-5-5', 'sonnet'
PROTOTYPES = ['constructor', '__proto__', 'toString']
MODEL_IDS = ['', FROM, TO, 'SONNET', 'other', '모델', *PROTOTYPES]
UUIDS = [f'abcdef1{i}-1234-1234-1234-123456789abc' for i in range(8)]
GOOD = UUIDS[0]
BAD = [
    '', GOOD[:-1], GOOD + 'a', GOOD + '\n', GOOD + '\r\n',
    'é' + GOOD[1:], 'é' + GOOD[2:], 'Ｇ' + GOOD[1:],
    GOOD[:7] + '-a' + GOOD[9:], GOOD.replace('-', '_', 1),
    'g' + GOOD[1:], GOOD[:-1] + ':', GOOD[:9] + '-' + GOOD[10:],
]


def fx(value):
    if value is None:
        return '_'
    if not isinstance(value, str):
        return '!'
    return value.encode().hex() or '-'


def texts(values):
    if values is None:
        return '_'
    return ','.join(map(fx, values)) or '.'


ENGINES = ['codex', 'claude', 'grok', 'agy', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor']
WORDS = ['opus', 'sonnet', 'haiku']
# Family ids, near misses and `[1m]` marks.
FAMILY = [
    'claude-opus-5', 'claude-opus-5-5', 'claude-haiku-4-5-20261001', 'claude-sonnet-4-1', 'claude-opus-0',
    'claude-opus-9', 'claude-opus-', 'claude-opus-5-', 'claude-opus--5', 'claude-opus-5a', 'claude-Opus-5',
    'Claude-opus-5', 'claude-opus-\u0665', 'claude-opus-5\n', 'claude-opus-5[1m]', 'claude-opus-5-5[1M]',
    'claude-opus', 'claude-', 'claude', 'claude-opusx-5', 'claude-opus5', 'claude-fable-5', 'claude-haiku-5/',
    'claude_opus-5', 'claudexopus-5', 'claude opus-5', 'claude-sonnet-5-5[1m]', 'x[1m]', '[1m]', '[1M]', '[1m][1m]', 'opus[1m]', 'opus[1M]', 'sonnet[1m]x',
    'opus[1n]', 'opus[2m]', 'opus(1m]', 'opus[1m)', '1m]', '\uBAA8\uB378[1m]',
]
LOOKUP = [*MODEL_IDS, *WORDS, *FAMILY, 'x', 'opus[1m][1m]']
SPECIAL = [*map(chr, range(32)), '"', '\\', '\u2028', '\u2029']


def model_case(ids, id_, current, engine='claude'):
    return f'M {texts(ids)} {fx(id_)} {fx(current)} {engine}'


def request_case(sessions, items):
    words = ['F', str(len(sessions))]
    for key, temporary, turns, queue, compactions in sessions:
        words.extend([fx(key), str(int(temporary)), str(len(turns))])
        for turn, merged, steers in turns:
            words.extend([fx(turn), texts(merged), texts(steers)])
        words.extend([texts(queue), texts(compactions)])
    words.append(str(len(items) if items is not None else -1))
    for item in items or ():
        if isinstance(item, tuple):
            words.extend(['O', *map(fx, item)])
        else:
            words.append('N' if item is None else 'P')
    return ' '.join(words)


def fixed_cases():
    for ch in SPECIAL:
        for id_ in [ch, 'opus' + ch, ch + 'opus', 'claude-opus-5' + ch, 'claude-opus' + ch + '5',
                    'opus[1m]' + ch, ch + '[1m]', 'opus[1' + ch + ']']:
            yield model_case([id_, 'opus', 'x' + ch], id_, id_)
            yield model_case(['opus', ch], id_, None)
        yield f'R {fx(GOOD[:-1] + ch)}'
        yield f'R {fx(ch + GOOD[1:])}'
        yield request_case([(ch, False, [(GOOD, [ch], None)], None, None)], [(ch, GOOD), (ch, ch)])
    # empty lists, empty texts, absent current, every flag false
    for engine in ENGINES:
        for current in [None, '']:
            yield model_case([], '', current, engine)
            yield model_case(None, '', current, engine)
    yield request_case([], [])
    yield request_case([], None)
    yield request_case([('', False, [], None, None)], [('', ''), (None, None)])
    yield request_case([('', True, [], [], [])], [('', GOOD)])


def gen_cases(seed, count):
    rng = random.Random(seed)
    for id_ in [*UUIDS, GOOD.upper(), *BAD]:
        yield f'R {fx(id_)}'
    for ids in [None, [], [TO], [TO, TO], [TO, FROM], [FROM, TO],
                [FROM, FROM, TO], ['other', 'other', ''], PROTOTYPES]:
        for id_ in MODEL_IDS:
            for current in [None, '', FROM, TO, id_]:
                yield model_case(ids, id_, current)

    lists = [[], WORDS, ['opus'], ['sonnet'], ['haiku'], ['x', 'opus', 'opus'], ['claude-opus-5', 'opus'],
             ['opus', 'claude-opus-5'], ['x', '', '[1m]'], ['opus[1m]', 'opus'], [FROM, *WORDS],
             ['claude-opus-5[1m]', 'claude-opus-5'], ['claude-opus-', 'claude', 'claude-opus']]
    for ids in lists:
        for id_ in [*FAMILY, *WORDS, FROM]:
            yield model_case(ids, id_, id_)
    for engine in ENGINES:
        for id_ in ['opus[1m]', 'opus[1M]', 'claude-opus-5-5[1m]', 'x[1m]', '[1m]', 'opus[1m][1m]', FROM + '[1m]']:
            for ids in [WORDS, ['x', ''], [id_, 'opus']]:
                yield model_case(ids, id_, None, engine)

    a, b, c, d, e, missing, other, _ = UUIDS
    sessions = [
        ('s', False, [(a, [b], [c]), (other, None, None)], [d], [e]),
        ('temp', True, [(a, None, None)], None, None),
        ('bare', False, [(a, None, None)], None, None),
        ('', False, [(a.upper(), None, None)], None, None),
    ]
    items = [
        ('s', e), ('s', a), ('s', b), ('s', c), ('s', d), ('s', other),
        ('s', a), ('s', missing), ('s', a.upper()), ('missing', a), ('temp', a),
        ('bare', a), ('', a.upper()), (7, a), ('s', 7), (None, a), ('s', None),
        None, 'primitive', *[('s', value) for value in BAD],
    ]
    for batch in [None, [], items, [('s', a)] * 100, [('s', a)] * 101]:
        yield request_case(sessions, batch)
    # Malformed IDs present in storage must still be rejected by item_found.
    yield request_case([('s', False, [], BAD, None)], [('s', value) for value in BAD])

    for i in range(count):
        if i % 3 == 0:
            def family_id():
                runs = '-'.join(str(rng.randrange(1000)) for _ in range(rng.randrange(1, 4)))
                id_ = f'claude-{rng.choice(WORDS)}-{runs}'
                if rng.randrange(4) == 0:
                    pos = rng.randrange(len(id_) + 1)
                    id_ = id_[:pos] + rng.choice(['-', 'a', '\n', '\u0665', '5', '']) + id_[pos + 1:]
                return id_

            def wanted():
                id_ = family_id() if rng.randrange(2) else rng.choice(LOOKUP)
                return id_ + rng.choice(['[1m]', '[1M]']) if rng.randrange(5) == 0 else id_

            ids = rng.choices(rng.choice([LOOKUP, [*WORDS, 'x'], MODEL_IDS]), k=rng.randrange(rng.choice([4, 22])))
            id_ = wanted()
            if rng.randrange(5) == 0:
                ids.insert(rng.randrange(len(ids) + 1), id_)
            current = rng.choice([None, '', id_, wanted()])
            yield model_case(ids, id_, current, rng.choice(['claude', 'claude', *ENGINES]))
        elif i % 3 == 1:
            valid = f'{rng.getrandbits(128):032x}'
            id_ = '-'.join(valid[a:b] for a, b in [(0, 8), (8, 12), (12, 16), (16, 20), (20, 32)])
            if rng.randrange(2):
                id_ = id_.upper()
            if rng.randrange(2):
                pos = rng.randrange(len(id_))
                id_ = id_[:pos] + rng.choice('0afg-é') + id_[pos + 1:]
            yield f'R {fx(id_)}'
        else:
            values = [*UUIDS, GOOD.upper(), *BAD]

            def group():
                return rng.choices(values, k=rng.randrange(5)) if rng.randrange(2) else None

            generated = [
                ('s', rng.randrange(4) == 0,
                 [(rng.choice(values), group(), group()) for _ in range(rng.randrange(5))],
                 group(), group()),
                ('other', False, [], group(), group()),
            ]
            pool = [None, 'primitive', *items, *[
                (rng.choice(['s', 'other', 'missing', 7]), rng.choice(values)) for _ in range(10)
            ]]
            yield request_case(generated, rng.choices(pool, k=rng.randrange(15)))


MUTANTS = [
    ('table_from', 'if string_eq(id, "claude-sonnet-5-5") {\n    match', 'if string_eq(id, "claude-sonnet-5-4") {\n    match'),
    ('table_to', 'match exact_index(ids, "sonnet") {', 'match exact_index(ids, "opus") {'),
    ('exact_skip_first', 'let mut i: usize = 0;\n  while i < len(ids)', 'let mut i: usize = 1;\n  while i < len(ids)'),
    ('exact_ignored', 'match exact_index(ids, id) {\n    Some(i) => { return Some(i); },', 'match exact_index(ids, id) {\n    Some(i) => {},'),
    ('fallback_reversed', 'if string_eq(id, "claude-sonnet-5-5") {\n    match', 'if string_eq(id, "sonnet") {\n    match'),
    ('stored_exact', 'if string_eq(vec_get::<String>(ids, i), c) {', 'if len(c) == 0 {'),
    ('gate_100', 'return !is_array || count > 100;', 'return !is_array || count >= 100;'),
    ('dash_shift', 'if i == 8 || i == 13 || i == 18 || i == 23 {', 'if i == 7 || i == 13 || i == 18 || i == 23 {'),
    ('reject_upper', 'return (48 <= b && b <= 57) || (65 <= b && b <= 70) ||', 'return (48 <= b && b <= 57) ||'),
    ('skip_regex', ' || !request_id_ok(request_id) {', ' {'),
    ('allow_temp', 'if !has_session || temporary {', 'if !has_session {'),
    ('drop_haiku', 'if word_then_version(id, "haiku") {', 'if word_then_version(id, "haiku") && false {'),
    ('one_digit_run', 'if c == 45 && run > 0 {', 'if c == 45 && run > 0 && false {'),
    ('trailing_dash', 'return run > 0;', 'return true;'),
    ('digit_no_nine', 'return 48 <= c && c <= 57;', 'return 48 <= c && c <= 56;'),
    ('prefix_unchecked', ' && b[6] == 45) {', ') {'),
    ('family_before_exact', '  match exact_index(ids, id) {\n    Some(i) => { return Some(i); },',
     '  match family_of(id) {\n    Some(f) => {\n      let early: str = family_name(f);\n'
     '      match exact_index(ids, early) {\n        Some(j) => { return Some(j); },\n        None => {},\n      }\n'
     '    },\n    None => {},\n  }\n  match exact_index(ids, id) {\n    Some(i) => { return Some(i); },'),
    ('case_sensitive_1m', '(b[n - 2] == 109 || b[n - 2] == 77)', 'b[n - 2] == 109'),
    ('strip_every_engine', '_ => { return None; },\n  }\n  if !ends_1m', '_ => {},\n  }\n  if !ends_1m'),
    ('strip_before_plain', '  let found: Option<usize> = listed_model(ids, id);\n',
     '  match engine {\n    Engine::Claude => {\n      if ends_1m(id) {\n'
     '        return listed_model(ids, subview(id, 0, usize(len(id)) - 4));\n      }\n    },\n    _ => {},\n  }\n'
     '  let found: Option<usize> = listed_model(ids, id);\n'),
]


def configure():
    spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    compiler, _ = common.configure(WORK)
    return compiler, common.PAIRS


def build(compiler, backend, tag, no_verify, root=ROOT):
    manifest = MANIFEST
    if root != ROOT:
        manifest = root.parent / 'pruv.json'
        manifest.write_text(MANIFEST.read_text())
    out = WORK / tag
    out.mkdir(parents=True, exist_ok=True)
    flags = ['--manifest', str(manifest)]
    if no_verify:
        flags.append('--no-verify')
    generated = compiler.compile_pruv('rs', str(root), str(out), backend, flags)
    if generated['rc'] < 0:
        raise RuntimeError(f'rs/{backend} compiler did not finish: {generated["stderr"]}')
    if generated['rc']:
        return None, generated['errors'] or generated['stderr']

    extra = []
    if generated['ll']:
        clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
        extra = llvm_lto.bench_link_args(clang, generated['ll'], REPO / 'pruvc/runtime.c', rustc=compiler.RUSTC)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text()
                       .replace('@SOL@', generated['rs']).replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    result = subprocess.run(
        [compiler.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra],
        capture_output=True, text=True, timeout=600,
    )
    if result.returncode:
        raise RuntimeError(result.stderr)
    return exe, None


def judge(args):
    dst = lair_copy(args.lair_copy)
    fixed = list(fixed_cases())
    cases = list(gen_cases(args.seed, args.random)) + fixed
    path = WORK / 'cases.txt'
    path.write_text('\n'.join(cases) + '\n')
    output = subprocess.run(['node', str(HERE / 'judge.mjs'), str(dst), str(path)],
                            capture_output=True, text=True, check=True, timeout=120)
    expected = output.stdout.splitlines()
    if len(expected) != len(cases):
        raise RuntimeError(f'judge produced {len(expected)} results for {len(cases)} cases')
    print(f'judge: {len(cases)} cases ({len(fixed)} fixed text/empty cases)', flush=True)
    return cases, expected


def compare(exe, cases, expected, lanes=(0, 1)):
    result = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')],
                            capture_output=True, text=True, timeout=300)
    if result.returncode:
        raise RuntimeError(result.stderr)
    lines = result.stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f'runner produced {len(lines)} results for {len(cases)} cases')
    differences = []
    for case, want, line in zip(cases, expected, lines):
        hand, pruv = line.split('\t')
        for lane in lanes:
            got = (hand, pruv)[lane]
            if got != want:
                differences.append((('hand', 'pruv')[lane], case[:160], want[:160], got[:160]))
    return differences


def run_mutants(compiler, args, cases, expected):
    first, last = (int(x) if x else None for x in (args.mutants or ':').split(':'))
    source = ROOT.read_text()
    statuses = {}
    for name, old, new in MUTANTS[first:last]:
        if source.count(old) != 1:
            raise ValueError(f'{name}: mutation target is not unique')
        variant = WORK / 'mutants' / name / 'root.pruv'
        variant.parent.mkdir(parents=True, exist_ok=True)
        variant.write_text(source.replace(old, new))
        exe, error = build(compiler, 'rust', f'mut_{name}', args.no_verify, variant)
        if error is not None:
            status = 'rejected'
            print(f'{name}: {status} {str(error)[:240]}')
        else:
            differences = compare(exe, cases, expected, lanes=(1,))
            status = 'detected' if differences else 'SURVIVED'
            print(f'{name}: {status} ({len(differences)} differences)')
        statuses[name] = status
    (WORK / 'mutants.json').write_text(json.dumps(statuses, indent=2) + '\n')
    return 'SURVIVED' in statuses.values()


def run_perf(exe, backend, args):
    for cell in args.cells.split(','):
        output = subprocess.run([str(exe), 'perf', str(args.rounds), cell],
                                capture_output=True, text=True, timeout=1800)
        if output.returncode:
            raise RuntimeError(output.stderr)
        rows = {}
        for line in output.stdout.splitlines():
            name, lane, time, lo, hi, peak = line.split()
            rows.setdefault(name, {})[lane] = (int(time), lo, hi, peak)
        for name, pairs in rows.items():
            hand, hand_lo, hand_hi, hand_peak = pairs['hand']
            pruv, pruv_lo, pruv_hi, pruv_peak = pairs['pruv']
            print(f'rs/{backend} {name} {cell}: median ns hand={hand} pruv={pruv} '
                  f'ratio={pruv / max(hand, 1):.3f} allocations/round '
                  f'hand={hand_lo}..{hand_hi} pruv={pruv_lo}..{pruv_hi} peak heap bytes '
                  f'hand={hand_peak} pruv={pruv_peak}')


def check_structure():
    pattern = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    hand, pruv = [pattern.findall(path.read_text()) for path in (HAND, ROOT)]
    if hand != pruv or not hand:
        raise ValueError(f'function order differs: {hand} != {pruv}')
    print(f'structure: {len(hand)} functions with identical names and order')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=['cases', 'mutants', 'perf'])
    parser.add_argument('--lair-copy', type=Path)
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=3000)
    parser.add_argument('--rounds', type=int, default=11)
    parser.add_argument('--cells', default='M,L')
    parser.add_argument('--mutants', help='slice a:b of the mutation list')
    parser.add_argument('--no-verify', action='store_true')
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0 or any(c not in ('M', 'L') for c in args.cells.split(',')):
        parser.error('expected positive rounds, nonnegative random count, and cells M or L')

    check_structure()
    cases, expected = judge(args) if args.only != 'perf' else ([], [])
    compiler, pairs = configure()
    failed = False
    if args.only == 'mutants':
        exe, error = build(compiler, 'rust', 'rs_rust', args.no_verify)
        if error is not None:
            raise RuntimeError(f'unmodified rs/rust baseline failed: {error}')
        differences = compare(exe, cases, expected)
        if differences:
            raise RuntimeError(f'unmodified rs/rust baseline differs: {differences[:6]}')
    if args.only in (None, 'cases', 'perf'):
        for _, backend in pairs:
            exe, error = build(compiler, backend, f'rs_{backend}', args.no_verify)
            if error is not None:
                print(f'rs/{backend} compile/verify failed: {error}')
                failed = True
                continue
            if args.only != 'perf':
                differences = compare(exe, cases, expected)
                print(f'rs/{backend}: {len(cases)} cases, {len(differences)} differences')
                for difference in differences[:6]:
                    print('  DIFF', difference)
                failed |= bool(differences)
            if args.only != 'cases':
                run_perf(exe, backend, args)
    if args.only in (None, 'mutants') and not failed:
        failed |= run_mutants(compiler, args, cases, expected)
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
