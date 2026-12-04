"""LMAP-DB runner: generated cases (boundaries + random) judged by Node on the Lair source at 0db0d8f2, hand Rust and
Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; perf smoke cells (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--cells CALLS:ROUNDS,..] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '0db0d8f2'
SOURCE = 'src/backend/app-log.ts'
SOURCE_SHA256 = '28504d1baf817b03e2f84f7108326e41d8bcb480dac9370a56c1216dbf44804d'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--cells', default='10000:9,1000000:3', help='perf cells <calls>:<rounds> (M, L)')
ap.add_argument('--backend', choices=['rust', 'llvm'], help='perf on one backend only')
ap.add_argument('--lair-copy', help=f'a folder holding {SOURCE} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/applogtext.rs'

# The whole file runs (sha256 asserted). Stubs: the two redaction imports become identity fns (the host redacts first).
STUBS = [
    ("import { redact } from './diagnostics';", 'const redact = (text: string) => ({ text });'),
    ("import { redactProviderKeys } from './provider-accounts';", 'const redactProviderKeys = (text: string) => text;'),
]
# Probes: the stamp is `probe.at`; append records its text and throws while `probe.fail` (the real dropped path runs);
# the stream object shows its `rest`.
PROBES = [
    ('  const at = stamp();', '  const at = probe.at;'),
    ('function append(text: string): void {\n',
     "function append(text: string): void {\n  probe.out.push(text);\n  if (probe.fail) throw new Error('probe: write failed');\n  return;\n"),
    ('    end() {\n      const last', '    get rest() { return rest; },\n    end() {\n      const last'),
]
EXPORTS = "export const probe = { at: '', out: [] as string[], fail: false };\nexport { MAX_LINE, readEnd };\n"
# The judge's LogSource names (judge.mjs SOURCES) come from this line.
LOG_SOURCE = "export type LogSource = 'main' | 'backend' | 'speech' | 'screen' | 'terminal';"
# spec.ts: the port's rule (README KD-1): the 2000-unit cut never keeps a lone high surrogate.
SPEC_EDITS = [
    ('KD-1', '`${line.slice(0, MAX_LINE)}…`',
     '`${line.slice(0, MAX_LINE - (/[\\uD800-\\uDBFF]/.test(line[MAX_LINE - 1]) ? 1 : 0))}…`'),
]


def source_text():
    if args.lair_copy:
        return (Path(args.lair_copy) / SOURCE).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{SOURCE}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts (the file at LAIR_COMMIT + STUBS + PROBES + EXPORTS), spec.ts (lair.ts + SPEC_EDITS)"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    s = source_text()
    assert hashlib.sha256(s.encode()).hexdigest() == SOURCE_SHA256, 'app-log.ts differs from 0db0d8f2'
    assert s.count(LOG_SOURCE) == 1
    print(f'source: {SOURCE} at {LAIR_COMMIT} ({s.count(chr(10))} lines, sha256 match)')
    for old, new in STUBS + PROBES:
        assert s.count(old) == 1, old
        s = s.replace(old, new)
    s += EXPORTS
    (dst / 'lair.ts').write_text(s)
    for _, old, new in SPEC_EDITS:
        assert s.count(old) == 1, old
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex()


def recipe(chunks):
    """a text as (piece, count) runs -> `<hex>*<count>` joined by `+` (harness.rs text_of), `-` if empty"""
    chunks = [(p, k) for p, k in chunks if p and k]
    return '+'.join(f'{hx(p)}*{k}' for p, k in chunks) or '-'


def one(t):
    return recipe([(t, 1)])


E = '😀'
# the JS trimEnd set beyond ASCII, and look-alikes it does not hold (U+0085, U+200B, U+180E, U+2060)
JS_SPACE = [' ', ' ', ' ', ' ', ' ', ' ', ' ', ' ', ' ', '　', '﻿']
NOT_SPACE = ['\u0085', '​', '᠎', '⁠', '‌', '‧', '‮', '、', '﻾']
ATS = ['2026-12-05 10:11:12.345', '', 'x y', '가나', E]
# lines around MAX_LINE: units vs UTF-8 bytes: 'a' 1/1, '가' 1/3, E 2/4
LONG = [
    [('a', 1999)], [('a', 2000)], [('a', 2001)], [('a', 2100)], [('가', 2000)], [('가', 2001)], [(E, 1000)],
    [(E, 1000), ('a', 1)], [('a', 1999), (E, 1)], [('a', 1998), (E, 1)], [('a', 1997), (E, 2)], [('a', 1999), ('가', 2)],
    [('a', 2000), (' ', 5)], [('a', 2000), ('　', 3)], [('a', 1999), (' ', 1), ('b', 1)], [(E, 999), ('가', 2)],
    [('a', 2001), ('\r\n', 1), ('b', 2001)], [('가', 1999), (E, 1), ('a', 3)], [('x', 4000)], [('a', 1), (E, 1500)],
]
B_PINS = ['', '\n', '\r\n', '\n\n\n', 'a', ' a ', 'a\nb', 'a\r\nb', 'a\r\r\nb', 'a\rb', 'a\n\r\nb\n', '  \n\t\n x',
          '\r', 'a\r', ' ', 'a b', '가나 \t', E + ' ', 'x\x00', '\x00 ']
B_PINS += [f'a{sp}' for sp in JS_SPACE] + [f'{sp}a{sp}{sp}' for sp in JS_SPACE] + [sp for sp in JS_SPACE]
B_PINS += [f'a{sp}' for sp in NOT_SPACE] + [f'a{sp} ' for sp in NOT_SPACE] + ['a   ']
DIRS = ['', '/', '/a', '/a/', '/Users/x/Library/Application Support/Lair', 'rel', 'rel/x/', '/데이터/폴더', '/a b/c',
        '/x/' + E, 'C:', '/logs', '/a/logs/']
S_PINS = [
    [], [''], ['a'], ['a\n'], ['\n'], ['\n\n\n'], ['a\nb'], ['a', 'b\n', 'c'], ['a\r', '\nb'], ['a\r\n'], ['\r\n'],
    ['\r', '\n'], ['\r', '\r\n'], ['a\r\r\n'], ['a\rb\n'], ['', '\n'], ['\n', ''], ['a\n', '', '\nb'], ['x\r', 'y'],
    ['가나\n다', '라\n'], [E + '\r\n' + E], ['  x  \n'], ['\r\r\r\n'], ['\n\r'], ['a\r', '\r', '\n'],
]
S_BIG = [
    [[('a', 2000)]], [[('a', 2001)]], [[('a', 1999), (E, 1)]], [[(E, 1000)]], [[(E, 1000), ('a', 1)]], [[('가', 2001)]],
    [[('a', 1500)], [('a', 501)]], [[('a', 1500)], [('a', 500)]], [[('a', 1500)], [('b\n', 1), ('a', 2001)]],
    [[('x\n', 1), ('a', 2001)], [('\n', 1)]], [[('a', 2001), ('\r', 1)], [('\n', 1)]], [[('a', 1999), ('\r', 1)], [('\n', 1)]],
    [[('a', 700)], [('a', 700)], [('a', 700)], [('a', 700)]], [[('가', 1000)], [('가', 1001)]],
]
T_PINS = ['', 'a', 'a\nb', 'a\n', '\n', '\n\n', ' a \n b \t\n', 'a\r\nb\r\n', 'x　\ny ', '﻿a﻿\n',
          'a\u0085\nb​', '가\n나\n']
R_PINS = [
    (0, ['a\nb', '!', '!']), (1, ['a\nb', 'c', '!']), (4, ['a\nb\nc', 'd\ne', 'f']), (200, ['a\nb\nc', 'd\ne', 'f']),
    (-1, ['a', 'b', 'c']), (3, ['!', '!', '!']), (2, ['!', 'x\ny\nz', '!']), (5, ['', ' \n', 'a\n\nb\n']),
    (3, ['a\nb\nc', 'd', 'e']), (2, ['a\nb\nc', 'd', 'e']), (1, ['!', '!', 'z']), (6, ['a \nb　', '!', 'c\r\nd\r\n']),
]


def r_text(r, alpha, nmax=10):
    runs = []
    for _ in range(r.randint(0, nmax)):
        if r.random() < 0.08:
            runs.append((r.choice(['a', '가', E, ' ']), r.choice([1990, 1999, 2000, 2001, 2050, 1000, 667])))
        else:
            runs.append((''.join(r.choice(alpha) for _ in range(r.choice([1, 2, 5, 20, r.randint(0, 60)]))), 1))
    return runs


ALPHA = ['a', 'b', 'xyz', ' ', '\n', '\n', '\r', '\t', '\r\n', '\n\n', '가', E, '　', ' ', '﻿', '\v',
         ' ', '\u0085', '​', '\x0c']


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'C'}]
    cases += [{'p': 'P', 'dir': hx(d) or '-'} for d in DIRS]
    for k, t in enumerate(B_PINS):
        cases.append({'p': 'B', 'source': k % 5, 'at': hx(ATS[k % len(ATS)]) or '-', 'text': one(t)})
    for k, runs in enumerate(LONG):
        cases.append({'p': 'B', 'source': k % 5, 'at': hx(ATS[0]), 'text': recipe(runs)})
        cases.append({'p': 'B', 'source': 2, 'at': hx(ATS[0]), 'text': recipe([('x\r\n', 1)] + runs + [('\n y', 1)])})
    for fails in ([1], [2], [9], [10], [99], [3, 4], [1, 1, 1], [12345], [1000000]):
        cases.append({'p': 'D', 'at': hx(ATS[0]), 'fails': fails})
    cases.append({'p': 'D', 'at': '-', 'fails': [7]})
    cases += [{'p': 'S', 'chunks': [one(ch) for ch in chs]} for chs in S_PINS]
    cases += [{'p': 'S', 'chunks': [recipe(runs) for runs in chs]} for chs in S_BIG]
    for t in T_PINS:
        for cut in (0, 1):
            cases.append({'p': 'T', 'cut': cut, 'junk': hx('junk 가\n'), 'text': one(t)})
    cases += [{'p': 'R', 'count': n, 'files': [f if f == '!' else one(f) for f in fs]} for n, fs in R_PINS]
    for _ in range(args.random):
        k = r.random()
        if k < 0.35:
            cases.append({'p': 'B', 'source': r.randint(0, 4), 'at': hx(r.choice(ATS)) or '-', 'text': recipe(r_text(r, ALPHA))})
        elif k < 0.7:
            cases.append({'p': 'S', 'chunks': [recipe(r_text(r, ALPHA, 4)) for _ in range(r.randint(0, 8))]})
        elif k < 0.85:
            cases.append({'p': 'T', 'cut': r.randint(0, 1), 'junk': hx(r.choice(['j', 'junk\n', '가 ', 'x\r\n\n'])),
                          'text': recipe(r_text(r, ALPHA))})
        elif k < 0.97:
            files = [r.choice(['!', recipe(r_text(r, ALPHA, 6))]) for _ in range(3)]
            cases.append({'p': 'R', 'count': r.choice([0, 1, 2, 3, 5, 10, 50, r.randint(-3, 40)]), 'files': files})
        else:
            cases.append({'p': 'D', 'at': hx(r.choice(ATS)) or '-', 'fails': [r.randint(1, 5000) for _ in range(r.randint(1, 3))]})
    return cases


def harness_line(cs):
    p = cs['p']
    if p == 'C':
        return 'C'
    if p == 'P':
        return f"P {cs['dir']}"
    if p == 'B':
        return f"B {cs['source']} {cs['at']} {cs['text']}"
    if p == 'D':
        return f"D {cs['at']} {','.join(map(str, cs['fails']))}"
    if p == 'S':
        return ' '.join(['S'] + cs['chunks'])
    if p == 'T':
        return f"T {cs['cut']} {cs['text']}"
    return ' '.join(['R', str(cs['count'])] + cs['files'])


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


OUTIMPL = 'impl Bytes for sol::pruv_owned::PruvOwned<u8> { fn bytes(&self) -> &[u8] { self.as_slice() } }'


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
        extra, err = g.build_llvm_objects(sol['ll'], 'applogtext', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUTIMPL if sol['ll'] else ''))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', '--max-old-space-size=8192', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')],
                       capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1800)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:
            kd.append(f"KD-1:{cs['p']}")      # the only spec edit
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def short(cs):
    return {k: (v[:120] + '...' if isinstance(v, str) and len(v) > 120 else v) for k, v in cs.items()}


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
        by, kinds, per = {}, {}, {}
        for lane, cs, _, _ in diffs:
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        for cs in cases:
            per[cs['p']] = per.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; '
              f'KD judged by spec: {len(kd)} {kinds}', flush=True)
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, str(short(cs))[:300], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('max_line', '  return 2000;', '  return 1999;'),
    ('file_name', 'return "lair.1.log";', 'return "lair.1.txt";'),
    ('source_push', 's = string_push_str(move s, "speech");', 's = string_push_str(move s, "speach");'),
    ('dir_slash', '} else if data_dir[len(data_dir) - 1] == 47 {', '} else if data_dir[len(data_dir) - 1] == 92 {'),
    ('ws_ascii', 'if c == 32 || (c >= 9 && c <= 13) {', 'if c == 32 || (c >= 9 && c <= 12) {'),
    ('ws_nbsp', 't[end - 2] == 194 && c == 160', 't[end - 2] == 194 && c == 161'),
    ('ws_range', '(c >= 128 && c <= 138)', '(c >= 128 && c <= 137)'),
    ('ws_ls', 'c == 168 || c == 169 || c == 175', 'c == 168 || c == 175'),
    ('ws_feff', 'if a == 239 && b == 187 && c == 191 {', 'if a == 239 && b == 187 && c == 190 {'),
    ('ws_3000', 'if a == 227 && b == 128 && c == 128 {', 'if a == 227 && b == 129 && c == 128 {'),
    ('cut_skip', '  if hi - lo <= max_line() {', '  if hi - lo <= 2 * max_line() {'),
    ('cut_astral', '      if n + 2 > max_line() {', '      if n + 1 > max_line() {'),
    ('cut_mark', 's = string_push_str(move s, "…");', 's = string_push_str(move s, "...");'),
    ('body_empty', '    if hi > start {\n', '    if hi >= start {\n'),
    ('body_sep', 'out = string_push_str(move out, "] ");', 'out = string_push_str(move out, "]  ");'),
    ('notice_text', '"줄을 쓰지 못했어.\\n"', '"줄을 쓰지 못했어\\n"'),
    ('stream_cr_first', '      if chunk[first - 1] == 13 {', '      if chunk[first - 1] == 14 {'),
    ('stream_cr_rest', '} else if len(rest) > 0 && rest[len(rest) - 1] == 13 {', '} else if len(rest) > 0 && rest[len(rest) - 1] == 14 {'),
    ('stream_cr_mid', 'if k > start && chunk[k - 1] == 13 {', 'if k > start + 1 && chunk[k - 1] == 13 {'),
    ('stream_units', 'if len(next) > max_line() && units(next) > max_line() {', 'if len(next) > max_line() && units(next) >= max_line() {'),
    ('stream_bytes', 'if len(next) > max_line() && units(next) > max_line() {', 'if len(next) > max_line() {'),
    ('tail_cut', '    if !(cut && start == 0) {', '    if !cut {'),
    ('merge_from', '      from = len(file_lines) - need;', '      from = len(file_lines) - need + 1;'),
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


# ---------------------------------------------------------------- perf (smoke)
def run_perf():
    for _, backend in c.PAIRS:
        if args.backend and backend != args.backend:
            continue
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for cell in args.cells.split(','):
            calls, rounds = cell.split(':')
            p = subprocess.run([str(exe), 'perf', rounds, calls], capture_output=True, text=True, timeout=3600)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf smoke (median ns per round; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<5} {n:<8} pruv {j['median_ns']:>13} hand {h['median_ns']:>13} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}", flush=True)


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv = pat.findall(ROOT.read_text())
    # the hand's find_nl stands for the Pruv builtin find_byte(t, 10, lo, len(t)) (no fn in root.pruv)
    hd = [f for f in pat.findall(HAND.read_text()) if f != 'find_nl']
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
