"""LMAP-CI runner: generated cases (boundaries + random) judged by Node on the Lair source at cabeafa5
(src/logic/request-raise.ts and src/logic/approval-raise-offer.ts, both whole), hand Rust and Pruv compared on rs/rust and
rs/llvm; mutants of root.pruv; a structure check; perf cells against hand (each entry M = 100 requests x1000,
L = 100,000 requests). The judge gets JS values; run.py reads them as the host does (kind is a string, refresh === true,
the seen code, the session fields' truthiness) and the harness gets those codes. Params bool / i64 / `str`, results bool:
every case runs on both back ends.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, math, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = 'cabeafa5'
REQ = 'src/logic/request-raise.ts'
OFFER = 'src/logic/approval-raise-offer.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=11)
ap.add_argument('--cells', default='M,L', help='perf cells')
ap.add_argument('--lair-copy', help=f'a folder holding {REQ} and {OFFER} at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/raiseverdict.rs'

# The judged lines at LAIR_COMMIT: (file, first line, last line, sha256 prefix of the lines joined by '\n' plus a final
# '\n', the first line's text). Each range is asserted by number, text and hash, so a different file cannot pass.
RANGES = [
    (REQ, 1, 14, '7841cea85c11cf88', '// 인자에 따라 보기 줄이 바꾸기로 올라가는 앱 요청 판정 한 곳(B-108). 정책 표(src/shared/request-policy.ts)는 kind 마다 고정 칸만 두고,'),
    (OFFER, 1, 13, '335174b100c3b5b3', '// 승인 카드의 "이 대화만 전체 허용으로 바꾸기"를 내놓을 수 있는 승인인지의 판정(docs/notes/b270-approval-owner-2026-10-22.md D4). 정의는 여기 한 곳이다.'),
]


def source_text(f):
    if args.lair_copy:
        return (Path(args.lair_copy) / f).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    parts, count = [], 0
    for f, a, b, h, first in RANGES:
        lines = source_text(f).split('\n')
        w = '\n'.join(lines[a - 1:b])
        assert lines[a - 1] == first, (f, a, lines[a - 1][:60])
        assert hashlib.sha256((w + '\n').encode()).hexdigest()[:16] == h, (f, a, b)
        parts.append(w)
        count += b - a + 1
    print(f'source: {count} lines in {len(RANGES)} ranges ({REQ}, {OFFER}) match {LAIR_COMMIT} (number, first line, hash)')
    (dst / 'lair.ts').write_text('\n'.join(parts) + '\n')
    return dst


# ---------------------------------------------------------------- cases
# JS values as judge.mjs reads them: None = null, bool, str, {'u': 1} undefined, {'num': t}, {'big': t},
# {'strobj': t}, {'obj': {...}}, {'arr': [...]}
U = {'u': 1}


def num(t):
    return {'num': t}


def hx(s):
    return s.encode('utf-8').hex() or '-'


def b(x):
    return '1' if x else '0'


def is_obj(v):
    return isinstance(v, dict) and ('obj' in v or 'arr' in v or 'strobj' in v)


def field(v, name):
    """value?.<name> for a request / action; undefined for a primitive (and for arrays and String objects here)."""
    return v['obj'].get(name, U) if isinstance(v, dict) and 'obj' in v else U


def host_kind(v):
    k = field(v, 'kind')
    return (True, k) if isinstance(k, str) else (False, '')


def host_seen(s):
    if s is True:
        return 1
    if isinstance(s, str) and s == 'true':
        return 2
    if isinstance(s, dict) and 'num' in s and float(s['num']) == 1.0:
        return 3
    return 0


def truthy(v):
    if v is None or v is False or (isinstance(v, dict) and 'u' in v):
        return False
    if isinstance(v, str):
        return v != ''
    if isinstance(v, dict) and 'num' in v:
        x = float(v['num'])
        return not (x == 0 or math.isnan(x))
    if isinstance(v, dict) and 'big' in v:
        return int(v['big']) != 0
    return True


REQ_KINDS = ['skills-list', 'read-github', 'skills-lisT', 'Skills-list', 'skills-lis', 'skills-lists', 'skills_list',
             ' skills-list', 'skills-list\n', 'read-githuB', 'read-githu', 'read-githubs', 'read_github', 'READ-GITHUB',
             'status', 'send', '', 'refresh', 'seen', 'sessions-list', 'read-pr-draft', 'skills-list\0', '결과', 'é']
KIND_VALUES = REQ_KINDS + [U, True, num('1'), {'strobj': 'skills-list'}, {'strobj': 'read-github'},
                           {'arr': ['skills-list']}, {'obj': {}}]
SEEN = [True, False, 'true', 'TRUE', 'True', ' true', 'true ', '1', '', 'false', num('1'), num('1.0'), num('1.0000000000000002'),
        num('0.9999999999999999'), num('0'), num('-1'), num('2'), num('NaN'), num('Infinity'), {'big': '1'},
        {'big': '0'}, U, {'arr': [True]}, {'obj': {}}, {'strobj': 'true'}]
REFRESH = [True, False, 'true', num('1'), {'big': '1'}, U, '', {'obj': {}}, {'strobj': 'true'}]
NON_OBJECTS = [U, 'skills-list', 'read-github', num('1'), True, {'arr': []}, {'arr': ['read-github', True]},
               {'strobj': 'skills-list'}]
AKINDS = ['command', 'file-change', 'question', 'elicitation', 'browser-origin', 'browser-handoff', 'browser-action',
          'mcp-tool', 'app-action', 'commanD', 'Command', 'comman', 'commands', 'file-changE', 'file_change',
          'file-changes', 'file-chang', '', ' command', 'command\0', '결과']
MODES = ['ask', 'workspace', 'full', 'Full', 'FULL', 'ful', 'fulll', 'full ', ' full', '', 'full\0', 'é']
TRUTH = [True, False, U, '', 'x', 'false', num('0'), num('-0'), num('NaN'), num('1'), num('-1'), {'big': '0'},
         {'big': '2'}, {'obj': {}}, {'arr': []}, {'strobj': ''}]


def r_case(v):
    s, k = host_kind(v)
    return ['R', [v]], f'R {b(s)} {hx(k)} {b(field(v, "refresh") is True)}'


def g_case(v):
    s, k = host_kind(v)
    return ['G', [v]], f'G {b(s)} {hx(k)} {host_seen(field(v, "seen"))}'


def f_case(kind, session, mode):
    return ['F', [kind, {'obj': session}, mode]], \
        f'F {hx(kind)} {b(truthy(session.get("settingsAssistant", U)))} {b(truthy(session.get("runAs", U)))} {hx(mode)}'


def gen_cases():
    r = random.Random(args.seed)
    out = []
    for v in NON_OBJECTS:
        out += [r_case(v), g_case(v)]
    for k in KIND_VALUES:
        out.append(r_case({'obj': {'kind': k}}))
        out.append(g_case({'obj': {'kind': k}}))
        for x in REFRESH:
            out.append(r_case({'obj': {'kind': k, 'refresh': x}}))
        for x in SEEN:
            out.append(g_case({'obj': {'kind': k, 'seen': x}}))
    for k in AKINDS:
        for m in MODES:
            for sa in (U, False, True):
                for ra in (U, False, True):
                    s = {}
                    if sa is not U or r.random() < 0.5:
                        s['settingsAssistant'] = sa
                    if ra is not U or r.random() < 0.5:
                        s['runAs'] = ra
                    out.append(f_case(k, s, m))
    for t in TRUTH:
        for k in ('command', 'file-change'):
            out.append(f_case(k, {'settingsAssistant': t}, 'ask'))
            out.append(f_case(k, {'runAs': t}, 'workspace'))
    # random: objects with random fields drawn from the pools, kinds and modes built from pieces
    kp = ['skills', '-', 'list', 'read', 'github', 'command', 'file', 'change', 'full', 'S', '_', ' ', 'é']
    for i in range(args.random):
        x = r.random()
        k = r.choice(['skills-list', 'read-github']) if x < 0.4 else r.choice(KIND_VALUES) if x < 0.8 else \
            ''.join(r.choice(kp) for _ in range(r.randint(0, 4)))
        o = {}
        if r.random() < 0.9:
            o['kind'] = k
        if r.random() < 0.7:
            o['refresh'] = r.choice(REFRESH)
        if r.random() < 0.7:
            o['seen'] = r.choice(SEEN)
        if i % 3 == 0:
            out.append(r_case({'obj': o}))
        elif i % 3 == 1:
            out.append(g_case({'obj': o}))
        else:
            ak = r.choice(AKINDS) if r.random() < 0.7 else ''.join(r.choice(kp) for _ in range(r.randint(0, 3)))
            md = r.choice(MODES) if r.random() < 0.7 else ''.join(r.choice(kp) for _ in range(r.randint(0, 2)))
            s = {}
            if r.random() < 0.6:
                s['settingsAssistant'] = r.choice(TRUTH)
            if r.random() < 0.6:
                s['runAs'] = r.choice(TRUTH)
            out.append(f_case(ak, s, md))
    return out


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
        extra, err = g.build_llvm_objects(sol['ll'], 'raiseverdict', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    pairs = gen_cases()
    cases = [line for _, line in pairs]
    (WORK / 'cases.json').write_text(json.dumps({'cases': [js for js, _ in pairs]}))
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
        want = e
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs[:200], want[:200], res[lane][:200]))
    return (diffs,), None


def run_cases(cases, expect):
    failed = False
    per = {}
    for cs in cases:
        per[cs[0]] = per.get(cs[0], 0) + 1
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, = res
        by = {}
        for lane, cs, _, _ in diffs:
            by[f'{lane}:{cs[0]}'] = by.get(f'{lane}:{cs[0]}', 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by} (no known differences)')
        for d in diffs[:6]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('refresh_off', '"skills-list") && refresh_true;', '"skills-list");'),
    ('refresh_kind', 'string_eq(kind, "skills-list")', 'string_eq(kind, "skills-lisT")'),
    ('refresh_string', '  return kind_is_string && string_eq(kind, "skills-list")', '  return string_eq(kind, "skills-list")'),
    ('seen_kind', 'string_eq(kind, "read-github")', 'string_eq(kind, "read-githuB")'),
    ('seen_true', '(seen == 1 || seen == 2 || seen == 3);', '(seen == 2 || seen == 3);'),
    ('seen_text', '(seen == 1 || seen == 2 || seen == 3);', '(seen == 1 || seen == 3);'),
    ('seen_one', '(seen == 1 || seen == 2 || seen == 3);', '(seen == 1 || seen == 2);'),
    ('seen_any', '(seen == 1 || seen == 2 || seen == 3);', '(seen >= 0);'),
    ('full_command', '(string_eq(kind, "command") ||', '(string_eq(kind, "comman") ||'),
    ('full_file', '|| string_eq(kind, "file-change"))', '|| string_eq(kind, "question"))'),
    ('full_mode', '!string_eq(execution_approval, "full")', '!string_eq(execution_approval, "ask")'),
    ('full_sa', '    && !settings_assistant && !run_as;', '    && !run_as;'),
    ('full_ra', '    && !settings_assistant && !run_as;', '    && !settings_assistant;'),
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
                print(f"  {lane[:-5]:<9} cell={n:<2} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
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
