"""LMAP-CX runner: generated cases (boundaries + random) judged by Node on the Lair source at a5814a70
(src/backend/engine-import/tail.ts l110-112 str, l131-134 oneLine, l136-139 validThread, l141-145 clipBytes), hand Rust
and Pruv compared on rs/rust and rs/llvm (the spec column: KD-1); mutants of root.pruv; a structure check; perf smoke
cells against hand (M = 10,000 calls, L = 1,000,000 calls; one_line 200 / 4,096-byte titles at max 120, clip_bytes max
64 / 4,000 with a 3- or 4-byte char at the cut). Every entry takes `str` and i64 and returns `String` or bool, so every
case runs on both back ends.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'a5814a70'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=6000)
ap.add_argument('--rounds', type=int, default=11)
ap.add_argument('--cells', default='M,L', help='perf cells')
ap.add_argument('--lair-copy', help='a folder holding the SOURCES files at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/tailtext.rs'

# The judged lines at LAIR_COMMIT per file: (line count, [(first line, last line, sha256 prefix of the lines joined by
# '\n' plus a final '\n', the first line's start)]). Each range is asserted by number, text and hash.
SOURCES = {
    'src/backend/engine-import/tail.ts': (530, [
        (110, 112, '88de0b0715384d83', 'export function str('),
        (131, 134, '8a8233913ef5ee91', '/** 줄바꿈을 공백으로 접고'),
        (136, 139, '6c478579a4410485', '/** 대화 번호를 파일 이름으로'),
        (141, 145, '2dd758464f646d57', '/** 글을 바이트 상한으로'),
    ]),
}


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
    for f, (n, ranges) in SOURCES.items():
        lines = source_text(f).split('\n')
        assert len(lines) == n, (f, len(lines))
        for a, b, h, first in ranges:
            w = '\n'.join(lines[a - 1:b])
            assert lines[a - 1].startswith(first), (f, a, lines[a - 1][:60])
            assert hashlib.sha256((w + '\n').encode()).hexdigest()[:16] == h, (f, a, b)
            parts.append(w)
            count += b - a + 1
    print(f'source: {count} lines in {sum(len(r) for _, r in SOURCES.values())} ranges of {len(SOURCES)} files match '
          f'{LAIR_COMMIT} (number, first line, hash)')
    # tail.ts's imports are not copied: they serve the fs / async half (record, parseLine, mapLimit, readers)
    (dst / 'lair.ts').write_text('\n\n'.join(parts) + '\n')
    return dst


# ---------------------------------------------------------------- cases
def fx(s):
    """a text: `-` '', else the hex of its UTF-8 bytes (lone surrogates cannot occur: Lair texts come from JSON.parse
    of UTF-8 lines and Node decodes lone surrogate escapes into U+FFFD only through Buffer, see README)"""
    return s.encode('utf-8').hex() or '-'


# every JS `\s` code point, plus near misses (U+0085 is Rust whitespace but not JS `\s`; U+180E left `\s` in ES2016;
# U+200B, U+2060, U+FEFE, U+3001, U+00A1, U+1681 are byte neighbours)
SPACES = ['\t', '\n', '\x0b', '\x0c', '\r', ' ', '\u00a0', '\u1680'] + [chr(x) for x in range(0x2000, 0x200b)] + \
         ['\u2028', '\u2029', '\u202f', '\u205f', '\u3000', '\ufeff']
NEAR = ['\u0085', '\u180e', '\u200b', '\u2060', '\ufefe', '\u3001', '\u00a1', '\u1681', '\u2027', '\u202a',
        '\u205e', '\u2081', '\u0008', '\x0e', '\x1f', '\x7f', '\x00']
CHARS = ['a', 'Z', '0', '-', '_', '.', '한', '가', 'é', '😀', '𝄞', '\ufffd', '\u20ac', '\u0800', '\uffff', '\U0010ffff',
         '\U00010000']
MAXES = [0, 1, 2, 3, 4, 5, 7, 8, 64, 119, 120, 121, 4000]


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    O = lambda m, t: cases.append(f'O {m} {fx(t)}')
    V = lambda t: cases.append(f'V {fx(t)}')
    C = lambda m, t: cases.append(f'C {m} {fx(t)}')
    # one_line: every space alone, between words, leading / trailing, runs, near misses
    for sp in SPACES + NEAR:
        for t in (sp, 'a' + sp + 'b', sp + 'a', 'a' + sp, sp * 3 + 'a' + sp * 2 + 'b' + sp, '한' + sp + '😀', sp + sp):
            for m in (0, 1, 2, 3, 120):
                O(m, t)
    # one_line: the cut at every unit count around each char kind, with and without gaps
    for ch in CHARS:
        for pre in ('', 'a', 'ab', 'a b', '한 ', '😀'):
            t = pre + ch * 3 + ' ' + ch
            for m in range(0, 9):
                O(m, t)
    for m in MAXES:
        O(m, '')
        O(m, 'x' * 130)
        O(m, ' '.join(['단어'] * 80))
        O(m, '😀' * 70)
        O(m, 'a' * 119 + '😀b')
        O(m, 'a' * 119 + ' ' + '😀')
        O(m, 'a' * 120 + ' b')
        O(m, 'a' * 118 + ' b c')
    # valid_thread: edges of the length cap, every byte class, non-ASCII
    for n in (0, 1, 2, 127, 128, 129, 200):
        V('a' * n)
        V('_' + 'a' * max(n - 1, 0))
        V('A' + '-' * max(n - 1, 0))
        V('9' + '_' * max(n - 1, 0))
    for x in range(0, 128):
        V(chr(x))
        V('a' + chr(x))
        V('a' + chr(x) + 'b')
    for ch in CHARS + SPACES + NEAR:
        V(ch)
        V('a' + ch)
        V('abc' + ch + 'd')
    V('019a2b3c-4d5e-6f70-8192-a3b4c5d6e7f8')
    V('rollout-2026-12-05T10-11-12-019a2b3c')
    # clip_bytes: the cut inside / at every char kind, real U+FFFD at / before the cut
    for ch in CHARS:
        for pre in ('', 'a', 'ab', 'abc', '\ufffd', 'a\ufffd', '\ufffd\ufffd'):
            t = pre + ch + ch + 'z' + '\ufffd' + ch
            for m in range(0, len(t.encode()) + 2):
                C(m, t)
    for m in MAXES:
        C(m, '')
        C(m, 'x' * 5000)
        C(m, '가' * 2000)
        C(m, '😀' * 1200)
        C(m, '\ufffd' * 1500)
        C(m, 'a' * 63 + '\ufffd' * 3 + 'b')
        C(m, 'a' * 3997 + '\ufffd' + 'tail')
    # random texts of all the above
    pool = SPACES + NEAR + CHARS + ['word', '세션 제목', '  ', 'abc_DEF-9']
    rnd = lambda k: ''.join(r.choice(pool) for _ in range(r.randint(0, k)))
    for _ in range(args.random):
        kind = r.random()
        m = r.choice(MAXES) if r.random() < 0.3 else r.randint(0, 40)
        if kind < 0.45:
            O(m, rnd(40))
        elif kind < 0.6:
            V(''.join(r.choice('aZ0_-한 .') for _ in range(r.randint(0, 6))) if r.random() < 0.5 else rnd(6))
        else:
            C(m, rnd(40))
    return cases


OUT_LLVM = 'impl Bytes for sol::pruv_owned::PruvText { fn bytes(&self) -> &[u8] { self.as_slice() } }'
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
        extra, err = g.build_llvm_objects(sol['ll'], 'tailtext', str(out))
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
    cases = gen_cases()
    (WORK / 'cases.txt').write_text('\n'.join(cases) + '\n')
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.txt')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    lines = p.stdout.split('\n')[:-1]
    assert len(lines) == len(cases), (len(lines), len(cases))
    ts = [x.split('|')[0] for x in lines]
    expect = [x.split('|')[1] for x in lines]
    kd = [(cs, t, e) for cs, t, e in zip(cases, ts, expect) if t != e]
    print(f'judge: {len(cases)} cases, {len(kd)} where the spec column differs from the TS (KD-1)')
    for d in kd[:3]:
        print('  KD-1', d)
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
    for cs, want, line in zip(cases, expect, got):
        h, s = line.split('\t')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs[:200], want, res[lane]))
    return diffs, None


def run_cases(cases, expect):
    failed = False
    per, ones = {}, {}
    for cs, e in zip(cases, expect):
        k = cs.split(' ')[0]
        per[k] = per.get(k, 0) + 1
    print('judge results:', len(set(expect)), 'distinct texts')
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for lane, cs, _, _ in diffs:
            by[lane] = by.get(lane, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}')
        for d in diffs[:6]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('width_cont', '  if c >= 128 && c < 192 {\n    return 0;', '  if c >= 128 && c < 191 {\n    return 0;'),
    ('width_astral', '  if c >= 240 {\n    return 2;', '  if c >= 240 {\n    return 1;'),
    ('space_tab', '    if c == 32 || (c >= 9 && c <= 13) {', '    if c == 32 || (c >= 9 && c <= 12) {'),
    ('space_nbsp', 's[i + 1] == 160 {', 's[i + 1] == 161 {'),
    ('space_200a', '((e >= 128 && e <= 138) ||', '((e >= 128 && e <= 139) ||'),
    ('space_feff', '(c == 239 && d == 187 && e == 191) {', '(c == 239 && d == 187 && e == 190) {'),
    ('space_202f', ' || e == 169 || e == 175) {', ' || e == 169) {'),
    ('gap_once', '          run = false;\n          gap = true;', '          run = false;\n          gap = false;'),
    ('gap_stop', '      } else if gap && units >= max {', '      } else if gap && units > max {'),
    ('cut_ge', '        if units + u > max {', '        if units + u >= max {'),
    ('gap_unit', '          units = units + 1;\n          gap = false;', '          gap = false;'),
    ('tail_end', 'subview(text, a, end));\n  }\n  return move out;', 'subview(text, a, n));\n  }\n  return move out;'),
    ('thread_cap', '  return 128;', '  return 127;'),
    ('thread_us', 'is_alnum(c) || c == 95 || c == 45;', 'is_alnum(c) || c == 45;'),
    ('thread_first', '  if !is_alnum(thread[0]) {', '  if !is_thread_byte(thread[0]) {'),
    ('alnum_z', '(c >= 97 && c <= 122);\n}', '(c >= 97 && c <= 121);\n}'),
    ('clip_fits', '  if len(text) <= max {', '  if len(text) < max {'),
    ('clip_back', '  while e > 0 && text[e] >= 128 && text[e] < 192', '  while e > 0 && text[e] >= 129 && text[e] < 192'),
    ('clip_fffd_once', '  {\n    e = e - 3;\n  }', '  {\n    e = e - 3;\n    return string_from(subview(text, 0, e));\n  }'),
    ('clip_fffd_none', '  while e >= 3 && text[e - 3] == 239', '  while e >= 3 && text[e - 3] == 238'),
    # always-empty results: the contracts must not hold for them
    ('one_empty', '  if run {\n    out = string_push_str(move out, subview(text, a, end));\n  }\n', ''),
    ('clip_empty', '  return string_from(subview(text, 0, e));', '  return string_from(subview(text, 0, 0));'),
    ('clip_fit_empty', '    return string_from(text);', '    return string_from(subview(text, 0, 0));'),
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
                print(f"  {lane[:-5]:<9} cell={n:<2} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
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
