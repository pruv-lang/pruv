"""LMAP-DK runner: generated cases (boundaries + random) judged by Node on the Lair source at 125f84be
(src/backend/clip-notice.ts l4-9 stamp, l11-58 clipNotice with a marker-text engineText stub), hand Rust and Pruv
compared on rs/rust and rs/llvm (the whole notice text: the host half in harness.rs, the order / stamps / durations /
frame lines from the module); mutants of root.pruv; a structure check; perf smoke cells against hand (clip_order on
1,000 / 100,000 attachments over 1-50 clips, stamp on 10,000 / 1,000,000 ms values over -10 h..10 h).
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '125f84be'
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
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/clipnotice.rs'

# The judged lines at LAIR_COMMIT per file: (line count, [(first line, last line, sha256 prefix of the lines joined by
# '\n' plus a final '\n', the first line's start)]). Each range is asserted by number, text and hash.
SOURCES = {
    'src/backend/clip-notice.ts': (59, [
        (4, 9, '7c6d1c3b42645f2c', '/** 0:03.2 모양(초 한 자리). */'),
        (11, 58, '743b33da0fedc1c0', 'type SceneAttachment = Attachment'),
    ]),
}

# ../shared/engine-text and ../shared/contracts are not copied (i18n tables): this stub (not Lair lines) gives marker
# texts that harness.rs's host half writes the same way.
STUB = '''type Attachment = any;
type InstructionLanguage = string;
const ENGINE_TEXT = { attachments: 0 };
const TEXT = {
  clipHeader: (d: string, n: number) => `H ${d} ${n}`,
  sheetHeader: (d: string, c: number, s: number) => `SH ${d} ${c} ${s}`,
  sheetCell: (n: number, st: string, k: string, p: string) => `C ${n} ${st} ${k} ${p}`,
  sheetVideo: (v: string) => `V ${v}`,
  sheetMore: (id: string) => `M ${id}`,
  sheetSmallText: 'S',
  kinds: new Proxy({}, { get: (_t: object, k: string | symbol) => `k:${String(k)}` }),
};
const engineText = (_t: unknown, _l: string) => TEXT;
'''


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
    (dst / 'lair.ts').write_text(STUB + '\n' + '\n\n'.join(parts) + '\n')
    return dst


# ---------------------------------------------------------------- cases
def fx(s):
    """a text: `-` '', else the hex of its UTF-8 bytes"""
    return s.encode('utf-8').hex() or '-'


SAFE = 2 ** 53
DUR = 2 ** 40
STAMP_EDGES = [0, 1, 49, 50, 51, 99, 100, 149, 150, 949, 950, 999, 1000, 5949, 5950, 5999, 6000, 9949, 9950, 59949,
               59950, 59999, 60000, 599949, 599950, 3599949, 3599950, 36000000, 2 ** 31 - 1, 2 ** 31, 2 ** 32,
               10 ** 12 + 50, 2 ** 40, SAFE - 51, SAFE - 50, SAFE - 49, SAFE - 1, SAFE]
DUR_EDGES = [0, 1, 4, 5, 49, 50, 51, 99, 100, 149, 150, 250, 750, 950, 1050, 1150, 1250, 9949, 9950, 9999, 10000,
             99950, 999950, 2 ** 31, 2 ** 32 + 50, DUR - 50, DUR - 1, DUR]
CLIPS = ['clip-1', 'clip-10', 'clip-1 ', 'Clip-1', '장면', '😀', 'a', 'b', 'c', 'x' * 40]
NAMES = ['frame-0001.png', '장면 1.jpg', 'a b', '', 'x\nnl', '😀.png']
KINDS = ['scene', 'cut', 'motion', '', '장면']
CELLS = ['/tmp/s/1.png', '', 'p q']


def frame(clip, key, dur=0, name='f.png', video='', card='', kind='scene'):
    return ['f', fx(clip), str(key), str(dur), fx(name), fx(video), fx(card), fx(kind), '0']


def sheet(clip, cells, dur=0, name='s.png', video='', card=''):
    w = ['s', fx(clip), '0', str(dur), fx(name), fx(video), fx(card), '-', str(len(cells))]
    for number, ms, kind, path in cells:
        w += [str(number), str(ms), fx(kind), fx(path)]
    return w


def none(name='n.txt'):
    return ['n', '-', '0', '0', fx(name), '-', '-', '-', '0']


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    T = lambda ms: cases.append(f'T {ms}')
    A = lambda atts: cases.append(' '.join(['A', str(len(atts))] + [x for a in atts for x in a]))
    # stamp: every edge and its negation, every r == 49 / 50 / 51 over 0..10 min, random over -10 h..10 h and large
    for ms in STAMP_EDGES:
        T(ms)
        T(-ms)
    for k in range(0, 6001, 7):
        for d in (49, 50, 51):
            T(100 * k + d)
    for _ in range(args.random):
        T(r.randint(-36_000_000, 36_000_000))
        T(r.randint(-SAFE, SAFE))
    # seconds_tenths through the headers: every edge, every r == 50 up to 100 s and random large halves, both signs
    durs = DUR_EDGES + [100 * k + 50 for k in range(0, 1001)] + [100 * r.randint(0, DUR // 100 - 1) + 50 for _ in range(1000)]
    for d in durs:
        for s in (1, -1):
            A([frame('c', 0, s * d)])
            A([sheet('c', [(1, 0, 'scene', 'p')], s * d)])
    # grouping and order edges
    A([])
    A([none()])
    A([frame('', 5)])
    A([sheet('', [(1, 0, 'cut', 'p')])])
    A([none(), frame('a', 5), none()])
    A([frame('a', 3), frame('b', 1), frame('a', 1), frame('b', 0)])
    A([frame('a', 3, name='x'), frame('a', 3, name='y'), frame('a', 1, name='z'), frame('a', 3, name='w')])
    A([frame('a', 3), sheet('a', [(2, 0, 'cut', 'p'), (3, 5, 'cut', 'q')]), sheet('a', [(1, 9, 'cut', 'r')]), frame('a', 1)])
    A([sheet('b', [(5, 0, 'cut', 'p')], name='s1'), sheet('b', [(5, 1, 'cut', 'q')], name='s2'), frame('a', 1)])
    A([frame('clip-1', 1), frame('clip-1 ', 2), frame('Clip-1', 3), frame('clip-10', 4), frame('clip-1', 0)])
    A([frame('a', 1, video='v1.mp4', card='c1'), frame('a', 0, video='v0.mp4'), frame('a', 2, card='c2')])
    A([sheet('a', [(2, 100, 'k', 'p')], video='v.mp4', card='card'), sheet('a', [(1, 50, 'k', 'q')], 1500)])
    A([frame('a', -5), frame('a', -SAFE // 2), frame('a', DUR), frame('a', 0)])
    # random lists: 0..40 attachments over a few ids (ties, unicode, near-equal ids), frames / sheets / neither
    for _ in range(args.random):
        ids = r.sample(CLIPS, r.randint(1, 5)) + ([''] if r.random() < 0.2 else [])
        atts = []
        for _ in range(r.randint(0, 40)):
            clip = r.choice(ids)
            kind = r.random()
            key = r.randint(0, 6) if r.random() < 0.6 else r.randint(-10 ** 9, 36_000_000)
            dur = r.choice([r.randint(0, 600_000), 100 * r.randint(0, 6000) + 50, r.randint(-1000, 0)])
            video = r.choice(['', '', 'v.mp4', '영상.mov'])
            card = r.choice(['', '', 'card-1', 'card-2'])
            if kind < 0.6:
                atts.append(frame(clip, key, dur, r.choice(NAMES), video, card, r.choice(KINDS)))
            elif kind < 0.9:
                cells = [(r.randint(0, 9), r.randint(-100, 36_000_000), r.choice(KINDS), r.choice(CELLS))
                         for _ in range(r.randint(1, 3))]
                atts.append(sheet(clip, cells, dur, r.choice(NAMES), video, card))
            else:
                atts.append(none(r.choice(NAMES)))
        A(atts)
    return cases


OUT_LLVM = ('impl Bytes for sol::pruv_owned::PruvOwned<u8> { fn bytes(&self) -> &[u8] { self.as_slice() } }\n'
            'impl Codes for sol::pruv_owned::PruvOwned<i64> { fn codes(&self) -> &[i64] { self.as_slice() } }')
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
        extra, err = g.build_llvm_objects(sol['ll'], 'clipnotice', str(out))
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
    print(f'judge: {len(cases)} cases, {len(kd)} where the spec column differs from the TS')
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
    ('stamp_round', '    tenths = (ms + 50) / 100;', '    tenths = (ms + 49) / 100;'),
    ('stamp_clamp', '  if ms > 0 {\n    tenths', '  if ms > 50 {\n    tenths'),
    ('stamp_min', 'tenths / 600);', 'tenths / 601);'),
    ('stamp_pad', 'rest / 10, 2);', 'rest / 10, 1);'),
    ('stamp_tenth', '48 + rest % 10);', '49 + rest % 10);'),
    ('stamp_colon', 'string_push_char(move out, 58);', 'string_push_char(move out, 46);'),
    ('pow2_base', 'v = v * 2 % 1000;', 'v = v * 2 % 1024;'),
    ('below_exp', 'pow2_mod(52 - e)', 'pow2_mod(51 - e)'),
    ('below_exact', '  if rem == 0 {\n    return 0;', '  if rem == 0 {\n    return 1;'),
    ('below_half', '  if rem < 500 {', '  if rem < 250 {'),
    ('below_up', '      t = t * 2;\n      e = e + 1;', '      t = t * 2;\n      e = e + 2;'),
    ('sec_half', 'if r > 50 ||', 'if r >= 50 ||'),
    ('sec_tie', 'below(d) != 1)', 'below(d) == 2)'),
    ('sec_neg', '    out = string_push_char(move out, 45);\n', ''),
    ('sec_abs', '    d = -ms;', '    d = ms;'),
    ('find_eq', '    if string_eq(', '    if !string_eq('),
    ('find_none', '      return g;', '      return len(heads);'),
    ('skip_empty', 'if len(vec_get::<String>(clip_id, i)) > 0 {', 'if len(vec_get::<String>(clip_id, i)) >= 0 {'),
    ('sheet_mark', '      if is_scene[i] != 1 {', '      if is_scene[i] == 2 {'),
    ('keep_all', 'if g >= 0 && (is_scene[k] != 1) == sheets[g] {', 'if g >= 0 {'),
    ('key_ties', '  return sort_key[a] > sort_key[b];', '  return sort_key[a] >= sort_key[b];'),
    ('group_rev', '    return x > y;', '    return x < y;'),
    ('merge_right', '!sorts_after(group, sort_key, vec_get::<i64>(src, i), vec_get::<i64>(src, j))',
     'sorts_after(group, sort_key, vec_get::<i64>(src, j), vec_get::<i64>(src, i))'),
    ('flag_sheet', '        out = vec_push::<i64>(move out, 1);', '        out = vec_push::<i64>(move out, 0);'),
    ('no_sep', '        out = vec_push::<i64>(move out, -1);\n', ''),
    ('line_space', '  out = string_push_char(move out, 32);\n  out = string_push_str(move out, name);',
     '  out = string_push_char(move out, 95);\n  out = string_push_str(move out, name);'),
    # always-empty results
    ('stamp_empty', '  out = string_push_char(move out, 48 + rest % 10);\n  return move out;',
     '  out = string_push_char(move out, 48 + rest % 10);\n  return string_new();'),
    ('sec_empty', '  out = string_push_char(move out, 48 + n % 10);\n  return move out;',
     '  out = string_push_char(move out, 48 + n % 10);\n  return string_new();'),
    ('line_empty', '  out = string_push_str(move out, kind_text);\n  return move out;',
     '  out = string_push_str(move out, kind_text);\n  return string_new();'),
    ('order_empty', '    q = q + 1;\n  }\n  return move out;', '    q = q + 1;\n  }\n  return vec_new::<i64>();'),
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
