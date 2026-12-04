"""LMAP-CK runner: generated cases (boundaries + random) judged by Node on the Lair source at cabeafa5
(src/logic/schedule-details.ts, the whole file), hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of
root.pruv; a structure check; perf cells against hand (M = 100 schedules x1000, L = 100,000 schedules).
rs/llvm refuses the read `Option<String>` entry param of `schedule_failure_unseen` (LGOPTSTR-L1), so the rs/llvm build
uses root.pruv without that entry (the `@opt-entry` block); there the harness's Option call goes to the
(has, text) pair entry, and the run prints the refusal of the whole root.pruv on rs/llvm.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = 'cabeafa5'
SRC = 'src/logic/schedule-details.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=11)
ap.add_argument('--cells', default='M,L', help='perf cells')
ap.add_argument('--lair-copy', help=f'a folder holding {SRC} at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/schedevent.rs'

# the judged lines at LAIR_COMMIT: (first line, last line, sha256 prefix of the lines joined by '\n' plus '\n', first line)
RANGE = (1, 26, '599b3576180e8bbe',
         '// 예약 목록의 파생 판단(PC 예약 패널 renderer/schedule-list.ts 와 폰 예약 투영 remote/phone-shapes.ts 가 같이 쓴다).')
OPT_BLOCK = re.compile(r'// @opt-entry-begin.*?// @opt-entry-end\n', re.S)
PRUV_OPT = {
    'rust': 'sol::schedule_failure_unseen(local, watch, o, f, s)',
    'llvm': 'sol::schedule_failure_unseen_pair(local, watch, o.is_some(), o.as_deref().unwrap_or(""), f, s)',
}


def source_text():
    if args.lair_copy:
        return (Path(args.lair_copy) / SRC).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{SRC}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    a, b, h, first = RANGE
    lines = source_text().split('\n')
    w = '\n'.join(lines[a - 1:b])
    assert lines[a - 1] == first, lines[a - 1][:60]
    assert hashlib.sha256((w + '\n').encode()).hexdigest()[:16] == h, (a, b)
    print(f'source: {b - a + 1} lines ({SRC} l{a}-{b}, the whole file) match {LAIR_COMMIT} (number, first line, hash)')
    (dst / 'lair.ts').write_text(w + '\n')
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


REPEATS = ['github', 'interval', 'daily', 'once', 'GitHub', 'githubs', 'githu']
ITEMS = ['E', 'U', 'N', 'Z', 'S', 'F']
WORDS = ['fail', 'timeout', 'unobservable', 'ok', 'success', 'fai', 'faill', 'failed', 'Fail', 'FAIL', ' fail', 'fail ',
         'timeou', 'timeouts', 'Timeout', 'unobservabl', 'unobservablee', 'Unobservable', 'unobserved', 'fail\n',
         'fail\0', 'tim', 'xxxx', 'xxxxxxx', 'xxxxxxxxxxxx', 'faiL', 'timeouT', 'unobservablE', 'fäil', '실패', '😀']
SEQS = ['U', '0', '1', '-1', '2', '5', '1000', '9007199254740991', '-9007199254740991']


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    pendings = ['-'] + ITEMS + [f'{x},E' for x in ITEMS] + ['E,E,E', 'U,U', 'N,E,E']
    for rep in REPEATS:
        for gh in ['U', 'N', 'G']:
            for p in pendings if gh == 'G' else ['-']:
                for lt in ITEMS:
                    cases.append(f'R {rep} {gh} {p} {lt}')
    results = ['U', '-'] + [hx(w) for w in WORDS]
    for lo in '01':
        for wa in '01':
            for st in 'UO':
                for res in results if st == 'O' else ['U']:
                    for f, s in [('U', 'U'), ('1', 'U'), ('U', '1'), ('3', '3'), ('4', '3'), ('2', '3'), ('0', '-1')]:
                        cases.append(f'F {lo} {wa} {st} {res} {f} {s}')
    for f in SEQS:
        for s in SEQS:
            cases.append(f'F 0 0 U U {f} {s}')
            cases.append(f'F 1 0 O {hx("fail")} {f} {s}')
    for i in range(args.random):
        if i % 2 == 0:
            gh = r.choice(['U', 'N', 'G', 'G', 'G'])
            p = '-' if r.random() < 0.3 else ','.join(r.choice(ITEMS) for _ in range(r.randint(1, 4)))
            cases.append(f'R {r.choice(REPEATS)} {gh} {p} {r.choice(ITEMS)}')
        else:
            res = r.choice(results) if r.random() < 0.7 else hx(''.join(r.choice('failtmeoubsrv') for _ in range(r.randint(0, 13))))
            fs = [r.choice(SEQS), str(r.randint(-5, 5))]
            cases.append(f'F {r.choice("01")} {r.choice("01")} {r.choice("UOO")} {res} {r.choice(fs)} {r.choice(fs)}')
    return cases


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


def llvm_root(root):
    """root.pruv without the `Option<String>` entry block, for rs/llvm (LGOPTSTR-L1)."""
    d = Path(root).parent / 'llvm_root' if Path(root) != ROOT else WORK / 'llvm_root'
    d.mkdir(exist_ok=True)
    src = Path(root).read_text()
    assert len(OPT_BLOCK.findall(src)) == 1
    (d / 'root.pruv').write_text(OPT_BLOCK.sub('', src))
    return d / 'root.pruv'


def build(backend, tag, root=None):
    root = root or ROOT
    if backend == 'llvm':
        root = llvm_root(root)
    out = WORK / tag
    out.mkdir(exist_ok=True)
    flags = ['--manifest', str(manifest(root))] + (['--no-verify'] if args.no_verify else [])
    sol = g.compile_pruv('rs', str(root), str(out), backend, flags)
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'schedevent', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@PRUV_OPT@', PRUV_OPT[backend]))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def llvm_refusal():
    """The whole root.pruv on rs/llvm: the `Option<String>` entry param is refused (LGOPTSTR-L1)."""
    out = WORK / 'llvm_full'
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(ROOT), str(out), 'llvm', ['--manifest', str(MANIFEST)])
    errs = sol['errors'] or []
    codes = [f"{e.get('stage')}/{e.get('code')} line {e.get('line')}" for e in errs if isinstance(e, dict)]
    print(f"rs/llvm whole root.pruv: {'refused ' + ', '.join(codes) if sol['rc'] else 'ACCEPTED (LGOPTSTR-L1 closed? re-open the Option cell)'}")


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
    diffs = []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        want = e.split('\t')[0]
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs[:200], want[:200], res[lane][:200]))
    return diffs, None


def run_cases(cases, expect):
    failed = False
    per, outs = {}, {}
    for cs, e in zip(cases, expect):
        per[cs[0]] = per.get(cs[0], 0) + 1
        k = f'{cs[0]}:{e.split(chr(9))[0][:24]}'
        outs[k] = outs.get(k, 0) + 1
    print(f'judged outputs: {outs}')
    llvm_refusal()
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for lane, cs, _, _ in diffs:
            by[f'{lane}:{cs[0]}'] = by.get(f'{lane}:{cs[0]}', 0) + 1
        note = '' if backend == 'rust' else ' (F: the Pruv Option column is the pair entry, LGOPTSTR-L1)'
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; KD: 0{note}')
        for d in diffs[:6]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('kind_not_github', '  if !repeat_is_github || !has_github {\n    return 0;', '  if !has_github {\n    return 0;'),
    ('kind_first', '  if pending_count > 0 && first_truthy {\n    return 1;', '  if pending_count > 0 {\n    return 1;'),
    ('kind_count', '  if pending_count > 0 && first_truthy {\n    return 1;', '  if pending_count > 1 && first_truthy {\n    return 1;'),
    ('kind_latest', '  if has_latest {\n    return 2;', '  if has_latest {\n    return 1;'),
    ('kind_tail', '    return 2;\n  }\n  return 0;', '    return 2;\n  }\n  return 2;'),
    ('word_fail', 'string_eq(r, "fail") || ', 'string_eq(r, "fai") || '),
    ('word_timeout', ' || string_eq(r, "timeout")', ''),
    ('word_unobs', 'string_eq(r, "unobservable");', 'string_eq(r, "unobservabl");'),
    ('opt_none', '      None => { return false; }', '      None => { return true; }'),
    ('opt_watch_only', '  if local || watch {\n    match last_result {', '  if watch {\n    match last_result {'),
    ('pair_local_only', '  if local || watch {\n    return has_result', '  if local {\n    return has_result'),
    ('opt_seq', '      None => { return false; }\n    }\n  }\n  return fail_seq > seen_fail_seq;',
     '      None => { return false; }\n    }\n  }\n  return fail_seq >= seen_fail_seq;'),
    ('opt_local_only', '  if local || watch {\n    match last_result {', '  if local {\n    match last_result {'),
    ('pair_has', '    return has_result && is_failure_word(result_text);', '    return is_failure_word(result_text);'),
    ('pair_seq', '    return has_result && is_failure_word(result_text);\n  }\n  return fail_seq > seen_fail_seq;',
     '    return has_result && is_failure_word(result_text);\n  }\n  return seen_fail_seq > fail_seq;'),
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
            status = 'detected (runner failed)' if rerr else f'detected ({len(res)} cases)' if res else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for n in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)'
              + ('' if backend == 'rust' else ' -- opt on rs/llvm is the pair entry vs the hand Option fn, off gate (LGOPTSTR-L1)'))
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<6} cell={n:<2} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {pv} != {hd}'))
    return pv != hd


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
