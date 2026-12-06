"""Compare Lair delegation text with the hand Rust and Pruv ports."""
import sys
sys.dont_write_bytecode = True
import argparse
import hashlib
import importlib.util
import json
import random
import re
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '8bd72631'
TYPES = 'src/shared/delegation-types.ts'
TEXTS = 'src/backend/delegation/texts.ts'
ROOT = HERE / 'root.pruv'
MANIFEST = HERE / 'pruv.json'
HAND = HERE / 'hand/workerphrasebook.rs'

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['judge', 'hand', 'cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=11)
ap.add_argument('--cells', default='finish,ability,group,lookup')
ap.add_argument('--lair-copy', type=Path)
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true')
ap.add_argument('--rustc', default='rustc', help='Rust compiler for --only hand')
args = ap.parse_args()

RANGES = [
    (TYPES, 403, 405, '0c8a7c4705928d60', "export const REPORT_MARKER = 'LAIR_REPORT';"),
    (TEXTS, 4, 4, 'df109fc2795c7ae8', "import { REPORT_END, REPORT_MARKER, REPORT_VERSION } from '../../shared/delegation-types';"),
    (TEXTS, 7, 9, '5d1bebb078d225d4', 'function groupDigits(value: number): string {'),
    (TEXTS, 11, 268, '369f3b15791febb9', 'export const DELEGATION_TEXT = {'),
]
TABLE_COUNTS = {
    'contract_text': 15,
    'report_text': 6,
    'receive_text': 3,
    'rules_text': 16,
    'rules_name': 9,
    'rules_frequency': 3,
    'ability_text': 14,
    'ability_mode_name': 4,
    'refuse_text': 7,
    'tool_text': 7,
    'followup_text': 11,
}
FORMAT_TYPES = {
    'contract_scope_line': ['str', 'i64'],
    'contract_shell_line': ['str', 'i64'],
    'contract_finish_shell': ['i64', 'i64'],
    'contract_report_example': ['str', 'i64'],
    'report_line': ['str', 'str', 'i64'],
    'report_missing': ['str', 'i64'],
    'receive_still_running': ['str', 'str', 'i64', 'i64'],
    'rules_review_rounds_meaning': ['i64', 'i64'],
    'rules_main_applies': ['str', 'i64'],
    'rules_receive_how': ['str', 'i64'],
    'rules_followup_how': ['i64', 'str', 'i64'],
    'rules_auto': ['str', 'i64'],
    'rules_role_target': ['str', 'str', 'str'],
    'rules_more': ['i64', 'i64'],
    'ability_line': ['str', 'str', 'str', 'str', 'i64'],
    'refuse_bad_done': ['i64', 'i64', 'i64'],
    'refuse_bad_returns': ['i64', 'i64'],
    'refuse_role_off': ['str', 'i64'],
    'refuse_role_main': ['str', 'i64'],
    'refuse_no_target': ['str', 'i64'],
    'refuse_followup_superseded': ['str', 'i64'],
    'refuse_chain_limit': ['i64', 'i64'],
    'followup_outcome': ['str', 'i64'],
    'followup_baseline': ['i64', 'bool', 'i64'],
    'followup_chain_line': ['i64', 'i64', 'str', 'i64'],
    'followup_remaining': ['i64', 'i64'],
}


def source_text(path):
    if args.lair_copy:
        return (args.lair_copy / path).read_text(encoding='utf-8')
    return subprocess.run(
        ['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'],
        capture_output=True, text=True, encoding='utf-8', check=True,
    ).stdout


def lair_copy():
    sources = {path: source_text(path) for path in (TYPES, TEXTS)}
    for path, start, end, digest, first in RANGES:
        lines = sources[path].split('\n')
        chunk = '\n'.join(lines[start - 1:end]) + '\n'
        assert lines[start - 1] == first, (path, start)
        assert hashlib.sha256(chunk.encode()).hexdigest()[:16] == digest, (path, start, end)
    print(f'source: {len(RANGES)} pinned ranges match Lair {LAIR_COMMIT}')

    constants = '\n'.join(sources[TYPES].split('\n')[402:405])
    import_line = RANGES[1][4]
    source = sources[TEXTS]
    assert source.count(import_line) == 1
    original = source.replace(import_line, constants) + '\nexport { groupDigits };\n'
    spec = original
    for name in ('id', 'prevId'):
        old = f'${{{name}.slice(0, 8)}}'
        new = old[:-1] + r".replace(/[\uD800-\uDBFF]$/, '')}"
        assert spec.count(old) == 2, name
        spec = spec.replace(old, new)
    dst = WORK / 'lair'
    dst.mkdir(exist_ok=True)
    (dst / 'lair.ts').write_text(original, encoding='utf-8')
    (dst / 'spec.ts').write_text(spec, encoding='utf-8')
    return dst


MAX_INT = 9007199254740991
BOUNDARY_INTS = [0, -1, 1, -2, 2, 999, 1000, -1000, MAX_INT, -MAX_INT]
BOUNDARY_TEXT = [
    '', 'plain', '한글가나다라마바사아', '😀😀😀😀😀', '1234567😀z',
    '123456😀z', '가나다라마바사😀z', 'é😀한\n\t\0"\\', 'abcdefghijk',
    'read-only', 'Read-only', 'read-only ', ' read-only',
]


def gen_cases():
    rng = random.Random(args.seed)
    cases = ['report_marker', 'report_version', 'report_end']

    def emit(name, values):
        words = [name]
        for value in values:
            if isinstance(value, str):
                words.append('s' + (value.encode().hex() or '-'))
            elif isinstance(value, bool):
                words.append('b1' if value else 'b0')
            else:
                words.append(str(value))
        cases.append(' '.join(words))

    for name, count in TABLE_COUNTS.items():
        for lang in (0, 1, -1, 2):
            for item in range(-1, count + 1):
                emit(name, [item, lang])
    magnitudes = {0, 1, MAX_INT - 1, MAX_INT}
    for power in (1000**i for i in range(1, 6)):
        magnitudes.update((power - 1, power, power + 1, power + 7))
    for value in sorted({sign * n for n in magnitudes for sign in (-1, 1)}):
        emit('group_digits', [value])
    for name, signature in FORMAT_TYPES.items():
        has_lang = name != 'rules_role_target'
        types = signature[:-1] if has_lang else signature
        for lang in ((0, 1, 2) if has_lang else (None,)):
            for i in range(len(BOUNDARY_TEXT)):
                values = []
                for j, kind in enumerate(types):
                    if kind == 'str':
                        values.append(BOUNDARY_TEXT[(i + 3 * j) % len(BOUNDARY_TEXT)])
                    elif kind == 'bool':
                        values.append(bool(i % 2))
                    else:
                        values.append(BOUNDARY_INTS[(i + 3 * j) % len(BOUNDARY_INTS)])
                emit(name, values + ([lang] if has_lang else []))
            if name == 'report_line':
                emit(name, ['', '', lang])
            if name == 'receive_still_running':
                for value in ('1234567😀z', '123456😀z', '가나다라마바사😀z'):
                    emit(name, [value, '', 0, lang])
            if name == 'followup_chain_line':
                for value in ('1234567😀z', '123456😀z', '가나다라마바사😀z'):
                    emit(name, [0, 1, value, lang])
    random_types = {**FORMAT_TYPES, 'group_digits': ['i64']}
    for i in range(args.random):
        name = list(random_types)[i % len(random_types)]
        signature = random_types[name]
        has_lang = name not in ('group_digits', 'rules_role_target')
        values = []
        for kind in (signature[:-1] if has_lang else signature):
            if kind == 'str':
                values.append(rng.choice(BOUNDARY_TEXT) if rng.randrange(3) == 0
                              else ''.join(rng.choices('a한é😀\n\0', k=rng.randrange(25))))
            elif kind == 'bool':
                values.append(bool(rng.randrange(2)))
            else:
                values.append(rng.choice(BOUNDARY_INTS) if rng.randrange(3) == 0
                              else rng.randint(-MAX_INT, MAX_INT))
        emit(name, values + ([rng.choice([0, 1, -1])] if has_lang else []))
    return cases


GLUE_LLVM = 'impl Text for sol::pruv_owned::PruvOwned<u8> { fn text(&self) -> &[u8] { self.as_slice() } }'
GLUE_RUST = ''


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


def build(backend, tag, root=None):
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    flags = ['--manifest', str(manifest(root))] + (['--no-verify'] if args.no_verify else [])
    sol = g.compile_pruv('rs', str(root), str(out), backend, flags)
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'workerphrasebook', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', GLUE_LLVM if sol['ll'] else GLUE_RUST))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps({'cases': cases}))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    try:
        p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=300)
    except subprocess.TimeoutExpired:
        return None, 'timeout 300 s'
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want, tag = e.split('\t')
        if tag != '-':
            kd.append(f'{tag}:{cs.split()[0]}')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs[:200], want[:200], res[lane][:200]))
    return (diffs, kd), None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by, kinds = {}, {}
        for lane, cs, _, _ in diffs:
            by[f'{lane}:{cs.split()[0]}'] = by.get(f'{lane}:{cs.split()[0]}', 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; KD judged by spec: '
              f'{len(kd)} {kinds}')
        for d in diffs[:6]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


MUTANTS = [
    ('group_width', 'magnitude / divisor, 3);', 'magnitude / divisor, 4);'),
    ('shell_mode', '    if string_eq(shell, "read-only") {\n', '    if string_eq(shell, "read_only") {\n'),
    ('utf16_cut', 'if units + width > 8 {', 'if units + width > 7 {'),
    ('review_boundary', '    if rounds <= 0 {\n', '    if rounds < 0 {\n'),
    ('table_item', 'return "## Goal";', 'return "## Task";'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    a, b = (int(x) if x else None for x in (args.mutants or ':').split(':'))
    for name, old, new in MUTANTS[a:b]:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


def run_perf():
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}')
            failed = True
            continue
        for cell in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), cell],
                               capture_output=True, text=True, timeout=300)
            if p.returncode:
                print(f'rs/{backend} {cell}: {p.stderr[-500:]}')
                failed = True
                continue
            hand, pruv = map(json.loads, p.stdout.splitlines())
            ratio = pruv['median_ns'] / max(hand['median_ns'], 1)
            matches = hand['check'] == pruv['check']
            print(f"rs/{backend} {cell}: median ns hand={hand['median_ns']} pruv={pruv['median_ns']} "
                  f"ratio={ratio:.3f}, allocations/round hand={hand['allocs_per_round']} "
                  f"pruv={pruv['allocs_per_round']}, peak heap bytes hand={hand['peak_heap_bytes']} pruv={pruv['peak_heap_bytes']}" + ('' if matches else ' CHECK MISMATCH'))
            failed |= not matches
    return failed


def run_hand(cases, expect):
    # Stand in for the compiler module so the same harness can run without pruvc.
    src = (HERE / 'harness.rs').read_text().replace('#[path = "@SOL@"] mod sol;', '')
    src = src.replace('@HAND@', str(HAND)).replace('@OUTIMPL@', 'use hand as sol;')
    harness = WORK / 'hand_main.rs'
    harness.write_text(src)
    exe = WORK / 'hand_runner'
    subprocess.run([args.rustc, '-O', '--edition', '2021', str(harness), '-o', str(exe)], check=True)
    compared, err = compare(exe, cases, expect, lanes=('hand',))
    if err:
        print(err)
        return True
    diffs, kd = compared
    print(f'hand: {len(cases)} cases, {len(diffs)} unexplained differences, {len(kd)} KD-1 cases')
    for diff in diffs[:6]:
        print('  DIFF', diff)
    return bool(diffs)


def check_structure():
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {pv} != {hd}'))
    return pv != hd


WORK.mkdir(exist_ok=True)
failed = check_structure()
if args.only != 'perf':
    cases, expect = judged_cases()
    print(f'Node judge: {len(expect)} cases')
if args.only == 'hand':
    failed |= run_hand(cases, expect)
elif args.only != 'judge':
    spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
    c = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(c)
    g, run = c.configure(WORK)
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
    if args.only in (None, 'perf'):
        failed |= run_perf()
sys.exit(int(failed))
