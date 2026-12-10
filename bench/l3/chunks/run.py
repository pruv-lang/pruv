"""LMAP-T runner (re-pinned by LMAP-ADA to Lair dc75b4738): fixed and generated cases judged by Node on the judged line
ranges of the pinned Lair sources, hand Rust and Pruv compared on rs/rust and rs/llvm. Structure check (fns and types),
mutants of root.pruv, a small perf cell (M/L, time and memory) against hand.
usage: run.py [--only cases|structure|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, itertools, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
CHUNKER, CONTEXT = 'src/documents/chunker.ts', 'src/documents/context.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'structure', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='2000,50000', help='perf n (texts and range lists) for the M and L cells')
ap.add_argument('--lair-copy', help='a folder holding the two files at LAIR_COMMIT under src/ (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
SRC, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/chunks.rs'
# The judged lines at LAIR_COMMIT: (file, first line, last line, sha256 of the lines joined by '\n'). Each range is
# asserted by number and hash, so a different file cannot pass. `splitText`, then `joinRangeParts`.
RANGES = [
    (CHUNKER, 7, 22, 'a963752892e0da5c229d71066146b4d773a517957b1ea18cddfb94d3d6a06c42'),
    (CONTEXT, 103, 113, 'cc69149700b4b9a9d8150d94a9946db7126368b6df5472d5cfd743cb5b0b73e6'),
]
# spec.ts: the judged text with every `.trim()` replaced by a strip of ASCII 9..13 and 32 (README KD-1).
TRIM_CALL, TRIM_HITS = r'\.trim\(\)', 3
ASCII_TRIM = ".replace(/^[\\t\\n\\v\\f\\r ]+|[\\t\\n\\v\\f\\r ]+$/g, '')"


# ---------------------------------------------------------------- cases
def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """chunks.ts (the judged ranges; both functions are already exported) and spec.ts (chunks.ts with the KD-1 edit)."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    cuts = []
    for path, a, b, h in RANGES:
        w = '\n'.join(source_text(path).split('\n')[a - 1:b])
        assert hashlib.sha256(w.encode()).hexdigest() == h, (path, a, b)
        cuts.append(w)
    print(f'source: {sum(b - a + 1 for _, a, b, _ in RANGES)} lines in {len(RANGES)} ranges match {LAIR_COMMIT} (number, sha256)')
    text = '\n'.join(cuts) + '\n'
    (dst / 'chunks.ts').write_text(text)
    spec_text, hits = re.subn(TRIM_CALL, lambda _: ASCII_TRIM, text)
    assert hits == TRIM_HITS, hits
    (dst / 'spec.ts').write_text(spec_text)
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


def fixed_cases():
    """Inputs the generators rarely make exactly."""
    t = [('T', 8, ''), ('T', 8, ' \t\n\x0b\x0c\r  '), ('T', 8, 'abcd efg'), ('T', 8, '  abcd efg  '),
         ('T', 8, 'abcdef\U0001F980'), ('T', 2, 'a\U0001F980b'), ('T', 2, '\U0001F980\U0001F980'),
         ('T', 2, 'ab\U0001F980\U0001F980')]
    j = [('J', []), ('J', ['one']), ('J', ['x' * 199, 'y' * 199]), ('J', ['x' * 199, 'y' * 200]),
         ('J', ['x' * 400]), ('J', ['x' * 401])]
    assert [units(', '.join(p)) for _, p in j[2:]] == [400, 401, 400, 401]
    return t + j


def gen_cases():
    r = random.Random(args.seed)
    cases = fixed_cases()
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
    """Returns (exe, err)."""
    out = WORK / tag
    out.mkdir(exist_ok=True)
    r = compile_pkg(backend, out, src)
    if r['rc']:
        return None, r['errors'] or r['stderr']
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', r['rs']).replace('@HAND@', str(HAND)))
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
    return exe, None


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
    assert len(got) == len(cases), (len(got), len(cases))
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('|')
        ts, want = e.split('|')
        if ts != want:                    # only KD-1 makes the spec column differ (judge.mjs)
            kd.append(cs)
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def run_cases(cases, expect):
    failed = False
    ops = {}
    for cs in cases:
        ops[cs[0]] = ops.get(cs[0], 0) + 1
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by = {}
        for _, cs, _, _ in diffs:
            by[cs[0]] = by.get(cs[0], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {ops} (fixed {len(fixed_cases())}), {len(diffs)} unexplained differences {by}; '
              f'KD-1 judged by spec: {len(kd)} {[ascii(k) for k in kd[:3]]}')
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
    ('tail_ascii', 'kept = string_push_str(move kept, ", …");', 'kept = string_push_str(move kept, ", ...");'),
    ('kept_by_count', '    let mut next: usize = part;\n    if len(kept) > 0 {', '    let mut next: usize = part;\n    if k > 0 {'),
    ('pair_one_unit', '  if c >= 240 {\n    return 2;', '  if c >= 240 {\n    return 1;'),
    ('half_strict', '      if 2 * u >= max {', '      if 2 * u > max {'),
    ('no_newline_first', 'match cut_of(last_unit_of(text, lo, hi, 10, max), max) {', 'match cut_of(last_unit_of(text, lo, hi, 32, max), max) {'),
    ('search_below_max', '  while i < hi && u <= max\n', '  while i < hi && u < max\n'),
    ('no_pair_step', '    if high_before(text, lo, hi, cut) {\n      cut = cut - 1;', '    if false {\n      cut = cut - 1;'),
    ('keep_empty', '    if b > a {\n      out = vec_push', '    if b >= a {\n      out = vec_push'),
    ('no_piece_trim', '    let b: usize = trim_end(text, a, at);', '    let b: usize = at;'),
    ('space_no_tab', '  return c == 32 || (c >= 9 && c <= 13);', '  return c == 32 || (c >= 10 && c <= 13);'),
    ('last_keep_empty', '  if lo < hi {\n    out = vec_push', '  if lo <= hi {\n    out = vec_push'),
    ('longer_ge', '    if u > max {\n      return true;', '    if u >= max {\n      return true;'),
    ('none_as_zero', '  let mut found: Option<usize> = None;', '  let mut found: Option<usize> = Some(0);'),
    ('trim_one_side', 'out = vec_push::<String>(move out, piece(text, a, b));', 'out = vec_push::<String>(move out, piece(text, a, at));'),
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
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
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


# ---------------------------------------------------------------- structure
def check_structure():
    """root.pruv against the hand: the same fns and the same types (structs / enums with their member names) in file
    order, and per fn the same count of loops and pushes."""
    hand = re.sub(r'//[^\n]*', '', HAND.read_text())
    root = re.sub(r'(?m)^\s*//[^\n]*', '', SRC.read_text())

    def fns(src):
        return re.findall(r'^(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            body = re.sub(r'\([^)]*\)', '', body)
            out.append((kind, name, tuple(re.sub(r'^pub ', '', m.strip()).split(':')[0] for m in body.split(',') if m.strip())))
        return out

    def body(src, name):
        m = re.search(rf'^(?:pub )?fn {name}\b', src, re.M)
        return src[m.start():src.index('\n}\n', m.start())]

    diffs = 0
    hf, rf = fns(hand), fns(root)
    if hf != rf:
        diffs += 1
        print(f'fns differ: hand {hf}\n  root {rf}')
    ht, rt = types(hand), types(root)
    if ht != rt:
        diffs += 1
        print(f'types differ: hand {ht}\n  root {rt}')
    for name in hf:
        if name not in rf:
            continue
        h = tuple(len(re.findall(p, body(hand, name))) for p in (r'\bwhile ', r'\.push\(', r'\.push_str\('))
        r = tuple(len(re.findall(p, body(root, name))) for p in (r'\bwhile ', r'vec_push::', r'string_push_str\('))
        if h != r:
            diffs += 1
            print(f'  {name}: hand loops/pushes/text pushes {h}, root {r}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)')
    return bool(diffs)


# ---------------------------------------------------------------- perf (smoke)
def memory(exe, n, lane):
    """allocations and peak heap of one lane run, and the max RSS (KB) of that process"""
    p = subprocess.Popen([str(exe), 'mem', str(n), lane], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    assert p.returncode == 0, (n, lane, p.returncode)
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return {**json.loads(out), 'rss_kb': rss}


def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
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
        print(f'\nrs/{backend} perf, smoke (median ns over {args.rounds} alternating rounds; ratio = Pruv / hand; '
              f'Pruv/hand allocs, peak heap bytes, max RSS KB)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                name = lane[:-5]
                h = rows[(name + '_hand', n)]
                mp, mh = memory(exe, n, lane), memory(exe, n, name + '_hand')
                print(f"  {name:<6} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {mp['allocs']}/{mh['allocs']} "
                      f"heap {mp['peak_heap']}/{mh['peak_heap']} rss {mp['rss_kb']}/{mh['rss_kb']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


failed = False
if args.only in (None, 'structure'):
    failed |= check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
