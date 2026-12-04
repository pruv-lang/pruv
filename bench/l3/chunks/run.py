"""LMAP-T runner: generated cases (boundaries + random) judged by Node on the Lair sources at 657ef63e, hand Rust and
Pruv compared on rs/rust and rs/llvm. On rs/llvm the full root stops at the exact `codegen/unsupported_type` error
(`join_range_parts` takes a `Vec<String>`: L-LG13), so the J cells print `wait`; a copy where that entry is not `pub`
builds and the T cells (`split_text_test`) run. Mutants of root.pruv; a small perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, itertools, json, random, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '657ef63e'
CHUNKER, CONTEXT = 'src/documents/chunker.ts', 'src/documents/context.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='2000,50000', help='perf n (texts and range lists) for the M and L cells')
ap.add_argument('--lair-copy', help='a folder holding the two files at LAIR_COMMIT under src/ (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
SRC, MANIFEST = HERE / 'root.pruv', HERE / 'pruv.json'
# The exact rs/llvm refusal: an entry with a `Vec<String>` param has no C ABI (L-LG13).
LLVM_WAIT = 'host entry crate::join_range_parts has owned collections in its signature, which have no C ABI'
TEXT_RUST = 'fn sol_text(s: String) -> String { s }'
TEXT_LLVM = 'fn sol_text(s: sol::pruv_owned::PruvOwned<u8>) -> String { s.into_string().unwrap() }'
JOIN_PUB = 'pub fn join_range_parts(parts: Vec<String>) -> String ! alloc'

# The exact source lines judged (asserted once each).
CHUNKER_LINES = [
    'export function splitText(text: string, max: number): string[] {\n'
    '  const out: string[] = [];\n'
    '  let rest = text.trim();\n'
    '  while (rest.length > max) {\n'
    "    let cut = rest.lastIndexOf('\\n', max);\n"
    "    if (cut < max * 0.5) cut = rest.lastIndexOf(' ', max);\n"
    '    if (cut < max * 0.5) cut = max;\n'
    '    // 서로게이트 쌍 가운데를 자르지 않는다\n'
    '    const code = rest.charCodeAt(cut - 1);\n'
    '    if (code >= 0xd800 && code <= 0xdbff) cut -= 1;\n'
    '    out.push(rest.slice(0, cut).trim());\n'
    '    rest = rest.slice(cut).trim();\n'
    '  }\n'
    '  if (rest) out.push(rest);\n'
    '  return out.filter(Boolean);\n'
    '}',
]
CONTEXT_LINES = [
    'export function joinRangeParts(parts: string[]): string {\n'
    "  const full = parts.join(', ');\n"
    '  if (full.length <= 400) return full;\n'
    "  let kept = '';\n"
    '  for (const part of parts) {\n'
    '    const next = kept ? `${kept}, ${part}` : part;\n'
    '    if (next.length + 3 > 400) break;\n'
    '    kept = next;\n'
    '  }\n'
    '  return `${kept}, …`;\n'
    '}',
]


# ---------------------------------------------------------------- cases
def lair_copy():
    """chunks.ts: the judged lines of the two files as of LAIR_COMMIT (git show, or --lair-copy)."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    out = []
    for f, wanted in ((CHUNKER, CHUNKER_LINES), (CONTEXT, CONTEXT_LINES)):
        if args.lair_copy:
            text = (Path(args.lair_copy) / f).read_text()
        else:
            text = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                                  check=True).stdout
        lines = text.split('\n')
        for w in wanted:
            n = w.count('\n') + 1
            hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
            assert hits == 1, (f, w[:50], hits)
            out.append(w)
    (dst / 'chunks.ts').write_text('\n'.join(out) + '\n')
    return dst


# Tokens near every boundary: ASCII text, the two cut characters, ASCII white space, 2/3-byte (one unit) and 4-byte
# (two units) chars, and the KD-1 Unicode spaces.
SMALL = ['a', ' ', '\n', '\U0001F980', 'é']
TOKENS = (['a', 'bc', 'word', ' ', '  ', '\n', '\n\n', '\t', '\r\n', '\x0b', '\x0c', 'é', '한', '\U0001F980',
           '\U0001F600\U0001F600', 'a\U0001F980', ' \U0001F980', '\n\U0001F980']
          + [' ', '　', '﻿', ' ', ' ', ' ', ' ', ' ', ' ', '\u0085', '​'])
PARTS = ['1', '3-5', '12', '100-120', '', 'é', '\U0001F980', '한글', ', ', 'x' * 7]


def units(s):
    return len(s.encode('utf-16-le')) // 2


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    # splitText: every text of up to 5 SMALL tokens at max 2..7
    for n in range(6):
        for combo in itertools.product(SMALL, repeat=n):
            t = ''.join(combo)
            for m in range(2, 8):
                cases.append(('T', m, t))
    # pinned shapes: a cut char exactly at max, at max + 1, at 2 * cut == max and one below; a pair across max
    for m in (2, 3, 4, 5, 8, 9, 10, 17, 400):
        for at in sorted({m // 2 - 1, m // 2, (m + 1) // 2, m - 1, m, m + 1}):
            if at < 1:
                continue
            for ch in ('\n', ' ', '\t'):
                cases.append(('T', m, 'a' * at + ch + 'b' * (m + 3)))
                cases.append(('T', m, 'a' * at + ch + 'b' * (m + 3) + '\n' + 'c' * (m + 2)))
            for k in (0, 1, 2):
                cases.append(('T', m, 'a' * (at - 1 + k) + '\U0001F980' + 'b' * (m + 2)))
                cases.append(('T', m, '\U0001F980' * (at + k)))
    for _ in range(args.random):
        t = ''.join(r.choice(TOKENS) for _ in range(r.randint(0, 30)))
        cases.append(('T', r.choice([2, 3, 4, 5, 6, 7, 8, 10, 13, 16, 20, 40]), t))
    for _ in range(args.random // 6):
        t = ''.join(r.choice(TOKENS) for _ in range(r.randint(100, 600)))
        cases.append(('T', r.choice([40, 100, 200, 400, 1200]), t))
    # joinRangeParts: lists whose full join is 399/400/401 units, first part alone near and over the limit,
    # kept + 3 exactly at 400, empty parts in front, two-unit chars.
    J = lambda parts: cases.append(('J', parts))
    J([])
    J([''])
    for L in (1, 2, 3, 5, 8, 13, 48, 98, 131, 198):
        for unit in ('x', '\U0001F980', 'é'):
            w = units(unit)
            if L % w:
                continue
            p = unit * (L // w)
            n0 = max(1, 400 // (L + 2) - 1)
            for n in range(n0, n0 + 4):
                J([p] * n)
                J([''] + [p] * n)
                J([p] * n + ['z'])
    for L in (394, 395, 396, 397, 398, 399, 400, 401, 402):
        J(['x' * L])
        J(['x' * L, 'y'])
        J(['\U0001F980' * (L // 2) + 'x' * (L % 2), 'y'])
        J(['', 'x' * L, 'y'])
        J(['a', 'x' * (L - 3), 'y'])
        J(['ab', 'x' * (L - 5), 'y' * 3])
    for _ in range(args.random):
        n = r.randint(0, 160)
        J([r.choice(PARTS) if r.random() < 0.8 else ''.join(r.choice(TOKENS) for _ in range(r.randint(0, 40)))
           for _ in range(n)])
    return cases


def hexw(s):
    return 'x' + s.encode('utf-8').hex()


def harness_line(cs):
    if cs[0] == 'T':
        return f'T {cs[1]} {hexw(cs[2])}'
    return ' '.join(['J'] + [hexw(p) for p in cs[1]])


def compile_pkg(backend, out, src=SRC):
    return g.compile_pruv('rs', str(src), str(out), backend, ['--manifest', str(Path(src).parent / 'pruv.json')])


def build(backend, tag, src=SRC):
    """Returns (exe, err, wait). On rs/llvm the exact refusal for `join_range_parts` is checked, then a copy where it
    is not `pub` is built with the J cells printing `wait`."""
    out = WORK / tag
    out.mkdir(exist_ok=True)
    r = compile_pkg(backend, out, src)
    wait = None
    if r['rc']:
        errs = r['errors']
        if not (backend == 'llvm' and errs and errs[0].get('stage') == 'codegen'
                and errs[0].get('code') == 'unsupported_type' and errs[0].get('message') == LLVM_WAIT):
            return None, errs or r['stderr'], None
        wait = errs[0]['message']
        text = Path(src).read_text()
        assert text.count(JOIN_PUB) == 1
        cp = out / 'nojoin'
        cp.mkdir(exist_ok=True)
        (cp / 'pruv.json').write_text(MANIFEST.read_text())
        (cp / 'root.pruv').write_text(text.replace(JOIN_PUB, JOIN_PUB[4:]))
        r = compile_pkg(backend, out, cp / 'root.pruv')
        if r['rc']:
            return None, r['errors'] or r['stderr'], None
    harness = out / 'main.rs'
    join = 'None' if wait else 'Some(sol::join_range_parts(parts))'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', r['rs']).replace('@HAND@', str(HERE / 'hand/chunks.rs'))
                       .replace('@SOLJOIN@', join).replace('@SOLTEXT@', TEXT_LLVM if r.get('ll') else TEXT_RUST))
    extra = []
    if r.get('ll'):
        extra, error = g.build_llvm_objects(r['ll'], tag, str(out))
        if error:
            raise RuntimeError(error)
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe)] + [str(x) for x in extra],
                       capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return exe, None, wait


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.txt')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.splitlines()
    assert len(expect) == len(cases)
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.splitlines()
    diffs, kd, waits = [], [], 0
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('|')
        ts, want = e.split('|')
        if ts != want:                    # only KD-1 makes the spec column differ (judge.mjs)
            kd.append(cs)
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if lane == 'pruv' and s == 'wait':
                waits += 1
                continue
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd, waits), None


def run_cases(cases, expect):
    failed = False
    ops = {}
    for cs in cases:
        ops[cs[0]] = ops.get(cs[0], 0) + 1
    for _, backend in c.PAIRS:
        exe, err, wait = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd, waits = res
        by = {}
        for _, cs, _, _ in diffs:
            by[cs[0]] = by.get(cs[0], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {ops}, {len(diffs)} unexplained differences {by}; KD-1 judged by spec: '
              f'{len(kd)} {[ascii(k) for k in kd[:3]]}; pruv wait: {waits}'
              + (f' (L-LG13: codegen/unsupported_type "{wait}")' if wait else ''))
        for d in diffs[:10]:
            print('  DIFF', ascii(d))
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('limit_401', '  if units(full) <= 400 {', '  if units(full) <= 401 {'),
    ('limit_bytes', '  if units(full) <= 400 {', '  if len(full) <= 400 {'),
    ('room_2', '    if next + 3 > 400 {', '    if next + 2 > 400 {'),
    ('room_ge', '    if next + 3 > 400 {', '    if next + 3 >= 400 {'),
    ('sep_count_1', '      next = size + 2 + part;', '      next = size + 1 + part;'),
    ('tail_ascii', 'return push_word(move kept, ", …");', 'return push_word(move kept, ", ...");'),
    ('kept_by_count', '    let mut next: i64 = part;\n    if len(kept) > 0 {', '    let mut next: i64 = part;\n    if k > 0 {'),
    ('pair_one_unit', '  if c >= 240 {\n    return 2;', '  if c >= 240 {\n    return 1;'),
    ('half_strict', '    if 2 * cut < max {\n      cut = last_unit_of', '    if 2 * cut <= max {\n      cut = last_unit_of'),
    ('no_newline_first', 'let mut cut: i64 = last_unit_of(text, lo, hi, 10, max);', 'let mut cut: i64 = last_unit_of(text, lo, hi, 32, max);'),
    ('search_below_max', '  while i < hi && u <= max\n', '  while i < hi && u < max\n'),
    ('no_pair_step', '    if high_before(text, lo, hi, cut) {\n      cut = cut - 1;', '    if false {\n      cut = cut - 1;'),
    ('keep_empty', '    if b > a {\n      out = vec_push', '    if b >= a {\n      out = vec_push'),
    ('no_piece_trim', '    let b: i64 = trim_end(text, a, at);', '    let b: i64 = at;'),
    ('space_no_tab', '  return c == 32 || (c >= 9 && c <= 13);', '  return c == 32 || (c >= 10 && c <= 13);'),
    ('last_keep_empty', '  if lo < hi {\n    out = vec_push', '  if lo <= hi {\n    out = vec_push'),
    ('longer_ge', '    if u > max {\n      return true;', '    if u >= max {\n      return true;'),
]
# Equivalent by construction: `rest` is trimmed, so `rest.slice(0, cut)` (cut >= 1) starts with a non-space byte and is
# never empty after `trim()`; the TS `filter(Boolean)` drops nothing (README: accident, kept for structure).
EQUIVALENT = {'keep_empty'}


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    src = SRC.read_text()
    results = []
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'pruv.json').write_text(MANIFEST.read_text())
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err, _ = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
            if status == 'SURVIVED' and name in EQUIVALENT:
                status = 'survived, equivalent (piece never empty)'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf
def run_perf():
    for _, backend in c.PAIRS:
        exe, err, wait = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for n in args.sizes.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)'
              + (' join: wait (L-LG13)' if wait else ''))
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<8} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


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
