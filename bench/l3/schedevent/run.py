"""LMAP-CK / LMAP-XO runner: generated cases (boundaries + random) judged by Node on the Lair source at dc75b4738
(src/logic/schedule-details.ts, the whole file), hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of
root.pruv; a structure check; perf cells against hand (M = 100 schedules x1000, L = 100,000 schedules).
Both back ends build the same root.pruv.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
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
RANGE = (1, 26, 'c18f49f52f5a28a6',
         '// 예약 목록의 파생 판단(PC 예약 패널 renderer/schedule-list.ts 와 폰 예약 투영 remote/phone-shapes.ts 가 같이 쓴다).')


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
WORDS = ['ok', 'empty', 'fail', 'timeout', 'unobservable', 'success', 'fai', 'faill', 'failed', 'Fail', 'FAIL', ' fail',
         'fail ', 'timeou', 'timeouts', 'Timeout', 'Okay', 'Ok', 'OK', 'emptyy', 'other', 'tim', 'xxxx', 'xxxxxxx',
         'faiL', 'timeouT', 'f\u00e4il', '\uc2e4\ud328', '\U0001f600']
# control characters, quote, backslash and line separators around the failure words (LMAPWXWY-T1)
SPECIAL = [w for ch in [*map(chr, range(32)), '"', '\\', '\u2028', '\u2029']
           for w in (ch, 'fail' + ch, ch + 'fail', 'timeout' + ch)]
SEQS = ['U', '0', '1', '-1', '2', '5', '1000', '9007199254740991', '-9007199254740991']


def fixed_cases():
    """Special texts, every flag pair with no / empty state, and all-false / all-true rows."""
    cases = [f'F {lo} {sc} O {hx(w)} 1 0' for lo, sc in ('10', '01', '11') for w in SPECIAL]
    cases += [f'F {lo} {sc} {st} U {f} {s}' for lo in '01' for sc in '01' for st in 'UO'
              for f, s in [('0', '0'), ('1', '0'), ('0', '1'), ('U', 'U'), ('9007199254740991', '0')]]
    cases += ['R interval U - U', 'R github U - U', 'R github N - E', 'R github G - U', 'R github G - E',
              'R github G N U', 'R github G N E', 'R github G E E', 'R github G E U']
    return cases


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
        for sc in '01':
            for st in 'UO':
                for res in results if st == 'O' else ['U']:
                    for f, s in [('U', 'U'), ('1', 'U'), ('U', '1'), ('3', '3'), ('4', '3'), ('2', '3'), ('0', '-1')]:
                        cases.append(f'F {lo} {sc} {st} {res} {f} {s}')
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
            res = r.choice(results) if r.random() < 0.7 else hx(''.join(r.choice('failtmeoubsrvpyk') for _ in range(r.randint(0, 13))))
            fs = [r.choice(SEQS), str(r.randint(-5, 5))]
            cases.append(f'F {r.choice("01")} {r.choice("01")} {r.choice("UOO")} {res} {r.choice(fs)} {r.choice(fs)}')
    fixed = fixed_cases()
    print(f'cases: {len(cases) + len(fixed)} ({args.random} random, {len(fixed)} fixed)')
    return cases + fixed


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
        extra = llvm_lto.bench_link_args(clang, sol['ll'], REPO / 'pruvc/runtime.c', rustc=g.RUSTC)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND)))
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
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; KD: 0')
        for d in diffs[:6]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('event_not_github', 'if !repeat_is_github || !has_github {', 'if !has_github {'),
    ('event_no_github', 'if !repeat_is_github || !has_github {', 'if !repeat_is_github {'),
    ('event_first_or_latest', '  if first {\n', '  if first || has_latest {\n'),
    ('event_pending_as_latest', 'return Some(RunEvent::Pending);', 'return Some(RunEvent::Latest);'),
    ('event_latest_as_pending', 'return Some(RunEvent::Latest);', 'return Some(RunEvent::Pending);'),
    ('event_tail', 'return Some(RunEvent::Latest);\n  }\n  return None;', 'return Some(RunEvent::Latest);\n  }\n  return Some(RunEvent::Latest);'),
    ('fail_dropped', 'Some(RunResult::Fail) => { return true; },', 'Some(RunResult::Fail) => { return false; },'),
    ('timeout_dropped', 'Some(RunResult::Timeout) => { return true; },', 'Some(RunResult::Timeout) => { return false; },'),
    ('other_counted', '      _ => { return false; },', '      Some(RunResult::Other) => { return true; },\n      _ => { return false; },'),
    ('rest_true', '      _ => { return false; },', '      _ => { return true; },'),
    ('script_ignored', 'if local || script {', 'if local {'),
    ('local_ignored', 'if local || script {', 'if script {'),
    ('local_and_script', 'if local || script {', 'if local && script {'),
    ('seq_ge', 'return fail_seq > seen_fail_seq;', 'return fail_seq >= seen_fail_seq;'),
    ('seq_reversed', 'return fail_seq > seen_fail_seq;', 'return seen_fail_seq > fail_seq;'),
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
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<6} cell={n:<2} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} peak heap {j['peak_bytes']}/{h['peak_bytes']}"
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
