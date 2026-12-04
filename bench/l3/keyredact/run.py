"""LMAP-AY runner: generated cases (boundaries + random) judged by Node on the Lair source at 5a1b2e62, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a structure check; a small perf cell (M 64 KB / L 4 MB
text) against hand. The entries take `str` and `Vec<String>` (rs/llvm since LG-LLVM-4, with the LMAPAU-P1 per-call
rewrap) or `Vec<i64>`, and return String / Vec<String> / Vec<i64> / bool / i64, so every case runs on both back ends.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--sizes M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '5a1b2e62'
SRC = 'src/backend/provider-accounts.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=7)
ap.add_argument('--sizes', default='65536,4194304', help='perf text bytes for the M and L cells')
ap.add_argument('--lair-copy', help=f'a folder holding {SRC} at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/keyredact.rs'

# The judged lines of SRC at LAIR_COMMIT: (first line, last line, sha256 prefix of the lines joined by '\n' plus a
# final '\n', the first line's text). Each range is asserted by number, text and hash, so a different file cannot pass.
RANGES = [
    (15, 16, '401869718bf376a6', '/** 공통 가림 등록부에 넣을 수 있는 값 길이(OAuth 토큰·MCP 비밀). */'),  # MAX_REDACTED_VALUE
    (27, 27, '4bca5ed072db02f7', "export const REDACTED = '<redacted>';"),
    (171, 186, 'a47ce6df4592547d', '/** 이 프로세스가 한 번이라도 받은 키(8자 이상). 바뀌거나 지워져도 앱이 끝날 때까지 가린다. 디스크에 쓰지 않는다. */'),  # everKeys .. addRedacted
    (210, 216, 'f1ce1dc04bdb77a8', '/**'),  # registerRedactedValue
    (238, 330, 'bf3c25a568c697c7', '/** 메모리에 든 연결 계정 키(8자 이상)를 글자 그대로 "<redacted>"로 바꾼다. 패턴 가림보다 앞에 건다(논쟁 1). */'),  # redactProviderKeys .. failureTable
]
# Glue after the judged lines: tablesOf (the Lair one caches {fail, reversed, reversedFail} per form in a module Map;
# only `.fail` is read here, the same table), the module-private names exported, and a setter for the module sets.
GLUE = '''const tablesOf = (form: string) => ({ fail: failureTable(form) });
export { MAX_REDACTED_VALUE, everKeys, everKeysEscaped, rememberRedacted, mergeRunLists };
export function setKeys(keys: string[], escaped: string[]): void {
  everKeys.clear(); everKeysEscaped.clear();
  for (const k of keys) everKeys.add(k);
  for (const e of escaped) everKeysEscaped.add(e);
}'''
# spec.ts: the port's rule. KD-1: `trim()` is ASCII 9..13 and 32.
SPEC_EDITS = [
    ('const trimmed = value.trim();', "const trimmed = value.replace(/^[\\t\\n\\v\\f\\r ]+|[\\t\\n\\v\\f\\r ]+$/g, '');"),
]


def source_text():
    if args.lair_copy:
        return (Path(args.lair_copy) / SRC).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{SRC}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    lines = source_text().split('\n')
    parts, count = [], 0
    for a, b, h, first in RANGES:
        w = '\n'.join(lines[a - 1:b])
        assert lines[a - 1] == first, (a, lines[a - 1][:60])
        assert hashlib.sha256((w + '\n').encode()).hexdigest()[:16] == h, (a, b)
        parts.append(w)
        count += b - a + 1
    print(f'source: {count} lines in {len(RANGES)} ranges of {SRC} match {LAIR_COMMIT} (number, first line, hash)')
    s = '\n'.join(parts) + '\n' + GLUE + '\n'
    (dst / 'lair.ts').write_text(s)
    for old, new in SPEC_EDITS:
        assert s.count(old) == 1, old
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


def lst(v):
    return ','.join('k' + s.encode('utf-8').hex() for s in v) if v else '-'


def esc(s):
    return json.dumps(s, ensure_ascii=False)[1:-1]


def gen_cases():
    r = random.Random(args.seed)
    cases = ['C']
    # the registerRedactedValue guard: UTF-16 length 3 / 4 and 16384 / 16385, multi-byte chars, the break bytes
    for v in ['', 'abc', 'abcd', '😀a', '😀😀', 'éé', 'ééé', 'éééé', '한글한', '한글한글', 'a' * 16384, 'a' * 16385,
              '😀' * 8192, '😀' * 8192 + 'a', '😀' * 8191 + 'ab', 'é' * 16384, 'é' * 16385, '한' * 16384,
              'ab\rcd', 'abcd\n', '\0abcd', 'abcd\t', 'ab cd', ' abcd', 'a\x7fbc']:
        cases.append(f'G {hx(v)}')
    # rememberRedacted over known: escapes, trim (ASCII and the KD-1 Unicode spaces), already known value / trimmed
    vals = ['abcdefgh', 'ab"cd', 'a\\b', 'tab\there', 'x\x01y\x1fz', 'q\x08\x0c\x0bq', '  abcd  ', ' abc ', '\tabcd',
            'abcd\r\n', '😀😀 ', ' 😀😀', ' 😀a ', '  "q"  ', '    ', ' ', '', 'a', ' abcd', 'abcd　',
            '﻿abcd﻿', ' abcd', '  abcd', '한글 키 ', 'k\x7fk']
    for v in vals:
        t = v.strip(' \t\n\x0b\x0c\r')
        for known in ([], [v], [t], ['zz', t, v], ['other']):
            cases.append(f'A {lst(known)} {hx(v)}')
    # failure tables
    for p in ['', 'a', 'aa', 'aaaa', 'abab', 'aabaaab', 'abcabd', 'abacabab', 'éé', '😀😀', 'aéaé', '한a한', 'ab"ab']:
        cases.append(f'T {hx(p)}')
    for _ in range(200):
        cases.append('T ' + hx(''.join(r.choice('ab') for _ in range(r.randint(1, 30)))))
    # mergeRunLists over normalized run lists (sorted, disjoint, not touching), overlapping and touching across lists

    def runlist(n, hi):
        pts = sorted(r.sample(range(hi), min(hi, 2 * n)))
        out = []
        for k in range(0, len(pts) - 1, 2):
            if out and pts[k] <= out[-1]:
                continue
            out += [pts[k], pts[k + 1]]
        return out
    fixed = [([], []), ([0, 2], []), ([], [3, 5]), ([0, 2], [2, 4]), ([0, 4], [1, 2]), ([1, 2], [0, 4]),
             ([0, 2, 5, 7], [2, 5]), ([0, 1], [0, 1]), ([3, 4], [0, 1]), ([0, 2, 4, 6], [1, 5]), ([0, 3], [3, 3])]
    for a, b in fixed:
        cases.append(f"M {','.join(map(str, a)) or '-'} {','.join(map(str, b)) or '-'}")
    for _ in range(300):
        a, b = runlist(r.randint(0, 6), 30), runlist(r.randint(0, 6), 30)
        cases.append(f"M {','.join(map(str, a)) or '-'} {','.join(map(str, b)) or '-'}")
    # redactFoundValues: overlaps (aa / aaa), shared prefix / suffix, a value inside another, empty / absent values,
    # duplicates, marks (ASCII, the caller's '[가림]', empty, astral), multi-byte texts
    marks = ['<redacted>', '[가림]', '', '😀']
    fixedf = [
        ('aaaa', ['aa']), ('aaaaa', ['aa']), ('aaaa', ['aaa']), ('aaaaaa', ['aaa']), ('xaaay', ['aa']),
        ('abcde', ['abc', 'cde']), ('abcdef', ['abc', 'def']), ('abcxdef', ['abc', 'def']), ('abcd', ['bc', 'abcd']),
        ('abcd', ['abcd', 'bc']), ('k=secret1;k=secret1secret1', ['secret1']), ('ab', ['']), ('ab', ['', 'b']),
        ('abc', ['zz']), ('', ['a']), ('abab', ['ab', 'ab']), ('aabaabaab', ['aab', 'baa']),
        ('한글한글한', ['한글한']), ('😀😀😀', ['😀😀']), ('é😀é😀', ['😀é']), ('aé', ['é']), ('\\"x\\"', ['\\"']),
        ('abcabcabd', ['abcabd']), ('ababababc', ['ababc', 'abab']),
    ]
    for t, v in fixedf:
        for m in marks:
            cases.append(f'F {lst(v)} {hx(m)} {hx(t)}')
    # redactProviderKeys: no keys (with escaped forms only), empty text, escaped forms in JSON text
    fixedr = [
        ('a secret here', [], []), ('a secret here', [], ['secret']), ('', ['secret'], []), ('secretsecret', ['secret'], []),
        ('{"k":"pa\\"ss"} and pa"ss', ['pa"ss'], ['pa\\"ss']), ('x\\\\y x\\y', ['x\\y'], ['x\\\\y']),
        ('aaaa', ['aa'], ['aaa']), ('k1k2', ['k1'], ['1k2']), ('nothing', ['secret'], ['sec\\"ret']),
        ('한글키한글키', ['글키한'], []), ('tok😀en tok😀en', ['tok😀en'], []),
    ]
    for t, k, e in fixedr:
        cases.append(f'R {lst(k)} {lst(e)} {hx(t)}')
    # random: texts over a small alphabet, values drawn as substrings of the text (many overlapping occurrences)
    alpha = ['a', 'b', 'a', 'b', 'c', '"', '\\', 'é', '😀', '한', '\n', ' ']
    for i in range(args.random):
        t = ''.join(r.choice(alpha) for _ in range(r.randint(0, 120)))
        vs = []
        for _ in range(r.randint(0, 6)):
            if t and r.random() < 0.85:
                a = r.randrange(len(t))
                vs.append(t[a:a + r.randint(1, 6)])
            else:
                vs.append(''.join(r.choice(alpha) for _ in range(r.randint(0, 4))))
        k = i % 3
        if k == 0:
            cases.append(f'F {lst(vs)} {hx(r.choice(marks))} {hx(t)}')
        elif k == 1:
            keys = vs[:r.randint(0, len(vs))]
            escs = [esc(x) for x in keys if esc(x) != x]
            if r.random() < 0.3:
                escs += [x for x in vs[len(keys):]]
            cases.append(f'R {lst(keys)} {lst(escs)} {hx(t)}')
        else:
            v = r.choice([' ', '', '\t']) + (vs[0] if vs else 'abcd') + r.choice([' ', '', '\n'])
            cases.append(f'A {lst(vs[1:])} {hx(v)}')
            cases.append(f'G {hx(v)}')
    return cases


GLUE_LLVM = ('impl Text for sol::pruv_owned::PruvOwned<u8> { fn text(&self) -> &[u8] { self.as_slice() } }\n'
             'impl Ints for sol::pruv_owned::PruvOwned<i64> { fn ints(&self) -> &[i64] { self.as_slice() } }\n'
             'type SolInts = sol::pruv_owned::PruvOwned<i64>;\n'
             'fn sol_ints(v: &[i64]) -> SolInts { SolInts::from_slice(v) }')
GLUE_RUST = 'type SolInts = Vec<i64>;\nfn sol_ints(v: &[i64]) -> SolInts { v.to_vec() }'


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
        extra, err = g.build_llvm_objects(sol['ll'], 'keyredact', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', GLUE_LLVM if sol['ll'] else GLUE_RUST))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps({'cases': cases}))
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
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want, tag = e.split('\t')
        if tag != '-':
            kd.append(f'{tag}:{cs[0]}')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs[:200], want[:200], res[lane][:200]))
    return (diffs, kd), None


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
        diffs, kd = res
        by, kinds = {}, {}
        for lane, cs, _, _ in diffs:
            by[f'{lane}:{cs[0]}'] = by.get(f'{lane}:{cs[0]}', 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; KD judged by spec: '
              f'{len(kd)} {kinds}')
        for d in diffs[:6]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('max_16k', '  return 16 * 1024;', '  return 16 * 1023;'),
    ('units_astral', '      n = n + 2;', '      n = n + 1;'),
    ('guard_ge4', '  return n >= 4 && n <= max_redacted_value()', '  return n > 4 && n <= max_redacted_value()'),
    ('guard_break_nul', '    if b == 13 || b == 10 || b == 0 {', '    if b == 13 || b == 10 {'),
    ('ws_vt', '  return b == 32 || (b >= 9 && b <= 13);\n}', '  return b == 32 || (b >= 9 && b <= 12);\n}'),
    ('esc_ctrl', '    if b == 34 || b == 92 || b < 32 {', '    if b == 34 || b == 92 || b < 31 {'),
    ('esc_hex', '  return 87 + d;', '  return 55 + d;'),
    ('esc_ff', '        out = string_push_char(move out, 102);', '        out = string_push_char(move out, 70);'),
    ('trim_len4', '  if units(trimmed) >= 4 && !has_form(known, trimmed) {', '  if units(trimmed) >= 3 && !has_form(known, trimmed) {'),
    ('trim_known', '  if units(trimmed) >= 4 && !has_form(known, trimmed) {', '  if units(trimmed) >= 4 {'),
    ('known_skip', '  if has_form(known, value) {\n    return move f;', '  if false {\n    return move f;'),
    ('fail_back', '      k = vec_get::<i64>(fail, k - 1);', '      k = 0;'),
    ('kmp_reset', '      q = vec_get::<i64>(fail, q - 1);\n    }\n  }\n  if open {', '      q = 0;\n    }\n  }\n  if open {'),
    ('runs_touch', '      if open && end >= start {', '      if open && end > start {'),
    ('merge_touch', '    if open && start <= hi {', '    if open && start < hi {'),
    ('merge_keep_end', '      if end > hi {\n        hi = end;', '      if end > hi + 1 {\n        hi = end;'),
    ('runs_last', '  if open {\n    runs = vec_push', '  if false {\n    runs = vec_push'),
    # (a[x] < b[y] for <= is equivalent: on a tie both runs start together and merge the same either way)
    ('merge_order', '(x < len(a) && vec_get::<i64>(a, x) <= vec_get::<i64>(b, y))', '(x < len(a) && vec_get::<i64>(a, x) >= vec_get::<i64>(b, y))'),
    ('skip_empty', '  if len(form) > 0 && len(form) <= MAX_TEXT {', '  if len(form) > 1 && len(form) <= MAX_TEXT {'),
    ('no_keys', '  if len(keys) == 0 || len(text) == 0 {', '  if len(text) == 0 {'),
    ('escaped_off', '  let all: Vec<i64> = runs_of(text, escaped, move runs);', '  let all: Vec<i64> = move runs;'),
    ('mark_text', '  return "<redacted>";', '  return "<redacted]";'),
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
                print(f"  {lane[:-5]:<9} bytes={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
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
