"""LMAP-H runner: generated cases (boundaries + random) judged by Node on the Lair sources at 657ef63e, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a small perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR] [--pruvc PATH]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, os, random, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '657ef63e'
LAIR_FILES = ['src/shared/requests/answer-detail.ts', 'src/shared/i18n/core.ts', 'src/desktop/theme/targets.ts',
              'src/logic/theme-values.ts', 'src/shared/theme-catalog.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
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
def lair_copy():
    """The five files as of LAIR_COMMIT, read with git show."""
    if args.lair_copy:
        return Path(args.lair_copy).resolve()
    dst = WORK / 'lair'
    for f in LAIR_FILES:
        p = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True)
        if p.returncode:
            raise RuntimeError(p.stderr)
        (dst / f).parent.mkdir(parents=True, exist_ok=True)
        (dst / f).write_text(p.stdout)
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
        joined, ends = '', []
        for t in cs['list'] or []:
            joined += t
            ends.append(len(joined.encode()))
        return ' '.join(['L', str(SETTING_CODE[cs['setting']]), hexs(joined)] + [str(e) for e in ends])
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


def build(backend, src, tag):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, FLAGS)
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, err = g.build_llvm_objects(built['ll'], 'shared', str(out))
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
    ('same_prefix', '  if len(a) != len(b) {\n    return false;\n  }\n', '  if len(a) < len(b) {\n    return false;\n  }\n'),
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


# ---------------------------------------------------------------- perf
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
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<10} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}")


failed = False
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
