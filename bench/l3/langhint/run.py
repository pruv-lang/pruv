"""LMAP-S runner: generated cases (boundaries + random) judged by Node on the Lair sources at 657ef63e, hand Rust and
Pruv compared on rs/rust and rs/llvm (the two Vec<String> entries wait on rs/llvm: L-LG13, asserted as the exact
codegen/unsupported_type error); the hint-name table check; mutants of root.pruv; a small perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '657ef63e'
LANG, HINTS, WEB = 'src/desktop/browser/accept-language.ts', 'src/desktop/browser/client-hints.ts', 'src/shared/web-sources.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,200000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help='a folder holding the three files at LAIR_COMMIT under src/ (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST = HERE / 'root.pruv', HERE / 'pruv.json'
MARK = '// ======================================================================== VEC ENTRIES'
# rs/llvm: the first Vec<String> entry refused, as LGAP-LLVM leaves it (R-6f-9 Vec<String> params are Rust only).
LLVM_WAIT = ('unsupported_type', 'host_within')
LLVM_MSG = 'host entry crate::host_within has owned collections in its signature, which have no C ABI'

# The exact source lines judged (asserted once each), in order.
LANG_LINES = [
    'export function chromeAcceptLanguages(preferred: readonly string[]): string {\n'
    '  const tags: string[] = [];\n'
    '  const add = (tag: string): void => {\n'
    '    if (!tags.includes(tag)) tags.push(tag);\n'
    '  };\n'
    "  let pendingBase = '';\n"
    '  for (const raw of preferred) {\n'
    "    const parts = raw.trim().replace(/_/g, '-').split('-').filter(Boolean);\n"
    '    if (parts.length === 0) continue;\n'
    '    const lang = parts[0].toLowerCase();\n'
    '    if (pendingBase && pendingBase !== lang) add(pendingBase);\n'
    "    pendingBase = '';\n"
    '    if (parts.length === 1) {\n'
    '      add(lang);\n'
    '      continue;\n'
    '    }\n'
    '    const rest = parts.slice(1).map((p) => (/^([a-z]{2}|\\d{3})$/i.test(p) ? p.toUpperCase() : p));\n'
    "    add([lang, ...rest].join('-'));\n"
    '    pendingBase = lang;\n'
    '  }\n'
    '  if (pendingBase) add(pendingBase);\n'
    "  if (!tags.some((t) => t === 'en' || t.startsWith('en-'))) {\n"
    "    add('en-US');\n"
    "    add('en');\n"
    '  }\n'
    '  // q 가중치는 크롬이 보낼 때 스스로 붙인다(여기서 붙이면 ";q=0.9;q=0.9" 로 두 번 붙는다, 실측).\n'
    "  return tags.join(',');\n"
    '}',
]
HINTS_LINES = [
    'export const HIGH_ENTROPY_HINT_NAMES: ReadonlySet<string> = new Set([\n'
    "  'sec-ch-ua-arch',\n"
    "  'sec-ch-ua-bitness',\n"
    "  'sec-ch-ua-full-version',\n"
    "  'sec-ch-ua-full-version-list',\n"
    "  'sec-ch-ua-model',\n"
    "  'sec-ch-ua-platform-version',\n"
    "  'sec-ch-ua-wow64',\n"
    ']);',
    'export function parseAcceptCh(value: string): string[] {\n'
    '  const names: string[] = [];\n'
    "  for (const part of value.split(',')) {\n"
    "    const name = part.trim().replace(/^\"|\"$/g, '').toLowerCase();\n"
    '    if (HIGH_ENTROPY_HINT_NAMES.has(name) && !names.includes(name)) names.push(name);\n'
    '  }\n'
    '  return names;\n'
    '}',
]
WEB_LINES = [
    'export function hostWithin(host: string, sites: readonly string[]): boolean {\n'
    '  const h = host.toLowerCase();\n'
    '  return sites.some(site => h === site || h.endsWith(`.${site}`));\n'
    '}',
]
# KD-1 spec copies: the Unicode trim / toLowerCase spots in ASCII form (each replaced exactly once). toUpperCase is only
# reached after /^([a-z]{2}|\d{3})$/i matched, so it already sees ASCII only.
ASCII_WS = '[\\t\\n\\v\\f\\r ]'
TRIM = lambda x: f"{x}.replace(/^{ASCII_WS}+|{ASCII_WS}+$/g, '')"
LOWER = lambda x: f'{x}.replace(/[A-Z]/g, (ch) => ch.toLowerCase())'
SPEC_EDITS = {
    'lang.ts': [('raw.trim()', TRIM('raw')), ('parts[0].toLowerCase()', LOWER('parts[0]'))],
    'hints.ts': [("part.trim().replace(/^\"|\"$/g, '').toLowerCase()", LOWER(TRIM('part') + ".replace(/^\"|\"$/g, '')"))],
    'web.ts': [('host.toLowerCase()', LOWER('host'))],
}


# ---------------------------------------------------------------- lair copy and table check
def lair_copy():
    """lang.ts / hints.ts / web.ts: the judged lines as of LAIR_COMMIT (git show, or --lair-copy);
    spec_*.ts: the same with SPEC_EDITS."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    for f, wanted, name in ((LANG, LANG_LINES, 'lang.ts'), (HINTS, HINTS_LINES, 'hints.ts'), (WEB, WEB_LINES, 'web.ts')):
        if args.lair_copy:
            text = (Path(args.lair_copy) / f).read_text()
        else:
            text = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                                  check=True).stdout
        lines = text.split('\n')
        for w in wanted:
            n = w.count('\n') + 1
            hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
            assert hits == 1, (f, w[:40], hits)
        s = '\n'.join(wanted) + '\n'
        (dst / name).write_text(s)
        for old, new in SPEC_EDITS[name]:
            assert s.count(old) == 1, old
            s = s.replace(old, new)
        (dst / ('spec_' + name)).write_text(s)
    return dst


def table_check(lair):
    """The local name tables of root.pruv and hand against the TS HIGH_ENTROPY_HINT_NAMES: count and names, in order."""
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), 'tables'], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    want = json.loads(p.stdout)
    ok = True
    for f, pat in ((ROOT, r'let names: \[str; (\d+)\] = \[(.*?)\];'), (HERE / 'hand/langhint.rs', r'let names: \[&str; (\d+)\] = \[(.*?)\];')):
        m = re.findall(pat, f.read_text(), re.S)
        assert len(m) == 1, f
        count, body = int(m[0][0]), re.findall(r'"([^"]*)"', m[0][1])
        good = count == len(want) and body == want
        ok &= good
        print(f'table {f.name}: {count} names {"== TS" if good else f"!= TS {want}: {body}"}')
    return not ok


# ---------------------------------------------------------------- cases
UWS = [' ', ' ', '　', '﻿', ' ', ' ']       # JS trim, not ASCII (KD-1)
WS = [' ', '\t', '\v', '\f', '  ', ' \t ', '\n', '\r\n']
BASES = ['en', 'EN', 'En', 'ko', 'KO', 'zh', 'ja', 'fr', 'es', 'de', 'pt', 'eng', 'enx', 'e', 'x', 'fil', 'zh_hant', 'é',
         'É', 'Ö', 'K', 'kO', 'İt']                                     # K Kelvin sign: JS lowers it to k (KD-1)
SUBS = ['us', 'US', 'Us', 'kr', 'KR', 'hant', 'Hant', 'HANT', 'tw', '419', '41', '4190', '0a', 'a', 'abc', 'é1', 'éa',
        'ab1', '001', 'latn', 'x', 'u', 'ca', 'é', 'Ⅻ', '١٢٣', 'ſs']


def hx(s):
    return 'x' + s.encode('utf-8').hex()


def rand_tag(r):
    k = r.random()
    if k < 0.08:
        return r.choice(['', ' ', '-', '_', '--', '-_-', '\t', 'en-', '-en', '_en_', 'en--us', 'en__US', 'en-US-', '　',
                         'en-US ', ' en', 'a-b-c-d-e', '-US', '　ko-kr　'])
    parts = [r.choice(BASES)]
    for _ in range(r.choice([0, 0, 1, 1, 1, 2, 3])):
        parts.append(r.choice(SUBS))
    t = ''
    for i, p in enumerate(parts):
        if i:
            t += r.choice(['-', '-', '_', '--', '-_'])
        t += p
    if r.random() < 0.15:
        t = r.choice(['-', '_']) + t
    if r.random() < 0.15:
        t += r.choice(['-', '_'])
    if r.random() < 0.25:
        t = r.choice(WS) + t
    if r.random() < 0.25:
        t += r.choice(WS)
    if r.random() < 0.06:
        t = r.choice(UWS) + t
    if r.random() < 0.06:
        t += r.choice(UWS)
    return t


HOSTS = ['example.com', 'EXAMPLE.COM', 'www.example.com', 'a.b.example.com', 'Www.Example.Com', 'notexample.com',
         'example.com.', '.example.com', 'example.co', 'xample.com', 'com', '', '.', 'localhost', 'é.com', 'É.com',
         'Korea.kr', 'korea.kr', 'www.Korea.kr', 'İ.com', 'i.com', 'a..example.com', 'example.com.evil.net']
SITES = ['example.com', 'Example.com', 'com', '', '.com', 'korea.kr', 'é.com', 'i.com', 'evil.net', 'xample.com',
         'b.example.com', 'example.com.', 'localhost', '.']
NAMES = ['sec-ch-ua-arch', 'sec-ch-ua-bitness', 'sec-ch-ua-full-version', 'sec-ch-ua-full-version-list', 'sec-ch-ua-model',
         'sec-ch-ua-platform-version', 'sec-ch-ua-wow64']
OTHER = ['sec-ch-ua', 'sec-ch-ua-mobile', 'sec-ch-ua-platform', 'dpr', 'viewport-width', 'sec-ch-ua-full', 'sec-ch-ua-arch2',
         'sec-ch-ua-wow6', '', 'é', 'sec-ch-ua-model;v=1']


def case_variant(r, n):
    k = r.random()
    if k < 0.4:
        return n
    if k < 0.6:
        return n.upper()
    return ''.join(ch.upper() if r.random() < 0.5 else ch for ch in n)


def rand_hint(r):
    n = r.choice(NAMES) if r.random() < 0.75 else r.choice(OTHER)
    n = case_variant(r, n)
    q = r.random()
    if q < 0.15:
        n = '"' + n + '"'
    elif q < 0.2:
        n = '"' + n
    elif q < 0.25:
        n += '"'
    elif q < 0.28:
        n = '""' + n + '""'
    elif q < 0.31:
        n = '" ' + n + '"'
    if r.random() < 0.3:
        n = r.choice(WS[:6]) + n
    if r.random() < 0.3:
        n += r.choice(WS[:6])
    if r.random() < 0.05:
        n = r.choice(UWS) + n
    return n


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    A = lambda v: cases.append({'p': 'A', 'v': [hx(x) for x in v]})
    # chromeAcceptLanguages: boundaries
    for v in [[], [''], [' '], ['-'], ['_'], ['en'], ['EN'], ['en-US'], ['en_us'], ['en-'], ['-en'], ['eng'], ['enx'],
              ['e'], ['ko'], ['ko-KR'], ['ko_kr', 'ko'], ['ko-kr', 'ko-KR'], ['ko-kr', 'ja'], ['ko-kr', 'ko-kp', 'ja'],
              ['ko-kr', 'ko'], ['ko', 'ko-kr'], ['zh-Hant-TW'], ['zh_hant_tw'], ['zh-hans-cn', 'zh-tw'], ['es-419'],
              ['es-41'], ['es-4190'], ['fr-ca', 'en-gb'], ['fr', 'fr', 'fr'], ['en-US', 'en'], ['en', 'en-US'],
              ['ko--kr'], ['ko-kr-'], ['  ko-kr  '], ['\tko\n'], [' ko'], ['ko　'], ['K'], ['Ko-kr'],
              ['É-fr'], ['İt'], ['de-ch-1901'], ['sr-latn-rs'], ['x-ab'], ['ab-x-cd'], ['ko-é1'], ['ko-ſs'], ['ko-١٢٣']]:
        A(v)
    for _ in range(args.random):
        A([rand_tag(r) for _ in range(r.choice([0, 1, 1, 2, 2, 3, 4, 6]))])
    # hostWithin
    for h in HOSTS:
        for s in [[], ['example.com'], ['com'], [''], ['Example.com'], ['korea.kr', 'é.com'], ['i.com', '.'], SITES]:
            cases.append({'p': 'H', 'host': hx(h), 'sites': [hx(x) for x in s]})
    for _ in range(args.random):
        h = r.choice(HOSTS) if r.random() < 0.5 else '.'.join(case_variant(r, r.choice(['a', 'www', 'example', 'com', 'korea',
                                                                                       'kr', 'é', 'net', ''])) for _ in range(r.randint(1, 4)))
        s = [r.choice(SITES) for _ in range(r.choice([0, 1, 2, 3, 5]))]
        cases.append({'p': 'H', 'host': hx(h), 'sites': [hx(x) for x in s]})
    # parseAcceptCh
    for v in ['', ',', ',,', ' ', '"', '""', '"""', 'sec-ch-ua-arch', 'SEC-CH-UA-ARCH', '"sec-ch-ua-arch"', '"sec-ch-ua-arch',
              'sec-ch-ua-arch"', '""sec-ch-ua-arch""', '" sec-ch-ua-arch"', ' "sec-ch-ua-arch" ', 'sec-ch-ua-arch,sec-ch-ua-arch',
              'sec-ch-ua-wow64, sec-ch-ua-arch', ','.join(NAMES), ','.join(reversed(NAMES)), ', '.join(NAMES + NAMES),
              'sec-ch-ua-arch ,', ',sec-ch-ua-model', 'sec-ch-ua-arch;sec-ch-ua-model', 'sec-ch-ua-arch ',
              '　sec-ch-ua-model', '\tsec-ch-ua-bitness\n', 'sec-ch-ua-full-version-lis', 'sec-ch-ua-full-version-list',
              'sec-ch-ua', 'dpr, viewport-width']:
        cases.append({'p': 'C', 'v': hx(v)})
    for _ in range(args.random):
        cases.append({'p': 'C', 'v': hx(r.choice([',', ', ', ' ,', ',,']).join(rand_hint(r) for _ in range(r.randint(0, 9))))})
    return cases


def harness_line(cs):
    if cs['p'] == 'A':
        return f"A {','.join(cs['v']) if cs['v'] else '-'}"
    if cs['p'] == 'H':
        return f"H {cs['host']} {','.join(cs['sites']) if cs['sites'] else '-'}"
    return f"C {cs['v']}"


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err, vec_waits)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    full = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    waits = False
    if backend == 'llvm':
        errs = full['errors']
        if full['rc'] == 0 or not errs or errs[0].get('stage') != 'codegen' or errs[0].get('code') != LLVM_WAIT[0] or LLVM_MSG not in json.dumps(errs[0]):
            return None, f'rs/llvm: expected the {LLVM_WAIT} refusal, got rc={full["rc"]} {errs or full["stderr"]}', False
        waits = True
        src = root.read_text()
        assert src.count(MARK) == 1
        pre = out / 'pre'
        pre.mkdir(exist_ok=True)
        (pre / 'root.pruv').write_text(src[:src.index(MARK)])
        sol = g.compile_pruv('rs', str(pre / 'root.pruv'), str(pre), backend, ['--manifest', str(manifest(pre / 'root.pruv'))])
    else:
        sol = full
    if sol['rc']:
        return None, sol['errors'] or sol['stderr'], False
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'langhint', str(out))
        if err:
            raise RuntimeError(err)
    txt = Path(sol['rs'])
    if waits:
        txt = out / 'txt_wait.rs'
        txt.write_text('pub fn host_within(_h: &str, _s: &Vec<String>) -> bool { false }\n'
                       'pub fn chrome_accept_languages(_p: &Vec<String>) -> String { String::new() }\n')
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@TXT@', str(txt))
                       .replace('@HAND@', str(HERE / 'hand/langhint.rs')).replace('@TXTWAIT@', 'true' if waits else 'false')
                       .replace('@OWNED@', 'impl Text for sol::pruv_owned::PruvText { fn text(self) -> String { self.into_string() } }' if sol['ll'] else ''))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None, waits


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect, lair


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases), (len(got), len(cases))
    diffs, kd, waits = [], [], 0
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:                    # only KD-1 makes the spec column differ (judge.mjs)
            kd.append(cs['p'])
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if lane == 'pruv' and res[lane] == 'wait':
                waits += 1
                continue
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd, waits), None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err, _ = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd, waits = res
        by, kinds = {}, {}
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; KD-1 judged by spec: '
              f'{len(kd)} {kinds}; Vec<String> entry cells waiting (L-LG13): {waits}')
        for d in diffs[:10]:
            print('  DIFF', str(d)[:400])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('sep_underscore', '  return b == 45 || b == 95;', '  return b == 45;'),
    ('site_dot', 'return n > m && host[n - m - 1] == 46 && eq_lower', 'return n > m && eq_lower'),
    ('site_exact', '  if n == m && eq_lower(host, 0, site, 0, m) {', '  if false {'),
    ('quote_lead', '    if lo < hi && value[lo] == 34 {', '    if false {'),
    ('hint_seen', '        if !seen {', '        if true {'),
    ('hint_name', '    "sec-ch-ua-wow64"\n', '    "sec-ch-ua-wow32"\n'),
    ('ch_trim', '    while hi > lo && is_space(value[hi - 1])', '    while false && is_space(value[hi - 1])'),
    ('pending_cmp', '    if len(pending) > 0 && !same_base(pending, tag.text, tag.lang) {', '    if len(pending) > 0 {'),
    ('pending_end', '  if len(pending) > 0 {\n    tags = add(move tags, move pending);\n  }\n', ''),
    ('en_check', '  if !en {', '  if false {'),
    ('en_us', 'string_from("en-US")', 'string_from("en-us")'),
    ('join_comma', 'string_push_str(move out, ",")', 'string_push_str(move out, ";")'),
    ('skip_empty', '    if tag.parts == 0 {\n      continue;\n    }\n', ''),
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
        exe, err, _ = build('rust', f'mut_{name}', d / 'root.pruv')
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
        exe, err, waits = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for n in args.sizes.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)'
              + ('; lang/host: wait (L-LG13)' if waits else ''))
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<8} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


failed = False
if args.only in (None, 'cases', 'mutants'):
    cases, expect, lair = judged_cases()
    failed |= table_check(lair)
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
