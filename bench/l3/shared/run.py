"""LMAP-H / LMAP-AAD runner: generated cases (boundaries + random + fixed) judged by Node on the Lair sources at
dc75b4738, hand Rust and Pruv compared on rs/rust and rs/llvm; a structure check; mutants of root.pruv; a small perf
cell (M/L) against hand. The Lair repo is $LAIR_REPO (default ~/Projects/lair), or --lair-copy DIR (DIR/src/...).
usage: run.py [--only cases|mutants|perf|structure] [--seed N] [--random N] [--rounds N] [--lair-copy DIR] [--pruvc PATH]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
REPO = HERE.parents[2]
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
LAIR_COMMIT = 'dc75b4738'
DETAIL = 'src/shared/requests/answer-detail.ts'
CORE = 'src/shared/i18n/core.ts'
VALUES = 'src/logic/theme-values.ts'
CATALOG = 'src/shared/theme-catalog.ts'
TARGETS = 'src/desktop/theme/targets.ts'
LAIR_FILES = [DETAIL, CORE, VALUES, CATALOG, TARGETS]
# The judged lines at LAIR_COMMIT: (file, first line, last line, sha256 of the lines joined by '\n').
RANGES = [
    (DETAIL, 1, 15, '617a60785c06b0ccc4693f8d3e45ccf0ab9e7345457273b18a4702b1c184c827'),
    (CORE, 12, 35, 'ba81513706af90757d90ef0bc9887cbb810ecee5e9398daedd4c1042551d844b'),
    (CORE, 57, 59, 'ced75e159fc9f6d2de9a6b8953283b800d68d7c6af0685c9d11ae5462e74f8bc'),
    (VALUES, 24, 27, 'c80c1981d43da1e3742700088cddfd3daaf79e2341aab0a6405b5269f89a3010'),
    (CATALOG, 132, 132, 'df847a0d62c81b8e2b0359be9eeaf89f2dd4c5b7dfe3f386797b4a0f0b7043ba'),
    (TARGETS, 28, 29, '59c4c346049ff63086b43f0b193debb67eeb291d50cbc81e4e189bcaf6d52139'),
]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf', 'structure'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,1000000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help='a dir that already holds LAIR_FILES at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--pruvc', help='pruvc-rs binary (default: this tree, or PRUVC_RS)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
pruvc = args.pruvc or os.environ.get('PRUVC_RS')
if pruvc:
    g.COMPILERS['rs'] = [pruvc]
FLAGS = ['--manifest', str(HERE / 'pruv.json')]

# Known differences (README.md): the case is judged by the spec judge instead of the TS output.
KNOWN = {'kelvin': 'TS toLowerCase maps U+212A KELVIN SIGN to k; the port folds ASCII only (KD-1)',
         'uspace': 'TS trim() strips Unicode white space (NBSP, U+FEFF, Zs, U+2028/9); the port trims ASCII 9..13 and 32 (KD-2)'}
USPACE = '                 　﻿'


# ---------------------------------------------------------------- cases
def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """The copy the judge runs, with every judged range checked by number and sha256: answer-detail.ts and core.ts
    whole, and target-ref.ts made of the asserted lines of the three theme files (only `export ` added to `validRef`)."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    parts = {}
    for path, first, last, digest in RANGES:
        text = '\n'.join(source_text(path).split('\n')[first - 1:last])
        assert hashlib.sha256(text.encode()).hexdigest() == digest, (path, first, last)
        parts[path] = text
    for path in (DETAIL, CORE):
        (dst / path).parent.mkdir(parents=True, exist_ok=True)
        (dst / path).write_text(source_text(path))
    (dst / 'target-ref.ts').write_text('\n'.join([parts[VALUES], parts[CATALOG], 'export ' + parts[TARGETS]]) + '\n')
    print(f'source: {sum(b - a + 1 for _, a, b, _ in RANGES)} lines in {len(RANGES)} ranges match {LAIR_COMMIT}')
    return dst


def variants(word):
    return [word, word.upper(), word.capitalize(), word[:-1], word + word[-1], ' ' + word, word + ' ', word + '\n', word + '\0']


TAGS = ['ko', 'en', 'KO', 'En', 'ko-KR', 'ko_KR', 'en-US', 'en_GB', 'ko.KR', 'ko KR', 'kor', 'eng', 'k', 'e', '', ' ', 'ko-',
        'en_', '-ko', 'ja', 'ja-JP', 'zh-Hant-TW', 'fr', 'de-ko', 'koen', ' \tko-kr\n', '\x0bEN\x0c', '\rko\r', 'ko\x00',
        'Ko', 'Ko-KR', 'eK', ' ko', 'en﻿', '　ko-KR ', 'İko', 'kö', '한국어', 'kó']


def rand_tag(r):
    base = r.choice(['ko', 'en', 'ja', 'fr', 'zh', 'k', 'e', 'kor', 'eng', ''])
    base = ''.join(ch.upper() if r.random() < 0.4 else ch for ch in base)
    sep = r.choice(['', '', '-', '_', '.', ' ', '--'])
    region = r.choice(['', 'KR', 'US', 'kr', 'Hant', '419'])
    pad = lambda: ''.join(r.choice([' ', '\t', '\n', '\r', '\x0b', '\x0c', ' ', '﻿']) for _ in range(r.choice([0, 0, 0, 1, 2])))
    return pad() + base + sep + region + pad()


def rand_host(r):
    k = r.random()
    if k < 0.15:
        return r.choice(['local', 'Local', 'locals', 'loca', ' local', 'h-'])
    n = r.choice([1, 2, 63, 64, 65, r.randint(1, 70)])
    body = ''.join(r.choice('abcXYZ019_-.:/ é') if r.random() < 0.1 else r.choice('aZ0_-') for _ in range(n))
    return r.choice(['h-', 'h-', 'h-', 'H-', 'h_', 'h']) + body


def rand_id(r):
    n = r.choice([0, 1, 127, 128, 129, r.randint(1, 140)])
    return ''.join(r.choice('aZ09_-.:') if r.random() < 0.95 else r.choice('/ #é\n') for _ in range(n))


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    for v in variants('simple') + variants('standard') + variants('full') + ['', 'standar', 'f', 'none', 'SIMPLE', 'ｆｕｌｌ']:
        cases.append({'p': 'A', 'v': v})
    for v in ['simple', 'standard', 'full', None]:
        cases.append({'p': 'F', 'v': v})
    for v in variants('system') + variants('ko') + variants('en') + ['', 'k', 'e', 'kr', 'english']:
        cases.append({'p': 'S', 'v': v})
    for setting in [None, 'system', 'ko', 'en']:
        cases.append({'p': 'L', 'setting': setting, 'list': None})
        cases.append({'p': 'L', 'setting': setting, 'list': []})
        for t in TAGS:
            cases.append({'p': 'L', 'setting': setting, 'list': [t]})
            cases.append({'p': 'L', 'setting': setting, 'list': ['ja', t, 'ko']})
            cases.append({'p': 'L', 'setting': setting, 'list': [t, 'en']})
    for _ in range(args.random):
        lst = None if r.random() < 0.05 else [rand_tag(r) for _ in range(r.choice([0, 1, 1, 2, 3, 6]))]
        cases.append({'p': 'L', 'setting': r.choice([None, 'system', 'system', 'ko', 'en']), 'list': lst})
    ok_id = 'a'
    hosts = ['local', 'Local', 'locals', 'loca', 'local\n', '', 'h', 'h-', 'H-a', 'h_a', 'h-a', 'h--', 'h-_', 'h-.', 'h-:',
             'h-a\n', 'h-é', 'h-' + 'a' * 63, 'h-' + 'a' * 64, 'h-' + 'a' * 65, 'h-' + 'Z9_-' * 16, 'hh-a', ' h-a']
    ids = ['', 'a', '.', ':', '-', '_', 'a/b', 'a b', 'a\n', 'é', 'a' * 127, 'a' * 128, 'a' * 129, 'set:1.2_x-Y', '0' * 128 + '\n']
    kinds = ['set', 'session', 'Set', 'sets', 'sessio', 'sessions', '', 'se', 'SESSION', ' set']
    for h in hosts:
        cases.append({'p': 'T', 'host': h, 'kind': 'set', 'id': ok_id})
    for i in ids:
        cases.append({'p': 'T', 'host': 'local', 'kind': 'session', 'id': i})
    for k in kinds:
        cases.append({'p': 'T', 'host': 'h-x', 'kind': k, 'id': ok_id})
    for _ in range(args.random):
        cases.append({'p': 'T', 'host': rand_host(r), 'kind': r.choice(kinds), 'id': rand_id(r)})
    return cases


def hexs(s):
    return s.encode().hex() or '-'


SETTING_CODE = {None: -1, 'system': 0, 'ko': 1, 'en': 2}


def harness_line(cs):
    p = cs['p']
    if p in 'AS':
        return f"{p} {hexs(cs['v'])}"
    if p == 'F':
        return f"F {['simple', 'standard', 'full', None].index(cs['v']) if cs['v'] else -1}"
    if p == 'L':
        tags = cs['list'] or []
        return ' '.join(['L', str(SETTING_CODE[cs['setting']]), str(len(tags))] + [hexs(t) for t in tags])
    return f"T {hexs(cs['host'])} {hexs(cs['kind'])} {hexs(cs['id'])}"


def known(cs):
    if cs['p'] != 'L' or cs['setting'] in ('ko', 'en'):
        return None
    tags = cs['list'] or []
    if any('K' in t for t in tags):
        return 'kelvin'
    if any(ch in USPACE for t in tags for ch in t):
        return 'uspace'
    return None


def spec_judge(cs, why):
    """The spec answer for a known difference: BCP 47 tags are ASCII, so trim ASCII white space and fold ASCII case."""
    assert why in KNOWN
    for t in cs['list'] or []:
        low = ''.join(chr(ord(ch) + 32) if 'A' <= ch <= 'Z' else ch for ch in t.strip(' \t\n\r\x0b\x0c'))
        for code in ('ko', 'en'):
            if low == code or low.startswith(code + '-') or low.startswith(code + '_'):
                return f"{code} {'en-US' if code == 'en' else 'ko-KR'}"
    return 'en en-US'


def fixed_cases():
    """Inputs the random generators rarely make (GAPS LMAPWXWY-T1)."""
    out = []

    def lang(tags):
        for setting in (None, 'system'):
            out.append({'p': 'L', 'setting': setting, 'list': tags})

    def target(host='local', kind='set', ident='a'):
        out.append({'p': 'T', 'host': host, 'kind': kind, 'id': ident})

    for b in range(32):
        ch = chr(b)
        for word in ('standard', 'system'):
            for v in (ch + word, word[:3] + ch + word[3:], word + ch):
                out.append({'p': 'A' if word == 'standard' else 'S', 'v': v})
        for t in (ch + 'ko-KR', 'k' + ch + 'o', 'ko' + ch):
            lang([t])
        for v in (ch + 'h-ab', 'h-a' + ch + 'b', 'h-ab' + ch):
            target(host=v)
        for v in (ch + 'set', 's' + ch + 'et', 'set' + ch):
            target(kind=v)
        for v in (ch + 'ab', 'a' + ch + 'b', 'ab' + ch):
            target(ident=v)
    lang([])
    for t in ['ko', 'ko-', 'ko_', 'kor', 'ko-KR\n', '  EN  ', '\0ko', '']:
        lang([t])
    for n in (64, 65):
        target(host='h-' + 'a' * n)
    for n in (128, 129):
        target(ident='a' * n)
    for k in ['set', 'Set', 'session ']:
        target(kind=k)
    for v in ['']:
        out.append({'p': 'A', 'v': v})
        out.append({'p': 'S', 'v': v})
    return out


def build(backend, src, tag):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, FLAGS)
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
        extra, err = llvm_lto.host_objects(g.RUSTC, clang, built['ll'], REPO / 'pruvc/runtime.c', str(out), 'gen')
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'shared.rs')))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    fixed = fixed_cases()
    by = {p: sum(cs['p'] == p for cs in cases) for p in 'AFSLT'}
    print(f'cases: {len(cases)} generated {by} + {len(fixed)} fixed')
    cases += fixed
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.splitlines()
    assert len(expect) == len(cases)
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.splitlines()
    diffs, kd = [], {}
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('|')
        why = known(cs)
        want = e
        if why:
            want = spec_judge(cs, why)
            if e != want:
                kd[why] = kd.get(why, 0) + 1
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by = {}
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; known differences judged by '
              f'spec: {kd}')
        for d in diffs[:10]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('detail_drop_full', 'let names: [str; 3] = ["simple", "standard", "full"];', 'let names: [str; 3] = ["simple", "standard", "fuller"];'),
    ('detail_default_full', 'None => { return AnswerDetail::Simple; }', 'None => { return AnswerDetail::Full; }'),
    ('table_not_eq', 'if string_eq(table[i], value) {', 'if !string_eq(table[i], value) {'),
    ('space_no_vt', 'return c == 32 || (c >= 9 && c <= 13);', 'return c == 32 || (c >= 9 && c <= 10);'),
    ('fold_no_z', 'if c >= 65 && c <= 90 { return c + 32; }', 'if c >= 65 && c <= 89 { return c + 32; }'),
    ('tag_no_underscore', 'tag[a + len(code)] == 45 || tag[a + len(code)] == 95', 'tag[a + len(code)] == 45'),
    ('tag_any_sep', 'return tag[a + len(code)] == 45 || tag[a + len(code)] == 95;', 'return true;'),
    ('tag_no_back_trim', 'while b > a && is_space(tag[b - 1])', 'while b > a && tag[b - 1] == 32'),
    ('pref_last_wins', '        if j == 0 {\n          return UiLanguage::Ko;', '        if j == 1 {\n          return UiLanguage::Ko;'),
    ('setting_system_ko', '    _ => { return language_from_preferred(preferred); }', '    Some(UiLanguageSetting::System) => { return UiLanguage::Ko; }\n    _ => { return language_from_preferred(preferred); }'),
    ('host_65', 'if len(host) < 3 || len(host) > 66', 'if len(host) < 3 || len(host) > 67'),
    ('host_empty_body', 'if len(host) < 3 || len(host) > 66', 'if len(host) < 2 || len(host) > 66'),
    ('ref_no_colon', 'if !id_byte(id[k]) && id[k] != 46 && id[k] != 58 {', 'if !id_byte(id[k]) && id[k] != 46 {'),
    ('ref_129', 'if len(id) < 1 || len(id) > 128 {', 'if len(id) < 1 || len(id) > 129 {'),
    ('kind_any', '    None => { return false; }\n  }\n}', '    None => { return true; }\n  }\n}'),
    # LMAP-AAD
    ('index_last_match', '  let mut i: usize = 0;\n  while i < len(table)\n    invariant i <= len(table)\n    invariant forall j in 0..i64(i): !string_eq(table[j], value)\n    decreases len(table) - i\n  {\n    if string_eq(table[i], value) {\n      return Some(i);\n    }\n    i = i + 1;\n  }\n  return None;',
     '  let mut i: usize = 0;\n  let mut found: Option<usize> = None;\n  while i < len(table)\n    invariant i <= len(table)\n    decreases len(table) - i\n  {\n    if string_eq(table[i], value) {\n      found = Some(i);\n    }\n    i = i + 1;\n  }\n  return found;'),
    ('tag_any_next_byte', 'return tag[a + len(code)] == 45 || tag[a + len(code)] == 95;', 'return tag[a + len(code)] != 0;'),
    ('empty_list_ko', '  let codes: [str; 2] = ["ko", "en"];\n', '  let codes: [str; 2] = ["ko", "en"];\n  if len(preferred) == 0 {\n    return UiLanguage::Ko;\n  }\n'),
    ('space_no_vt_only', 'return c == 32 || (c >= 9 && c <= 13);', 'return c == 32 || (c >= 9 && c <= 10) || (c >= 12 && c <= 13);'),
    ('host_bound_low', 'if len(host) < 3 || len(host) > 66', 'if len(host) < 3 || len(host) > 65'),
]


def run_mutants(cases, expect):
    src = (HERE / 'root.pruv').read_text()
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    (mdir / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    results = []
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        (mdir / 'root.pruv').write_text(src.replace(old, new))
        global FLAGS
        saved, FLAGS = FLAGS, ['--manifest', str(mdir / 'pruv.json')]
        try:
            exe, err = build('rust', mdir / 'root.pruv', f'mut_{name}')
        finally:
            FLAGS = saved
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
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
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
        print(f'\nrs/{backend} perf, smoke (median ns over {args.rounds} alternating rounds; ratio = Pruv / hand; '
              f'Pruv/hand allocs and peak heap bytes of one run)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<10} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs']}/{h['allocs']} "
                      f"peak {j['peak']}/{h['peak']}{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


# ---------------------------------------------------------------- structure
def check_structure():
    """root.pruv against the hand: the same fns and the same types (with their member names) in file order, and per fn
    the same count of loops, vector reservations and pushes."""
    hand = re.sub(r'//[^\n]*', '', (HERE / 'hand/shared.rs').read_text())
    root = re.sub(r'(?m)^\s*//[^\n]*', '', (HERE / 'root.pruv').read_text())

    def fns(src):
        return re.findall(r'^\s*(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            body = re.sub(r'\([^)]*\)', '', body)
            out.append((kind, name, tuple(re.sub(r'^pub ', '', m.strip()).split(':')[0] for m in body.split(',') if m.strip())))
        return out

    def body(src, name):
        m = re.search(rf'^([ \t]*)(?:pub )?fn {name}\b', src, re.M)
        return src[m.start():src.index(f'\n{m.group(1)}}}\n', m.start())]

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
        h = tuple(len(re.findall(p, body(hand, name))) for p in (r'\bwhile ', r'Vec::with_capacity\(', r'\.push\('))
        r = tuple(len(re.findall(p, body(root, name))) for p in (r'\bwhile ', r'vec_reserve::', r'vec_push::'))
        if h != r:
            diffs += 1
            print(f'  {name}: hand loops/reservations/pushes {h}, root {r}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)')
    return bool(diffs)


failed = check_structure() if args.only in (None, 'structure') else False
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
