"""LMAP-CQ runner: generated cases (boundaries + random) judged by Node on the Lair source at f5eacd9d
(src/backend/auto-continue.ts l129-151, src/shared/engine-text.ts l44 / l54-58, src/shared/request-budget.ts l93), hand
Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a structure check; perf smoke cells against hand
(auto_continue_text, M = 10 done + 5 verify, L = 10,000 done + 10,000 verify, both languages). The entry takes `str`,
two `Vec<String>`, `[bool]` and i64 and returns `String`, so every case runs on both back ends.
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
LAIR_COMMIT = 'f5eacd9d'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=11)
ap.add_argument('--cells', default='M,L', help='perf cells')
ap.add_argument('--lair-copy', help='a folder holding the SOURCES files at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/contintext.rs'

# The judged lines at LAIR_COMMIT per file: (line count, [(first line, last line, sha256 prefix of the lines joined by
# '\n' plus a final '\n', the first line's start)]). Each range is asserted by number, text and hash.
SOURCES = {
    'src/shared/engine-text.ts': (1320, [
        (44, 44, 'ed5cf4d53f18b67a', 'export interface EngineTextEntry<T> {'),
        (54, 58, '5c9575923fde5b80', 'export function engineText<T>(entry: EngineTextEntry<T>, language: '),
    ]),
    'src/shared/request-budget.ts': (136, [(93, 93, '11b5fcea6bd047a9', 'export const AUTO_CONTINUE_MAX = 2;')]),
    'src/backend/auto-continue.ts': (152, [(129, 151, '8fec5e8fbfe8fb36', '// 엔진에 가는 글: ')]),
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
    # imports are not copied: WorkCard / EngineLanguage are types (stripped by Node); engine-text.ts's imports serve
    # other entries of its table
    (dst / 'lair.ts').write_text('\n\n'.join(parts) + '\n')
    return dst


# ---------------------------------------------------------------- cases
def fx(s):
    """a text: `-` '', else the hex of its UTF-8 bytes"""
    return s.encode('utf-8').hex() or '-'


def fl(xs):
    return ','.join(fx(x) for x in xs) or '.'


def fv(items):
    """card.verify: None absent, else (status letter, label) items"""
    if items is None:
        return '~'
    return ','.join(st + fx(lb) for st, lb in items) or '.'


TEXTS = ['', ' ', 'a', '표 60행', 'Tests pass', '- dash', '\n', 'a\nb', '\n\n', ':', '😀', '\u2028', '\x00', '"q"\\',
         '  lead', 'trail  ', 'é', '\t', 'done', 'planned']
ROUNDS = [1, 2, 0, 3, -1, 10, 100, 2 ** 31, -(2 ** 31), 2 ** 53 - 1, -(2 ** 53 - 1)]


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    for lang in ('ko', 'en'):
        for rd in ROUNDS:
            cases.append(f'T {lang} {rd} {fx("산출물 하나")} {fl(["a"])} {fv(None)}')
        for t in TEXTS:
            cases.append(f'T {lang} 1 {fx(t)} {fl([t])} {fv([("p", t)])}')
            cases.append(f'T {lang} 2 {fx(t)} {fl([t, t])} {fv([("d", t), ("p", t), ("s", t)])}')
        for done in ([], [''], ['', ''], ['x'], ['x', 'y', 'z']):
            for ver in (None, [], [('p', 'v')], [('d', 'v')], [('s', 'v')], [('d', 'a'), ('s', 'b')],
                        [('p', 'a'), ('p', '')], [('d', 'a'), ('p', 'b'), ('s', 'c'), ('p', 'd')], [('p', '')]):
                cases.append(f'T {lang} 1 {fx("d")} {fl(done)} {fv(ver)}')
    rnd = lambda: ''.join(r.choice(TEXTS) for _ in range(r.randint(0, 3)))
    for _ in range(args.random):
        lang = r.choice(('ko', 'en'))
        rd = r.choice(ROUNDS) if r.random() < 0.3 else r.randint(-5, 5)
        done = [rnd() for _ in range(r.randint(0, 6))]
        ver = None if r.random() < 0.15 else [(r.choice('pds'), rnd()) for _ in range(r.randint(0, 6))]
        cases.append(f'T {lang} {rd} {fx(rnd())} {fl(done)} {fv(ver)}')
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
        extra, err = g.build_llvm_objects(sol['ll'], 'contintext', str(out))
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
        k = cs.split(' ')[1]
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
    ('max_value', '  return 2;\n}', '  return 3;\n}'),
    ('head_lang', '  if lang == 1 {\n    return "The app', '  if lang == 0 {\n    return "The app'),
    ('head_text', 'still has work left (";', 'still has work left(";'),
    ('round_skip', '  out = string_push_int(move out, round);\n', ''),
    ('slash', '  out = string_push_str(move out, "/");', '  out = string_push_str(move out, "-");'),
    ('sep_deliv', '  out = string_push_str(move out, ": ");', '  out = string_push_str(move out, ":");'),
    ('deliv_label', '    return "Deliverable";', '    return "Deliverables";'),
    ('done_label', '    return "Done conditions";', '    return "Done condition";'),
    ('item_dash', '  let s: String = push_text(move out, "\\n- ");', '  let s: String = push_text(move out, "\\n-");'),
    ('done_empty', '  if len(done) == 0 {\n    out = push_text(move out, "\\n");\n  }\n', ''),
    ('planned_all', '    if verify_planned[k] {', '    if true {'),
    ('planned_not', '    if verify_planned[k] {', '    if !verify_planned[k] {'),
    ('planned_head_once', '        any = true;\n', ''),
    ('planned_label', '  return "아직 안 한 확인 계획";', '  return "아직 안 한 확인";'),
    ('tail_lang', '  if lang == 1 {\n    return "Continue', '  if lang != 0 && lang != 1 {\n    return "Continue'),
    ('tail_sep', '  out = push_text(move out, "\\n\\n");\n  let tail: str', '  out = push_text(move out, "\\n");\n  let tail: str'),
    ('cap_guard', '  if len(t) > text_max() - len(out) {', '  if len(t) > text_max() - len(out) || len(t) > 200 {'),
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
