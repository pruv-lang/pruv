"""LMAP-AEA runner: generated cases (boundaries + random) judged by Node on the Lair source lines at fc7754176, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; the structure check against hand; smoke perf cells.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--sizes M,L] [--oai N]
              [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, subprocess
from itertools import zip_longest
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'fc7754176'
SRCS = {'nav': 'src/desktop/browser/nav-guard.ts', 'allow': 'src/desktop/browser-origin-allow.ts',
        'file': 'src/desktop/browser/local-file.ts'}
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=6000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='1000,100000', help='navigation_allowed call counts for the M and L cells')
ap.add_argument('--oai', type=int, default=10000, help='origin count of the origin_allowed_in L cell')
ap.add_argument('--lair-copy', help='a folder holding the three source files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
ROOT = HERE / 'root.pruv'


def source(key):
    if args.lair_copy:
        return (Path(args.lair_copy) / SRCS[key]).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{SRCS[key]}'], capture_output=True, text=True,
                          check=True).stdout


# Joined with '\n', without a final newline. The order places dependencies before their uses.
RANGES = [
    ('file', 7, 7, '2fda1ca61aeb21cb4b384a07b82724051a70217bbf4184ac7ed64739b96132c0'),
    ('allow', 5, 9, '5e920671685194cc25a0ca82c5d0ddc4365a07a94cb2baaa08fb1e817e5c0d0d'),
    ('nav', 34, 138, '0ae9de25ef73f1e292014142ffbee3ab81ade9518475c9f19257aaffcc790bfc'),
]

# Production redaction has its own benchmark family. Judge these verdicts on the raw URL.
PRELUDE = 'const redactAgentUrl = (url: string): string => url;\n'
CUT200 = """function cut200(s: string): string {
  const c = s.charCodeAt(199);
  return s.length > 200 && c >= 0xd800 && c <= 0xdbff ? s.slice(0, 199) : s.slice(0, 200);
}
"""
RETURN_OBJECT = r'(?m)^(\s*return\s*\{\s*\w+(?:\s*,\s*\w+)*)\s*\};(?=\s*\}\s*\Z)'
KD1 = r'(\btab\s*\.\s*info\s*\.\s*ownerSessionId)\s*\?\?\s*(tab\s*\.\s*info\s*\.\s*sharedSessionId\b)'
KD2 = r'(redactAgentUrl\s*\(\s*\w+\s*\))\s*\.\s*slice\s*\(\s*0\s*,\s*200\s*\)'


def edit(src, pattern, replacement, expected):
    result, hits = re.subn(pattern, replacement, src)
    assert hits == expected, (pattern, hits, expected)
    return result


def lair_copy():
    dst = WORK / 'lair'
    dst.mkdir(exist_ok=True)
    parts = []
    for key, first, last, digest in RANGES:
        text = source(key).splitlines()
        part = '\n'.join(text[first - 1:last])
        assert hashlib.sha256(part.encode('utf-8')).hexdigest() == digest, (SRCS[key], first, last)
        parts.append(part)
    src = PRELUDE + '\n'.join(parts) + '\n'
    src = edit(src, RETURN_OBJECT, r'\1, navigationPasses, restricted };', 1)
    (dst / 'guard.ts').write_text(src)
    spec1 = edit(src, KD1, r'\1 || \2', 3)
    (dst / 'spec_1.ts').write_text(spec1)
    (dst / 'spec.ts').write_text(edit(spec1, KD2, r'cut200(\1)', 1) + CUT200)
    return dst


# ---------------------------------------------------------------- cases
ORIGINS = ['https://a.com', 'http://a.com', 'https://b.org:8443', 'http://localhost:5173', 'null', '*', '', 'https://xn--3e0b707e.kr',
           'https://a.com/', 'HTTPS://A.COM', '**', ' *']
URLS = ['https://a.com/', 'https://a.com', 'http://a.com/x', 'https://A.COM/p?q', 'https://a.com:443/', 'http://a.com:80/',
        'https://b.org:8443/z', 'https://b.org/z', 'http://localhost:5173/', 'https://한국.kr/', 'file:///work/a.html',
        'FILE:///work/a.html', 'File:/x', 'fıle:///x', 'file', 'file:', 'data:text/plain,x', 'about:blank', 'chrome://settings',
        'blob:https://a.com/1234', 'javascript:alert(1)', 'not a url', '', 'https://', 'http://[::1]:8080/', 'ftp://a.com/',
        'https://user:pw@a.com/', 'ws://a.com/', ' https://a.com/']


def long_urls():
    base = 'https://a.com/'
    out = []
    for n in (185, 186, 187, 200, 201, 300):
        out.append(base + 'a' * (n - len(base)))
    for tail in ('😀', 'é', '한', 'a😀', '😀a'):
        for pad in range(182, 190):
            out.append(base + 'p' * (pad - len(base)) + tail * 6)
    out.append(base + '😀' * 120)
    out.append(base + '😀' * 93 + 'b')
    return out


LONG = long_urls()
HUMAN = [None, 0, 1, '', 'x', True, False, 'absent']
OWNER = ['absent', '', 'o1', 'o2']
SHARED = ['absent', '', 's1']


def truthy(v):
    return v not in (None, False, '', 0, 'absent')


def gen_g(r, url=None):
    cs = {'p': 'G', 'url': url if url is not None else r.choice(URLS + LONG if r.random() < 0.8 else LONG)}
    h = r.choice(HUMAN)
    if h != 'absent':
        cs['human'] = h
    o, s = r.choice(OWNER), r.choice(SHARED)
    if o != 'absent':
        cs['owner'] = o
    if s != 'absent':
        cs['shared'] = s
    cs['takeover'] = r.random() < 0.15
    cs['run'] = r.random() < 0.6
    cs['userTurn'] = r.random() < 0.3
    cs['guard'] = r.random() < 0.8
    cs['origins'] = r.sample(ORIGINS, r.choice([0, 1, 1, 2, 3, 5]))
    cs['project'] = r.sample(ORIGINS, r.choice([0, 0, 1, 2]))
    cs['attempt'] = r.sample(ORIGINS, r.choice([0, 0, 1, 2]))
    cs['web'] = r.random() < 0.75
    cs['local'] = r.random() < 0.2
    cs['inside'] = r.random() < 0.4
    cs['live'] = r.sample(['o1', 'o2', 's1', ''], r.randint(0, 2))
    cs['now'] = r.choice([1_780_000_000_000, 0, 500, 9_007_199_254_740_000]) + r.randint(-3, 3)
    if r.random() < 0.7:
        at = cs['now'] - r.choice([0, 1, 499, 500, 501, 502, 100000, -1, -500, -501])
        cs['last'] = {'url': cs['url'] if r.random() < 0.7 else r.choice(URLS), 'at': at}
    cs['kind'] = r.randrange(3)
    return cs


def edge_g():
    """every tab bit set x the three flag answers, one restricted URL each, plus the 500 ms window around a repeat."""
    E = []
    r = random.Random(7)
    for bits in range(64):
        for web in (0, 1):
            for local in (0, 1):
                for inside in (0, 1):
                    cs = gen_g(r, r.choice(['https://a.com/', 'file:///w/a', 'https://z.com/']))
                    cs.pop('human', None); cs.pop('owner', None); cs.pop('shared', None)
                    if bits & 2: cs['human'] = 'x'
                    if bits & 4: cs['owner'] = 'o1'
                    if bits & 8: cs['shared'] = 's1'
                    cs.update(takeover=bool(bits & 1), run=bool(bits & 16), userTurn=bool(bits & 32), web=bool(web),
                              local=bool(local), inside=bool(inside), guard=True, origins=['https://a.com'],
                              live=r.choice([[], ['o1'], ['s1'], ['o1', 's1']]))
                    E.append(cs)
    for d in (-1, 0, 499, 500, 501):
        for same in (True, False):
            cs = gen_g(r, 'https://z.com/q')
            cs.pop('human', None)
            cs.update(owner='o1', takeover=False, run=True, web=True, local=False, inside=False, guard=True, origins=[],
                      now=1_780_000_000_000, last={'url': 'https://z.com/q' if same else 'https://z.com/r', 'at': 1_780_000_000_000 - d})
            E.append(cs)
    return E


def fixed_cases():
    origin_checks = [('http://a.com/', ['*']), ('https://a.com/', ['*']), ('file:///w/a', ['*']),
                     ('not a url', ['*']), ('https://a.com/', []), ('https://a.com/', ['https://a.com'])]
    out = [{'p': 'O', 'url': url, 'origins': origins} for url, origins in origin_checks]
    base = dict(p='G', owner='o1', run=True, takeover=False, userTurn=False, guard=True,
                origins=[], project=[], attempt=[], local=False, inside=False, live=['o1'],
                now=1_780_000_000_000, kind=0)
    for url, web in [('http://a.com/', True), ('https://a.com/', True), ('file:///w/a', False),
                     ('data:text/plain,x', False), ('chrome://settings', False)]:
        for tab_auto in (None, False, True):
            for risk_modes in (None, {}, {'autoApproveOrigins': False}, {'autoApproveOrigins': True}):
                case = dict(base, url=url, web=web)
                if tab_auto is not None:
                    case['tabAuto'] = tab_auto
                if risk_modes is not None:
                    case['riskModes'] = risk_modes
                out.append(case)
    out.append(dict(base, url='https://a.com/', web=True, guard=False, tabAuto=True))
    for key in ('origins', 'project', 'attempt'):
        out.append(dict(base, url='https://a.com/', web=True, **{key: ['https://a.com']}))
    return out


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    for u in URLS + LONG[:6]:
        for k in range(len(ORIGINS) + 1):
            cases.append({'p': 'O', 'origins': ORIGINS[k:k + 1] if k < len(ORIGINS) else [], 'url': u})
        cases.append({'p': 'O', 'origins': list(ORIGINS), 'url': u})
    for _ in range(600):
        cases.append({'p': 'O', 'origins': r.sample(ORIGINS, r.randint(0, 6)), 'url': r.choice(URLS)})
    cases += edge_g()
    for u in URLS + LONG:
        cases.append(gen_g(r, u))
    cases += [gen_g(r) for _ in range(args.random)]
    auto = random.Random(args.seed + 73)
    for case in cases:
        if case['p'] == 'G':
            if auto.randrange(2):
                case['tabAuto'] = bool(auto.randrange(2))
            risk_modes = auto.choice((None, {}, {'autoApproveOrigins': False}, {'autoApproveOrigins': True}))
            if risk_modes is not None:
                case['riskModes'] = risk_modes
    fixed = fixed_cases()
    return cases + fixed, len(fixed)


# ---------------------------------------------------------------- harness lines (README.md "Entries")
def hx(s):
    return 'x' + s.encode('utf-8').hex()


def lst(xs):
    return ','.join(hx(x) for x in xs) if xs else '_'


def tab_bits(cs):
    return (int(cs['takeover']) | 2 * truthy(cs.get('human', 'absent')) | 4 * truthy(cs.get('owner', 'absent'))
            | 8 * truthy(cs.get('shared', 'absent')) | 16 * int(cs['run']) | 32 * int(cs['userTurn']))


def harness_line(cs, origin_hex):
    origin = '_' if origin_hex == '_' else 'x' + origin_hex
    if cs['p'] == 'O':
        return f"O {lst(cs['origins'])} {origin}"
    live = set(cs['live'])
    last = cs.get('last')
    tab_auto = cs['guard'] and cs.get('tabAuto') is True
    call_auto = cs.get('riskModes', {}).get('autoApproveOrigins') is True
    w = ['G', tab_bits(cs), hx(cs['url']), int(cs['web']), int(cs['local']), int(cs['inside']),
         lst(cs['origins'] if cs['guard'] else []), lst(cs['project']), lst(cs['attempt']), origin,
         int(tab_auto), int(call_auto), int(cs.get('owner') in live), int(cs.get('shared') in live),
         hx(last['url']) if last else '_', last['at'] if last else 0, cs['now'], cs['kind']]
    return ' '.join(str(x) for x in w)


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, [])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra = llvm_lto.bench_link_args(g.CLANG, sol['ll'], REPO / 'pruvc/runtime.c', 'navguard', g.RUSTC)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs'])
                       .replace('@HAND@', str(HERE / 'hand/navguard.rs')))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases, fixed_count = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    rows = [e.split('\t') for e in p.stdout.split('\n')[:-1]]
    assert len(rows) == len(cases), (len(rows), len(cases))
    assert not any('LASTBLOCK' in x for e in rows for x in e), 'lastBlock is not { url, at: now }'
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs, e[0]) for cs, e in zip(cases, rows)) + '\n')
    expect = [e[1:] for e in rows]
    kinds = {}
    for cs in cases:
        kinds[cs['p']] = kinds.get(cs['p'], 0) + 1
    codes = {}
    for cs, e in zip(cases, expect):
        if cs['p'] == 'G':
            v = e[2].split(',')[12][0]
            codes[v] = codes.get(v, 0) + 1
    print(f'judged: {len(cases)} cases ({fixed_count} fixed) {kinds}; navigationAllowed verdict codes (spec) {dict(sorted(codes.items()))}')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases), (len(got), len(cases))
    diffs, kd = [], {}
    for cs, (ts, s1, want), line in zip(cases, expect, got):
        h, s = line.split('\t')
        if ts != s1:
            kd[f"KD-1 {cs['p']}"] = kd.get(f"KD-1 {cs['p']}", 0) + 1
        if s1 != want:
            kd[f"KD-2 {cs['p']}"] = kd.get(f"KD-2 {cs['p']}", 0) + 1
        for lane, v in (('hand', h), ('pruv', s)):
            if lane in lanes and v != want:
                diffs.append((lane, cs, want, v))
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
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences; judged by spec (ts != spec): {kd}')
        for d in diffs[:10]:
            print('  DIFF', d[0], 'want', d[2], 'got', d[3], json.dumps(d[1], ensure_ascii=False)[:800])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('exact_origin_ignored', 'if string_eq(vec_get::<String>(origins, k), o) {',
     'if !string_eq(vec_get::<String>(origins, k), o) {'),
    ('walk_skips_last', 'while k < n\n', 'while k + 1 < n\n'),
    ('file_case', '(url[0] | 32) == 102 && (url[1] | 32) == 105 && (url[2] | 32) == 108\n    &&',
     'url[0] == 102 && (url[1] | 32) == 105 && (url[2] | 32) == 108\n    &&'),
    ('takeover_ignored', 'return tab.takeover || tab.human;', 'return tab.human;'),
    ('shared_no_run', 'return !human_control(tab) && (tab.owner || (tab.shared && tab.run));',
     'return !human_control(tab) && (tab.owner || tab.shared);'),
    ('sid_shared_first', '  if tab.owner {\n    return Some(SidSource::Owner);\n  }\n  if tab.shared {\n    return Some(SidSource::Shared);\n  }',
     '  if tab.shared {\n    return Some(SidSource::Shared);\n  }\n  if tab.owner {\n    return Some(SidSource::Owner);\n  }'),
    ('downloads_user_turn', '|| (!tab.owner && tab.user_turn)', '|| tab.user_turn'),
    ('frame_takeover', 'let owned: bool = !tab.human &&', 'let owned: bool = !human_control(tab) &&'),
    ('window_ge', 'now - 500 > block.at', 'now - 500 >= block.at'),
    ('cut_astral', 'if url[i] >= 240 {', 'if url[i] >= 248 {'),
    ('cut_201', 'if units + width > 200 {', 'if units + width > 201 {'),
    ('popup_any_kind', 'if popup && file_inside {', 'if file_inside {'),
    ('refuse_file_outside', 'if !is_web && !local_file_passes(url, file_inside) {', 'if !is_web {'),
    ('auto_any_url', 'return auto && is_web;', 'return auto;'),
    ('auto_ignored', 'return auto && is_web;', 'return false;'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            # only a verifier diagnostic kills; a compiler that did not run or crashed is BROKEN, not a kill
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else None
            status = f'rejected ({code})' if code else f'BROKEN ({str(err)[:80]})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' or r['status'].startswith('BROKEN') for r in results)


# ---------------------------------------------------------------- structure
def run_structure():
    def normalize(text):
        text = re.sub(r'\s+|\bpub\b', '', text)
        return text.replace('&[String]', 'Vec<String>').replace('&', '')

    def shapes(src, pruv):
        src = re.sub(r'//[^\n]*', '', src)
        headers = list(re.finditer(r'^(pub )?fn (\w+)\((.*?)\)\s*->\s*(\w+(?:<\w+>)?)', src, re.M | re.S))
        functions = []
        for i, head in enumerate(headers):
            visible, name, params, result = head.groups()
            body = src[head.end():headers[i + 1].start() if i + 1 < len(headers) else len(src)]
            body = body.split('\n{', 1)[1] if pruv else body.split('{', 1)[1]
            flow = re.findall(r'\b(?:if|match|while|return)\b', body)
            allocations = re.findall(r'\b(?:vec_push|vec_new|vec!|String::new|String::from)', body)
            functions.append((name, bool(visible), normalize(params).rstrip(','), result, flow, allocations))
        types = [(kind, name, normalize(body).rstrip(','))
                 for kind, name, body in re.findall(r'^pub (enum|struct) (\w+)\s*\{([^}]*)}', src, re.M)]
        return functions, types

    hand = shapes((HERE / 'hand/navguard.rs').read_text(), False)
    pruv = shapes(ROOT.read_text(), True)
    diffs = 0
    for hand_items, pruv_items in zip(hand, pruv):
        for a, b in zip_longest(hand_items, pruv_items):
            if a != b:
                print(f'  hand {a}\n  pruv {b}')
                diffs += 1
    print(f'structure diff vs hand: {diffs} ({len(pruv[0])} functions, {len(pruv[1])} types; signatures, flow, allocations)')
    return bool(diffs)


# ---------------------------------------------------------------- perf (smoke)
def run_perf():
    cells = [(int(n), 'nav') for n in args.sizes.split(',')] + [(args.oai, 'oai')]
    results = []
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}')
            failed = True
            continue
        for n, cell in cells:
            p = subprocess.run([str(exe), 'perf', str(args.rounds), str(n), cell],
                               capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}/{cell} n={n}: perf failed: {p.stderr[-500:]}')
                failed = True
                continue
            lanes = {row['lane']: row for row in map(json.loads, p.stdout.splitlines())}
            hand, port = lanes[f'{cell}_hand'], lanes[f'{cell}_pruv']
            if hand['check'] != port['check']:
                print(f'rs/{backend}/{cell} n={n}: checksums differ: {hand["check"]}, {port["check"]}')
                failed = True
            for metric in ('median_ns', 'allocs_per_round', 'peak_bytes'):
                h, v = hand[metric], port[metric]
                ratio = v / h if h else ('inf' if v else 1)
                results.append(dict(backend=backend, cell=cell, n=n, rounds=args.rounds,
                                    metric=metric, hand=h, pruv=v, ratio=ratio))
                display = f'{ratio:.4f}x' if ratio != 'inf' else 'inf'
                print(f'smoke rs/{backend}/{cell} n={n} {metric}: {v}/{h} = {display}', flush=True)
    (WORK / 'smoke.json').write_text(json.dumps(results, indent=2) + '\n')
    return failed


failed = False
if args.only == 'structure':
    sys.exit(1 if run_structure() else 0)
g, run = c.configure(WORK)
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only is None:
    failed |= run_structure()
if args.only in (None, 'perf'):
    failed |= run_perf()
sys.exit(1 if failed else 0)
