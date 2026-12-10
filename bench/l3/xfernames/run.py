"""LMAP-AD runner: generated cases (boundaries + random) judged by Node on the Lair sources at 657ef63e, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a small perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '657ef63e'
LAIR_FILES = ['src/backend/transfer/folder.ts', 'src/backend/requests/common.ts', 'src/backend/requests/ai-result.ts',
              'src/documents/sheets.ts', 'src/remote/phone-contract.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=2000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,200000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help='a dir that already holds LAIR_FILES at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
FLAGS = ['--manifest', str(HERE / 'pruv.json')]


# ---------------------------------------------------------------- cases
def lair_copy():
    """The five source files as of LAIR_COMMIT, read with git show (the judge cuts the pieces out of them)."""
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


def check_cuts(lair):
    """LMAP-O form: every line the judge runs is a line of the Lair copy, and each piece is a run of consecutive lines."""
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), '-', '--print-cuts'], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    files = [(lair / f).read_text().split('\n') for f in LAIR_FILES]
    cuts = json.loads(p.stdout)
    for piece in cuts:
        lines = piece.split('\n')
        hit = any(src[i:i + len(lines)] == lines for src in files for i in range(len(src)))
        assert hit, f'judge piece is not a run of Lair lines: {lines[0]}'
    return len(cuts), sum(len(x.split('\n')) for x in cuts)


def u(s):
    """UTF-16 code units of a Python string; ints pass through (lone surrogates, `[u16]` pieces only)."""
    out = []
    for part in (s if isinstance(s, list) else [s]):
        if isinstance(part, int):
            out.append(part)
        else:
            b = part.encode('utf-16-le', 'surrogatepass')
            out += [b[i] | b[i + 1] << 8 for i in range(0, len(b), 2)]
    return out


HI, LO = 0xD83D, 0xDE00          # one emoji pair
SURR = [0xD800, 0xDBFF, 0xDC00, 0xDFFF, 0xD7FF, 0xE000, HI, LO]
JS_SPACE = ['\t', '\n', '\x0b', '\x0c', '\r', ' ', '\xa0', '\u1680', '\u2000', '\u2005', '\u200a', '\u2028', '\u2029',
            '\u202f', '\u205f', '\u3000', '\ufeff']
NOT_SPACE = ['\x85', '\u200b', '\x08', '\x0e', '\x1c', '\x1f', '\u180e', '_']
BAD = list('<>:"|?*\\/') + ['\x00', '\x01', '\x1f', '\x7f']
RESERVED = ['con', 'prn', 'aux', 'nul'] + [f'{w}{d}' for w in ('com', 'lpt') for d in range(1, 10)]
RES_NEAR = ['com0', 'lpt0', 'com10', 'co', 'cons', 'xcon', 'com', 'lpt', 'com¹', 'ſon', 'nİl', 'ｃon', 'c\u212aon', 'K']
CHARS = ['a', 'Z', '.', ' ', '/', '\\', '..', '한', '😀', 'é', '\t', '\u3000', ':', '_', '-', '1'] + BAD[:6]


def mixcase(r, s):
    return ''.join(ch.upper() if r.random() < 0.5 else ch for ch in s)


def rnd_text(r, alphabet, lo, hi):
    return ''.join(r.choice(alphabet) for _ in range(r.randint(lo, hi)))


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    paths = ['', '/', 'a', '.', '..', '...', 'a/b', 'a//b', '/a', 'a/', 'a/./b', 'a/../b', './a', '../a', 'a/..', 'a/.',
             '.a', 'a.', '..a', 'a..', 'a\x00b', '\x00', 'a\\b', '한/😀', 'a/b/c/d', ' ', ' /a', 'a/ ']
    for p in paths:
        cases.append({'p': 'P', 'u': u(p)})
    targets = ['', '/', '/a', 'a', '.', '..', '../a', 'a/..', 'a/../..', '../..', 'a/b/../../..', './../a', '..//..', 'a/./..',
               'C:', 'c:/x', 'C:x', 'z:', '1:', ':a', '\\a', '\\\\srv', 'a\\..\\..', 'a\x00', '한/../..', 'a/', '//a',
               'x/../../y', '...', '.../..']
    dirs = ['', 'a', 'a/b', 'a/b/c', '/', 'a/', '.', '..', 'a//b']
    for t in targets:
        for d in dirs:
            for w in (False, True):
                cases.append({'p': 'L', 'd': u(d), 'u': u(t), 'w': w})
    names = ['', '.', '..', '...', 'a', 'a.', 'a ', ' a', 'a. ', 'a .', '.a', 'a.b', 'a..b', ' ', '. ', ' .', '사진', '😀',
             'name', 'é.', 'a/b', '/', '\\', '\x00', '\x00\x00', 'a\x01b', '\x1f', '\x7f', '..a', 'a..', '/..', './.', '_']
    for ch in BAD + [' ', '.', '\t', 'é', '한', '😀', '\u3000', '_', '#', '%']:
        names += [ch, f'a{ch}b', f'ab{ch}', f'{ch}ab', f'{ch}{ch}']
    for w in RESERVED + RES_NEAR:
        for form in ['{}', '{}.txt', '{}.', '{}.a.b', '{}x', '{} ', 'a{}', '{}..', '.{}']:
            names += [form.format(w), form.format(w.upper()), form.format(mixcase(r, w))]
    for n in names:
        cases.append({'p': 'B', 'u': u(n)})
        cases.append({'p': 'R', 'u': u(n), 'win': True})
        cases.append({'p': 'R', 'u': u(n), 'win': False})
    comp = ['', '.', '..', '...', '. .', ' . ', 'a..b', 'a...b', '..a..', 'a. .b', ' a ', '\u3000a\ufeff', '\x85a\x85',
            '\u200ba\u200b', 'a\u2028', 'Mac:Book', 'a/b\\c', '..//..', 'x' * 63, 'x' * 64, 'x' * 65, 'x' * 63 + ' y',
            '😀' * 63, '😀' * 64, '😀' * 65, 'a' * 63 + '😀b', ' ' * 70 + 'a', 'a' + ' ' * 70 + 'b', 'é' * 64 + ' ',
            '\x7f\x7fa', 'a\x00.\x00.b', '.\x01.']
    for s in comp + JS_SPACE + NOT_SPACE:
        cases.append({'p': 'N', 'u': u(s)})
    for sp in JS_SPACE + NOT_SPACE:
        cases.append({'p': 'N', 'u': u(f'{sp}a{sp}b{sp}')})
        cases.append({'p': 'T', 'u': u(f'{sp}a{sp}b{sp}'), 'max': None})
        cases.append({'p': 'T', 'u': u(f'{sp}ab{sp}cd{sp}'), 'max': 3})
    titles = ['', ' ', 'a', 'ab cd', 'a b c d e f g h', 'word ' * 20, 'x' * 47, 'x' * 48, 'x' * 49, 'x' * 47 + '😀',
              'x' * 46 + '😀y', 'x' * 48 + ' y', 'x' * 24 + ' ' + 'y' * 30, 'x' * 23 + ' ' + 'y' * 30,
              'x' * 25 + ' ' + 'y' * 30, '😀' * 30, ' 😀 ' * 20, '한 글 ' * 20, 'a\t\n b', 'ab ' * 16 + 'c']
    for t in titles:
        cases.append({'p': 'T', 'u': u(t), 'max': None})
        for mx in [0, 1, 2, 3, 4, 5, 6, 7, 10, 47, 48, 49, 100]:
            cases.append({'p': 'T', 'u': u(t), 'max': mx})
    for _ in range(args.random):
        t = rnd_text(r, ['a', 'b', ' ', '  ', '\t', '😀', '한', '\u3000', 'é', '\ufeff', '\x85'], 0, 40)
        cases.append({'p': 'T', 'u': u(t), 'max': r.choice([None, r.randint(0, 30)])})
        cases.append({'p': 'N', 'u': u(rnd_text(r, CHARS + JS_SPACE[:6] + ['..', '...'], 0, 80))})
        n = rnd_text(r, CHARS + ['con', 'LPT1', 'aux.', '.'], 0, 8)
        cases.append({'p': 'B', 'u': u(n)})
        cases.append({'p': 'R', 'u': u(n), 'win': r.random() < 0.5})
        cases.append({'p': 'P', 'u': u(rnd_text(r, ['a', '/', '.', '..', '\x00', '한'], 0, 8))})
        cases.append({'p': 'L', 'd': u(rnd_text(r, ['a', '/', '..'], 0, 4)), 'u': u(rnd_text(r, ['a', '/', '.', '..', '\\', 'C:'], 0, 8)),
                      'w': r.random() < 0.5})
        cases.append({'p': 'V', 'u': u(rnd_text(r, ['a', '.', '/', '\\', '표', '😀', 'x.csv', '..'], 0, 6))})
    # alignOffset / clipChars / utf8ByteLength: UTF-16 units with lone and paired surrogates
    texts = [[], u('a'), u('ab'), [HI, LO], u(['a', HI, LO, 'b']), [HI], [LO], [HI, HI], [LO, HI, LO], [0xDBFF, 0xE000],
             [0xD800, 0xDC00, 0xD800], [0xD7FF, 0xDC00], u('한글😀x'), [0x7F, 0x80, 0x7FF, 0x800, 0xFFFF], [LO, LO, HI]]
    for t in texts:
        for k in range(-2, len(t) + 3):
            cases.append({'p': 'A', 'u': t, 'off': k})
            if k >= 0:
                cases.append({'p': 'C', 'u': t, 'n': k})
        cases.append({'p': 'U', 'u': t})
    for k in [10000, 2 ** 40]:
        cases.append({'p': 'A', 'u': u('abc'), 'off': k})
        cases.append({'p': 'C', 'u': u('abc'), 'n': k})
    for _ in range(args.random):
        n = r.randint(0, 16)
        t = [r.choice([97, 0x4E00, 0x7F, 0x80, 0x7FF, 0x800] + SURR) for _ in range(n)]
        cases.append({'p': 'A', 'u': t, 'off': r.randint(-1, n + 1)})
        cases.append({'p': 'C', 'u': t, 'n': r.randint(0, n + 1)})
        cases.append({'p': 'U', 'u': t})
    # colLetters: around every power of 26, the bound of a sheet (16384) and a large value
    cols = [-5, -1, 0, 1, 2, 25, 26, 27, 51, 52, 53, 701, 702, 703, 704, 16384, 18277, 18278, 18279, 475254, 475255,
            12356630, 12356631, 999999999999, 1000000000000]
    cols += [r.randint(1, 20000) for _ in range(200)]
    for col in cols:
        cases.append({'p': 'K', 'col': col})
    csv = ['', '.', '..', 'a', 'a.', '.a', 'a.b', 'a.b.c', 'a..', 'dir/a.csv', 'dir\\a.xlsx', 'dir/', 'dir/.', 'dir/.csv',
           'a/b\\c.d', '/', '\\', 'a.b/c', 'a.b/', '표.csv', '😀.😀', 'é.é', 'x/y/z.tar.gz', '...csv', 'a. ', 'a.\n']
    for s in csv:
        cases.append({'p': 'V', 'u': u(s)})
    return cases


def hexu(units):
    return ''.join(f'{x:04x}' for x in units)


def harness_line(cs):
    p = cs['p']
    if p == 'L':
        return f"L {1 if cs['w'] else 0} {hexu(cs['d'])} {hexu(cs['u'])}"
    if p == 'R':
        return f"R {1 if cs['win'] else 0} {hexu(cs['u'])}"
    if p == 'T':
        return f"T {'d' if cs['max'] is None else cs['max']} {hexu(cs['u'])}"
    if p == 'A':
        return f"A {cs['off']} {hexu(cs['u'])}"
    if p == 'C':
        return f"C {cs['n']} {hexu(cs['u'])}"
    if p == 'K':
        return f"K {cs['col']}"
    return f"{p} {hexu(cs['u'])}"


OUTIMPL = ('impl Out for sol::pruv_owned::PruvText '
           '{ fn text(self) -> String { String::from_utf8(self.as_slice().to_vec()).unwrap() } }')


def build(backend, src, tag):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, FLAGS)
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, err = g.build_llvm_objects(built['ll'], 'xfernames', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'xfernames.rs'))
                       .replace('@OUTIMPL@', OUTIMPL if built['ll'] else ''))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    pieces, lines = check_cuts(lair)
    print(f'judge: {pieces} pieces, {lines} lines, each a run of lines of the Lair copy at {LAIR_COMMIT}')
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.splitlines()
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.splitlines()
    diffs = []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('|')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != e:
                diffs.append((lane, cs['p'], json.dumps(cs)[:160], e, res[lane]))
    return diffs, None


def run_cases(cases, expect):
    failed = False
    by_piece = {}
    for cs in cases:
        by_piece[cs['p']] = by_piece.get(cs['p'], 0) + 1
    for _, backend in c.PAIRS:
        exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
        if err:
            codes = [e.get('code') for e in err] if isinstance(err, list) else []
            if backend == 'llvm' and codes and all(x == 'codegen/unsupported_type' for x in codes):
                print(f'rs/llvm: wait ({len(codes)} x codegen/unsupported_type: {[e.get("message", "")[:80] for e in err][:3]})')
                continue
            print(f'rs/{backend}: compile/verify failed:'); failed = True
            for e in (err if isinstance(err, list) else [err]):
                print('  ', json.dumps(e)[:400] if not isinstance(e, dict) else
                      f"{e.get('line')} {e.get('code')} {e.get('message', '')[:110]} {json.dumps(e.get('counterexample', {}))[:240]}")
            continue
        diffs, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for d in diffs:
            by[f'{d[0]}:{d[1]}'] = by.get(f'{d[0]}:{d[1]}', 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {by_piece}, {len(diffs)} unexplained differences {by}; known differences: none')
        for d in diffs[:12]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
# (name, [(old, new, count)]): every occurrence of `old` is replaced; `count` pins how many there are.
MUTANTS = [
    ('entry_dotdot_ok', [('(len == 2 && path[start] == 46 && path[start + 1] == 46)', 'false', 1)]),
    ('link_no_drive', [('target[1] == 58 &&', 'target[1] == 59 &&', 1)]),
    ('link_dir_depth_0', [('    depth = 1;\n', '    depth = 0;\n', 1)]),
    ('link_pop_below_ok', [('        if depth == 0 {\n          return false;', '        if depth < 0 {\n          return false;', 1)]),
    ('reserved_com0', [('&& w[3] >= 49 && w[3] <= 57', '&& w[3] >= 48 && w[3] <= 57', 1)]),
    ('badwin_no_backslash', [('c == 42 || c == 92 {', 'c == 42 {', 1)]),
    ('badwin_last_dot', [('if c == 46 && dot == n {', 'if c == 46 {', 1)]),
    ('root_keep_trailing', [('  if win {\n    out = string_truncate(move out, keep);', '  if false {\n    out = string_truncate(move out, keep);', 1)]),
    ('root_win_no_colon', [('v == 62 || v == 58 || v == 34 || v == 124 || v == 63 || v == 42));', 'v == 62 || v == 34 || v == 124 || v == 63 || v == 42));', 1)]),
    ('space_no_feff', [(' || c == 12288 || c == 65279;', ' || c == 12288;', 1)]),
    ('computer_max_63', [('COMPUTER_NAME_MAX: i64 = 64;', 'COMPUTER_NAME_MAX: i64 = 63;', 1)]),
    ('computer_no_dot_fold', [('(v == 46 && last == 46)', '(v == 46 && last == 47)', 1)]),
    ('title_half_ge', [('if 2 * space > max {', 'if 2 * space >= max {', 1)]),
    ('title_no_pair_cut', [('if v >= 65536 { units = units + 2; } else { units = units + 1; }', 'units = units + 1;', 1)]),
    ('title_default_47', [('TITLE_MAX: i64 = 48;', 'TITLE_MAX: i64 = 47;', 1)]),
    ('align_no_high_check', [('  if offset > 0 && offset < len(text) && low(text[offset]) && high(text[offset - 1]) {',
                              '  if offset > 0 && offset < len(text) && low(text[offset]) {', 1)]),
    ('clip_no_high', [('  if chars > 0 && high(text[chars - 1]) {\n    return subview', '  if false {\n    return subview', 1)]),
    ('col_off_by_one', [('65 + (n - 1) % 26', '64 + n % 26', 1)]),
    ('csv_keep_dot_end', [('      if j + 1 < n {\n        end = j;', '      if j < n {\n        end = j;', 1)]),
    ('utf8_pair_3', [('      bytes = bytes + 4;', '      bytes = bytes + 3;', 1)]),
]


def run_mutants(cases, expect):
    global FLAGS
    src = (HERE / 'root.pruv').read_text()
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    (mdir / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    results = []
    for name, edits in MUTANTS:
        m = src
        for old, new, count in edits:
            assert m.count(old) == count, (name, old, m.count(old))
            m = m.replace(old, new)
        (mdir / 'root.pruv').write_text(m)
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
            status = 'detected (runner failed)' if rerr else f'detected ({len(res)} cases)' if res else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {json.dumps(err)[:500]}'); continue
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
                ok = 'same' if j['check'] == h['check'] else 'CHECK DIFFERS'
                print(f"  {lane[:-5]:<8} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} {ok}")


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
