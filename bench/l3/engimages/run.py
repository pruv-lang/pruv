"""LMAP-EI runner: generated cases (boundaries + random) judged by Node on the Lair source at 654d6c67
(src/backend/engine-images.ts l8-104 with a stub for imports, texts and file reads), hand Rust and Pruv compared on
rs/rust and rs/llvm (the limit fields, takes_image / skips_ocr / image_mime, acpImageBlocks through the host loop of
harness.rs over acp_step / acp_after_read, acp_pick, attachment_notice); mutants of root.pruv; a structure check; perf
smoke cells against hand (takes_image on 100,000 names; acp_pick 1,000 / 100,000 calls over 12 attachments;
attachment_notice 10,000 calls over 8 attachments).
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '654d6c67'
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
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/engimages.rs'

# The judged lines at LAIR_COMMIT per file: (line count, [(first line, last line, sha256 prefix of the lines joined by
# '\n' plus a final '\n', the first line's start)]). Each range is asserted by number, text and hash.
SOURCES = {
    'src/backend/engine-images.ts': (105, [
        (8, 104, 'ab286f029397bae0', 'export interface EngineImageInput {'),
    ]),
}

# l1-6 (imports of node:fs/promises, node:path, ../shared/*, ./clip-notice) are not copied: this stub (not Lair lines)
# gives the real posix extname, the types, marker texts for engineText (harness.rs passes the same), clipNotice as the
# case's clips text, and a fake `open` / `Buffer` that carry byte counts: path `fake:<index>:<stat>:<avail>`, avail -1
# throws on open, reads give at most 1 MiB per call; a block's data is `<index>:<bytes>`.
STUB = '''import { extname } from 'node:path';
type FileHandle = any;
type Attachment = any;
type EngineId = string;
type InstructionLanguage = string;
const ENGINE_TEXT = { attachments: 0 };
const engineText = (_t: unknown, _l: string) => ({ notice: 'Attached: ', noticeAi: 'AI 첨부: ' });
const clipNotice = (_a: unknown, _l: string): string => (globalThis as any).__clips;
let cur = -1;
const open = async (path: string, _flags: string) => {
  const [, i, stat, avail] = path.split(':').map(Number);
  if (avail < 0) throw new Error('open failed');
  cur = i;
  return {
    stat: async () => ({ size: stat }),
    read: async (_b: unknown, _o: number, length: number, position: number) =>
      ({ bytesRead: Math.max(0, Math.min(length, 1048576, avail - position)) }),
    close: async () => undefined,
  };
};
const Buffer = {
  alloc: (n: number) => {
    const i = cur;
    return { length: n, subarray: (a: number, b: number) => ({ toString: () => `${i}:${b - a}` }) };
  },
};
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


ENGINES = list(range(-1, 10))
MB = {1: 3700000, 2: 20971520, 3: 9999999, 4: 20971520, 5: 5000000, 6: 5000000}
CAP = {1: 15000000, 4: 20971520, 5: 20000000, 6: 20000000}
NAMES = ['a.png', 'a.PNG', 'x.JpEg', 'b.jpeg', 'c.webp', 'd.gif', 'e.GIF', 'f.WebP', 'g.JPG', '.png', '..png', '...png',
         'a..png', 'a.', '..', '.', 'dir/.png', 'a.png/', 'a.png//', 'a/b.PNG', '.hidden.gif', 'noext', '장면 1.png',
         '😀.jpg', 'a.png.txt', 'a.txt.png', 'a.pn', 'a.pngg', '.jpeg', 'x/y/', '/', '', 'a b.jpg', 'a.ｐng', 'İ.png',
         'a.\u212apng', 'a.pnG ', '/.gif', 'a/.', 'a.jpeg/', 'abc/.gif.png', 'a/..', 'a/..png', 'x.jpe', 'x.jpegg',
         'x.bmp', 'x.svg', 'x.tiff', 'IMG_0001.HEIC', 'a\\b.png', 'c:\\x.gif', 'q.WEBP', 'q.webp.', 'name.Jpeg', '.gif.']
TEXTS = ['', 'a', 'a"b', 'back\\slash', 'nl\nx', 'tab\tx', '\b\f\r', '\x00\x01\x1f', '\x7f', '장면 1.png', '😀',
         '/Users/u/Library/Application Support/Lair/att/f.png', 'C:\\Users\\u\\x.png', '"\\"', '</script>', 'é\u2028\u2029']


def gen_cases():
    r = random.Random(args.seed)
    cases = []

    def P(e, files):
        cases.append(' '.join(['P', str(e), str(len(files))] + [x for f in files for x in (fx(f[0]),) + tuple(map(str, f[1:]))]))

    def Q(e, files):
        cases.append(' '.join(['Q', str(e), str(len(files))] + [x for f in files for x in (fx(f[0]), str(f[1]))]))

    def N(clips, atts):
        cases.append(' '.join(['N', fx(clips), str(len(atts))] + [x for a in atts for x in (fx(a[0]), fx(a[1]), str(a[2]), str(a[3]))]))

    for e in ENGINES:
        cases.append(f'F {e}')
        for name in NAMES:
            cases.append(f'I {e} {fx(name)}')
    for _ in range(args.random):
        stem = r.choice(['a', '장면', '.x', '', 'dir/b', 'a.b', '..'])
        ext = r.choice(['.png', '.jpg', '.jpeg', '.webp', '.gif', '.txt', '', '.', '.PnG', '.JPEG', '.Gif', '.WEBp', '/'])
        cases.append(f'I {r.choice(ENGINES)} {fx(stem + ext + r.choice(["", "", "", "/", ".png", "x"]))}')

    # acpImageBlocks: size edges per engine, copies and reads, count / total caps, read shrink / growth, open failures
    for e in ENGINES:
        mb = MB.get(e, 1000)
        for size in (0, 1, mb - 1, mb, mb + 1):
            P(e, [('a.png', size, -1, size, size)])
            P(e, [('a.png', size, size, 0, -1)])
            P(e, [('a.png', 10, size, 10, 10)])
            P(e, [('a.png', 10, -1, size, size)])
            P(e, [('a.png', 10, -1, size, size + 1)])
            P(e, [('a.png', 10, -1, size, max(size - 1, 0))])
            P(e, [('a.png', 10, -1, size, size + 10 ** 7)])
            Q(e, [('a.png', size), ('b.gif', size), ('c.webp', 1)])
        P(e, [('a.png', 5, -1, 5, -1), ('b.png', 6, -1, 6, 6)])
        P(e, [('a.txt', 5, 5, 5, 5), ('b.jpg', 6, -1, 6, 6), ('c.gif', 7, 7, 0, 0)])
        P(e, [('%d.png' % i, 100 + i, -1 if i % 2 else 100 + i, 100 + i, 100 + i) for i in range(14)])
        Q(e, [('%d.png' % i, 100 + i) for i in range(14)])
        Q(e, [('%d.txt' % i, 1) for i in range(12)] + [('x.png', 1)])
        if e in CAP:
            cap = CAP[e]
            third = min(MB[e], cap // 3)
            for extra in (-1, 0, 1):
                k = cap // third
                left = cap - k * third + extra
                files = [('%d.png' % i, third) for i in range(k)] + [('last.png', max(left, 0)), ('tiny.jpg', 1)]
                Q(e, files)
                P(e, [(f[0], f[1], -1, f[1], f[1]) for f in files])
                P(e, [(f[0], f[1], f[1], 0, 0) for f in files])
                # the pre-read check uses the record size, the post-read check the bytes read
                P(e, [(f[0], 1, -1, f[1], f[1]) for f in files])
    for _ in range(args.random):
        e = r.choice(ENGINES)
        mb = MB.get(e, 10 ** 6)
        files = []
        for _ in range(r.randint(0, 14)):
            name = r.choice(NAMES[:12] + ['a.png', 'b.jpg', 'c.webp', 'd.gif', 'e.txt'])
            size = r.choice([0, 1, r.randint(0, mb), mb - 1, mb, mb + 1, r.randint(0, 3 * mb), r.randint(0, 2 ** 40)])
            copy = -1 if r.random() < 0.6 else r.choice([size, r.randint(0, mb + 1), mb, mb + 1])
            stat = r.choice([size, size, max(size - 1, 0), size + 1, mb, mb + 1, r.randint(0, mb)])
            avail = r.choice([-1, stat, stat, max(stat - 1, 0), stat + 1, stat + r.randint(1, 2 * mb), 0])
            files.append((name, size, copy, stat, avail))
        P(e, files)
        Q(e, [(f[0], f[1]) for f in files])

    # attachmentNotice: empty, one group, both groups, interleaved, escapes, clips
    N('', [])
    N('clip text', [])
    N('', [('a.png', '/p/a.png', 0, 0)])
    N('', [('a.png', '/p/a.png', 1, 1)])
    N('clips\nline 2', [('a.png', '/p/a.png', 0, 1), ('b', 'q', 1, 0), ('c', 'r', 0, 1), ('d', 's', 1, 0)])
    for t in TEXTS:
        N(t, [(t, t, 0, 0), (t, t, 1, 1)])
    N(''.join(chr(i) for i in range(32)), [(''.join(chr(i) for i in range(1, 128)), ''.join(chr(i) for i in range(32)), 1, 0)])
    for _ in range(args.random):
        atts = [(r.choice(TEXTS + NAMES), r.choice(TEXTS), r.randint(0, 1), int(r.random() < 0.35)) for _ in range(r.randint(0, 10))]
        N(r.choice(['', '', 'H 1.0 2\n0:01.2 f.png k:scene', r.choice(TEXTS)]), atts)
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
        extra, err = g.build_llvm_objects(sol['ll'], 'engimages', str(out))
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


MUTANTS = [
    ('mb_claude', '    return 3700000;', '    return 3700001;'),
    ('mb_kiro', '    return 9999999;', '    return 10000000;'),
    ('total_cap', '    return 15000000;', '    return 15000001;'),
    ('count_eq', 'if cap >= 0 && count >= cap {', 'if cap >= 0 && count > cap {'),
    ('size_eq', 'if mime == 0 || length > max_bytes(engine) {', 'if mime == 0 || length >= max_bytes(engine) {'),
    ('total_eq', 'if cap_total >= 0 && total + length > cap_total {', 'if cap_total >= 0 && total + length >= cap_total {'),
    ('read_size', 'if read > size || read > limit {', 'if read > limit {'),
    ('read_total', 'if cap_total >= 0 && total + read > cap_total {', 'if cap_total >= 0 && total + size > cap_total {'),
    ('narrow', 'if m >= 3 && !wide_types(engine) {', 'if m >= 4 && !wide_types(engine) {'),
    ('jpeg_mime', '".jpeg") {\n      return 2;', '".jpeg") {\n      return 1;'),
    ('gif_mime', '      return 4;', '      return 3;'),
    ('lower_off', '    return b + 32;', '    return b;'),
    ('dotfile', 'pre_dot == 1 && start_dot == end - 1 && ', 'pre_dot == 1 && '),
    ('lead_dot', 'pre_dot == 0 || ', ''),
    ('slash_trail', '      if !matched_slash {', '      if true {'),
    ('pick_total', '      total = total + sizes[i];', '      total = total + 0;'),
    ('esc_bslash', 'b == 34 || b == 92 || b < 32', 'b == 34 || b < 32'),
    ('esc_hex', 'hex_digit(b % 16)', 'hex_digit(b / 16)'),
    ('esc_nl', 'string_push_char(move o, 110);', 'string_push_char(move o, 116);'),
    ('group_flip', 'if (ai[i] != 0) == (group == 1) {', 'if (ai[i] != 0) != (group == 1) {'),
    ('mode_flip', 'if modes[i] == 1 {', 'if modes[i] == 0 {'),
    ('comma', 'o = string_push_char(move o, 44);', 'o = string_push_char(move o, 59);'),
    ('clips_sep', 'move out, "\\n\\n")', 'move out, "\\n")'),
    ('clips_empty', 'if len(clips) > 0 {', 'if len(clips) >= 0 {'),
    ('group_order', 'ai, 0, notice);', 'ai, 1, notice);'),
    ('sure_vision', 'return engine == 1 || engine == 2;', 'return engine == 1;'),
    ('takes_gt', 'return image_mime(engine, name) != 0;', 'return image_mime(engine, name) > 1;'),
    # always-empty / always-skip results
    ('notice_empty', '    out = string_push_str(move out, clips);\n  }\n  return move out;',
     '    out = string_push_str(move out, clips);\n  }\n  return string_new();'),
    ('pick_empty', '    i = i + 1;\n  }\n  return move out;', '    i = i + 1;\n  }\n  return vec_new::<i64>();'),
    ('mime_none', '  return m;\n}', '  return 0;\n}'),
    ('after_skip', '    return 0;\n  }\n  return 1;\n}', '    return 0;\n  }\n  return 0;\n}'),
    ('step_skip', '  return mime;\n}', '  return -1;\n}'),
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
