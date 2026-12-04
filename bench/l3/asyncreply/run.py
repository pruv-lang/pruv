"""LMAP-BC runner: generated cases (boundaries + random) judged by Node on the Lair source at 5a1b2e62, hand Rust and
Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; perf cells (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '5a1b2e62'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--cells', default='16:2048:2048,10000:2048:1048576',
                help='perf cells <entries>:<question bytes>:<clip bytes> (M, L)')
ap.add_argument('--lair-copy', help='a folder holding src/shared/async-reply.ts at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/asyncreply.rs'

# The exact source lines judged, in order, each asserted once against the file at LAIR_COMMIT: lines 6-12 (the four
# constants and AsyncReplyEntry; ParsedAsyncReply is a type only) and 15-39 (clipQuestion, buildAsyncReply). The i18n
# imports (lines 3-4) serve the display functions only and are not copied. The constants and clipQuestion are not
# exported, so lair.ts appends one export line for them (EXPORTS).
FILE = 'src/shared/async-reply.ts'
PIECES = [
    (FILE, r'''const OPEN = '<send_user_message_question_reply>';
const CLOSE = '</send_user_message_question_reply>';
const ITEM_KIND = 'request_user_input_async';
/** 공식 형식이 질문 글에 허용하는 UTF-8 바이트 수. */
const QUESTION_BYTES = 512;

export interface AsyncReplyEntry { itemId: string; index: number; question: string; answer: string }'''),
    (FILE, r'''/** CR/LF 를 공백으로 바꾸고 UTF-8 512바이트 안에서 글자 경계를 지켜 자른다. */
function clipQuestion(question: string): string {
  const flat = question.replace(/[\r\n]/g, ' ');
  if (flat.length * 3 <= QUESTION_BYTES) return flat;
  let bytes = 0;
  let end = 0;
  for (const char of flat) {
    const size = char.length === 2 ? 4 : char.charCodeAt(0) < 0x80 ? 1 : char.charCodeAt(0) < 0x800 ? 2 : 3;
    if (bytes + size > QUESTION_BYTES) break;
    bytes += size;
    end += char.length;
  }
  return flat.slice(0, end);
}

/** 공식 답 글을 만든다. 답이 빈 항목은 빼고, 하나도 없으면 빈 글. */
export function buildAsyncReply(entries: AsyncReplyEntry[]): string {
  const rows = entries.flatMap(entry => {
    const answer = entry.answer.trim();
    if (!answer) return [];
    return [{ answer, question: clipQuestion(entry.question), questionItemId: JSON.stringify([ITEM_KIND, entry.itemId, entry.index]) }];
  });
  if (!rows.length) return '';
  return `${OPEN}\n${JSON.stringify(rows)}\n${CLOSE}`;
}'''),
]
EXPORTS = 'export { OPEN, CLOSE, ITEM_KIND, QUESTION_BYTES, clipQuestion };'
# spec.ts: the port's rule. KD-1 `trim()` of the ASCII white space only (JS also trims NBSP, U+2028, BOM, U+3000, ...).
ASCII_TRIM = r".replace(/^[\t\n\v\f\r ]+|[\t\n\v\f\r ]+$/g, '')"
SPEC_EDITS = [
    ('const answer = entry.answer.trim();', f'const answer = entry.answer{ASCII_TRIM};'),
]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts (the judged lines as of LAIR_COMMIT + EXPORTS), spec.ts (lair.ts + SPEC_EDITS)"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    texts = {}
    for path, w in PIECES:
        if path not in texts:
            texts[path] = source_text(path).split('\n')
        lines = texts[path]
        n = w.count('\n') + 1
        hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
        assert hits == 1, (path, w[:60], hits)
    print(f'source: {sum(w.count(chr(10)) + 1 for _, w in PIECES)} lines in {len(PIECES)} pieces match {LAIR_COMMIT} once each')
    s = '\n\n'.join(w for _, w in PIECES) + '\n\n' + EXPORTS + '\n'
    (dst / 'lair.ts').write_text(s)
    for old, new in SPEC_EDITS:
        assert s.count(old) == 1, old
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex()


def hd(s):
    return hx(s) or '-'


def recipe(chunks):
    """a text as (piece, count) chunks -> the case form `<hex>*<count>` joined by `,` (harness.rs text_of)"""
    chunks = [(p, k) for p, k in chunks if p and k]
    return ','.join(f'{hx(p)}*{k}' for p, k in chunks) or '-'


E = '😀'
# clipQuestion: the fast path bound (170 / 171 units of ASCII, 85 / 86 pairs), the 512-byte cut in ASCII and with a
# 2/3/4-byte char across it (509..512), CR / LF / CRLF anywhere (a CR is one byte and one unit like the space),
# non-ASCII under the fast path, U+0800 / U+07FF / U+FFFF / U+10000 borders, a pair right at the cut
Q_PINS = [
    [], [('a', 1)], [('\r', 1)], [('\n', 1)], [('\r\n', 1)], [('a\rb\nc\r\nd', 1)], [('\n', 600)], [('\r\n', 300)],
    [('a', 170)], [('a', 171)], [('a', 511)], [('a', 512)], [('a', 513)], [('a', 1000)], [('\n', 170)], [('\n', 171)],
    [(E, 42)], [(E, 43)], [(E, 85)], [(E, 86)], [(E, 128)], [(E, 129)], [(E, 200)],
    [('a', 509), (E, 1)], [('a', 508), (E, 1)], [('a', 510), (E, 1)], [('a', 511), ('é', 1)], [('a', 510), ('é', 1)],
    [('a', 510), ('가', 1)], [('a', 509), ('가', 1)], [('a', 511), ('가', 1)], [('가', 170)], [('가', 171)],
    [('가', 200)], [('é', 170)], [('é', 171)], [('é', 256)], [('é', 257)], [('߿', 300)], [('ࠀ', 300)],
    [('￿', 200)], [('\U00010000', 200)], [('\U0010ffff', 130)], [('a', 511), ('\r', 1), ('b', 5)],
    [('a', 512), ('\n', 1)], [('\n', 511), ('😀', 1)], [('x\r\n', 200)], [('\x00\x1f\x7f', 200)],
    [('  ', 100)], [('a', 100), ('\n', 1), ('가', 200)], [(' ', 600)],
]
Q_ALPHA = ['a', 'Z', ' ', '\r', '\n', '\r\n', '\t', '"', '\\', 'é', '߿', 'ࠀ', '가', '￿', E, '\U0010ffff',
           'abc', '\x00', '\x1f', ' ', '😀가']


def r_question(r):
    target = r.choice([r.randint(0, 40), r.randint(160, 180), r.randint(480, 540), r.randint(0, 1200)])
    chunks, units = [], 0
    while units < target:
        p = r.choice(Q_ALPHA)
        u = len(p.encode('utf-16-le')) // 2
        k = r.randint(1, max(1, min(r.choice([1, 3, 40]), (target - units) // u + 1)))
        chunks.append((p, k))
        units += u * k
    return chunks


# buildAsyncReply answers: blank in each ASCII space and in the Unicode spaces (KD-1: blank in Lair, kept here),
# spaces around text, JSON escapes (" \ controls \b \t \n \f \r, \u00XX, DEL and U+2028 as is), non-ASCII
A_PINS = ['', ' ', '\t\n\x0b\x0c\r ', 'ok', ' ok ', '\n yes \r\n', '"quoted"', 'back\\slash', 'a\x00b\x01\x1f',
          '\b\t\n\x0c\r inner', 'del\x7f', ' line ', ' ', '　', '﻿', ' x ',
          '　답　', '😀', '가나다', '\x85', '​', '   ', 'x' * 300]
ID_PINS = ['', 'call_1', 'id "quoted"', 'back\\', 'ctl\x01\n', '가', E, 'a/b:c', ' ']
IDX_PINS = [0, 1, 7, -1, 9007199254740991, -9007199254740991, 2147483648, 10, 123456789]


def e_row(item_id, index, question, answer):
    return [hd(item_id), index, recipe(question), hd(answer)]


def b_pins():
    out = [{'p': 'B', 'e': []}]
    for a in A_PINS:
        out.append({'p': 'B', 'e': [e_row('call_1', 0, [('Which one?', 1)], a)]})
    for i, item in enumerate(ID_PINS):
        out.append({'p': 'B', 'e': [e_row(item, IDX_PINS[i % len(IDX_PINS)], [('q', 1)], 'yes')]})
    for idx in IDX_PINS:
        out.append({'p': 'B', 'e': [e_row('id', idx, [], 'a')]})
    for q in Q_PINS:
        out.append({'p': 'B', 'e': [e_row('id', 3, q, 'a')]})
    # rows dropped at the start, middle, end; all dropped; order kept
    rows = [e_row('a', 0, [('q0', 1)], ' '), e_row('b', 1, [('q1', 1)], 'one'), e_row('c', 2, [('q2', 1)], ''),
            e_row('d', 3, [('q3\n', 1)], 'two '), e_row('e', 4, [('q4', 1)], '\n')]
    out += [{'p': 'B', 'e': rows}, {'p': 'B', 'e': rows[::-1]}, {'p': 'B', 'e': [rows[0], rows[2], rows[4]]},
            {'p': 'B', 'e': [rows[1]] * 3}]
    return out


def r_build(r):
    n = r.choice([0, 1, 1, 2, 3, 5, 8])
    rows = []
    for _ in range(n):
        a = r.choice(A_PINS) if r.random() < 0.6 else ''.join(r.choice(Q_ALPHA + [' ', ' ']) for _ in range(r.randint(0, 6)))
        item = r.choice(ID_PINS) if r.random() < 0.7 else ''.join(r.choice(Q_ALPHA) for _ in range(r.randint(0, 4)))
        idx = r.choice(IDX_PINS) if r.random() < 0.4 else r.randint(-100, 10 ** 6)
        rows.append(e_row(item, idx, r_question(r) if r.random() < 0.7 else r.choice(Q_PINS), a))
    return {'p': 'B', 'e': rows}


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'C'}]
    cases += [{'p': 'Q', 'q': recipe(q)} for q in Q_PINS]
    cases += b_pins()
    for _ in range(args.random):
        if r.random() < 0.4:
            cases.append({'p': 'Q', 'q': recipe(r_question(r))})
        else:
            cases.append(r_build(r))
    return cases


def harness_line(cs):
    p = cs['p']
    if p == 'C':
        return 'C'
    if p == 'Q':
        return f"Q {cs['q']}"
    return 'B ' + ('/'.join(f'{i}:{k}:{q}:{a}' for i, k, q, a in cs['e']) or '-')


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    mf = root.parent / 'pruv.json'
    mf.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return mf


GLUE_RUST = 'fn sol_i(v: &[i64]) -> Vec<i64> { v.to_vec() }'
GLUE_LLVM = 'fn sol_i(v: &[i64]) -> sol::pruv_owned::PruvOwned<i64> { sol::pruv_owned::PruvOwned::from_slice(v) }'
OUTIMPL = 'impl Text for sol::pruv_owned::PruvOwned<u8> { fn bytes(&self) -> &[u8] { self.as_slice() } }'


def show_err(err):
    if isinstance(err, list):
        return '\n'.join(f"  {e.get('line')}:{e.get('col')} {e.get('code')}: {e.get('message')}"
                         f"{' ' + json.dumps(e['counterexample']) if e.get('counterexample') else ''}" for e in err)
    return str(err)[-3000:]


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'asyncreply', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@SOLGLUE@', GLUE_LLVM if sol['ll'] else GLUE_RUST)
                       .replace('@OUTIMPL@', OUTIMPL if sol['ll'] else ''))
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
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def kd_kind(cs, ts):
    """the KD row a case belongs to when lair.ts and spec.ts differ: only the answer trim differs (B, KD-1)"""
    return 'KD-1' if cs['p'] == 'B' else '?'


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:
            kd.append(kd_kind(cs, ts))
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed:\n{show_err(err)}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by, kinds, per = {}, {}, {}
        for lane, cs, _, _ in diffs:
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        for cs in cases:
            per[cs['p']] = per.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; KD judged by spec: '
              f'{len(kd)} {kinds}')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, str(cs)[:300], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs) or '?' in kinds
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('question_bytes', 'ensures result == 512\n{\n  return 512;', 'ensures result == 512\n{\n  return 511;'),
    ('open_text', 'return "<send_user_message_question_reply>";', 'return "<send_user_message_question_replY>";'),
    ('space_cr', 'return b == 32 || (b >= 9 && b <= 13);', 'return b == 32 || (b >= 9 && b <= 12);'),
    ('trim_hi', 'while hi > lo && is_space(t[hi - 1])', 'while hi > lo && t[hi - 1] == 32'),
    ('blank_keep', '    if lo < hi {\n      // the room guard', '    if lo <= hi {\n      // the room guard'),
    ('flat_cr', 'if question[k] == 10 || question[k] == 13 {', 'if question[k] == 10 {'),
    ('flat_char', '      out = string_push_str(move out, " ");\n      run = k + 1;', '      out = string_push_str(move out, "_");\n      run = k + 1;'),
    ('fast_path', 'if utf16_len(flat) * 3 <= question_bytes() {', 'if utf16_len(flat) * 2 <= question_bytes() {'),
    ('units_pair', '    if c >= 240 {\n      units = units + 2;', '    if c >= 240 {\n      units = units + 1;'),
    ('size_pair', '  if c >= 240 {\n    return 4;', '  if c >= 240 {\n    return 3;'),
    ('size_two', '  } else if c < 224 {\n    return 2;', '  } else if c < 224 {\n    return 3;'),
    ('cut_fit', 'if size != 0 && bytes + size > question_bytes() {', 'if size != 0 && bytes + size >= question_bytes() {'),
    ('esc_quote', 'if c < 32 || c == 34 || c == 92 {\n      s = string_push_str(move s, subview(t, run, k));',
     'if c < 32 || c == 92 {\n      s = string_push_str(move s, subview(t, run, k));'),
    ('esc_tab', 's = string_push_str(move s, "\\\\t");', 's = string_push_str(move s, "\\\\u0009");'),
    ('hex_case', '  return 87 + d;', '  return 55 + d;'),
    ('id_index', 'id = string_push_int(move id, index);', 'id = string_push_int(move id, index + 1);'),
    ('id_twice', 'out = push_json_text(move out, id);', 'out = push_json_text(move out, kind);'),
    ('row_comma', 'out = string_push_char(move out, 44);', 'out = string_push_char(move out, 59);'),
    ('answer_raw', 'return push_json_text(move out, subview(answer, lo, hi));',
     'return push_json_text(move out, subview(answer, 0, hi));'),
    ('question_col', 'let question: String = clip_question(vec_get::<String>(questions, k));',
     'let question: String = clip_question(vec_get::<String>(item_ids, k));'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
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
            print(f'rs/{backend}: compile/verify failed:\n{show_err(err)}'); continue
        rows = {}
        for cell in args.cells.split(','):
            n, qb, cb = cell.split(':')
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n, qb, cb], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns per call over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<6} {n:<16} pruv {j['per_call_ns']:>14} hand {h['per_call_ns']:>14} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd_ = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd_)} in hand, '
          + ('same names in the same order' if pv == hd_ else f'DIFFER {pv} != {hd_}'))
    return pv != hd_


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
