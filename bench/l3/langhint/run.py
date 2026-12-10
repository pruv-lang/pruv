"""LMAP-S / LMAP-ADC runner: generated cases (fixed + boundaries + random) judged by Node on the Lair sources at the
pinned commit, hand Rust and Pruv compared on rs/rust and rs/llvm (every entry runs on both); the hint-name table
check; the structure check against the hand; mutants of root.pruv; perf cells (time, allocations, peak heap, max RSS).
usage: run.py [--only cases|mutants|perf|structure] [--seed N] [--random N] [--rounds N] [--k N] [--sizes M,L]
              [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
LANG, HINTS, WEB = 'src/desktop/browser/accept-language.ts', 'src/desktop/browser/client-hints.ts', 'src/shared/web-sources.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf', 'structure'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--k', type=int, default=3, help='perf repetitions (alternating hand/Pruv processes)')
ap.add_argument('--sizes', default='10000,200000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help='a folder holding the three files at LAIR_COMMIT under src/ (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST = HERE / 'root.pruv', HERE / 'pruv.json'

# The judged lines at LAIR_COMMIT: per file (name of the copy, [(first line, last line, sha256 of the lines joined by
# '\n')]). Each range is asserted by number and hash, so a different file cannot pass.
RANGES = {
    LANG: ('lang.ts', [(5, 32, 'e0d4d4d66f1c76a4c786c5f11bb0915f46435027a58930b8e9106700b16af70c')]),
    HINTS: ('hints.ts', [(10, 18, 'e6d4ccadd9d3c8e7add069d2346feb3f8d0338c6ce68d3ef8d2bfd59edc155b6'),
                         (86, 93, '7488302cea176b5cca9f3500d515226ce781ba5d60d04c9282b6c3dee787a932')]),
    WEB: ('web.ts', [(47, 50, '0ecd39780fe3647af26792fd52ab32210484a55d259bb7d78729798ff7b87b96')]),
}
# KD-1 spec copies: every Unicode trim / toLowerCase call of the loaded text in ASCII form, by JS-syntax regex (one
# pass each, so an inserted call is not matched again), with the hit count per file asserted. toUpperCase is only
# reached after the ASCII subtag test, so it already sees ASCII only.
ASCII_WS = '[\\t\\n\\v\\f\\r ]'
SPEC_EDITS = [
    (r'\.trim\(\)', f".replace(/^{ASCII_WS}+|{ASCII_WS}+$/g, '')"),
    (r'\.toLowerCase\(\)', '.replace(/[A-Z]/g, (ch) => ch.toLowerCase())'),
]
SPEC_HITS = {'lang.ts': (1, 1), 'hints.ts': (1, 1), 'web.ts': (0, 1)}


# ---------------------------------------------------------------- lair copy and table check
def lair_copy():
    """lang.ts / hints.ts / web.ts: the judged ranges as of LAIR_COMMIT (git show, or --lair-copy);
    spec_*.ts: the same with SPEC_EDITS."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    count = 0
    for f, (name, ranges) in RANGES.items():
        if args.lair_copy:
            text = (Path(args.lair_copy) / f).read_text()
        else:
            text = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                                  check=True).stdout
        lines = text.split('\n')
        parts = []
        for a, b, h in ranges:
            w = '\n'.join(lines[a - 1:b])
            assert hashlib.sha256(w.encode()).hexdigest() == h, (f, a, b)
            parts.append(w)
            count += b - a + 1
        s = '\n'.join(parts) + '\n'
        (dst / name).write_text(s)
        for (pat, new), want in zip(SPEC_EDITS, SPEC_HITS[name]):
            s, hits = re.subn(pat, lambda _: new, s)
            assert hits == want, (name, pat, hits)
        (dst / ('spec_' + name)).write_text(s)
    print(f'source: {count} lines of {len(RANGES)} files match {LAIR_COMMIT} (number, sha256)')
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


# Fixed cases for inputs the random generators rarely make (GAPS LMAPWXWY-T1); appended after the generated ones.
FIXED = (
    [{'p': 'A', 'v': [hx(x) for x in v]} for v in
     [[], [''], [' \t\r\n '], ['en'], ['ko', 'en'], ['es-419'], ['zh_hant_tw']]]
    + [{'p': 'H', 'host': hx(h), 'sites': [hx(x) for x in s]} for h, s in
       [('example.com', []), ('example.com', ['']), ('example.com.', ['']), ('example.com.', ['example.com']),
        ('example.com.', ['example.com.'])]]
    + [{'p': 'C', 'v': hx(v)} for v in
       ['', '"', '"sec-ch-ua-model"', 'sec-ch-ua-model,sec-ch-ua-model', ','.join(NAMES)]]
)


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
    return cases + FIXED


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
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'langhint', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs'])
                       .replace('@HAND@', str(HERE / 'hand/langhint.rs')))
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
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:                    # only KD-1 makes the spec column differ (judge.mjs)
            kd.append(cs['p'])
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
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
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        total = {}
        for cs in cases:
            total[cs['p']] = total.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {total} (fixed {len(FIXED)}), {len(diffs)} unexplained differences {by}; '
              f'KD-1 judged by spec: {len(kd)} {kinds}')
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
    ('pending_cmp', 'if len(pending) > 0 && !same_base(pending, tag.text, tag.lang) {', 'if len(pending) > 0 {'),
    ('pending_end', '  if len(pending) > 0 {\n    tags = add(move tags, move pending);\n  }\n  let mut en', '  let mut en'),
    ('en_check', '  if !en {', '  if false {'),
    ('en_us', 'string_from("en-US")', 'string_from("en-us")'),
    ('join_comma', 'string_push_str(move out, ",")', 'string_push_str(move out, ";")'),
    ('skip_empty', '  if parts == 0 {\n    return None;\n  }\n', ''),
    ('tag_none_one', '  if parts == 0 {\n    return None;\n', '  if parts <= 1 {\n    return None;\n'),
    ('subtag_two_digits', '  return (hi - lo == 2 && is_alpha(t[lo]) && is_alpha(t[lo + 1]))\n',
     '  return (hi - lo == 2 && is_alpha(t[lo]) && is_alpha(t[lo + 1])) || (hi - lo == 2 && is_digit(t[lo]) && is_digit(t[lo + 1]))\n'),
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
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- structure
def check_structure():
    """root.pruv against the hand: the same fns and the same types (structs / enums with their member names) in file
    order, and per fn the same count of loops, reservations, element / char pushes and text appends."""
    hand = re.sub(r'(?m)//[^\n]*$', '', (HERE / 'hand/langhint.rs').read_text())
    root = re.sub(r'(?m)^\s*//[^\n]*', '', ROOT.read_text())

    def fns(src):
        return re.findall(r'^\s*(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            body = re.sub(r'\([^)]*\)', '', body)
            out.append((kind, name, tuple(re.sub(r'^pub ', '', m.strip()).split(':')[0] for m in body.split(',') if m.strip())))
        return out

    def body(src, name):
        m = re.search(rf'^(?:pub )?fn {name}\b.*?(?=^(?:pub )?(?:fn|struct|enum) |\Z)', src, re.M | re.S)
        return m.group(0)

    diffs = 0
    hf, rf = fns(hand), fns(root)
    if hf != rf:
        diffs += 1
        print(f'fns differ: hand {hf}\n  root {rf}')
    ht, rt = types(hand), types(root)
    if ht != rt:
        diffs += 1
        print(f'types differ: hand {ht}\n  root {rt}')
    for name in hf:
        if name not in rf:
            continue
        h = tuple(len(re.findall(p, body(hand, name))) for p in
                  (r'\bwhile ', r'::with_capacity\(', r'\.push\(', r'\.push_str\('))
        r = tuple(len(re.findall(p, body(root, name))) for p in
                  (r'\bwhile ', r'string_with_capacity\(|vec_reserve::', r'vec_push::|string_push_char\(', r'string_push_str\('))
        if h != r:
            diffs += 1
            print(f'  {name}: hand loops/reservations/pushes/appends {h}, root {r}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)')
    return bool(diffs)


# ---------------------------------------------------------------- perf
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        got = {}
        for n in args.sizes.split(','):
            for k in range(args.k):
                for lane in (('hand', 'pruv') if k % 2 == 0 else ('pruv', 'hand')):
                    p = subprocess.run([str(exe), 'perf', str(args.rounds), n, lane], capture_output=True, text=True, timeout=1800)
                    if p.returncode:
                        raise RuntimeError(f'rs/{backend}: perf failed {p.stderr[-500:]}')
                    for line in p.stdout.splitlines():
                        j = json.loads(line)
                        got.setdefault((j['lane'], j['n']), []).append(j)
        rows = {}
        for key, js in got.items():
            if 'max_rss_raw' in js[0]:
                rows[key] = {'max_rss_raw': max(j['max_rss_raw'] for j in js)}
            else:
                rows[key] = sorted(js, key=lambda j: j['median_ns'])[len(js) // 2]
        print(f'\nrs/{backend} perf (median over K={args.k} alternating processes of {args.rounds} rounds; ratio = Pruv / hand; '
              'allocs per round; peak heap bytes; max RSS raw)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if not lane.endswith('_pruv'):
                continue
            h = rows[(lane[:-5] + '_hand', n)]
            if lane == 'rss_pruv':
                print(f"  rss   n={n:<8} pruv {j['max_rss_raw']:>12} hand {h['max_rss_raw']:>12} "
                      f"ratio {j['max_rss_raw'] / max(h['max_rss_raw'], 1):6.3f}")
                continue
            print(f"  {lane[:-5]:<5} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                  f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} "
                  f"peak {j['peak_heap_bytes']}/{h['peak_heap_bytes']} ({j['peak_heap_bytes'] / max(h['peak_heap_bytes'], 1):.3f})"
                  f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}", flush=True)


failed = False
if args.only in (None, 'structure', 'cases', 'mutants'):
    failed |= check_structure()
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
