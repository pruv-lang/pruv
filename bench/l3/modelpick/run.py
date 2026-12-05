"""Compare model and request selection with Lair 7ef7449c."""
import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import random
import re
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand/modelpick.rs'
MANIFEST = HERE / 'pruv.json'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '7ef7449c'

# File, split-line count, inclusive range, hash prefix, first line, import lines to omit.
SOURCES = [
    ('src/shared/engine-model.ts', 76, 28, 28, 'c33b14932c23f7dd',
     'export const STORED_MODEL_FALLBACKS:', ()),
    ('src/backend/requests/common.ts', 79, 71, 71, 'ca935de1282472c4',
     'export const identifier = ', ()),
    ('src/logic/listed-model.ts', 13, 1, 12, '9b2de373e9ed54a0',
     'import { STORED_MODEL_FALLBACKS,', (1,)),
    ('src/backend/find-requests.ts', 22, 1, 21, '851376cdd23f8c5f',
     '// service.ts remoteFindRequests', (2, 3, 4)),
]

STUB = '''type EngineModel = { id: string; label: string; labelI18n?: unknown; note?: string; noteI18n?: unknown };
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


def model_case(ids, id_, current):
    return f'M {texts(ids)} {fx(id_)} {fx(current)}'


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


def gen_cases(seed, count):
    rng = random.Random(seed)
    yield 'T'
    for id_ in [*UUIDS, GOOD.upper(), *BAD]:
        yield f'R {fx(id_)}'
    for ids in [None, [], [TO], [TO, TO], [TO, FROM], [FROM, TO],
                [FROM, FROM, TO], ['other', 'other', ''], PROTOTYPES]:
        for id_ in MODEL_IDS:
            for current in [None, '', FROM, TO, id_]:
                yield model_case(ids, id_, current)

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
            ids = rng.choices(MODEL_IDS, k=rng.randrange(22))
            yield model_case(ids, rng.choice(MODEL_IDS), rng.choice([None, *MODEL_IDS]))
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
    ('table_from', 'return string_from("claude-sonnet-5-5");', 'return string_from("sonnet");'),
    ('table_to', 'return string_from("sonnet");', 'return string_from("claude-sonnet-5-5");'),
    ('exact_skip_first', 'let mut i: i64 = 0;\n  while i < len(ids)', 'let mut i: i64 = 1;\n  while i < len(ids)'),
    ('exact_ignored', 'if exact >= 0 {', 'if exact < -1 {'),
    ('fallback_reversed', 'if string_eq(id, "claude-sonnet-5-5") {', 'if string_eq(id, "sonnet") {'),
    ('stored_exact', 'if found < 0 || string_eq(vec_get::<String>(ids, found), current) {', 'if found < 0 {'),
    ('gate_100', 'if !is_array || count > 100 {', 'if !is_array || count >= 100 {'),
    ('dash_shift', 'if i == 8 || i == 13 || i == 18 || i == 23 {', 'if i == 7 || i == 13 || i == 18 || i == 23 {'),
    ('reject_upper', 'return (48 <= b && b <= 57) || (65 <= b && b <= 70) ||', 'return (48 <= b && b <= 57) ||'),
    ('skip_regex', ' || !request_id_ok(request_id) {', ' {'),
    ('allow_temp', 'if !has_session || temporary {', 'if !has_session {'),
]


def configure():
    spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    compiler, _ = common.configure(WORK)
    return compiler, common.PAIRS


OUT_LLVM = ('impl Text for sol::pruv_owned::PruvOwned<u8> { '
            'fn bytes(&self) -> &[u8] { self.as_slice() } }')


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
        extra, error = compiler.build_llvm_objects(generated['ll'], 'modelpick', str(out))
        if error:
            raise RuntimeError(error)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text()
                       .replace('@SOL@', generated['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUT_LLVM if generated['ll'] else ''))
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
    cases = list(gen_cases(args.seed, args.random))
    path = WORK / 'cases.txt'
    path.write_text('\n'.join(cases) + '\n')
    output = subprocess.run(['node', str(HERE / 'judge.mjs'), str(dst), str(path)],
                            capture_output=True, text=True, check=True, timeout=120)
    expected = output.stdout.splitlines()
    if len(expected) != len(cases):
        raise RuntimeError(f'judge produced {len(expected)} results for {len(cases)} cases')
    print(f'judge: {len(cases)} cases', flush=True)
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
            name, lane, time, lo, hi = line.split()
            rows.setdefault(name, {})[lane] = (int(time), lo, hi)
        for name, pairs in rows.items():
            hand, hand_lo, hand_hi = pairs['hand']
            pruv, pruv_lo, pruv_hi = pairs['pruv']
            print(f'rs/{backend} {name} {cell}: median ns hand={hand} pruv={pruv} '
                  f'ratio={pruv / max(hand, 1):.3f} allocations/round '
                  f'hand={hand_lo}..{hand_hi} pruv={pruv_lo}..{pruv_hi}')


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
