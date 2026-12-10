"""LMAP-AF runner: generated cases (boundaries + random) judged by Node on src/backend/canvas-scrollbar.ts and
src/backend/svg-image.ts at Lair 657ef63e, hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv;
a small perf cell (M/L) against hand. `Number(text)` is the trusted crate jsnum/ (LMAPAF-G1; `--rust-extern
jsnum=...` to pruvc, `--extern jsnum=...` to rustc).
usage: run.py [--only cases|mutants|perf|hand] [--seed N] [--random N] [--rounds N] [--sizes M,L] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '657ef63e'
FILES = {  # judge copy name: (Lair file, SHA-256, line count)
    'canvas.ts': ('src/backend/canvas-scrollbar.ts', 'e3ade6f4ccda8f77c4b49aad25091a060ad172b1ebd5d3fea4d12e646e1b1316', 91),
    'svg.ts': ('src/backend/svg-image.ts', '87e7c00a88f630f49679f829214fbd9cacd25f61c0ad4f7558767e83990d7e89', 114),
}
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf', 'hand'], help='hand: judge hand Rust only (no compiler)')
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='16384,1048576', help='SVG bytes for the M and L cells')
ap.add_argument('--lair-copy', help='a folder holding the two Lair files at 657ef63e (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)

# Known differences (README.md): KD-1, JS `\s` / `trim()` read Unicode spaces (U+00A0, U+FEFF, U+2028, ...); the port
# reads ASCII spaces in `length` and the viewBox split. A case where TS and the spec judge differ and the port gives
# the spec answer is KD-1.

# Exact Lair lines the port and the judge rely on (LMAP-O form), 1-based line numbers.
LINES = {
    'canvas.ts': {
        1: "import { Buffer } from 'node:buffer';",
        13: 'export function canvasStyleFor(type: string): Buffer | null {',
        14: "  return type.toLowerCase().startsWith('text/html') ? CANVAS_SCROLLBAR_STYLE : null;",
        18: 'export const CANVAS_STYLE_SCAN = 1024;',
        26: 'export function canvasStyleOffset(head: Uint8Array, complete: boolean): number | null {',
        27: "  const text = Buffer.from(head.buffer, head.byteOffset, head.byteLength).toString('latin1');",
    },
    'svg.ts': {
        8: 'export const SVG_LIMIT = 1024 * 1024;',
        11: 'const DEFAULT_BOX = { width: 300, height: 150 };',
        13: 'const MAX_RATIO = 20;',
        31: '  const text = value.trim();',
        33: "  return /^[0-9.eE+-]+$/.test(number) ? positive(Number(number)) : undefined;",
        41: "  try { text = new TextDecoder('utf-8', { fatal: true }).decode(bytes); } catch { return null; }",
        43: '  if (/<!entity/i.test(text)) return null;',
        100: '  const parts = viewBox?.trim().split(/[\\s,]+/);',
    },
}
ATRIM = "const atrim = (s) => s.replace(/^[\\t\\n\\v\\f\\r ]+|[\\t\\n\\v\\f\\r ]+$/g, '');\n"
# KD-1 spec: these exact source pieces become ASCII whitespace reads (each must hit once).
SPEC_EDITS = [
    ('  const text = value.trim();', '  const text = atrim(value);'),
    ('  const parts = viewBox?.trim().split(/[\\s,]+/);',
     '  const parts = viewBox === undefined ? undefined : atrim(viewBox).split(/[\\t\\n\\v\\f\\r ,]+/);'),
]


def lair_copy():
    """canvas.ts / svg.ts: the whole files as of LAIR_COMMIT (pinned by SHA-256, lines asserted); spec_svg.ts: svg.ts
    with SPEC_EDITS; style.txt: the fixed CANVAS_SCROLLBAR_STYLE bytes (line 11)."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    for name, (lf, sha, nlines) in FILES.items():
        if args.lair_copy:
            text = (Path(args.lair_copy) / lf).read_text()
        else:
            text = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{lf}'], capture_output=True,
                                  text=True, check=True).stdout
        assert hashlib.sha256(text.encode()).hexdigest() == sha, f'Lair source changed: {lf}'
        lines = text.split('\n')
        assert len(lines) == nlines + 1 and lines[-1] == '', (lf, len(lines))
        for no, want in LINES[name].items():
            assert lines[no - 1] == want, (lf, no, lines[no - 1])
        (dst / name).write_text(text)
        if name == 'canvas.ts':
            pre = "export const CANVAS_SCROLLBAR_STYLE: Buffer = Buffer.from('"
            ln = lines[10]
            assert ln.startswith(pre) and ln.endswith("', 'utf8');") and '\\' not in ln
            (dst / 'style.txt').write_text(ln[len(pre):-len("', 'utf8');")])
        else:
            s = text
            for old, new in SPEC_EDITS:
                assert s.count(old) == 1, old
                s = s.replace(old, new)
            assert '.trim()' not in s and '\\s' not in s
            (dst / 'spec_svg.ts').write_text(ATRIM + s)
    return dst


# ---------------------------------------------------------------- cases
BOM = b'\xef\xbb\xbf'
H_SP = [b'', b' ', b'\n', b'\t', b'\r\n', b'\x0c', b'  \n ', b'\x0b']
H_COMMENT = [b'<!-- c -->', b'<!---->', b'<!-- a > b -->', b'<!--', b'<!-- x', b'<!-->', b'<!--->', b'<!-- -- -->',
             b'<!-- -- >', b'<!-- \xe9 -->']
H_DOCTYPE = [b'<!DOCTYPE html>', b'<!doctype html>', b'<!DocType HTML PUBLIC "x">', b'<!DOCTYPE>', b'<!DOCTYPEhtml>',
             b'<!DOCTYPE html', b'<!doctyp>', b'<!DOCTYPE "a>b">', b'<!\xc4OCTYPE html>']
H_HTML = [b'<html>', b'<HTML>', b'<html lang="ko">', b"<html data-x='a>b'>", b'<html data-x="a>b>', b'<html/>',
          b'<html\n>', b'<htmlx>', b'<html-x>', b'<html', b'<html ', b'<Html\tclass=x>', b'<html a="\'">',
          b"<html a='\"'>", b'<ht', b'<html\xff>', b'<html \xe9="1">']
H_HEAD = [b'<head>', b'<HEAD>', b'<head data-y="1">', b'<header>', b'<head/>', b'<head', b'<head ', b'<he',
          b'<head a=">">', b'<Head\n>', b'<body>', b'<head-x>']
H_REST = [b'', b'<title>x</title>', b'<meta charset="utf-8">', b'text', b'<script>a<b</script>', b'\xe9\xe8',
          b'\xc3\xa9', b'<', b'>']
TYPES = ['text/html', 'TEXT/HTML', 'text/html; charset=utf-8', 'Text/Html', 'text/htm', 'text/plain', '', 'text/html2',
         ' text/html', 'texthtml', 'application/xhtml+xml', 'İext/html', 'téxt/html', 'text/htmł', 'K', 'text/Kml',
         'tExT/hTmL;x', 'text/HTMl', 'te', 'text/htmL', 'ＴＥＸＴ/html', 'ſext/html']

S_SP = [b'', b' ', b'\n', b'\t', b'\r\n', b'\x0c', b'\xc2\xa0']
S_PROLOG = [b'<?xml version="1.0"?>', b'<?xml ?>', b'<?xml', b'<!-- c -->', b'<!--', b'<!DOCTYPE svg>',
            b'<!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "x">', b'<!DOCTYPE svg [ <!ELEMENT x ANY> ]>',
            b'<!DOCTYPE svg', b'<!doctype svg>', b'<!DOCTYPE[>', b'<?x?>', b'<??>']
S_OPEN = [b'<svg', b'<svg', b'<svg', b'<SVG', b'<svgx', b'<sv', b'<svg:svg']
S_AFTER = [b' ', b'\n', b'\t', b'>', b'/', b'', b'x', b'\r']
VB = ['0 0 100 50', '0,0,100,50', ' 0  0 1e2 5e1 ', '0 0 0x10 20', '0 0 Infinity 5', '0 0 -1 5', '0 0 100', '0 0 1 2 3',
      '0 0 .5 .5', '0 0 1_0 2', '0 0 10 20', '0 0 10 20', '0 0 10 20 ', ' 0 0 10 20', '0, 0, 10, 20',
      ',0 0 10 20', '0 0 10 20,', '0 0 1e400 5', '0 0 1e-400 5', '0 0 +5 +5', '0 0 5. 5.', '0 0 . 5', '0 0 0b11 0o7',
      '0 0 1000 1', '0 0 1 1000', '0 0 21 1', '0 0 20 1', '', ' ', '0 0 10 20 ', '0 0 10 20', '0 0 10 20',
      '0 0 -0 5', '0 0 00010 5', '0 0 1.e2 5', '0 0 .e2 5', '0 0 1e 5', '0 0 0x 5', '0 0 0X1F 2', '0 0 1E+2 3E-1',
      '0 0 ﻿5 6', '0 0 5﻿ 6', '0 0 0.1 0.2', '0 0 123456789012345678901234567890 1', '0 0 4.9e-324 1',
      '0 0 1.7976931348623157e308 1', '0 0 0x1fffffffffffff1 1', '0 0 -Infinity 5', '0 0 +Infinity 5', '0 0 inf 5',
      '0 0 NaN 5', '0 0 0.30000000000000004 3']
LEN = ['100', '100px', ' 10 ', '1e3', '+5', '-5', '5.', '.', 'e', '0x10', '10pt', '100%', '', '1e400', '1e-400', 'px',
       '10 px', '10PX', '0', '1.5px', ' 10', '10 ', '\t10\n', '1e+2px', '--1', '1-1', '0.0001', '20000',
       '1e-5', '.5e1', '5e', 'E5', '+.5', '-0', '1​', '　10']
ATTR_SEP = [b' ', b'\n', b'\t', b'  ', b' / ']


def attr(r, name, value):
    q = r.choice(['"', '"', "'", ''])
    v = value.encode()
    if q == '' and (b' ' in v or b'>' in v or v == b'' or b'\t' in v or b'\n' in v):
        q = '"'
    eq = r.choice([b'=', b'=', b' = ', b'\n=\t'])
    return name.encode() + eq + q.encode() + v + q.encode()


def svg_doc(r):
    out = []
    if r.random() < 0.15:
        out.append(BOM)
    for _ in range(r.choices([0, 1, 2, 3], [0.4, 0.3, 0.2, 0.1])[0]):
        out.append(r.choice(S_SP))
        out.append(r.choice(S_PROLOG))
    out.append(r.choice(S_SP))
    out.append(r.choice(S_OPEN))
    out.append(r.choice(S_AFTER))
    attrs = []
    if r.random() < 0.6:
        attrs.append(attr(r, 'viewBox', r.choice(VB)))
    if r.random() < 0.6:
        attrs.append(attr(r, 'width', r.choice(LEN)))
    if r.random() < 0.6:
        attrs.append(attr(r, 'height', r.choice(LEN)))
    for _ in range(r.randint(0, 2)):
        k = r.random()
        if k < 0.3:
            attrs.append(attr(r, r.choice(['viewBox', 'width', 'height']), r.choice(VB + LEN)))
        elif k < 0.5:
            attrs.append(attr(r, r.choice(['xmlns', 'viewbox', 'Width', 'data-x', 'fill', 'w']), r.choice(['a>b', 'x', '', '한'])))
        elif k < 0.7:
            attrs.append(r.choice([b'disabled', b'a', b'/', b'x=', b'="v"', b'a="unclosed', b"b='c", b'w\xc3\xa9="1"']))
        else:
            attrs.append(attr(r, 'xmlns', 'http://www.w3.org/2000/svg'))
    r.shuffle(attrs)
    for a in attrs:
        out.append(r.choice(ATTR_SEP))
        out.append(a)
    out.append(r.choice([b'>', b'>', b'/>', b' >', b'', b'\n>', b'>']))
    out.append(r.choice([b'<rect/></svg>', b'', b'</svg>', b'<!ENTITY x "y">', b'<!entity', b'<!EnTiTy', b'<!ent',
                         b'\xff', b'\xc3', b'\xed\xa0\x80', b'\xe2\x82\xac', b'\xf0\x9f\x98\x80', b'<path d="M0 0"/>']))
    return b''.join(out)


def html_doc(r):
    out = []
    if r.random() < 0.2:
        out.append(BOM if r.random() < 0.8 else BOM[:r.randint(1, 2)])
    for part in (H_COMMENT, H_DOCTYPE, H_COMMENT, H_HTML, H_COMMENT, H_HEAD):
        out.append(r.choice(H_SP))
        if r.random() < (0.35 if part is H_COMMENT else 0.75):
            out.append(r.choice(part))
    out.append(r.choice(H_REST))
    return b''.join(out)


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    add = lambda p, a, f=0: cases.append({'p': p, 'f': f, 'a': a.hex()})
    for t in TYPES:
        add('S', t.encode())
    for _ in range(args.random // 10):
        t = r.choice(TYPES)
        k = r.randrange(len(t) + 1)
        add('S', (t[:k] + r.choice(['', 'x', ';', ' ', 'L', 'é']) + t[k:]).encode())
    # canvasStyleOffset: fixed heads, every prefix of a few (complete false and true), random heads
    fixed = [b'', BOM, BOM[:1], BOM[:2], b'\xef', b'\xef\xbb\x00', b'\xff', b' ', b'<', b'<!', b'<!-', b'<!--',
             b'<!-- a -->', b'<!-- a --', b'<!DOCTYPE html><html><head>', b'<html><head>', b'<head>', b'<body>', b'x',
             b'<!DOCTYPE html>\n<!-- c -->\n<html lang="ko">\n<head data-y="1"><title>t</title>',
             b"<html data-x='a>b'><head>", b'<html data-x="a>b><head>', b'<html/><head/>', b'<htmlx><head>',
             BOM + b'<!doctype html><HTML><HEAD>x', b'<!DOCTYPE html', b'<!DOCTYPE', b'<!DOCTYP', b'<html', b'<head']
    for h in fixed:
        add('O', h, 0); add('O', h, 1)
    for h in fixed[-12:]:
        for k in range(len(h) + 1):
            add('O', h[:k], 0); add('O', h[:k], 1)
    for _ in range(args.random):
        h = html_doc(r)
        add('O', h, r.randint(0, 1))
        k = r.randrange(len(h) + 1)
        add('O', h[:k], 0)
        if r.random() < 0.2:
            add('O', bytes(r.choice(b'<!-dDhHtTmMlLeEaA> \n"\'/=x\xef\xbb\xbf') for _ in range(r.randint(0, 24))),
                r.randint(0, 1))
    # svgCandidateHead: heads of up to 16 bytes
    for h in [b'', BOM, BOM + b'<', b' <', b'\n\t\r <svg', b'\x0c<', b'x<', BOM + BOM + b'<', b'\xef\xbb<', b'\xc2\xa0<',
              b'<', b'   ', BOM + b'   ', b'\xef\xbb\xbf\n<?xml']:
        add('C', h)
    # svgImage: fixed docs, near-limit sizes, random docs
    docs = [b'', b'<svg>', b'<svg/>', b'<svg', b'<svg >', b'<svgx>', b'<svg\n>', BOM + b'<svg>', BOM + BOM + b'<svg>',
            b'<svg width="10" height="300">', b'<svg width="300" height="10">', b'<svg width="10px" height="10PX">',
            b'<svg viewBox="0 0 1 1000">', b'<svg viewBox="0 0 30 1.5">', b'<svg viewBox="0 0 30.000001 1.5">',
            b'<?xml?><!-- --><!DOCTYPE svg><svg>', b'<!DOCTYPE svg [<!ENTITY a "b">]><svg>', b'<!ENTITY<svg>',
            b'<svg><!entity', b'\xff<svg>', b'<svg width="\xc3\xa9">', b'<svg width="1" width="2" height="3" height="4">',
            b'<svg viewBox="0 0 2 3" viewBox="0 0 5 7">', b'<svg viewBox=" " width="5" height="6">',
            b'<svg viewBox=0,0,4,5>', b'<svg a="x>y" width=7 height=8>', b'<svg width = "9" height\n=\n"10">',
            b'<svg / width="1" / height="2" />', b'<svg =="3" width="4" height="5">', b'<svg\x0bwidth="1" height="2">',
            b"<svg viewBox='0 0 7 9'>", b'<svg viewBox="0 0 7 9>', b'<!---->\n<svg>', b'<!-- -- --><svg>',
            b'<!DOCTYPE svg PUBLIC "a" "b"><svg>', b'<?xml version="1.0" encoding="UTF-8" standalone="no"?>\n<svg>',
            b' \t\r\n<svg>', b'\x0c<svg>', b'<!DOCTYPE svg [ ]><svg>', b'<!DOCTYPE>[<svg>', b'<!DOCTYPE svg>[<svg>',
            b'<svg viewBox="0 0 1 20.5">', b'<svg width="2" height="41">', b'<svg viewBox="0 0 20.5 1">',
            b'<svg width="41" height="2">', b'<svg viewBox="0 0 1 20">', b'<svg viewBox="0 0 20 1">']
    for d in docs:
        add('V', d)
    for n in (1048576, 1048577):
        body = b'<svg width="3" height="4">'
        add('V', body + b' ' * (n - len(body)))
    for _ in range(args.random * 2):
        add('V', svg_doc(r))
    return cases


def harness_line(cs):
    return ' '.join([cs['p'], str(cs['f']), cs['a'] or '~'])


# ---------------------------------------------------------------- build
rlib = WORK / 'libjsnum.rlib'


def build_rlib():
    run([g.RUSTC, '-O', '--edition', '2021', '--crate-type', 'rlib', '--crate-name', 'jsnum', HERE / 'jsnum/lib.rs',
         '-o', rlib])


def short(err):
    if isinstance(err, list) and err:
        e = err[0]
        return f"{e.get('code')}: {e.get('file')}:{e.get('line')}: {str(e.get('message', ''))[:200]}"
    return str(err)[-400:]


STUB = ('pub fn canvas_style_for(_: &str) -> bool { unreachable!() }\n'
        'pub fn canvas_style_offset(_: &[u8], _: bool) -> Option<i64> { unreachable!() }\n'
        'pub fn svg_candidate_head(_: &[u8]) -> bool { unreachable!() }\n'
        'pub fn svg_image_flag(_: &[u8]) -> bool { unreachable!() }\n'
        'pub fn svg_image_width(_: &[u8]) -> f64 { unreachable!() }\n'
        'pub fn svg_image_height(_: &[u8]) -> f64 { unreachable!() }\n')


def build(backend, tag=None, src=None):
    """Compile root.pruv for one back end and link one runner. If the back end rejects the root, every Pruv cell
    waits and the reason is returned."""
    out = WORK / (tag or f'rs_{backend}')
    out.mkdir(exist_ok=True)
    src = src or HERE / 'root.pruv'
    flags = ['--rust-extern', f'jsnum={rlib}', '--manifest', str(Path(src).with_name('pruv.json'))]
    built = g.compile_pruv('rs', str(src), str(out), backend, flags) if args.only != 'hand' else {'rc': 1, 'errors': 'hand only'}
    extra, wait, sol = [], None, None
    if built['rc']:
        wait = built['errors'] or built['stderr']
    else:
        sol = built['rs']
        if built['ll']:
            extra, err = g.build_llvm_objects(built['ll'], 'htmlhead', str(out))
            if err:
                wait, sol, extra = err, None, []
    stub = out / 'stub.rs'
    stub.write_text(STUB)
    hsrc = ((HERE / 'harness.rs').read_text().replace('@SOL@', sol or str(stub))
            .replace('@HAVE@', 'true' if sol else 'false').replace('@HAND@', str(HERE / 'hand/htmlhead.rs')))
    harness = out / 'main.rs'
    harness.write_text(hsrc)
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), '--extern', f'jsnum={rlib}',
                        *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, wait


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.splitlines()
    assert len(expect) == len(cases)
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=900)
    if p.returncode:
        return None, p.stderr[-800:]
    got = p.stdout.splitlines()
    diffs, kd, waits = [], {}, 0
    for cs, e, line in zip(cases, expect, got):
        ts, sp = e.split('|')
        h, s = line.split('|')
        res = {'hand': h, 'pruv': s}
        if s == 'wait':
            waits += 1
        for lane in lanes:
            if lane == 'pruv' and s == 'wait':
                continue
            if res[lane] == ts:
                continue
            if res[lane] == sp and ts != sp:
                kd[f'KD-1 {lane}'] = kd.get(f'KD-1 {lane}', 0) + 1
                continue
            diffs.append((lane, cs['p'], cs['f'], bytes.fromhex(cs['a'])[:160], ts, res[lane]))
    return (diffs, kd, waits), None


def run_cases(cases, expect):
    failed = False
    for _, backend in (c.PAIRS[:1] if args.only == 'hand' else c.PAIRS):
        exe, wait = build(backend)
        if wait:
            print(f'rs/{backend}: root.pruv waits (gap): {short(wait)}')
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd, nwait = res
        by = {}
        for d in diffs:
            by[d[0] + ' ' + d[1]] = by.get(d[0] + ' ' + d[1], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases ({nwait} waiting), {len(diffs)} unexplained differences {by}; '
              f'known differences judged by spec: {kd}', flush=True)
        for d in diffs[:10]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits)
MUTANTS = [
    ('lower_z', 'if b >= 65 && b <= 90 {', 'if b >= 65 && b <= 89 {'),
    ('cut_complete', '  if complete {\n    return 0;\n  }\n  return -1;', '  return 0;'),
    ('space_ff', 'return b == 32 || b == 9 || b == 13 || b == 10 || b == 12;', 'return b == 32 || b == 9 || b == 13 || b == 10;'),
    ('doctype_from', 'index_of(head, ">", pos + 9)', 'index_of(head, ">", pos + 10)'),
    ('quote_off', '} else if ch == 34 || ch == 39 {', '} else if ch == 34 {'),
    ('bom_cut', '(n < 1 || head[0] == 239) && (n < 2 || head[1] == 187)', '(n < 1 || head[0] == 239)'),
    ('first_wins', '      if width_lo < 0 {\n        width_lo', '      if true {\n        width_lo'),
    ('px_strip', 't[b - 2] == 112 && t[b - 1] == 120', 't[b - 2] == 112 && t[b - 1] == 121'),
    ('ratio_swap', '  } else if h > w * 20.0 {', '  } else if h > w * 21.0 {'),
    ('view_parts', '    if count == 4 {', '    if count >= 4 {'),
    ('doctype_bracket', '|| index_of(subview(bytes, 0, close), "[", at) >= 0', ''),
    ('entity_off', '  if has_entity(bytes) {\n    return None;\n  }\n', ''),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    (mdir / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    results = []
    for name, old, new in MUTANTS:
        src = (HERE / 'root.pruv').read_text()
        assert src.count(old) == 1, (name, src.count(old))
        (mdir / 'root.pruv').write_text(src.replace(old, new))
        exe, wait = build('rust', tag=f'mut_{name}', src=mdir / 'root.pruv')
        if wait:
            status = f'rejected ({short(wait)[:70]})'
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
        exe, wait = build(backend)
        if wait:
            print(f'rs/{backend}: perf waits (gap)')
        rows = {}
        for n in args.sizes.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round; '
              f'offset = 64 calls on a 1024-byte head)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<7} n={n:<8} bytes={j['bytes']:<8} pruv {j['median_ns']:>10} hand {h['median_ns']:>10} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}")


build_rlib()
failed = False
if args.only in (None, 'cases', 'mutants', 'hand'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases', 'hand'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
