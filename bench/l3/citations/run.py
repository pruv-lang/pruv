"""LMAP-AE runner: generated cases (boundaries + random) judged by Node on Lair src/shared/evidence.ts at 657ef63e,
hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a small perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '657ef63e'
LAIR_FILES = ['src/shared/evidence.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,200000', help='perf text length (UTF-16 units) for the M and L cells')
ap.add_argument('--lair-copy', help='a dir that already holds LAIR_FILES at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
FLAGS = ['--manifest', str(HERE / 'pruv.json')]
KEY_START = '// ---------------------------------------------------------------- citeKey\n'
KEY_END = '// ---------------------------------------------------------------- excludedRanges\n'


# ---------------------------------------------------------------- cases
def lair_copy():
    """evidence.ts as of LAIR_COMMIT, read with git show (the judge cuts the pieces out of it)."""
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
    """UTF-16 code units of a Python string; ints pass through (lone surrogates)."""
    out = []
    for part in (s if isinstance(s, list) else [s]):
        if isinstance(part, int):
            out.append(part)
        else:
            b = part.encode('utf-16-le', 'surrogatepass')
            out += [b[i] | b[i + 1] << 8 for i in range(0, len(b), 2)]
    return out


JS_SPACE = ['\t', '\n', '\x0b', '\x0c', '\r', ' ', '\xa0', ' ', ' ', ' ', ' ', ' ', ' ',
            ' ', ' ', '　', '﻿']
NOT_SPACE = ['\x85', '​', '\x08', '\x0e', '\x1c', '\x1f', '᠎']
DIGITS = ['0', '1', '9', '01', '10', '000001', '999999', '123456', '0000000', '1234567', '١', '０', '¹']


def keys():
    out = ['', 'S1-1', 'S0-1', 'S1-0', 'S00-01', 'S000001-000001', 'S999999-999999', 'S1234567-1', 'S1-1234567', 's1-1',
           'S1-', 'S-1', 'S1', 'S1--1', 'S1-1x', 'xS1-1', 'S 1-1', 'S1 -1', 'S1- 1', 'S1-1,S2-2', '[S1-1]', 'S١-1',
           'S０-1', 'S1-1\x00', 'S+1-1', 'S1-1.0']
    for sp in JS_SPACE + NOT_SPACE:
        out += [f'{sp}S2-3', f'S2-3{sp}', f'{sp}{sp}S4-5{sp}', f'S2{sp}-3']
    return out


def texts():
    t = ['', '[', ']', '[]', '[S1-1]', '[S0-1]', '[S1-0]', '[ S1-1 ]', '[S1-1 ,S2-2]', '[S1-1,S2-2, S3-3]', '[S1-1,]',
         '[,S1-1]', '[S1-1 S2-2]', '[S1-1][S2-2]', '[[S1-1]]', '[S1-1', 'S1-1]', '[S1234567-1]', '[S123456-123456]',
         '[S1-1234567]', '[S1-1,S1234567-1]', '[S0-0,S1-1]', '[S1-1,S0-1]', '[S01-001]', '[s1-1]', '[S1-1\n]',
         '[\nS1-1\n]', '[　S1-1﻿]', '[\x85S1-1]', '[​S1-1]', '[S1-1\xa0, S2-2]', '😀[S1-1]',
         '[S1-1]😀[S2-2]', 'a[S5-6]b[S5-6]c[S6-5]', '[S1-1](x)', '[S1-1] (x)', '![S1-1](x)', '[a](b)[S1-1]',
         '[a [S1-1]](u)', '[S1-1](u)[S2-2]', '[x](a[S1-1])', '`[S1-1]`', '``[S1-1]``', '`` [S1-1] `', '` `[S1-1]`',
         '`a``b`[S1-1]', '```\n[S1-1]\n```\n[S2-2]', '```\n[S1-1]\n``\n[S2-2]', '```\n[S1-1]\n````\n[S2-2]',
         '````\n[S1-1]\n```\n[S2-2]', '~~~\n[S1-1]\n~~~\n[S2-2]', '~~~\n[S1-1]\n```\n[S2-2]', '```\n[S1-1]',
         '   ```\n[S1-1]\n   ```\n[S2-2]', '    ```\n[S1-1]\n```\n[S2-2]', '```js\n[S1-1]\n``` \n[S2-2]',
         '```\n[S1-1]\n``` x\n[S2-2]', '```\n[S1-1]\n```　\n[S2-2]', '```\r\n[S1-1]\r\n```\r\n[S2-2]',
         '``\n[S1-1]\n``', '~~\n[S1-1]', '`~~~\n[S1-1]', '\t```\n[S1-1]\n```', '```\n```\n[S1-1]', 'x```\n[S1-1]',
         '[S1-1]\n```\n[S2-2]\n```\n[S3-3]', '`[S1-1]\n```\n`[S2-2]', '[a`](b)` [S1-1]', '`[a](b`)[S1-1]',
         '[a](b)`[S1-1]`', '[S1-1`](x)`', '![x](y)![S1-1](z)', '!![S1-1](z)', '[a]\n(b)[S1-1]', '[a](\nb)[S1-1]',
         '[a]](b)[S1-1]', '[a](b))[S1-1]', '[S1-1]](x)', '[[a](b)][S1-1]', '[ S1-1 , S2-2 , S1-1 ]',
         '[S1-1][S1-2]', '[S1-1,S1-2,S2-1,S1-1]', '[S2-1] [S1-2] [S2-2] [S1-2]', '[a](b) `c` [S1-1]']
    t += [[0xD800] + u('[S1-1]'), u('[S1-') + [0xDC00] + u('1]'), u('[S1-1]') + [0xDBFF], u('`') + [0xD83D] + u('`[S1-1]')]
    return t


def rnd_text(r):
    pieces = ['[', ']', '(', ')', '`', '``', '```', '~~~', '!', '\n', ' ', '\t', ',', 'S', '-', '1', '12', '0', '9',
              '1234567', 'S1-1', 'S12-3', '[S1-2]', '[S3-4, S5-6]', 'a', '한', '😀', '　', '\r\n', '   ', [0xD800]]
    out = []
    for _ in range(r.randint(0, 24)):
        out += u(r.choice(pieces)) if not isinstance(p := r.choice(pieces), list) else p
    return out


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    for k in keys():
        cases.append({'p': 'P', 'u': u(k)})
    for s in [0, 1, 9, 10, 99, 100, 123456, 999999]:
        for cc in [0, 1, 9, 10, 999999]:
            cases.append({'p': 'K', 's': s, 'c': cc})
    for t in texts():
        x = t if isinstance(t, list) else u(t)
        for p in 'XFU':
            cases.append({'p': p, 'u': x})
    for _ in range(args.random):
        x = rnd_text(r)
        cases.append({'p': r.choice('XFU'), 'u': x})
        cases.append({'p': 'P', 'u': u(r.choice(keys())) if r.random() < 0.3 else
                      u(''.join(r.choice(['S', '-', '1', '0', '9', ' ', '　', 'x', '1234567']) for _ in range(r.randint(0, 6))))})
        cases.append({'p': 'K', 's': r.randint(0, 999999), 'c': r.randint(0, 999999)})
    return cases


def hexu(units):
    return ''.join(f'{x:04x}' for x in units)


def harness_line(cs):
    if cs['p'] == 'K':
        return f"K {cs['s']} {cs['c']}"
    return f"{cs['p']} {hexu(cs['u'])}"


OUTIMPL = ('impl Out for sol::pruv_owned::PruvOwned<u8> '
           '{ fn text(self) -> String { String::from_utf8(self.as_slice().to_vec()).unwrap() } }\n'
           'impl<T> Seq<T> for sol::pruv_owned::PruvOwned<T> { fn items(&self) -> &[T] { self.as_slice() } }')


def build(backend, src, tag, no_key=False):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    if no_key:
        text = src.read_text()
        i, j = text.index(KEY_START), text.index(KEY_END)
        src = out / 'root.pruv'
        src.write_text(text[:i] + text[j:])
        (out / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    flags = ['--manifest', str(out / 'pruv.json')] if no_key else FLAGS
    built = g.compile_pruv('rs', str(src), str(out), backend, flags)
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, err = g.build_llvm_objects(built['ll'], 'citations', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'citations.rs'))
                       .replace('@OUTIMPL@', OUTIMPL if built['ll'] else '')
                       .replace('@SOLKEY@', '"wait".to_string()' if no_key else 'sol::cite_key(sol::CiteRef { s, c }).text()'))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return exe, None


def build_backend(backend):
    """root.pruv on one back end; on rs/llvm an exact LG-25 refusal of citeKey (codegen/unsupported_type for integer
    text) builds the rest without citeKey and reports citeKey as wait."""
    exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
    if not err:
        return exe, None, False
    lg25 = (backend == 'llvm' and isinstance(err, list) and err
            and all(str(e.get('code', '')).endswith('unsupported_type') and 'integer text' in e.get('message', '') for e in err))
    if not lg25:
        return None, err, False
    print(f"rs/llvm: citeKey wait (LG-25: {err[0].get('message', '')[:100]})")
    exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}_nokey', no_key=True)
    return exe, err, True


def compare(exe, cases, expect, lanes=('hand', 'pruv'), no_key=False):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.splitlines()
    diffs = []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('|')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if lane == 'pruv' and no_key and cs['p'] == 'K':
                continue
            if res[lane] != e:
                diffs.append((lane, cs['p'], json.dumps(cs)[:160], e, res[lane]))
    return diffs, None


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


def show_err(err):
    for e in (err if isinstance(err, list) else [err]):
        print('  ', json.dumps(e)[:400] if not isinstance(e, dict) else
              f"{e.get('line')} {e.get('code')} {e.get('message', '')[:110]} {json.dumps(e.get('counterexample', {}))[:240]}")


def run_cases(cases, expect):
    failed = False
    by_piece = {}
    for cs in cases:
        by_piece[cs['p']] = by_piece.get(cs['p'], 0) + 1
    for _, backend in c.PAIRS:
        exe, err, no_key = build_backend(backend)
        if err:
            print(f'rs/{backend}: compile/verify failed:'); failed = True; show_err(err)
            continue
        diffs, err = compare(exe, cases, expect, no_key=no_key)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for d in diffs:
            by[f'{d[0]}:{d[1]}'] = by.get(f'{d[0]}:{d[1]}', 0) + 1
        wait = ' (Pruv K skipped: wait)' if no_key else ''
        print(f'rs/{backend}: {len(cases)} cases {by_piece}{wait}, {len(diffs)} unexplained differences {by}; '
              f'known differences: none')
        for d in diffs[:12]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
# (name, [(old, new, count)]): every occurrence of `old` is replaced; `count` pins how many there are.
MUTANTS = [
    ('space_no_feff', [(' || u == 12288 || u == 65279;', ' || u == 12288;', 1)]),
    ('digits_7', [('d - (at + 1) > 6', 'd - (at + 1) > 7', 1)]),
    ('pair_no_dash', [('|| d >= n || text[d] != 45 {', '|| d >= n {', 1)]),
    ('parse_allow_zero', [('  if p.s >= 1 && p.c >= 1 {\n    return Some', '  if p.s >= 0 && p.c >= 1 {\n    return Some', 1)]),
    ('parse_prefix', [('  if p.end != len(t) {', '  if p.end < 0 {', 1)]),
    ('fence_4_spaces', [('t - start < 3 && text[t] == 32', 't - start < 4 && text[t] == 32', 1)]),
    ('fence_close_any_len', [(' && r - t >= mark_len && ', ' && ', 1)]),
    ('fence_close_other_mark', [('open && i64(text[t]) == mark && ', 'open && ', 1)]),
    ('fence_open_2', [('let open: bool = r - t >= 3;', 'let open: bool = r - t >= 2;', 1)]),
    ('inline_skip_run_1', [('    if close < 0 {\n      i = i + run;', '    if close < 0 {\n      i = i + 1;', 1)]),
    ('link_no_bang', [('if text[p] == 33 && p + 1 < n && text[p + 1] == 91 {', 'if false {', 1)]),
    ('link_ignore_ranges', [('    if !in_ranges(ranges, p) {\n      ranges = vec_push',
                             '    if true {\n      ranges = vec_push', 1)]),
    # Ties never reach merge_runs (an inline or link start inside a fence, or a link start inside inline code, is
    # skipped, and the three kinds start on different units), so `< best` -> `<= best` is an equivalent mutant; this one
    # drops the link run's place in the order instead.
    ('merge_links_last', [('if z < n && (pick == 0 || vec_get::<Span>(ranges, z).a < best) {', 'if z < n && pick == 0 {', 1)]),
    ('group_no_comma', [('while j < n && text[j] == 44', 'while j < n && text[j] == 59', 1)]),
    ('overlap_touch', [('if start < vec_get::<Span>(skip, k).b && end > vec_get::<Span>(skip, k).a {',
                        'if start <= vec_get::<Span>(skip, k).b && end >= vec_get::<Span>(skip, k).a {', 1)]),
    ('unique_by_s', [('vec_get::<CiteRef>(list, k).s == s && vec_get::<CiteRef>(list, k).c == c',
                      'vec_get::<CiteRef>(list, k).s == s', 1)]),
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
        exe, err, _ = build_backend(backend)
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
