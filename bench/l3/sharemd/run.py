"""LMAP-BW runner: generated cases (boundaries + random) judged by Node on the Lair source at e148099a
(src/web/share.ts, the text side of the shared-chat page), hand Rust and Pruv compared on rs/rust and rs/llvm (every
entry runs on both); mutants of root.pruv; a structure check; perf cells (M/L) against hand.
Params are str; results Vec<String> / bool / [u8].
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
LAIR_COMMIT = 'e148099a'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--cells', default='M,L', help='perf cells: M (a 40-line reply / 1 line) and L (10,000 lines each)')
ap.add_argument('--lair-copy', help='a folder holding src/web/share.ts at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/sharemd.rs'

# ---------------------------------------------------------------- the lair copy
SRC = 'src/web/share.ts'
SRC_LINES, SRC_SHA = 234, 'ab9c53dd58102c67'
EL = (17, 22)        # el()
B64 = (30, 43)       # base64urlToBytes, base64ToBytes
INLINE = (77, 88)    # appendInline
BLOCKS = (90, 151)   # renderMarkdown
# a fake `document`: element nodes record tag / textContent / appended children, text nodes their text
DOC = '''const document = {
  createElement: (tag: string) => ({ tag, className: '', textContent: '', inline: undefined as string | undefined,
    children: [] as any[], append(...xs: any[]) { this.children.push(...xs); } }),
  createTextNode: (s: string) => ({ tag: '#text', textContent: s }),
} as any;
type HTMLElementTagNameMap = any;
type HTMLElement = any;
'''
# renderMarkdown's appendInline stand-in: the port's markdown_blocks returns the inline source, inline_spans splits it
STAND_IN = 'function appendInline(parent: HTMLElement, source: string): void { parent.inline = source; }\n'
BLOCKS_GLUE = 'export function judgeBlocks(s: string) { return renderMarkdown(s); }\n'
INLINE_GLUE = "export function judgeInline(s: string) { const p = document.createElement('div'); appendInline(p, s); return p; }\n"
B64_GLUE = ('export function judgeUrl(s: string) { return base64urlToBytes(s); }\n'
            'export function judgePlain(s: string) { return base64ToBytes(s); }\n')
# spec: KD-1, `\s` and `trim()` are ASCII 9..13 and 32 (atob's forgiving-base64 is ASCII already)
WS = r'\t\n\v\f\r '
TRIM = r".replace(/^[\t\n\v\f\r ]+|[\t\n\v\f\r ]+$/g, '')"


def ascii_ws(t):
    t = t.replace(r'[^)\s]', '[^)' + WS + ']').replace(r'\s', '[' + WS + ']')
    return t.replace('.trim()', TRIM)


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lines_of(src, a, b):
    return '\n'.join(src.split('\n')[a - 1:b]) + '\n'


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    src = source_text(SRC)
    assert len(src.split('\n')) == SRC_LINES + 1, len(src.split('\n'))
    h = hashlib.sha256(src.encode()).hexdigest()[:16]
    assert h == SRC_SHA, h
    el = lines_of(src, *EL)
    assert el.startswith('function el<') and lines_of(src, *BLOCKS).startswith('function renderMarkdown(')
    assert lines_of(src, *INLINE).startswith('function appendInline(') and lines_of(src, *B64).startswith('function base64urlToBytes(')
    files = {
        'blocks.ts': DOC + STAND_IN + el + lines_of(src, *BLOCKS) + BLOCKS_GLUE,
        'inline.ts': DOC + el + lines_of(src, *INLINE) + INLINE_GLUE,
        'b64.ts': lines_of(src, *B64) + B64_GLUE,
    }
    for name, text in files.items():
        (dst / name).write_text(text)
        (dst / ('spec.' + name)).write_text(ascii_ws(text) if name != 'b64.ts' else text)
    print(f'source: {LAIR_COMMIT} {SRC} {SRC_LINES} lines (sha256 {SRC_SHA}), lines '
          f'{EL[0]}-{EL[1]}, {B64[0]}-{B64[1]}, {INLINE[0]}-{INLINE[1]}, {BLOCKS[0]}-{BLOCKS[1]}')
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


USPACES = [' ', '﻿', ' ', ' ', '　', ' ', ' ', ' ', '\u0085', '​']
FENCES = ['```', '```rust', '  ```py  ', '```c++', '```c#', '```a.b-c_d', '``` ts', '```\t', '```ts x', '````', '``',
          '```é', '``` ', ' ```', '\v```\f', 'x```', '```rust ```', '```' + '　']
BLANKS = ['', ' ', '\t', '\v', '\f', '  \t ', ' ', '　', ' ', '﻿', '\u0085', '​']
TABLES = ['|a|b|', ' | x', '\t|', '|', ' |a', 'a|b', '||', '|---|---|']
HEADS = ['# a', '## b', '### c', '#### d', '###### f', '####### g', '#h', '# ', '#\ta', '#\va', '# a', '# a b',
         '# a ', '## **b** `c`', ' # a', '##  x  ', '#', '#  ']
ITEMS = ['- a', '* a', '1. a', '-a', '1) a', '+ a', '- ', '- a', '٣. a', '12. b', '0. c', '  - x', '\t* y', '1.a',
         '- a ', '-  b', '* **s** `c`', '- [l](u)', '1.\ta', '.  a', '-\t', '99999999999999999999. z']
PLAIN = ['a', 'Plain text', '한글 문장', '😀', 'x`y`', '[a](b)', '  lead', 'a b', '*', '-', '1.', '|']
ALL_LINES = FENCES + BLANKS + TABLES + HEADS + ITEMS + PLAIN
ENDS = ['\n', '\r\n', '\r', '\r\r\n', '\n\r']
IN_PIECES = ['`', '``', '`a`', '**', '**a**', '*', '***', '****', 'a', ' ', '[', ']', '(', ')', '[a](b)', '[a](b c)', '[](', '[a]',
             '](', '[a](b)c)', '\n', '😀', 'é', ' ', '\t', '\v', '[a]( )', 'x']
B64_PIECES = ['A', 'Q', 'z', '0', '+', '/', '-', '_', '=', ' ', '\t', '\n', '\v', '\f', '\r', 'é', ' ', '.']


def pick(r, pool, n):
    return ''.join(r.choice(pool) for _ in range(r.randint(0, n)))


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    add = lambda p, text: cases.append({'p': p, 'text': hx(text)})
    # B: each line alone and between context lines, every line end
    for l in ALL_LINES:
        add('B', l)
        for e in ENDS[:3]:
            for ctx in (('para', 'para'), ('- a', '- b'), ('1. a', '2. b'), ('```', '```'), ('', ''), ('|t|', '|u|')):
                add('B', ctx[0] + e + l + e + ctx[1])
                add('B', l + e + ctx[1])
    for a in ALL_LINES:
        for b in ALL_LINES:
            if r.random() < 0.15:
                add('B', a + '\n' + b)
    for t in ['', '\n', '\r', '\r\n', '\n\n', 'a\n', 'a\r\n\r\nb', '```\ncode\n', '```js\nx\n```\nafter', '```\n```', '```\n\n```',
              '- a\n* b\n1. c\n2. d\n- e', '- a\n\n- b', '- a\npara\n- b', 'p1\np2\n# h\np3', '|a\n|b\nc\n|d', '# h\n- a\n```',
              '- a\n1. b', '1. a\n- b', 'a\r\rb', '```\r\nx\r\n```\r\ny', '  ```  \nx\n  ```  ', '```\nx\n````\ny\n```']:
        add('B', t)
    # I: inline pieces, exhaustive pairs and triples, then a few longer lines
    for a in IN_PIECES:
        add('I', a)
        for b in IN_PIECES:
            add('I', a + b)
            if r.random() < 0.3:
                add('I', 'x' + a + 'y' + b + 'z')
    for t in ['`code` and **bold** and [link](https://a.b/c)', '[a]](b)', '[[a](b)', '[a](b)(c)', '[a](b)[c](d)', '[a\n](b)',
              '**a*b**', '**a`b**`', '`**a**`', '``a``', '`a``b`', '****a****', '**\n**', '[`a`](b)', '[a](`b`)', '[**a**](b)',
              '[a](b' + ' ' + 'c)', '[a](' + 'x' * 1000 + ')', '[' * 50 + ']', '[' * 50 + '](x)', '😀[😀](😀)😀']:
        add('I', t)
    # U / S: atob over every text of <= 2 pieces, the {A, =, space, -} texts of length 3..4, keys
    for p in ('U', 'S'):
        add(p, '')
        for a in B64_PIECES:
            add(p, a)
            for b in B64_PIECES:
                add(p, a + b)
        small = ['A', '=', ' ', '-']
        for n in (3, 4, 5):
            for k in range(len(small) ** n):
                s, x = '', k
                for _ in range(n):
                    s, x = s + small[x % 4], x // 4
                add(p, s)
        for t in ['QUJD', 'QUI=', 'QQ==', 'QQ', 'QUI', 'QQ=', 'Q===', 'QUJD====', 'QUJDRA', 'QU JD', ' QUJD ', 'QUJD\n',
                  'Q\vUJD', 'QUJ=D', '=QUJ', 'QU=J', 'QQ==QQ==', 'Qg', 'Qh', 'Qh==', '_-8', '+/8', '-_-_', '____', '/+/+',
                  'AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA', 'BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB', 'A' * 4000 + '=',
                  'QUJD' * 1000, 'é', 'QUJ D', 'QUJD　']:
            add(p, t)
    # random
    for _ in range(args.random):
        p = r.choice('BBIIUS')
        if p == 'B':
            k = r.randint(0, 10)
            t = ''.join(r.choice(ALL_LINES) + r.choice(ENDS) for _ in range(k))
            add('B', t[:-1] if t and r.random() < 0.5 else t)
        elif p == 'I':
            add('I', pick(r, IN_PIECES, 14))
        else:
            add(p, pick(r, B64_PIECES[:8] + ['A', 'b', '9', 'Q'] * 3, 12))
    return cases


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


OUTIMPL = 'impl Text for sol::pruv_owned::PruvText { fn text(&self) -> &[u8] { self.as_slice() } }'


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
        extra, err = g.build_llvm_objects(sol['ll'], 'sharemd', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUTIMPL if extra else ''))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    rows = [line.split('\t') for line in p.stdout.split('\n')[:-1]]
    assert len(rows) == len(cases), (len(rows), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(f"{cs['p']} {cs['text']}" for cs in cases) + '\n')
    kd, by_p = {}, {}
    for cs, row in zip(cases, rows):
        kd[row[2]] = kd.get(row[2], 0) + 1
        by_p[cs['p']] = by_p.get(cs['p'], 0) + 1
    print(f'judge: {len(cases)} cases {by_p}; kd column {kd}')
    return cases, rows


def compare(exe, cases, rows, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-800:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs = []
    for cs, row, line in zip(cases, rows, got):
        h, s = line.split('\t')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != row[1]:          # judged by spec (the TS column differs only on KD rows)
                diffs.append((lane, cs, row, res[lane]))
    return diffs, None


def dec(h):
    try:
        return bytes.fromhex(h).decode() if h not in ('-', '') else ''
    except ValueError:
        return h


def toks(v):
    return v if v == '-' or '|' in v else [dec(x[1:]) for x in v.split(',')]


def show(cs, out):
    return f"{cs['p']} {dec(cs['text'])[:120]!r} -> {str(toks(out))[:300]}"


def run_cases(cases, rows):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed:')
            for e in (err if isinstance(err, list) else [err]):
                print('  ', {k: e[k] for k in ('line', 'code', 'message', 'counterexample') if k in e} if isinstance(e, dict) else e)
            failed = True; continue
        diffs, err = compare(exe, cases, rows)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for lane, _, _, _ in diffs:
            by[lane] = by.get(lane, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}')
        for lane, cs, row, got in diffs[:10]:
            print('  DIFF', lane, row[2], '\n    want', show(cs, row[1]), '\n    got ', show(cs, got))
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('ws_no_cr', 'return b == 32 || (b >= 9 && b <= 13);', 'return b == 32 || (b >= 9 && b <= 12);'),
    ('lang_no_hash', 'b == 95 || b == 43 || b == 35 || b == 46 || b == 45;', 'b == 95 || b == 43 || b == 46 || b == 45;'),
    ('crlf_one', 'if t[e] == 13 && e + 1 < len(t) && t[e + 1] == 10 {', 'if t[e] == 13 && e + 1 < len(t) && t[e + 1] == 13 {'),
    ('dot_2029', '(t[i + 2] == 168 || t[i + 2] == 169)', '(t[i + 2] == 168)'),
    ('head_7', 'if h == a || h - a > 6 || h == e || !is_ws(t[h]) {', 'if h == a || h - a > 7 || h == e || !is_ws(t[h]) {'),
    ('head_level', 'if marks >= 3 {', 'if marks >= 2 {'),
    ('item_digit', 'if d == i || d >= e || t[d] != 46 {', 'if d >= e || t[d] != 46 {'),
    ('list_kind', 'if len(list) > 0 && (kind == 0 || (kind == 2) != ordered) {', 'if len(list) > 0 && kind == 0 {'),
    ('fence_eat_close', '''      if next <= n {
        next = line_next(t, line_end(t, next));
      }''', '''      if next < 0 {
        next = line_next(t, line_end(t, next));
      }'''),
    ('table_run', '''        if !table_row(t, next, re) {
          break;
        }
        rows''', '''        if !table_row(t, next, re) || re == next + 1 {
          break;
        }
        rows'''),
    ('link_url_ws', "while k < n && t[k] != 41 && !is_ws(t[k])", "while k < n && t[k] != 41"),
    ('code_empty', 'if j < m && j > i + 1 {', 'if j < m {'),
    ('strong_empty', 'if j + 1 < m && j > i + 2 && f[j + 1] == 42 {', 'if j + 1 < m && f[j + 1] == 42 {'),
    ('b64_ws_vt', 'return b == 32 || b == 9 || b == 10 || b == 12 || b == 13;', 'return b == 32 || b == 9 || b == 10 || b == 11 || b == 12 || b == 13;'),
    ('url_map', 'if b == 43 || (url && b == 45) {', 'if b == 43 || b == 45 {'),
    ('strip_2', 'if d >= 2 && last2 == 61 {', 'if d >= 2 && last2 == 61 && d > 4 {'),
    ('len_mod1', 'if e % 4 == 1 || e > count || (first_bad >= 0 && first_bad < e) {', 'if e > count || (first_bad >= 0 && first_bad < e) {'),
    ('pad_formula', 'pad = (4 - len(value) % 4) % 4;', 'pad = (4 - count % 4) % 4;'),
    ('tail_byte', '''  if p % 4 == 3 {
    arr_push''', '''  if p % 4 == 4 {
    arr_push'''),
]


def run_mutants(cases, rows):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    sel = MUTANTS
    if args.mutants:
        a, b = args.mutants.split(':')
        sel = MUTANTS[int(a or 0):int(b) if b else None]
    for name, old, new in sel:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, rows, lanes=('pruv',))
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
        for cell in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), cell], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns per round over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<8} {n:<2} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {[(a, b) for a, b in zip(pv, hd) if a != b][:5]}'))
    return pv != hd


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, rows = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, rows)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, rows)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
