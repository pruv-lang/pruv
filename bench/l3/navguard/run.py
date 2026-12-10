"""LMAP-DX runner: generated cases (boundaries + random) judged by Node on the Lair source lines at b64726c5, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; the structure check against hand; smoke perf cells.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--sizes M,L] [--oai N]
              [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'b64726c5'
SRCS = {'nav': 'src/desktop/browser/nav-guard.ts', 'allow': 'src/desktop/browser-origin-allow.ts',
        'file': 'src/desktop/browser/local-file.ts', 'origins': 'src/shared/browser-origins.ts'}
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=6000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='1000,100000', help='navigation_allowed call counts for the M and L cells')
ap.add_argument('--oai', type=int, default=10000, help='origin count of the origin_allowed_in L cell')
ap.add_argument('--lair-copy', help='a folder holding the four source files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
ROOT = HERE / 'root.pruv'


def source(key):
    if args.lair_copy:
        return (Path(args.lair_copy) / SRCS[key]).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{SRCS[key]}'], capture_output=True, text=True,
                          check=True).stdout


# The exact source lines judged (asserted once each): ALL_SITES_ORIGIN browser-origins.ts:60, isFileUrl local-file.ts:7,
# originAllowedIn browser-origin-allow.ts:8-13, originOf + createNavGuard nav-guard.ts:33-139 (lines 33 to 139 of the file).
def lines():
    nav = source('nav').split('\n')
    assert nav[32].startswith('export function originOf') and nav[138] == '}', 'nav-guard.ts moved'
    allow = source('allow').split('\n')
    return [('origins', "export const ALL_SITES_ORIGIN = '*';"),
            ('file', "export const isFileUrl = (url: string): boolean => /^file:/i.test(url);"),
            ('allow', '\n'.join(allow[7:13])),
            ('nav', '\n'.join(nav[32:139]))]


RETURN = ('  return { callOrigins, callAllows, originAllowed, humanControl, agentUses, agentBusy, findBlocked, humanDownloads, '
          'markOf, navigationAllowed, framePasses, recordBlocked, blockedKeyOf };')
# spec.ts: the port's rules (README.md "Intent / bug / accident")
SID = 'tab.info.ownerSessionId ?? tab.info.sharedSessionId'
KD1 = [(SID, 'tab.info.ownerSessionId || tab.info.sharedSessionId', 3)]
CUT200 = ("function cut200(s: string): string { const c = s.charCodeAt(199); "
          "return s.length > 200 && c >= 0xd800 && c <= 0xdbff ? s.slice(0, 199) : s.slice(0, 200); }\n")
KD2 = [('tab.run?.blockedUrls.push(url.slice(0, 200));', 'tab.run?.blockedUrls.push(cut200(url));', 1)]


# ---------------------------------------------------------------- lair copy
def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    parts = []
    for key, w in lines():
        text = source(key).split('\n')
        n = w.count('\n') + 1
        hits = sum(1 for i in range(len(text)) if '\n'.join(text[i:i + n]) == w)
        assert hits == 1, (key, w[:50], hits)
        parts.append(w)
    s = '\n'.join(parts) + '\n'
    assert s.count(RETURN) == 1
    s = s.replace(RETURN, RETURN.replace('blockedKeyOf };', 'blockedKeyOf, navigationPasses, restricted };'))
    (dst / 'guard.ts').write_text(s)

    def edit(s, edits):
        for old, new, k in edits:
            assert s.count(old) == k, old
            s = s.replace(old, new)
        return s
    s1 = edit(s, KD1)
    (dst / 'spec_1.ts').write_text(s1)
    (dst / 'spec.ts').write_text(edit(s1, KD2) + CUT200)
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
    return cases


# ---------------------------------------------------------------- harness lines (README.md "Entries")
def hx(s):
    return 'x' + s.encode('utf-8').hex()


def lst(xs):
    return ','.join(hx(x) for x in xs) if xs else '_'


def tab_bits(cs):
    return (int(cs['takeover']) | 2 * truthy(cs.get('human', 'absent')) | 4 * truthy(cs.get('owner', 'absent'))
            | 8 * truthy(cs.get('shared', 'absent')) | 16 * int(cs['run']) | 32 * int(cs['userTurn']))


def harness_line(cs, origin_hex, scheme):
    origin = 'x' + origin_hex
    if cs['p'] == 'O':
        return f"O {lst(cs['origins'])} {origin} {scheme}"
    live = set(cs['live'])
    last = cs.get('last')
    w = ['G', tab_bits(cs), hx(cs['url']), int(cs['web']), int(cs['local']), int(cs['inside']),
         lst(cs['origins'] if cs['guard'] else []), lst(cs['project']), lst(cs['attempt']), origin, scheme,
         int(cs.get('owner') in live), int(cs.get('shared') in live), int(last is not None), hx(last['url'] if last else ''),
         last['at'] if last else 0, cs['now'], cs['kind']]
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
        extra, err = g.build_llvm_objects(sol['ll'], 'navguard', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs'])
                       .replace('@HAND@', str(HERE / 'hand/navguard.rs')))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    rows = [e.split('\t') for e in p.stdout.split('\n')[:-1]]
    assert len(rows) == len(cases), (len(rows), len(cases))
    assert not any('LASTBLOCK' in x for e in rows for x in e), 'lastBlock is not { url, at: now }'
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs, e[0], e[1]) for cs, e in zip(cases, rows)) + '\n')
    expect = [e[2:] for e in rows]
    kinds = {}
    for cs in cases:
        kinds[cs['p']] = kinds.get(cs['p'], 0) + 1
    codes = {}
    for cs, e in zip(cases, expect):
        if cs['p'] == 'G':
            v = e[2].split(',')[12][0]
            codes[v] = codes.get(v, 0) + 1
    print(f'judged: {len(cases)} cases {kinds}; navigationAllowed verdict codes (spec) {dict(sorted(codes.items()))}')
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
    ('all_sites_any_scheme', '(is_all_sites(vec_get::<String>(origins, k)) && is_http(scheme))',
     'is_all_sites(vec_get::<String>(origins, k))'),
    ('https_only', '  return scheme == 1 || scheme == 2;', '  return scheme == 2;'),
    ('walk_skips_last', '  while k < len(origins)\n', '  while k + 1 < len(origins)\n'),
    ('file_case', '(url[0] | 32) == 102 && (url[1] | 32) == 105 && (url[2] | 32) == 108 && (url[3] | 32) == 101\n    && url[4] == 58;',
     'url[0] == 102 && (url[1] | 32) == 105 && (url[2] | 32) == 108 && (url[3] | 32) == 101\n    && url[4] == 58;'),
    ('takeover_ignored', '  return takeover(tab) || human(tab);', '  return human(tab);'),
    ('shared_no_run', '  return !human_control(tab) && (owner(tab) || (shared(tab) && run(tab)));',
     '  return !human_control(tab) && (owner(tab) || shared(tab));'),
    ('sid_shared_first', '  if owner(tab) {\n    return 1;\n  }\n  if shared(tab) {\n    return 2;\n  }',
     '  if shared(tab) {\n    return 2;\n  }\n  if owner(tab) {\n    return 1;\n  }'),
    ('downloads_user_turn', '|| (!owner(tab) && user_turn(tab))', '|| user_turn(tab)'),
    ('frame_takeover', '  let owned: bool = !human(tab) &&', '  let owned: bool = !human_control(tab) &&'),
    ('window_ge', 'now - last_at > 500', 'now - last_at >= 500'),
    ('cut_astral', '      if url[i] >= 240 {\n        w = 2;', '      if url[i] >= 248 {\n        w = 2;'),
    ('cut_201', '      if u + w > 200 {', '      if u + w > 201 {'),
    ('popup_any_kind', '    if kind == kind_popup() && file_inside != 0 {', '    if file_inside != 0 {'),
    ('refuse_file_outside', '  if is_web == 0 && !local_file_passes(url, file_inside) {', '  if is_web == 0 {'),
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


# ---------------------------------------------------------------- structure (fn names, order, loops, early returns)
def run_structure():
    """the same fns in the same order and, per fn, the same count of loops and returns (hand's tail expression counts as
    one return; `if .. { 1 } else ..` value arms in hand count as returns of root's `return` arms)."""
    hand = (HERE / 'hand/navguard.rs').read_text()
    root = ROOT.read_text()
    hf = re.findall(r'^(?:pub )?fn (\w+)', hand, re.M)
    rf = re.findall(r'^(?:pub )?fn (\w+)', root, re.M)
    diffs = 0 if hf == rf else 1
    print(f'fns hand {hf}\nfns root {rf}\nfn diff {diffs}')

    def body(src, name):
        i = src.index(f'fn {name}(')
        ends = [x for x in (src.find('\nfn ', i + 1), src.find('\npub fn ', i + 1), len(src)) if x > 0]
        return src[i:min(ends)]
    for f in hf:
        hb, rb = body(hand, f), body(root, f)
        h = (hb.count('while '), hb.count('vec!') + hb.count('.push(') + hb.count('String::'))
        r = (rb.count('while '), rb.count('vec_push') + rb.count('vec_new'))
        if h != r:
            print(f'  {f}: hand loops/allocs {h}, root {r}')
            diffs += 1
    print(f'structure diff vs hand: {diffs} (fns {len(hf)}; loops/allocs per fn compared)')
    return bool(diffs)


# ---------------------------------------------------------------- perf (smoke, loaded)
def run_perf():
    cells = [(n, 'nav') for n in args.sizes.split(',')] + [(str(args.oai), 'oai')]
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for n, cell in cells:
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n, cell], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke, loaded (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][0][:3], kv[0][1])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<4} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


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
    run_perf()
sys.exit(1 if failed else 0)
