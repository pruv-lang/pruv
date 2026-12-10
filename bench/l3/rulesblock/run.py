"""LMAP-AB runner: generated cases (boundaries + random) judged by Node on src/backend/common-rules.ts at Lair 657ef63e,
hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a small perf cell (M/L) against hand.
The hash is the trusted crate rulesha/ (`--rust-extern rulesha=...` to pruvc, `--extern rulesha=...` to rustc).
usage: run.py [--only cases|mutants|perf|hand] [--seed N] [--random N] [--rounds N] [--sizes M,L] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '657ef63e'
LAIR_FILE = 'src/backend/common-rules.ts'
LAIR_SHA256 = 'b4e6b234e4d4a7ba265fc99ab8ac44491025b9b2ba89dce633a828e25e100e80'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf', 'hand'], help='hand: judge hand Rust only (no compiler)')
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='2000,200000', help='perf lines for the M and L cells')
ap.add_argument('--lair-copy', help=f'a folder holding {LAIR_FILE} at {LAIR_COMMIT} (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)

# Known differences (README.md): KD-1, JS `\s` / `trim()` read Unicode spaces (U+00A0, U+FEFF, U+2028, ...); the port
# reads ASCII spaces. A case where TS and the spec judge differ and the port gives the spec answer is KD-1.
KNOWN = {'KD-1'}


# ---------------------------------------------------------------- the judge's Lair copy (LMAP-O form)
STUBS = ("const wire = (key) => key;\n"
         "class WireError extends Error { constructor(wire, message) { super(message); this.wire = wire; } }\n")
ATRIM = "const atrim = (s) => s.replace(/^[\\t\\n\\v\\f\\r ]+|[\\t\\n\\v\\f\\r ]+$/g, '');\n"
# KD-1 spec: these exact source pieces become ASCII whitespace reads (each must hit once).
SPEC_EDITS = [
    (r"const RULES_START = /^<!--\s*lair:rules:start\s+v1\s+hash=([a-f\d]{12})\b.*-->\s*$/;",
     r"const RULES_START = /^<!--[\t\n\v\f\r ]*lair:rules:start[\t\n\v\f\r ]+v1[\t\n\v\f\r ]+hash=([a-f\d]{12})\b.*-->[\t\n\v\f\r ]*$/;"),
    ("if (lines[j].trim() === RULES_END)", "if (atrim(lines[j]) === RULES_END)"),
    ("if (lines[0]?.trim() !== '---')", "if (atrim(lines[0]) !== '---')"),
    ("if (lines[i].trim() === '---')", "if (atrim(lines[i]) === '---')"),
    ("a.block.startText.trim() !== b.block.startText.trim()", "atrim(a.block.startText) !== atrim(b.block.startText)"),
]


def lair_copy():
    """rules.ts: lines 6-108 of the file as of LAIR_COMMIT (whole file pinned by SHA-256), the crypto import and stubs
    for the i18n import; spec.ts: the same with SPEC_EDITS."""
    if args.lair_copy:
        text = (Path(args.lair_copy) / LAIR_FILE).read_text()
    else:
        text = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{LAIR_FILE}'], capture_output=True,
                              text=True, check=True).stdout
    assert hashlib.sha256(text.encode()).hexdigest() == LAIR_SHA256, 'Lair source changed'
    lines = text.split('\n')
    assert lines[2] == "import { createHash } from 'node:crypto';", lines[2]
    assert lines[3] == "import { wire, WireError, type WireText } from '../shared/i18n/wire';", lines[3]
    assert lines[107] == '}' and lines[108] == '', lines[107:]
    body = '\n'.join(lines[5:108]) + '\n'
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    head = lines[2] + '\ntype WireText = string;\n' + STUBS
    (dst / 'rules.ts').write_text(head + body)
    sbody = body
    for old, new in SPEC_EDITS:
        assert sbody.count(old) == 1, old
        sbody = sbody.replace(old, new)
    assert '.trim()' not in sbody and '\\s' not in sbody
    (dst / 'spec.ts').write_text(head + ATRIM + sbody)
    return dst


# ---------------------------------------------------------------- cases
END = '<!-- lair:rules:end -->'


def normalize(b):
    return re.sub(r'\r\n?', '\n', b).rstrip('\n')


def hash12(b):
    return hashlib.sha256(normalize(b).encode()).hexdigest()[:12]


def marker(h):
    return (f'<!-- lair:rules:start v1 hash={h} — managed by Lair shared rules; edits here are reported as a conflict '
            'on the next apply -->')


H = '0123456789ab'
START_NEAR = [
    f'<!-- lair:rules:start v1 hash={H} -->', f'<!--lair:rules:start v1 hash={H}-->', f'<!--\tlair:rules:start\tv1\thash={H}\t-->\t',
    f'<!-- lair:rules:start v1 hash={H} -->   ', f'<!-- lair:rules:start v1 hash={H} --> x', f' <!-- lair:rules:start v1 hash={H} -->',
    f'<!-- lair:rules:start v1 hash={H}0 -->', f'<!-- lair:rules:start v1 hash={H[:11]} -->', f'<!-- lair:rules:start v1 hash={H.upper()} -->',
    f'<!-- lair:rules:start v1 hash={H}_ -->', f'<!-- lair:rules:start v1 hash={H}-->', f'<!-- lair:rules:start v1 hash={H}->',
    f'<!-- lair:rules:start v1 hash={H}- -->', f'<!-- lair:rules:start v1 hash={H}', f'<!-- lair:rules:start v1hash={H} -->',
    f'<!-- lair:rules:startv1 hash={H} -->', f'<!-- lair:rules:start v2 hash={H} -->', f'<!-- lair:rules:start v1 hash={H}   -->',
    f'<!-- lair:rules:start v1 hash={H} -->', f'<!-- lair:rules:start v1 hash={H} ', f'<!-- lair:rules:start v1 hash={H} --> ',
    f'<!-- lair:rules:start v1 hash={H} -->', f'<!-- lair:rules:start v1 hash={H} -->', f'<!-- lair:rules:start v1 hash={H} --> ',
    f'<!-- lair:rules:start v1 hash={H} -->﻿', f'<!-- lair:rules:start v1 hash={H}é-->', f'<!-- lair:rules:start v1 hash={H} 한 -->',
    f'<!-- lair:rules:start v1 hash={H}　-->', f'<!-- lair:rules:start v1 hash={H} -->　', f'<!-- lair:rules:start  v1  hash={H}-->-->',
    f'<!-- lair:rules:start v1 hash={H} -- >', f'<!-- lair:rules:start v1 hash={H}\x0b-->\x0c', f'<!--lair:rules:start v1 hash=-->',
    marker(H), marker('ffffffffffff'),
]
END_NEAR = [END, '  ' + END + '  ', '\t' + END, END + 'x', 'x' + END, ' ' + END, END + ' ', '﻿' + END,
            END + ' ', '<!-- lair:rules:end-->', '<!--  lair:rules:end -->', END + '\x0b', '　' + END]
PLAIN = ['', '', '', ' ', '\t', 'a', 'rule one', '- keep it short', '한글 줄', '---', ' --- ', '----', '--- x', ' ---',
         '--- ', 'title: x', ' ', ' ', '😀', '﻿', 'x y']
NL = ['\n', '\r\n', '\r']


def join(r, lines, uniform):
    nl = r.choice(NL)
    out = []
    for k, ln in enumerate(lines):
        if k:
            out.append(nl if uniform else r.choice(NL))
        out.append(ln)
    return ''.join(out)


def body_lines(r):
    return [r.choice(PLAIN) if r.random() < 0.6 else r.choice(['x', 'y z', 'rule ' + str(r.randint(0, 9))]) for _ in range(r.randint(0, 5))]


def block_lines(r, good=True):
    """A block whose marker holds the real hash of its body (or a near / wrong one)."""
    body = body_lines(r)
    h = hash12('\n'.join(body))
    k = r.random()
    if good or k < 0.4:
        start = marker(h) if r.random() < 0.6 else f'<!-- lair:rules:start v1 hash={h} -->'
    elif k < 0.7:
        start = r.choice(START_NEAR)
    else:
        start = marker('0' * 12)
    end = END if good or r.random() < 0.6 else r.choice(END_NEAR)
    return [start] + body + [end], body


def text_lines(r):
    lines = []
    if r.random() < 0.2:
        lines += ['---', 'title: x', '---' if r.random() < 0.8 else ' --- ']
    for _ in range(r.randint(0, 4)):
        lines.append(r.choice(PLAIN))
    nb = r.choices([0, 1, 2], [0.25, 0.6, 0.15])[0]
    for _ in range(nb):
        bl, _ = block_lines(r, r.random() < 0.7)
        at = r.randint(0, len(lines))
        lines[at:at] = bl
    for _ in range(r.randint(0, 3)):
        k = r.random()
        item = r.choice(START_NEAR) if k < 0.3 else r.choice(END_NEAR) if k < 0.5 else r.choice(PLAIN)
        lines.insert(r.randint(0, len(lines)), item)
    if r.random() < 0.3:
        lines.append('')
    return lines


def text(r):
    t = join(r, text_lines(r), r.random() < 0.6)
    return ('﻿' + t) if r.random() < 0.2 else t


def body(r):
    b = join(r, body_lines(r), r.random() < 0.5)
    if r.random() < 0.4:
        b += ''.join(r.choice(NL + ['\r\n\r', '\n\r']) for _ in range(r.randint(1, 3)))
    return b


def edit(r, t):
    """A near copy of t: one line changed, added or removed, or the spaces around the marker changed."""
    lines = re.split(r'\r\n|\n|\r', t)
    k = r.random()
    i = r.randrange(len(lines))
    if k < 0.25:
        lines[i] = lines[i] + r.choice([' ', '\t', 'x', ' '])
    elif k < 0.45:
        lines[i] = r.choice([' ', '\t', ' ']) + lines[i]
    elif k < 0.65:
        lines.insert(i, r.choice(PLAIN))
    elif k < 0.8 and len(lines) > 1:
        del lines[i]
    else:
        return t.replace('\n', '\r\n') if r.random() < 0.5 else t
    return '\n'.join(lines)


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    add = lambda p, a, b='': cases.append({'p': p, 'a': a.encode().hex(), 'b': b.encode().hex()})
    # boundaries: every near marker / end alone, as a block, after a BOM, with each newline kind
    fixed = ['', '﻿', '\n', '\r', '\r\n', '\n\n', '\r\r', '\r\n\r\n', '\n\r', '﻿\n', 'a', 'a\n', '﻿a',
             '\n\n\r\n', '\n\n\n\r\n\r\n', '\r\n\n\r\n', 'a\n\nb\r\n\r\nc\r\n', '﻿﻿', '---\n---', '---\nx']
    for s in START_NEAR:
        for e in END_NEAR[:6]:
            for nl in NL:
                fixed.append(nl.join([s, 'body', e]))
                fixed.append(nl.join(['pre', s, '', e, '', 'post']))
        fixed.append(s)
    for nl in NL:
        b = ['one', '', 'two', '', '']
        good = [marker(hash12('\n'.join(b)))] + b + [END]
        fixed += [nl.join(good), nl.join(good + ['']), nl.join(good + ['', '']), nl.join(good + ['', 'x']),
                  '﻿' + nl.join(['---', 'a: 1', '---', 'x'] + good), nl.join(good + good), nl.join(good[:3] + good),
                  nl.join(good[:-1]), nl.join(['x'] + good + ['', 'y']), nl.join(good[:1] + [END])]
    bodies = ['', '\n', '\r\n', '\r', 'a', 'a\n', 'a\r\n', 'a\r', 'a\r\r\n', 'a\n\r', '\na', '\r\na', 'a\n\nb', 'a\r\rb',
              'one\n\ntwo', 'one\ntwo\n\n', 'x\r\n\r\n\r\n', '한\r\n글', ' ', ' ', 'a' * 55, 'a' * 56, 'a' * 64]
    for t in fixed:
        add('F', t); add('R', t); add('Z', t); add('H', t)
        for b in (bodies if len(t) < 6 or t.startswith('﻿') else bodies[:8] + ['one\n\ntwo']):
            add('A', t, b)
    for b in bodies:
        add('Z', b); add('H', b)
    for _ in range(args.random):
        t = text(r)
        add('F', t); add('R', t)
        add('A', t, body(r))
        add('D', t, edit(r, t))
        add('D', text(r), text(r))
        b = body(r)
        add('Z', b); add('H', b)
    # apply of the same body (the "already the same" path), and edited after an apply
    for _ in range(args.random // 3):
        lines, bl = block_lines(r)
        t = join(r, ['pre'] + lines + ['post'], r.random() < 0.7)
        add('A', t, join(r, bl, True) + r.choice(['', '\n', '\r\n\n']))
        add('D', t, edit(r, t))
    return cases


def harness_line(cs):
    return ' '.join([cs['p'], cs['a'] or '~', cs['b'] or '~'])


# ---------------------------------------------------------------- build
rlib = WORK / 'librulesha.rlib'


def build_rlib():
    run([g.RUSTC, '-O', '--edition', '2021', '--crate-type', 'rlib', '--crate-name', 'rulesha', HERE / 'rulesha/lib.rs',
         '-o', rlib])


def short(err):
    if isinstance(err, list) and err:
        e = err[0]
        return f"{e.get('code')}: {e.get('file')}:{e.get('line')}: {str(e.get('message', ''))[:200]}"
    return str(err)[-400:]


def build(backend, tag=None, src=None):
    """Compile root.pruv for one back end and link one runner. If the back end rejects the root, every Pruv cell
    waits and the reason is returned."""
    out = WORK / (tag or f'rs_{backend}')
    out.mkdir(exist_ok=True)
    src = src or HERE / 'root.pruv'
    flags = ['--rust-extern', f'rulesha={rlib}', '--manifest', str(Path(src).with_name('pruv.json'))]
    built = g.compile_pruv('rs', str(src), str(out), backend, flags) if args.only != 'hand' else {'rc': 1, 'errors': 'hand only'}
    extra, wait, sol = [], None, None
    if built['rc']:
        wait = built['errors'] or built['stderr']
    else:
        sol = built['rs']
        if built['ll']:
            extra, err = g.build_llvm_objects(built['ll'], 'rulesblock', str(out))
            if err:
                wait, sol, extra = err, None, []
    stub = out / 'stub.rs'
    stub.write_text('pub fn find_block_code(_: &str, _: &mut [i64]) -> i64 { unreachable!() }\n'
                    'pub fn find_block_text(_: &str, _: i64) -> String { unreachable!() }\n'
                    'pub fn apply_block(_: &str, _: &str) -> Result<String, i64> { unreachable!() }\n'
                    'pub fn remove_block(_: &str) -> Result<String, i64> { unreachable!() }\n'
                    'pub fn block_edited(_: &str, _: &str) -> bool { unreachable!() }\n'
                    'pub fn normalize_body(_: &str) -> String { unreachable!() }\n'
                    'pub fn block_hash(_: &str) -> String { unreachable!() }\n')
    hsrc = ((HERE / 'harness.rs').read_text().replace('@SOL@', sol or str(stub))
            .replace('@HAVE@', 'true' if sol else 'false').replace('@HAND@', str(HERE / 'hand/rules.rs'))
            .replace('@LLVM_BYTES@', 'impl Bytes for sol::pruv_owned::PruvText { fn b(&self) -> Vec<u8> '
                     '{ self.as_slice().to_vec() } }' if sol and built['ll'] else ''))
    harness = out / 'main.rs'
    harness.write_text(hsrc)
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), '--extern', f'rulesha={rlib}',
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
            diffs.append((lane, cs['p'], bytes.fromhex(cs['a']).decode()[:120], bytes.fromhex(cs['b']).decode()[:60], ts[:120], res[lane][:120]))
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
        for d in diffs[:8]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits)
MUTANTS = [
    ('space_vt', 'return b == 32 || (b >= 9 && b <= 13);', 'return b == 32 || (b >= 9 && b <= 12);'),
    ('hex_g', '(b >= 97 && b <= 102);', '(b >= 97 && b <= 103);'),
    ('word_skip', 'if after < hi && is_word(text[after]) {', 'if after < hi && false {'),
    ('crlf_tie', 'return crlf > lf;', 'return crlf >= lf;'),
    ('lf_every', '} else if i == from || i > next {', '} else {'),
    ('split_cr', 'text[i] == 13 && i + 1 < len(text) && text[i + 1] == 10', 'text[i] == 13 && i + 1 < len(text) && text[i + 1] == 13'),
    ('scan_q7', 'while q + 6 <= z', 'while q + 7 <= z'),
    ('drop_tail', 'while last > start && vec_get', 'while false && last > start && vec_get'),
    ('empty_after', 'if after + 1 < n && vec_get', 'if after + 2 < n && vec_get'),
    ('edited_body', '|| !string_eq(a.body, b.body);', ';'),
    ('edited_none', 'return b.code != NONE;', 'return false;'),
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
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<8} lines={n:<7} bytes={j['bytes']:<9} pruv {j['median_ns']:>11} hand {h['median_ns']:>11} "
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
