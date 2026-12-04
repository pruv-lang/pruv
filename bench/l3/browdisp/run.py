"""LMAP-EC runner: generated cases (boundaries + random) judged by Node on the Lair source at 38275d93
(src/backend/browser-tools.ts lines 153-265), hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv;
a structure check; perf smoke cells against hand (url_spans M = 1 KiB, L = 1 MiB; D = the input decision of 100,000
calls over a 20-step run). Every entry takes `str` / i64 / bool / `[i64]` and returns i64 / bool / `String` / `[i64]`,
so every case runs on both back ends.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L,D] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '38275d93'
TOOLS = 'src/backend/browser-tools.ts'
SOURCES = [TOOLS]
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=11)
ap.add_argument('--cells', default='M,L,D', help='perf cells')
ap.add_argument('--lair-copy', help='a folder holding the SOURCES at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/browdisp.rs'

# The judged lines at LAIR_COMMIT: (file, first line, last line, sha256 prefix of the lines joined by '\n' plus a final
# '\n', the first line's text). The range is asserted by number, text and hash, so a different file cannot pass.
SOURCE_LINES = {TOOLS: 806}
RANGES = [(TOOLS, 153, 265, 'a8afc10ea6da7984', 'const SECRET_NAME = /token|secret|key|session|auth|password|code|sig/i;')]
# two imports of browser-tools.ts the range uses (l200 `wire`, l213's default `browserTools('ko')`); never reached by a case
PRELUDE = "const wire = (key: string, value: unknown) => ({ key, value });\nfunction browserTools(_l: string): any[] { return []; }"
EXPORT = 'export { SECRET_NAME, SECRET_PAIR, URL_DEPTH, urlForDisplay, chars, OMITTED_TEXT };'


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
    texts = {f: source_text(f).split('\n') for f in SOURCES}
    for f, n in SOURCE_LINES.items():
        assert len(texts[f]) == n, (f, len(texts[f]))
    parts, lines_by_no, count = [], {}, 0
    for f, a, b, h, first in RANGES:
        lines = texts[f]
        w = '\n'.join(lines[a - 1:b])
        assert lines[a - 1] == first, (f, a, lines[a - 1][:60])
        assert hashlib.sha256((w + '\n').encode()).hexdigest()[:16] == h, (f, a, b)
        parts.append(w)
        lines_by_no.update({n: lines[n - 1] for n in range(a, b + 1)})
        count += b - a + 1
    print(f'source: {count} lines in {len(RANGES)} range of {len(SOURCES)} file match {LAIR_COMMIT} (number, first line, hash)')
    (dst / 'lair.ts').write_text(PRELUDE + '\n' + '\n\n'.join(parts) + '\n' + EXPORT + '\n')
    (dst / 'lines.json').write_text(json.dumps(lines_by_no, ensure_ascii=False))
    return dst


# ---------------------------------------------------------------- cases
def fx(s):
    """a text: `-` for '', else the hex of its UTF-8 bytes"""
    return s.encode('utf-8').hex() or '-'


WS = ['\t', '\n', '\x0b', '\x0c', '\r', ' ', '\u00a0', '\u1680', '\u2000', '\u200a', '\u2028', '\u2029', '\u202f',
      '\u205f', '\u3000', '\ufeff']
NOT_WS = ['\u0085', '\u180e', '\u200b', '\u2060']
KEYWORDS = ['token', 'secret', 'key', 'session', 'auth', 'password', 'code', 'sig']
NAMES = KEYWORDS + [k.upper() for k in KEYWORDS] + ['Token', 'apikey', 'x_sig', 'tok', 'secre', 'ke', 'sessio', 'aut',
                                                    'passwor', 'cod', 'si', 'q', 'page', '', '토큰', 'k e y', 'KEY😀',
                                                    'signature', 'authorization', 'coder', 'monkey', 'ſig', 'K\u0131y']
PAIRS = ['token=1', 'token:1', 'token =1', 'token\t:', 'token\u3000=', 'token\u0085=', 'key.a-b_c=', 'keyé=', 'key-=',
         'key', 'key ', 'key x=', 'key.=', 'a token=', 'xKEY:', 'SIG=', 'k=token', '=token', 'tokens=', 'session_id: 1',
         'passwordx\n=', 'code😀=', 'token.\u00a0=', 'auth\u200b=', 'tok en=', '']
RAWS = ['//a.test/x', '/a', '///', '//', '/', 'https://x.test', 'HTTP://x', 'a://', 'a:/', 'a+b.c-d://', 'a_b://',
        'a b://', '1a://', '-a://', 'é://', 'z://', 'a://x', 'u:p@h', 'u:@h', ':p@h', 'u@h', 'a/u:p@h', 'u:p/@h', 'u :p@h',
        'u:p @h', 'u\u3000:p@h', 'x:y:z@', 'token=1', 'key:', 'plain', '', 'a:b', '@', '😀:😀@😀', 'u:p\u0085@h',
        'u:p\u00a0@h', 'abc//d']
URLS = ['https://a.test/', 'https://u:p@a.test/', 'https://u@a.test/', 'https://:p@a.test/', 'https://a.test/#x',
        'https://a.test/#', 'https://u:p@a.test/x?q=1#f', 'not a url', '', 'http://', 'mailto:a@b', 'file:///x',
        'file://u:p@x/', 'data:,x', 'a:b', 'https://a.test/#***', 'javascript:alert(1)', 'ftp://u:p@h/', 'ws://u@h/#',
        'blob:https://a.test/x', 'https://[::1]/', 'https://a b/', 'HTTPS://U:P@A.TEST/#F', 'x://u:p@h#f']
EVALS = ['browser_evaluate', 'mcp__lair_app__browser_evaluate', 'lair_app.browser_evaluate', 'x__browser_evaluate',
         'x_browser_evaluate', '_browser_evaluate', '.browser_evaluate', 'xbrowser_evaluate', 'browser_evaluatex',
         'browser_evaluat', 'BROWSER_EVALUATE', 'a.b.browser_evaluate', '__browser_evaluate', 'browser_evaluate\n', '',
         'browser_read', '😀.browser_evaluate', '😀__browser_evaluate', 'browser_evaluate.browser_evaluate']
SHORTS = ['mcp__lair_app__browser_read', 'lair_app__browser_read', 'lair_app.browser_read', 'mcp__lair_app__',
          'lair_app__', 'lair_app.', 'lair_app', 'mcp__lair_app_', 'MCP__LAIR_APP__x', 'xmcp__lair_app__y',
          'mcp__lair_app__lair_app__x', 'lair_app.lair_app.x', 'browser_read', '', 'lair_appx', 'lair_app_x', '😀']
SPAN_TEXTS = ['http://x', 'https://x', 'http://', 'https://', 'http://.', 'http://a.', 'see http://a.test/x.', 'http://a,b,',
              '(http://a.test)', '[https://a.test/x]', '{http://a}', 'http://a?!.;:', 'HTTP://A HTTPS://B', 'hTtPs://x',
              'httpss://x', 'http:/x', 'http//x', 'http://a<b', 'http://a>b', 'http://a"b', "http://a'b", 'http://a`b',
              'http://a\tb', 'http://a\u3000b', 'http://a\u00a0b', 'http://a\u0085b', 'http://a\u200bb', 'http://가나.',
              'http://😀', 'http://x http://y', 'http://xhttp://y', 'xhttp://y', 'http://<', 'https:// x', 'http://)',
              'http://a.).', 'https://u:p@h/#f, ok', '"https://a.test"', 'http://a\nhttp://b', 'http://a.test/?x=1&y=2.',
              'ahttp://b', 'http', 'https:', '', 'http://' + 'a' * 300, 'é http://é.', 'http://a]}']
LONGS = [n * 'a' for n in (0, 1, 299, 300, 301, 600)] + ['😀' * 150, 'a' + '😀' * 150, 'a' * 299 + '😀', 'a' * 298 + '😀',
                                                          'a' * 299 + '😀b', 'a' * 300 + '😀', '가' * 300, '가' * 301,
                                                          'a' * 299 + '가', 'é' * 301, 'a' * 200, 'a' * 201, '😀' * 100,
                                                          '😀' * 100 + 'a', 'a' * 199 + '😀', 'a' * 198 + '😀']
OPS = ['click', 'evaluate', 'drag', 'type', 'dialog', 'fill', 'open', 'navigate', 'run']
KEYS = ['expression', 'from', 'to', 'text', 'value', 'values', 'fields', 'url', 'steps', 'x', 'ref', '0', '7', '10',
        '01', '-1', '4294967295', 'Url', 'tool']
VALUES = ['zz', 7, True, False, ['a'], [], {}, None, {'ref': 'r'}, 0, '']


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    for s in NAMES + PAIRS + RAWS:
        cases += [f'N {fx(s)}', f'P {fx(s)}', f'K {fx(s)}']
    for w in WS + NOT_WS:
        cases += [f'P {fx("token" + w + "=")}', f'P {fx("key" + w + w + ":")}', f'K {fx("a" + w + "://")}',
                  f'Q {fx("q")} {fx("u" + w + ":p@h")}', f'Q {fx("q")} {fx("u:p" + w + "@h")}']
    for name in ['q', 'token', 'TOKEN', 'x_sig', 'page', '', 'monkey']:
        for raw in RAWS + PAIRS:
            if raw != '***':
                cases.append(f'Q {fx(name)} {fx(raw)}')
    for u in URLS + [f'https://a.test/?{n}={v}' for n in ('q', 'token') for v in ('1', '//b.test/', 'u:p@h')]:
        for depth in range(0, 6):
            cases.append(f'H {fx(u)} {depth}')
    for t in EVALS:
        cases += [f'E {fx(t)}', f'S {fx(t)}']
    for t in SHORTS:
        cases += [f'S {fx(t)}', f'E {fx(t)}']
    for t in SPAN_TEXTS:
        cases.append(f'U {fx(t)}')
    for n in (-1, 0, 1, 2, 10, 300):
        cases.append(f'C {n}')
    cases += ['O 0', 'O 1']
    for a, b in [('', ''), ('a', ''), ('', 'a'), ('a', 'a'), ('a', 'b'), ('값', 'value'), ('ab', 'a'), ('😀', '😀')]:
        cases.append(f'I {fx(a)} {fx(b)}')
    for t in LONGS + SPAN_TEXTS[:10]:
        cases += [f'L {fx(t)}', f'X {fx(t)}', f'R {fx(t)}']
    for n in (0, 1, 19, 20, 21, 40):
        cases.append(f'Z {n}')
    tools = ['browser_read', 'browser_run', 'mcp__lair_app__browser_run', 'lair_app.browser_read', '', 'x' * 100,
             'x' * 101, '😀' * 50, '😀' * 50 + 'x', '가' * 100, '가' * 101, 'browser_run ', 'Browser_run']
    args_values = [{}, {'a': 1}, [], None, 'x', 3, True]
    for tool in tools + [7, None, ['browser_read'], {'t': 1}, True]:
        for av in args_values:
            cases.append(f'T {fx(json.dumps({"tool": tool, "args": av}))}')
        cases.append(f'T {fx(json.dumps({"tool": tool}))}')
    # every op x every key x every value type, alone in the schema and in the input
    for op in OPS:
        for k in KEYS:
            for v in VALUES:
                g1 = {'name': 'mcp__lair_app__browser_x', 'op': op, 'props': [k], 'input': {k: v}}
                cases.append(f'G {fx(json.dumps(g1))}')
    cases.append(f'G {fx(json.dumps({"name": "browser_x", "op": None, "props": [], "input": {"a": 1}}))}')
    cases.append(f'G {fx(json.dumps({"name": "browser_x", "op": "click", "props": [], "input": {}}))}')
    # random: inputs of several keys (integer-like keys reorder in Object.entries), some outside the schema
    for _ in range(args.random):
        op = r.choice(OPS + [None]) if r.random() < 0.97 else None
        props = r.sample(KEYS, r.randint(0, 6))
        keys = r.sample(KEYS, r.randint(0, 7))
        g1 = {'name': r.choice(['browser_x', 'lair_app__browser_x']), 'op': op, 'props': props,
              'input': {k: r.choice(VALUES) for k in keys}}
        cases.append(f'G {fx(json.dumps(g1))}')
        pieces = ['a', ' ', 'http://', 'https://', 'HTTP://', '.', ')', ',', '?', '<', '"', '😀', '가', '\u3000', '\u00a0',
                  'x', '/', ':', '@', '\n', 'token', '=', 'key', '\u0085']
        t = ''.join(r.choice(pieces) for _ in range(r.randint(0, 14)))
        cases.append(r.choice([f'U {fx(t)}', f'P {fx(t)}', f'N {fx(t)}', f'K {fx(t)}', f'Q {fx("q")} {fx(t)}',
                               f'E {fx(t)}', f'S {fx(t)}', f'L {fx(t)}']))
    return cases


OUT_LLVM = ('impl Bytes for sol::pruv_owned::PruvOwned<u8> { fn utf8(&self) -> &[u8] { self.as_slice() } }\n'
            'impl Ints for sol::pruv_owned::PruvOwned<i64> { fn ints(&self) -> &[i64] { self.as_slice() } }')
OUT_RUST = ''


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
        extra, err = g.build_llvm_objects(sol['ll'], 'browdisp', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUT_LLVM if sol['ll'] else OUT_RUST))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    """The judge rewrites H / T / G lines into the codes the port takes (the host half: `new URL`, the JSON walk), so
    the harness reads the judge's first column. Third column: the KD row the expected value follows, or `-`."""
    raw = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps({'cases': raw}))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    rows = [l.split('\t') for l in p.stdout.split('\n')[:-1]]
    assert len(rows) == len(raw), (len(rows), len(raw))
    cases, expect, kd = [r[0] for r in rows], [r[1] for r in rows], [r[2] for r in rows]
    (WORK / 'cases.txt').write_text('\n'.join(cases) + '\n')
    return cases, expect, kd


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
    for cs, want, line in zip(cases, expect, got):
        h, s = line.split('\t')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs[:200], want, res[lane]))
    return diffs, None


def run_cases(cases, expect, kd):
    failed = False
    per = {}
    for cs in cases:
        per[cs[0]] = per.get(cs[0], 0) + 1
    kds = {}
    for k in kd:
        if k != '-':
            kds[k] = kds.get(k, 0) + 1
    print(f'judge: {len(cases)} cases {per}; expected values following a KD row: {kds or "none"}')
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
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}')
        for d in diffs[:8]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('depth', 'if depth > url_depth() {', 'if depth >= url_depth() {'),
    ('hash_bit', 'code = code + 16;', 'code = code + 32;'),
    ('kw_sig', 'lit_at(b, i, "sig")', 'lit_at(b, i, "sih")'),
    ('nested_plus', 'raw[j] == 43)', 'raw[j] == 45)'),
    ('userinfo_first', 'if raw[p] == 58 && !run_start {', 'if raw[p] == 58 {'),
    ('span_https_case', 'if (text[q] | 32) == 115 {', 'if text[q] == 115 {'),
    ('span_tail', 'while t > q + 3 && tail_char', 'while t > q + 4 && tail_char'),
    ('span_next', 'i = e;', 'i = i + 1;'),
    ('short_dot', '"lair_app.", 0, 9', '"lair_app_", 0, 9'),
    ('detail_same', 'return len(ko) > 0 && len(en) > 0 && !(len(ko) == len(en) && eq_range(ko, 0, en, 0, len(en)));',
     'return len(ko) > 0 && len(en) > 0;'),
    ('plain_300', 'if w > 0 && u + w > 300 {', 'if w > 0 && u + w > 299 {'),
    ('ref_200', 'return utf16_units(text) <= 200;', 'return utf16_units(text) < 200;'),
    ('fill_values', 'if op == 5 && key == 6 {', 'if op == 6 && key == 6 {'),
    ('values_array', 'if vtype != 3 {', 'if vtype != 4 {'),
    ('step_cap', 'if count > 20 {', 'if count > 21 {'),
    ('tool_100', 'utf16_units(tool) > 100', 'utf16_units(tool) > 101'),
    ('tool_run', '"browser_run", 0, 11', '"browser_ruN", 0, 11'),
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
        print(f'\nrs/{backend} perf, smoke, loaded (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<7} cell={n:<2} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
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
    cases, expect, kd = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect, kd)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
