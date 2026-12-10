"""LMAP-CC runner: generated cases (boundaries + random) judged by Node on the Lair source at cabeafa5
(src/shared/conversation-color.ts lines 1-37, src/backend/conversation-color.ts lines 4-17), hand Rust and Pruv
compared on rs/rust and rs/llvm; mutants of root.pruv; a structure check; perf cells against hand
(is_conversation_color and normalize_conversation_color, M = 100 values, L = 100,000 values). Every entry takes
bool / `str` and returns bool / i64 / String / Option<String> / Vec<String>, so every case runs on both back ends.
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
LAIR_COMMIT = 'cabeafa5'
SHARED = 'src/shared/conversation-color.ts'
BACKEND = 'src/backend/conversation-color.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=11)
ap.add_argument('--cells', default='M,L', help='perf cells')
ap.add_argument('--lair-copy', help=f'a folder holding {SHARED} and {BACKEND} at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/convcolor.rs'

# The judged lines at LAIR_COMMIT: (file, line count, first line, last line, sha256 prefix of the lines joined by '\n'
# plus a final '\n', the first line's text). Each range is asserted by number, text and hash, so a different file
# cannot pass.
RANGES = [
    (SHARED, 38, 1, 37, 'ae542a8aa8a2c6d5', '// 대화 색(docs/notes/tester-feedback-setup-color-2026-10-28.md "다시 보기(10-29)", '
     'docs/notes/sidebar-color-tag-progress-2026-11-01.md "색 저장"). 모양과 데이터만 둔다.'),
    (BACKEND, 18, 4, 17, 'ba12878d202d8408', 'const PRESETS: readonly unknown[] = CONVERSATION_COLORS;'),
]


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
    for f, total, a, b, h, first in RANGES:
        lines = source_text(f).split('\n')
        assert len(lines) == total, (f, len(lines))
        w = '\n'.join(lines[a - 1:b])
        assert lines[a - 1] == first, (f, a, lines[a - 1][:60])
        assert hashlib.sha256((w + '\n').encode()).hexdigest()[:16] == h, (f, a, b)
        parts.append(w)
        count += b - a + 1
    print(f'source: {count} lines in {len(RANGES)} ranges of {SHARED} and {BACKEND} match {LAIR_COMMIT} (number, first line, hash)')
    # the shared file as a whole, then the backend lines after its import (l2, dropped: both sit in one module)
    (dst / 'lair.ts').write_text(parts[0] + '\n\n' + parts[1] + '\n')
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


PRESETS = ['red', 'orange', 'amber', 'yellow', 'lime', 'green', 'emerald', 'teal', 'sky', 'blue', 'indigo', 'violet',
           'purple', 'pink', 'brown', 'gray']
LEGACY = ['sand', 'moss', 'slate', 'lavender', 'rose', 'stone', 'clay', 'olive', 'plum']
OTHERS = ['header', 'background', 'medium', 'mild', 'Red', 'RED', 'Blue', 'blue ', ' blue', 'blue\n', 'grey', 'lavendar',
          're', 'redd', 'pur', 'purpl', 'purples', 'plu', 'plumm', 'gold', 'white', 'black', '', '#', '#1', '#12345',
          '#1234567', '#12345g', '#12345G', '#ABCDEG', '123456', '#123456\n', '#123456 ', ' #123456', '##12345', '#-12345',
          '#12 456', '#１２３４５６', '#12345\u00e9', '#ÿÿÿÿÿÿ', '#abcdef', '#ABCDEF', '#AbCdEf', '#000000', '#ffffff', '#FFFFFF',
          '#a0B1c2', '#09afAF', '#/:@`gG', '#GHIJKL', 'red\u0000', '결과', '😀', 'rouge', 'teal\t']
KINDS = ['w', 'n', 'u', 'l', 'a', 'o', 'b']
HEXCH = '0123456789abcdefABCDEF'
NEAR = '/:@G`gzZ #\n-'


def gen_cases():
    r = random.Random(args.seed)
    cases = ['C']
    for v in PRESETS + LEGACY + OTHERS:
        for op in ('I', 'N'):
            cases.append(f'{op} s {hx(v)}')
    for k in KINDS:
        for v in ['red', '#abcdef', '#ABCDEF', 'plum', '']:
            for op in ('I', 'N'):
                cases.append(f'{op} {k} {hx(v)}')
    # every hex digit (both cases) and every near miss at every position
    for pos in range(1, 7):
        for ch in HEXCH + NEAR:
            v = '#' + ''.join('a' if q != pos else ch for q in range(1, 7))
            for op in ('I', 'N'):
                cases.append(f'{op} s {hx(v)}')
    names = PRESETS + LEGACY
    for i in range(args.random):
        op = 'I' if i % 2 else 'N'
        x = r.random()
        if x < 0.05:
            cases.append(f'{op} {r.choice(KINDS)} {hx(r.choice(names))}')
            continue
        if x < 0.35:
            v = r.choice(names)
            if r.random() < 0.5:  # one edit: drop, add, change or case-flip a byte
                k = r.randrange(len(v) + 1)
                e = r.randrange(4)
                if e == 0 and k < len(v):
                    v = v[:k] + v[k + 1:]
                elif e == 1:
                    v = v[:k] + r.choice('abcdeglmnoprstuy -') + v[k:]
                elif e == 2 and k < len(v):
                    v = v[:k] + r.choice('abcdeglmnoprstuy') + v[k + 1:]
                elif k < len(v):
                    v = v[:k] + v[k].upper() + v[k + 1:]
        else:
            n = 6 if r.random() < 0.7 else r.choice([0, 1, 5, 7, 8])
            body = ''.join(r.choice(HEXCH if r.random() < 0.95 else NEAR) for _ in range(n))
            v = ('#' if r.random() < 0.95 else r.choice(['', '##', 'x', ' '])) + body
        cases.append(f'{op} s {hx(v)}')
    return cases


GLUE_LLVM = 'impl Bytes for sol::pruv_owned::PruvText { fn bytes(&self) -> &[u8] { self.as_slice() } }'
GLUE_RUST = ''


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
        extra, err = g.build_llvm_objects(sol['ll'], 'convcolor', str(out))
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
        per[cs[0]] = per.get(cs[0], 0) + 1
        ones[f'{cs[0]}={e}'] = ones.get(f'{cs[0]}={e}', 0) + 1
    print('judge results:', dict(sorted(ones.items(), key=lambda kv: -kv[1])[:12]))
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
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}')
        for d in diffs[:6]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('preset_name', 'string_eq(v, "emerald")', 'string_eq(v, "emerold")'),
    ('preset_last', ' || string_eq(v, "gray");', ';'),
    ('legacy_name', 'string_eq(v, "lavender")', 'string_eq(v, "lavendar")'),
    ('legacy_or', 'return is_string && (is_preset(value) || is_legacy(value) ||', 'return is_string && (is_preset(value) ||'),
    ('not_string', 'return is_string && (is_preset', 'return (is_preset'),
    ('hex_len', '  if len(t) != 7 || t[0] != 35 {\n    return false;\n  }\n  let mut k: i64 = 1;\n  while k < 7\n'
     '    invariant 1 <= k && k <= 7 && len(t) == 7\n    invariant forall r in 1..k: (t[r] >= 48 && t[r] <= 57) || (t[r] >= 97 && t[r] <= 102)\n',
     '  if len(t) < 7 || t[0] != 35 {\n    return false;\n  }\n  let mut k: i64 = 1;\n  while k < 7\n'
     '    invariant 1 <= k && k <= 7 && len(t) == 7\n    invariant forall r in 1..k: (t[r] >= 48 && t[r] <= 57) || (t[r] >= 97 && t[r] <= 102)\n'),
    ('lower_digit_f', '  return (b >= 48 && b <= 57) || (b >= 97 && b <= 102);', '  return (b >= 48 && b <= 57) || (b >= 97 && b <= 101);'),
    ('hex_upper_g', '|| (b >= 65 && b <= 70);\n}', '|| (b >= 65 && b <= 71);\n}'),
    ('lower_off', '    if b >= 65 && b <= 90 {\n      b = b + 32;', '    if b >= 66 && b <= 90 {\n      b = b + 32;'),
    ('norm_raw', '    return Some(string_from(value));', '    return Some(string_from("blue"));'),
    ('norm_not_string', '  if !is_string {\n    return None;\n  }\n  if is_hex_color', '  if is_hex_color'),
    ('list_short', '  while i < 16\n', '  while i < 15\n'),
    ('const_tag', '  return 24;', '  return 25;'),
    ('strength', 'return string_from("medium");', 'return string_from("mild");'),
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
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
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
