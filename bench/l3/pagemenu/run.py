"""LMAP-DS / LMAP-ZB runner: generated cases (boundaries + random) judged by Node on the Lair source at dc75b4738
(src/desktop/browser/page-menu.ts l12/l14/l16 constants, l24-25 humanBasisValid, l30-31 sameMenuLayout, l49 webUrl,
l56-64 pageMenuFacts, l67-80 pageMenuItems; src/shared/preview-tab.ts l255 PREVIEW_PAGE_MENU_ITEMS), hand Rust and Pruv
compared on rs/rust and rs/llvm (the spec column: KD-1); mutants of root.pruv; a structure check; perf smoke cells
against hand (selection_range M 1,000 / L 100,000-byte selections; link_kept / web_url M / L links; page_menu_facts M)
with allocations, peak heap and max RSS. LAIR_REPO names the Lair checkout (default ~/Projects/lair).
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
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
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/pagemenu.rs'

# The judged lines at LAIR_COMMIT per file: (line count, [(first line, last line, sha256 of the lines joined by '\n')]).
SOURCES = {
    'src/shared/preview-tab.ts': (358, [
        (255, 255, 'febc7af8dea060868eae4eac87866b41200ddffb02a85e7904b2fb7d1f1c8872'),
    ]),
    'src/desktop/browser/page-menu.ts': (102, [
        (12, 12, 'c5330819bcef44e0d3aad5f6aab6f86bdf9232f806422a7a8da7b67b75953f50'),
        (14, 14, 'd3dec3c884ea85296e25ea3ca75b27a852ea6ca0f782262aae94f129091de57d'),
        (16, 16, '3b36c66331ea40b82e57749f1821450f997c797b0b95f4e7fd2887462772ea68'),
        (24, 25, 'd5277e16bc5d1a316b6b2706ae1f176d896caf0079c5444b0cf84f20d4641492'),
        (30, 31, '04db87f27c01451d4e4914669b6552871baae837d00305d0caec3dbd4874bea0'),
        (49, 49, '2f1aeb20841cc73230bc1e82a2ea9737c31db1c7b9856237f9972e0691882813'),
        (56, 64, '408798db1388ed1ae9b63604321b94378925eedc6ae26cdf4d9361ca2fc09dc8'),
        (67, 80, '5160cb0d9c36a4be44cb2f97fdcaef080265fb5a0adeef6cb248326450c64daf'),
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
        for a, b, h in ranges:
            w = '\n'.join(lines[a - 1:b])
            assert hashlib.sha256(w.encode()).hexdigest() == h, (f, a, b)
            parts.append(w)
            count += b - a + 1
    print(f'source: {count} lines in {sum(len(r) for _, r in SOURCES.values())} ranges of {len(SOURCES)} files match '
          f'{LAIR_COMMIT} (number, sha256)')
    # page-menu.ts's electron / i18n / preview-tab type imports are not copied (they serve popupEditMenu and types)
    (dst / 'lair.ts').write_text('\n\n'.join(parts) + '\n\nexport { LINK_LIMIT, webUrl };\n')
    return dst


# ---------------------------------------------------------------- cases
def fx(s):
    """a text: `-` '', else the hex of its UTF-8 bytes (lone surrogates cannot occur: Lair texts come from JSON.parse
    of UTF-8 lines and Node decodes lone surrogate escapes into U+FFFD only through Buffer, see README)"""
    return s.encode('utf-8').hex() or '-'


# every JS `trim()` space (WhiteSpace + LineTerminator), plus near misses (U+0085 is Rust whitespace but not JS; U+180E
# left the set in ES2016; U+200B, U+2060, U+FEFE, U+3001, U+00A1, U+1681 are byte neighbours)
SPACES = ['\t', '\n', '\x0b', '\x0c', '\r', ' ', '\u00a0', '\u1680'] + [chr(x) for x in range(0x2000, 0x200b)] + \
         ['\u2028', '\u2029', '\u202f', '\u205f', '\u3000', '\ufeff']
NEAR = ['\u0085', '\u180e', '\u200b', '\u2060', '\ufefe', '\u3001', '\u00a1', '\u1681', '\u2027', '\u202a',
        '\u205e', '\u2081', '\u0008', '\x0e', '\x1f', '\x7f', '\x00']
CHARS = ['a', 'Z', '0', '-', '한', 'é', '😀', '𝄞', '\ufffd', '\u0800', '\uffff', '\U0010ffff', '\U00010000']
PREFIXES = ['http://', 'https://', 'HTTP://', 'HtTpS://', 'hTTp://x', 'https://example.com/a', 'http:/', 'https:/',
            'http:', 'https', 'http', 'htt', 'httpss://', 'ftp://', 'file:///a', 'about:blank', 'javascript:x',
            ' http://', 'http:\\\\', 'http//', 'https;//', 'ſhttp://', 'httpſ://', 'http\u017f://', 'HTTPſ://',
            'h\u0074tp://', 'ｈttp://', 'http：//', 'data:image/png;base64,AA', 'blob:https://a', '']
LIMIT, LINK = 10000, 4096


def flt(x):
    if x != x:
        return 'NaN'
    if x in (float('inf'), float('-inf')):
        return 'Infinity' if x > 0 else '-Infinity'
    return repr(x)


def gen_cases():
    r = random.Random(args.seed)
    cases = ['C']
    H = lambda *v: cases.append('H ' + ' '.join(str(x) for x in v))
    L = lambda ints, fa, fb: cases.append('L ' + ' '.join(str(x) for x in ints) + f' {flt(fa)} {flt(fb)}')
    W = lambda t: cases.append(f'W {fx(t)}')
    K = lambda t: cases.append(f'K {fx(t)}')
    S = lambda t: cases.append(f'S {fx(t)}')
    M = lambda link, src, img, sel, b, f, d: cases.append(f"M {fx(link)} {fx(src)} {'I' if img else 'X'} {fx(sel)} {b} {f} {d}")
    # humanBasisValid: each field equal / off by one, the 1000 ms edge, negative gaps, large ms times
    for present in (0, 1):
        for dd in (0, 1, -1):
            for dg in (0, 1, -1):
                for gap in (-5, 0, 1, 999, 1000, 1001, 5000):
                    for at in (0, 1733300000000, 9007199254735991):
                        H(present, 7 + dd, 3 + dg, at, 7, 3, at + gap)
    for _ in range(args.random // 6):
        at = r.choice([0, r.randint(0, 2 ** 45), 1733300000000])
        H(r.randint(0, 1), r.randint(0, 3), r.randint(0, 3), at, r.randint(0, 3), r.randint(0, 3), at + r.randint(-2000, 2000))
    # sameMenuLayout: each int field off, factors at / around 0.001, NaN, infinities, -0, tiny, large
    base = [10, 20, 800, 600]
    FACTORS = [(1.0, 1.0), (1.0, 1.001), (1.0, 1.0009999), (1.0, 1.0010001), (1.0, 0.999), (0.5, 0.501), (2.0, 2.001),
               (1.1, 1.101), (1.25, 1.249), (0.0, 0.001), (0.0, -0.001), (-0.0, 0.0), (0.001, 0.0), (1e-9, 0.0),
               (float('nan'), 1.0), (1.0, float('nan')), (float('nan'), float('nan')), (float('inf'), float('inf')),
               (float('inf'), 1.0), (float('-inf'), float('-inf')), (1e300, 1e300), (3.0, 3.0 + 0.001)]
    for fa, fb in FACTORS:
        L(base + base, fa, fb)
        L(base + base, fb, fa)
        for k in range(4):
            off = list(base)
            off[k] += 1
            L(base + off, fa, fb)
            L([-x for x in base] + [-x for x in base], fa, fb)
    for _ in range(args.random // 6):
        a = [r.randint(-3, 3) for _ in range(4)]
        b = [x if r.random() < 0.8 else r.randint(-3, 3) for x in a]
        fa = r.choice([1.0, 0.5, 2.0, 1.1, r.uniform(0.25, 5)])
        L(a + b, fa, fa + r.choice([0, 0.001, -0.001, r.uniform(-0.002, 0.002)]))
    # webUrl: prefixes alone, with tails, and every ASCII byte at each prefix position
    for p in PREFIXES:
        for tail in ('', 'a', 'example.com/한', '😀'):
            W(p + tail)
    for pos in range(8):
        for x in list(range(0, 128)) + [0xa0, 0x17f, 0x212a, 0x130, 0x131]:
            t = list('https://')
            t[pos] = chr(x)
            W(''.join(t))
            W(''.join(t[:7] if pos < 7 else t))
    # link_kept: unit lengths around LINK_LIMIT made of 1-, 2-, 3-byte and astral chars
    for ch in ('a', 'é', '한', '😀'):
        u = 2 if ch == '😀' else 1
        for units in (0, 1, LINK - 2, LINK - 1, LINK, LINK + 1, LINK + 2, 2 * LINK):
            K(ch * (units // u) + ('a' if units % u else ''))
            K('https://' + ch * max(0, (units - 8) // u))
    for k in range(LINK - 3, LINK + 3):
        K('a' * k + '😀')
        K('😀' + 'a' * k)
        K('한' * k)
    # selection: every space alone / leading / trailing / both / runs, near misses, all-space texts
    for sp in SPACES + NEAR:
        for t in (sp, sp + 'a', 'a' + sp, sp + 'a b' + sp, sp * 3 + '한' + sp * 2, sp + sp, '😀' + sp, sp + '😀' + sp + 'x'):
            S(t)
        S(sp + ''.join(SPACES))
    S('')
    S(''.join(SPACES) * 3)
    # selection: the cut at the unit limit with each char kind before / at it, with and without trims
    for ch in CHARS:
        u = 2 if ord(ch) > 0xffff else 1
        for pre in (LIMIT - 3, LIMIT - 2, LIMIT - 1, LIMIT):
            for lead in ('', '\n', ' \u3000'):
                S(lead + 'a' * pre + ch * 3 + ' x\n')
                S(lead + ch * (pre // u) + 'b' * (pre % u) + '😀z')
    S('a' * (LIMIT - 1) + ' ' + 'b')
    S('a' * (LIMIT - 1) + '\u3000' + 'b')
    S('a' * LIMIT + '\n')
    S('\n' + 'a' * (LIMIT + 1))
    # pageMenuItems via pageMenuFacts: every flag combination over link / image / selection kinds
    LINKS = ['', 'https://a', 'HTTP://b', 'mailto:x', 'a' * (LINK + 1), 'https://' + 'a' * (LINK - 8), 'javascript:x']
    SRCS = ['', 'https://img', 'data:image/png;base64,AA', 'blob:https://a']
    SELS = ['', ' \n', 'text', '\n선택\n']
    for link in LINKS:
        for src in SRCS:
            for img in (0, 1):
                for sel in SELS:
                    for b in (0, 1):
                        for f in (0, 1):
                            for d in (0, 1):
                                M(link, src, img, sel, b, f, d)
    # random texts of all the above
    pool = SPACES + NEAR + CHARS + ['word', '선택 글', '  ', 'http://', 'HTTPS://', 'ſ']
    rnd = lambda k: ''.join(r.choice(pool) for _ in range(r.randint(0, k)))
    for _ in range(args.random):
        kind = r.random()
        if kind < 0.25:
            W(rnd(4) if r.random() < 0.5 else r.choice(PREFIXES) + rnd(3))
        elif kind < 0.4:
            K(rnd(30))
        elif kind < 0.75:
            S(rnd(40))
        else:
            M(r.choice(LINKS + [rnd(5)]), r.choice(SRCS + [rnd(5)]), r.randint(0, 1), rnd(8), r.randint(0, 1),
              r.randint(0, 1), r.randint(0, 1))
    fixed = fixed_cases()
    print(f'cases: {len(cases)} generated, {len(fixed)} fixed')
    return cases + fixed


def fixed_cases():
    """GAPS LMAPWXWY-T1: inputs the random generator rarely makes. Lone surrogates stay host-side (a str is UTF-8)."""
    cases = []
    F = lambda link, src, media, sel: cases.append(f'F {fx(link)} {fx(src)} {fx(media)} {fx(sel)}')
    odd = [chr(x) for x in range(32)] + ['"', '\\', '\u2028', '\u2029', '\ufeff', '\u0085', '\u180e']
    base = ('https://a', 'https://img', 'image', 'text')
    F(*base)
    for k in range(4):
        for ch in odd:
            for t in (base[k] + ch, ch + base[k], ch):
                v = list(base)
                v[k] = t
                F(*v)
                cases.append({0: f'K {fx(t)}', 1: f'W {fx(t)}', 3: f'S {fx(t)}'}.get(k, f'F {fx(base[0])} {fx(base[1])} {fx(t)} -'))
        v = list(base)
        v[k] = ''
        F(*v)
    F('', '', '', '')
    for media in ('image', 'video', '', 'Image', 'image ', ' image', 'imag', 'images', 'audio', 'none'):
        for src in ('', 'https://img', 'data:image/png;base64,AA'):
            F('', src, media, '')
    for sel in (' ', ' \n\t ', ''.join(SPACES), '\u3000' * 5):
        F('', '', '', sel)
        cases.append(f'S {fx(sel)}')
    for units in (LINK, LINK + 1):
        for link in ('https://' + 'a' * (units - 10) + '😀', '😀' + 'a' * (units - 2), 'https://' + 'a' * (units - 9) + '😀'):
            F(link, link, 'image', '')
            cases.append(f'K {fx(link)}')
    F('', '', '', 'a' * (LIMIT - 1) + '😀')
    for fa, fb in ((float('nan'), float('nan')), (float('inf'), float('inf')), (float('-inf'), float('inf')),
                   (-0.0, 0.0), (0.0, -0.0), (-0.0, -0.0), (float('nan'), -0.0)):
        cases.append(f'L 0 0 0 0 0 0 0 0 {flt(fa)} {flt(fb)}')
    for now in (0, 1000, 1733300000000):
        cases.append(f'H 0 0 0 0 0 0 {now}')
    return cases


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
        extra, err = g.build_llvm_objects(sol['ll'], 'pagemenu', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND)))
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
        print('  KD-1', d[0][:60] + '..', d[1][-12:], d[2][-12:])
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
    ('text_limit', '  return 10000;', '  return 9999;'),
    ('basis_ms', '  return 1000;', '  return 1001;'),
    ('link_limit', '  return 4096;', '  return 4095;'),
    ('basis_present', '    None => { return false; }', '    None => { return true; }'),
    ('basis_gen', 'b.human_gen == human_gen && now - b.at', 'b.human_gen >= human_gen && now - b.at'),
    ('basis_edge', 'now - b.at <= human_basis_ms(); }', 'now - b.at < human_basis_ms(); }'),
    ('layout_h', '&& a.width == b.width && a.height == b.height && f64_abs', '&& a.width == b.width && f64_abs'),
    ('layout_eps', '<= 0.001;', '< 0.001;'),
    ('layout_abs', 'f64_abs(a.factor - b.factor) <= 0.001', 'a.factor - b.factor <= 0.001'),
    ('lower_z', '  if c >= 65 && c <= 90 {\n    return c + 32;', '  if c >= 65 && c <= 89 {\n    return c + 32;'),
    ('web_s', '  if lower(u8(value[4])) == 115 {', '  if value[4] == 115 {'),
    ('web_short', '  if n < 7 ||', '  if n < 8 ||'),
    ('web_slash', 'value[i + 1] == 47 && value[i + 2] == 47;', 'value[i + 1] == 47;'),
    ('width_astral', '  if c >= 240 {\n    return 2;', '  if c >= 240 {\n    return 1;'),
    ('link_fast', '  if n <= link_limit() {\n    return true;', '  if n < link_limit() {\n    return true;'),
    ('link_count', '    if units > link_limit() {', '    if units >= link_limit() {'),
    ('space_nbsp_tail', 's[e - 2] == 194 && c == 160', 's[e - 2] == 194 && c == 161'),
    ('space_three_tail', '  if e - a >= 3 && space_at(s, e - 3) == 3 {\n    return 3;', '  if e - a >= 3 && space_at(s, e - 3) == 3 {\n    return 0;'),
    ('space_feff', '(c == 239 && d == 187 && e == 191) {', '(c == 239 && d == 187 && e == 190) {'),
    ('trim_head', '    a = a + w;\n', '    a = a + 1;\n'),
    ('cut_ge', '    if units + u > menu_text_limit() {', '    if units + u >= menu_text_limit() {'),
    ('span_end', '  return Some(Span { start: a, end: i });', '  return Some(Span { start: a, end: e });'),
    ('items_web', '    if facts.link_web {\n      items = vec_push::<MenuItem>(move items, MenuItem::LinkNewTab);\n    }\n', ''),
    ('items_save', 'if facts.image && state.human_download {', 'if facts.image {'),
    ('items_copy', '  if facts.has_image {', '  if facts.image {'),
    ('items_fwd', 'items = vec_push::<MenuItem>(move items, MenuItem::Forward);', 'items = vec_push::<MenuItem>(move items, MenuItem::Back);'),
    # always-empty / always-none results: the contracts must not hold for them
    ('sel_none', '  if a == e {\n    return None;', '  if a <= e {\n    return None;'),
    ('link_never', '  if n <= link_limit() {\n    return true;', '  if n <= link_limit() {\n    return false;'),
    ('web_never', '  return i + 3 <= n && value[i] == 58 && value[i + 1] == 47 && value[i + 2] == 47;', '  return false;'),
    ('layout_never', '  return a.x == b.x && a.y == b.y && a.width == b.width && a.height == b.height && f64_abs(a.factor - b.factor) <= 0.001;', '  return false;'),
    # LMAP-ZB: the new shapes
    ('save_no_download', 'if facts.image && state.human_download {', 'if facts.image || state.human_download {'),
    ('web_unkept', 'link_web: link && web_url(link_url),', 'link_web: web_url(link_url),'),
    ('basis_gen_ignored', 'return b.doc == doc && b.human_gen == human_gen && now', 'return b.doc == doc && now'),
    ('facts_sel_none', 'selection: selection_range(selection_text) };', 'selection: None };'),
    ('image_media', 'string_eq(media_type, "image")', 'len(media_type) == 5'),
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
def memory(exe, cell, lane):
    """allocations and peak heap of one lane run, and the max RSS (KB) of that process"""
    p = subprocess.Popen([str(exe), 'mem', cell, lane], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    assert p.returncode == 0, (cell, lane, p.returncode)
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return {**json.loads(out), 'rss_kb': rss}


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
        print(f'\nrs/{backend} perf, smoke (median ns over {args.rounds} rounds; ratio = Pruv / hand; Pruv/hand allocs per '
              f'round, peak heap bytes, max RSS KB)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                name = lane[:-5]
                h = rows[(name + '_hand', n)]
                mp, mh = memory(exe, n, lane), memory(exe, n, name + '_hand')
                print(f"  {name:<5} cell={n:<2} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {mp['allocs']}/{mh['allocs']} "
                      f"heap {mp['peak_heap']}/{mh['peak_heap']} rss {mp['rss_kb']}/{mh['rss_kb']}"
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
