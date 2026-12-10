"""Compare Lair delegation text with the hand Rust and Pruv ports."""
import sys
sys.dont_write_bytecode = True
import argparse
import hashlib
import importlib.util
import json
import os
import random
import re
import shutil
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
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

# (path, first line, last line, sha256 prefix of those lines). No Lair text is pasted here.
RANGES = [
    (TYPES, 405, 407, '0c8a7c4705928d60'),
    (TEXTS, 4, 4, 'df109fc2795c7ae8'),
    (TEXTS, 7, 9, '5d1bebb078d225d4'),
    (TEXTS, 11, 268, '8cc2b0e0caa27def'),
]
# Lair keys of each text table, in declaration order.
TABLE_KEYS = {
    'contract_text': 'goalHead scopeHead doneHead doneNone returnsHead returnsDefault finishHead finishAll finishNoShell finishParallel finishPartial finishScope reportHow reportFields writeConditions'.split(),
    'report_text': 'done partial blocked formatIssue unstructured empty'.split(),
    'receive_text': 'allDone notDone deliveryOnly'.split(),
    'rules_text': 'none head delegateRoles mainRoles offRoles reviewRounds writeDelegation allow deny lairDevRules devRules userRules targetsLimited contractHow workers engineModes'.split(),
    'rules_name': 'research design implement verify review chores debate docs translate'.split(),
    'rules_frequency': 'low normal high'.split(),
    'ability_text': 'filesScope filesCopy shellReadOnly shellApproval shellCopy writeCopy web noShell noWrite noWeb appTools priorResults followup none'.split(),
    'ability_mode_name': 'research generate check write'.split(),
    'refuse_text': 'badInput targetRemoved followupFixed followupMode followupBusy writePending followupNotFound'.split(),
    'tool_text': 'done returns continue targetSpeed codes acceptTail acceptTailNoSteer'.split(),
    'followup_text': 'carryHead outcomeDone outcomePartial outcomeBlocked summaryLabel missingLabel evidenceLabel bodyLabel notFull noFormat priority'.split(),
}
LANGS = ('ko', 'en')
FORMAT_TYPES = {
    'contract_scope_line': ['str', 'lang'],
    'contract_shell_line': ['str', 'lang'],
    'contract_finish_shell': ['optint', 'lang'],
    'contract_report_example': ['str', 'lang'],
    'report_line': ['str', 'str', 'lang'],
    'report_missing': ['str', 'lang'],
    'receive_still_running': ['str', 'str', 'i64', 'lang'],
    'rules_review_rounds_meaning': ['i64', 'lang'],
    'rules_main_applies': ['str', 'lang'],
    'rules_receive_how': ['str', 'lang'],
    'rules_followup_how': ['i64', 'str', 'lang'],
    'rules_auto': ['str', 'lang'],
    'rules_role_target': ['str', 'str', 'str'],
    'rules_more': ['i64', 'lang'],
    'ability_line': ['str', 'str', 'str', 'str', 'lang'],
    'refuse_bad_done': ['i64', 'i64', 'lang'],
    'refuse_bad_returns': ['i64', 'lang'],
    'refuse_role_off': ['str', 'lang'],
    'refuse_role_main': ['str', 'lang'],
    'refuse_no_target': ['str', 'lang'],
    'refuse_followup_superseded': ['str', 'lang'],
    'refuse_chain_limit': ['i64', 'lang'],
    'followup_outcome': ['str', 'lang'],
    'followup_baseline': ['i64', 'bool', 'lang'],
    'followup_chain_line': ['i64', 'i64', 'str', 'lang'],
    'followup_remaining': ['i64', 'lang'],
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
    for path, start, end, digest in RANGES:
        lines = sources[path].split('\n')
        chunk = '\n'.join(lines[start - 1:end]) + '\n'
        assert hashlib.sha256(chunk.encode()).hexdigest()[:16] == digest, (path, start, end)
    print(f'source: {len(RANGES)} pinned ranges match Lair {LAIR_COMMIT}')

    constants = '\n'.join(sources[TYPES].split('\n')[404:407])
    import_line = sources[TEXTS].split('\n')[3]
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


def word(value):
    if value is None:
        return 'none'
    if isinstance(value, str):
        return 's' + (value.encode().hex() or '-')
    if isinstance(value, bool):
        return 'b1' if value else 'b0'
    return str(value)


ASTRAL = ('1234567😀z', '123456😀z', '가나다라마바사😀z')
OPT_INTS = [None, *BOUNDARY_INTS]
ODD_CHARS = [chr(i) for i in range(32)] + ['"', '\\', '\u2028', '\u2029', '\ufeff']


def default_value(kind, i):
    if kind == 'str':
        return 'plain'
    if kind == 'bool':
        return bool(i % 2)
    return 1000


def gen_cases():
    """Returns (cases, number of fixed cases at the end of the list)."""
    rng = random.Random(args.seed)
    cases = ['report_marker', 'report_version', 'report_end']

    def emit(name, values, lang=None):
        cases.append(' '.join([name, *map(word, values), *([lang] if lang else [])]))

    for name, keys in TABLE_KEYS.items():
        for key in keys:
            for lang in LANGS:
                cases.append(f'{name} {key} {lang}')
    magnitudes = {0, 1, MAX_INT - 1, MAX_INT}
    for power in (1000**i for i in range(1, 6)):
        magnitudes.update((power - 1, power, power + 1, power + 7))
    for value in sorted({sign * n for n in magnitudes for sign in (-1, 1)}):
        emit('group_digits', [value])
    signatures = {name: ([k for k in sig if k != 'lang'], 'lang' in sig) for name, sig in FORMAT_TYPES.items()}
    for name, (types, has_lang) in signatures.items():
        for lang in (LANGS if has_lang else (None,)):
            for i in range(len(BOUNDARY_TEXT)):
                values = []
                for j, kind in enumerate(types):
                    if kind == 'str':
                        values.append(BOUNDARY_TEXT[(i + 3 * j) % len(BOUNDARY_TEXT)])
                    elif kind == 'bool':
                        values.append(bool(i % 2))
                    else:
                        pool = OPT_INTS if kind == 'optint' else BOUNDARY_INTS
                        values.append(pool[(i + 3 * j) % len(pool)])
                emit(name, values, lang)
            if name == 'report_line':
                emit(name, ['', ''], lang)
            if name == 'receive_still_running':
                for value in ASTRAL:
                    emit(name, [value, '', 0], lang)
            if name == 'followup_chain_line':
                for value in ASTRAL:
                    emit(name, [0, 1, value], lang)
    random_types = {**signatures, 'group_digits': (['i64'], False)}
    for i in range(args.random):
        name = list(random_types)[i % len(random_types)]
        types, has_lang = random_types[name]
        values = []
        for kind in types:
            if kind == 'str':
                values.append(rng.choice(BOUNDARY_TEXT) if rng.randrange(3) == 0
                              else ''.join(rng.choices('a한é😀\n\0', k=rng.randrange(25))))
            elif kind == 'bool':
                values.append(bool(rng.randrange(2)))
            elif kind == 'optint' and rng.randrange(6) == 0:
                values.append(None)
            else:
                values.append(rng.choice(BOUNDARY_INTS) if rng.randrange(3) == 0
                              else rng.randint(-MAX_INT, MAX_INT))
        emit(name, values, rng.choice(LANGS) if has_lang else None)

    # Fixed cases (LMAPWXWY-T1): inputs the random generator rarely makes.
    first_fixed = len(cases)
    for name, (types, has_lang) in signatures.items():
        for lang in (LANGS if has_lang else (None,)):
            for slot, kind in enumerate(types):
                if kind != 'str':
                    continue
                texts = ['']
                for ch in ODD_CHARS:
                    texts += [ch, ch + 'plain', 'plain' + ch]
                for value in texts:
                    values = [default_value(k, slot) for k in types]
                    values[slot] = value
                    emit(name, values, lang)
    for lang in LANGS:
        for limit in (None, 0, -1, MAX_INT):
            emit('contract_finish_shell', [limit], lang)
        for shell in ('read-only', 'read-only ', 'READ-ONLY', 'read-only\0', ''):
            emit('contract_shell_line', [shell], lang)
        # An astral character ending at, straddling and starting at the 8 unit cut; plain 7 / 8 / 9 units.
        for text in [*('a' * n + '😀z' for n in (5, 6, 7, 8)), *('a' * n for n in (7, 8, 9))]:
            emit('receive_still_running', [text, 'research', 3], lang)
            emit('followup_chain_line', [1, 2, text], lang)
    return cases, len(cases) - first_fixed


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
        clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
        extra = llvm_lto.bench_link_args(clang, sol['ll'], REPO / 'pruvc/runtime.c', 'workerphrasebook', g.RUSTC)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases, fixed = gen_cases()
    print(f'cases: {len(cases)}, of which fixed: {fixed}')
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


# (name, [(old, new), ...]). Every `old` text occurs exactly once in root.pruv.
OLD_CODES = (
    'Refusal codes: role-off and role-main (the policy turns that role off or leaves it to main'
    '), no-target (no target), bad-done, bad-returns and bad-input (input errors), followup-fix'
    'ed, followup-mode, followup-superseded, followup-busy, write-pending, chain-limit and foll'
    'owup-not-found (follow-up refusals).'
)
MUTANTS = [
    ('group_width', [('magnitude / divisor, 3);', 'magnitude / divisor, 4);')]),
    ('shell_mode', [('    if string_eq(shell, "read-only") {\n', '    if string_eq(shell, "read_only") {\n')]),
    ('utf16_cut', [('if units + width > 8 {', 'if units + width > 7 {')]),
    ('review_boundary', [('    if rounds <= 0 {\n', '    if rounds < 0 {\n')]),
    ('tool_arms_swapped', [('    ToolItem::Done => {\n', '    ToolItem::@ => {\n'),
                           ('    ToolItem::Returns => {\n', '    ToolItem::Done => {\n'),
                           ('    ToolItem::@ => {\n', '    ToolItem::Returns => {\n')]),
    # The 8bd72631 English `codes` text, contract adjusted so only a case can catch it.
    ('old_codes_text', [('item == ToolItem::Codes && lang == Lang::En ==> len(result) == 0',
                         f'item == ToolItem::Codes && lang == Lang::En ==> len(result) == {len(OLD_CODES.encode())}'),
                        ('    ToolItem::Codes => {\n      if lang == Lang::En {\n        return "";',
                         f'    ToolItem::Codes => {{\n      if lang == Lang::En {{\n        return "{OLD_CODES}";')]),
    ('frequency_lang_swapped', [('    Frequency::Low => {\n      if lang == Lang::En {',
                                 '    Frequency::Low => {\n      if lang == Lang::Ko {')]),
    ('finish_zero_not_omitted', [('        if n != 0 {\n          let mut s: String = string_with_capacity(259);',
                                  '        if true {\n          let mut s: String = string_with_capacity(259);')]),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    a, b = (int(x) if x else None for x in (args.mutants or ':').split(':'))
    for name, edits in MUTANTS[a:b]:
        text = src
        for old, new in edits:
            assert text.count(old) == 1, (name, old)
            text = text.replace(old, new)
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(text)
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
            rows = {}
            for lane in ('hand', 'pruv'):
                p = subprocess.Popen([str(exe), 'perf', str(args.rounds), cell, lane],
                                     stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
                out, err = p.stdout.read(), p.stderr.read()
                _, status, usage = os.wait4(p.pid, 0)
                p.returncode = os.waitstatus_to_exitcode(status)
                if p.returncode:
                    print(f'rs/{backend} {cell} {lane}: {err[-500:]}')
                    failed = True
                    break
                rows[lane] = json.loads(out)
                rows[lane]['max_rss'] = usage.ru_maxrss * (1 if sys.platform == 'darwin' else 1024)
            if len(rows) != 2:
                continue
            hand, pruv = rows['hand'], rows['pruv']
            ratio = pruv['median_ns'] / max(hand['median_ns'], 1)
            matches = hand['check'] == pruv['check']
            print(f"rs/{backend} {cell}: median ns hand={hand['median_ns']} pruv={pruv['median_ns']} "
                  f"ratio={ratio:.3f}, allocations/round hand={hand['allocs_per_round']} "
                  f"pruv={pruv['allocs_per_round']}, peak heap bytes hand={hand['peak_heap_bytes']} pruv={pruv['peak_heap_bytes']}, "
                  f"max RSS bytes hand={hand['max_rss']} pruv={pruv['max_rss']}" + ('' if matches else ' CHECK MISMATCH'))
            failed |= not matches
    return failed


def run_hand(cases, expect):
    # Stand in for the compiler module so the same harness can run without pruvc.
    src = (HERE / 'harness.rs').read_text().replace('#[path = "@SOL@"] mod sol;', 'use hand as sol;')
    src = src.replace('@HAND@', str(HAND))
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
