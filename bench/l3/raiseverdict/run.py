"""LMAP-CI / LMAP-YZ runner: generated cases (boundaries + fixed + random) judged by Node on the Lair source at dc75b4738
(src/logic/request-raise.ts and src/logic/approval-raise-offer.ts, both whole), hand Rust and Pruv compared on rs/rust and
rs/llvm; mutants of root.pruv; a structure check; perf cells against hand (each entry M = 100 requests x1000,
L = 100,000 requests). The judge gets JS values; run.py reads them as the host does (the kind text or None, refresh ===
true, Seen, the session fields' truthiness, the union texts as enum codes) and the harness gets those.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b] [--compiler PATH]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, json, math, os, platform, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
REQ = 'src/logic/request-raise.ts'
OFFER = 'src/logic/approval-raise-offer.ts'
PAIRS = ('rust', 'llvm')

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--cells', default='M,L', help='perf cells')
ap.add_argument('--lair-copy', help=f'a folder holding {REQ} and {OFFER} at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--compiler', default=os.environ.get('PRUVC_RS') or str(REPO / 'pruvc-rs/target/release/pruvc'))
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/raiseverdict.rs'

# The judged lines at LAIR_COMMIT: (file, first line, last line, sha256 of the lines joined by '\n'). No Lair text here.
RANGES = [
    (REQ, 1, 14, 'ae7f020c7120d4a2f2e9533500e660b6a9a39651755a2a2a69b3eb2c016b5ff4'),
    (OFFER, 1, 13, 'b6c8ef2f89eab66bb3ab67d5538b512240424b4929e57793658ccf88ea94269f'),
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
    for f, a, b, h in RANGES:
        w = '\n'.join(source_text(f).split('\n')[a - 1:b])
        assert hashlib.sha256(w.encode()).hexdigest() == h, (f, a, b)
        parts.append(w)
        count += b - a + 1
    print(f'source: {count} lines in {len(RANGES)} ranges ({REQ}, {OFFER}) match {LAIR_COMMIT} (line numbers, sha256)')
    (dst / 'lair.ts').write_text('\n'.join(parts) + '\n')
    return dst


# ---------------------------------------------------------------- cases
# JS values as judge.mjs reads them: None = null, bool, str, {'u': 1} undefined, {'num': t}, {'big': t},
# {'strobj': t}, {'obj': {...}}, {'arr': [...]}
U = {'u': 1}


def num(t):
    return {'num': t}


def hx(s):
    """The kind packet: `-` is None, else `=` + hex of UTF-8. A lone surrogate cannot reach a Rust String (host-side)."""
    return '-' if s is None else '=' + s.encode('utf-8').hex()


def b(x):
    return '1' if x else '0'


def is_obj(v):
    return isinstance(v, dict) and ('obj' in v or 'arr' in v or 'strobj' in v)


def field(v, name):
    """value?.<name> for a request / action; undefined for a primitive (and for arrays and String objects here)."""
    return v['obj'].get(name, U) if isinstance(v, dict) and 'obj' in v else U


def host_kind(v):
    k = field(v, 'kind')
    return k if isinstance(k, str) else None


def host_seen(s):
    """The Seen code: 0 Other, 1 True, 2 TrueText, 3 One."""
    if s is True:
        return 1
    if isinstance(s, str) and s == 'true':
        return 2
    if isinstance(s, dict) and 'num' in s and float(s['num']) == 1.0:
        return 3
    return 0


# the union texts in the order of the enum variants; any other text maps to Other (the code after the last)
UNION_KINDS = ['command', 'file-change', 'question', 'elicitation', 'browser-origin', 'browser-handoff', 'browser-action',
               'mcp-tool', 'app-action']
UNION_MODES = ['ask', 'workspace', 'full']


def host_union(text, union):
    return union.index(text) if text in union else len(union)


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
    return ['R', [v]], f'R {hx(host_kind(v))} {b(field(v, "refresh") is True)}'


def g_case(v):
    return ['G', [v]], f'G {hx(host_kind(v))} {host_seen(field(v, "seen"))}'


def f_case(kind, session, mode):
    return ['F', [kind, {'obj': session}, mode]], \
        f'F {host_union(kind, UNION_KINDS)} {b(truthy(session.get("settingsAssistant", U)))} ' \
        f'{b(truthy(session.get("runAs", U)))} {host_union(mode, UNION_MODES)}'


# fixed cases (GAPS LMAPWXWY-T1): characters random generators rarely make, around every matched name
ODD = [chr(i) for i in range(32)] + ['"', '\\', '\u2028', '\u2029', '\ufeff']


def odd_texts(names):
    return [''] + [t for n in names for ch in ODD for t in (n + ch, ch + n)]


def fixed_cases():
    out = []
    for k in odd_texts(['skills-list', 'read-github']):
        out += [r_case({'obj': {'kind': k, 'refresh': True}}), g_case({'obj': {'kind': k, 'seen': True}})]
    for o in ({}, {'kind': None}, {'kind': num('0')}, {'kind': False}, {'kind': {'obj': {}}}):
        o = {**o, 'refresh': True, 'seen': True}
        out += [r_case({'obj': o}), g_case({'obj': o})]
    out += [r_case(None), g_case(None)]
    allow = {'settingsAssistant': False, 'runAs': False}
    for k in odd_texts(UNION_KINDS):
        out.append(f_case(k, allow, 'ask'))
    for m in odd_texts(UNION_MODES):
        out.append(f_case('command', allow, m))
    for k in UNION_KINDS:
        for m in UNION_MODES:
            for sa in (False, True):
                for ra in (False, True):
                    out.append(f_case(k, {'settingsAssistant': sa, 'runAs': ra}, m))
    return out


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
    fixed = fixed_cases()
    print(f'cases: {len(out)} boundary + random, {len(fixed)} fixed')
    return out + fixed


def tool(name):
    return shutil.which(name) or str(Path.home() / '.cargo/bin' / name)


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, diagnostics)."""
    out = WORK / tag
    if out.exists():
        shutil.rmtree(out)
    out.mkdir()
    src = out / 'root.pruv'
    src.write_text((root or ROOT).read_text(encoding='utf-8'), encoding='utf-8')
    manifest = out / 'pruv.json'
    shutil.copyfile(MANIFEST, manifest)
    binding = out / 'solution.rs'
    llvm = backend == 'llvm'
    artifact = out / 'gen.ll' if llvm else binding
    cmd = [args.compiler, str(src), '--manifest', str(manifest), '--backend', backend, '-o', str(artifact),
           '--proof-cache', str(WORK / 'proof'), '--module-cache', str(WORK / 'modules')]
    if llvm:
        cmd += ['--rust-bindings', str(binding)]
    if args.no_verify:
        cmd += ['--no-verify']
    p = subprocess.run(cmd, capture_output=True, encoding='utf-8')
    if p.returncode:
        return None, (p.stdout + p.stderr)[-1500:]
    link = []
    if llvm:
        clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
        link = llvm_lto.bench_link_args(clang, artifact, REPO / 'pruvc/runtime.c', rustc=tool('rustc'))
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text(encoding='utf-8').replace('@SOL@', str(binding))
                       .replace('@HAND@', str(HAND)), encoding='utf-8')
    exe = out / 'runner'
    p = subprocess.run([tool('rustc'), '-O', '--edition', '2021', str(harness), '-o', str(exe), *link],
                       capture_output=True, encoding='utf-8')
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
    for backend in PAIRS:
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
    ('refresh_off', 'return refresh_true && string_eq(k, "skills-list");', 'return string_eq(k, "skills-list");'),
    ('refresh_kind', 'string_eq(k, "skills-list")', 'string_eq(k, "skills-lisT")'),
    ('refresh_none', '    None => { return false; }\n  }\n}\n\n// value?.kind === \'read-github\'',
     '    None => { return refresh_true; }\n  }\n}\n\n// value?.kind === \'read-github\''),
    ('seen_kind', 'string_eq(k, "read-github")', 'string_eq(k, "read-githuB")'),
    ('seen_true', 'string_eq(k, "read-github") && (seen == Seen::True || ', 'string_eq(k, "read-github") && ('),
    ('seen_text', '"read-github") && (seen == Seen::True || seen == Seen::TrueText || ', '"read-github") && (seen == Seen::True || '),
    ('seen_one', ' || seen == Seen::One); }', '); }'),
    ('seen_any', '"read-github") && (seen == Seen::True ||', '"read-github") && (seen == Seen::Other || seen == Seen::True ||'),
    ('full_command', '  return (kind == ApprovalKind::Command ||', '  return (kind == ApprovalKind::Question ||'),
    ('full_file', '|| kind == ApprovalKind::FileChange) && execution_approval != ApprovalMode::Full\n    &&',
     '|| kind == ApprovalKind::Question) && execution_approval != ApprovalMode::Full\n    &&'),
    ('full_other', '  return (kind == ApprovalKind::Command ||', '  return (kind == ApprovalKind::Other || kind == ApprovalKind::Command ||'),
    ('full_mode', 'execution_approval != ApprovalMode::Full\n    && !settings_assistant && !run_as;',
     'execution_approval != ApprovalMode::Ask\n    && !settings_assistant && !run_as;'),
    ('full_workspace', 'execution_approval != ApprovalMode::Full\n    && !settings_assistant && !run_as;',
     'execution_approval != ApprovalMode::Full && execution_approval != ApprovalMode::Workspace\n    && !settings_assistant && !run_as;'),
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


# ---------------------------------------------------------------- perf (smoke)
def one_run(exe, lane, cell):
    """One process: the harness's timed passes plus that process's max RSS (bytes) from /usr/bin/time."""
    mac = platform.system() == 'Darwin'
    p = subprocess.run(['/usr/bin/time', '-l' if mac else '-v', str(exe), 'perf', lane, cell], capture_output=True,
                       text=True, timeout=1800)
    if p.returncode:
        raise RuntimeError(p.stderr[-500:])
    j = json.loads(p.stdout)
    if mac:
        j['rss'] = int(re.search(r'(\d+)\s+maximum resident set size', p.stderr).group(1))
    else:
        j['rss'] = 1024 * int(re.search(r'Maximum resident set size \(kbytes\): (\d+)', p.stderr).group(1))
    return j


def run_perf():
    med = lambda v: sorted(v)[len(v) // 2]
    for backend in PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        print(f'rs/{backend} perf smoke, load {os.getloadavg()[0]:.1f} ({platform.system()}; median of {args.rounds} alternating '
              'processes; ratio = Pruv / hand)')
        for cell in args.cells.split(','):
            for entry in ('refresh', 'seen', 'full'):
                runs = {'hand': [], 'pruv': []}
                for r in range(args.rounds):
                    for who in (('hand', 'pruv') if r % 2 == 0 else ('pruv', 'hand')):
                        runs[who].append(one_run(exe, f'{entry}_{who}', cell))
                h, s = runs['hand'], runs['pruv']
                ht, st = med([x['ns'] for x in h]), med([x['ns'] for x in s])
                hr, sr = med([x['rss'] for x in h]), med([x['rss'] for x in s])
                print(f"  {entry:<7} cell={cell} time {st / max(ht, 1):.3f} ({st}/{ht} ns) allocs {s[0]['allocs']}/{h[0]['allocs']} "
                      f"peak_heap {s[0]['peak_heap']}/{h[0]['peak_heap']} rss {sr / hr:.3f} ({sr}/{hr})"
                      f"{'' if s[0]['check'] == h[0]['check'] else '  CHECK MISMATCH'}", flush=True)


def check_structure():
    pat = re.compile(r'^(?:pub )?(?:fn|enum|struct) (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} types + fns in root.pruv, {len(hd)} in hand, '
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
