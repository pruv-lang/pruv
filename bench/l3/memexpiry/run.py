"""LMAP-FN runner: generated cases (boundaries + random) judged by Node on the Lair store-memory-expiry.ts lines at
d4ba65e3 (per time zone), hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of the Pruv source; structure
against hand; smoke perf cells.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, datetime, importlib.util, json, os, random, re, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'd4ba65e3'
LAIR_FILES = ['src/backend/store-memory-expiry.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000, help='random texts per piece')
ap.add_argument('--mutant', help='run only the mutants whose name holds this text')
ap.add_argument('--rounds', type=int, default=7)
ap.add_argument('--sizes', default='100000,1000000,1000000', help='perf calls: fix_row L, is_canonical L, zoned_ms M')
ap.add_argument('--lair-copy', help='a dir that already holds LAIR_FILES at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)


# ---------------------------------------------------------------- Lair copy and cuts
def lair_copy():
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


def node(lair, path, flag=None, tz='UTC'):
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(path)] + ([flag] if flag else []),
                       capture_output=True, text=True, env={**os.environ, 'TZ': tz})
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return p.stdout


# ---------------------------------------------------------------- the host and the case texts
MIN_MS, MAX_MS = -30610224000000, 253402300799999
TZS = ['America/New_York', 'Asia/Seoul', 'UTC', 'Australia/Lord_Howe']
UWS = [' ', '　', '﻿', ' ', ' ', ' ']


def hx(v):
    return 'x' + v.encode('utf-8').hex()


def host_line(cs):
    p = cs['p']
    if p == 'F':
        return f"F {hx(cs['v'])} {cs['host_ms']} {cs['host_same']}"
    if p == 'T':
        return f"T {cs['ms']}"
    return f"{p} {hx(cs['v'])}"


def pick(r, xs):
    return xs[r.randrange(len(xs))]


def two(r):
    return pick(r, ['00', '01', '09', '10', '12', '13', '23', '24', '28', '29', '30', '31', '32', '59', '60', '99',
                    f'{r.randint(0, 99):02}', f'{r.randint(0, 99):02}', '1', 'a1', '٣٣', ' 1'])


def text(r):
    y = pick(r, ['2026', '2024', '1900', '2000', '2100', '1000', '0999', '0100', '0099', '0000', '9999', '9998', '0400',
                 f'{r.randint(0, 9999):04}', f'{r.randint(1000, 9999)}', '202', '20260', '2O26'])
    mo, d = two(r), two(r)
    if r.random() < 0.6:
        mo = f'{r.randint(1, 12):02}'
        d = f'{r.randint(1, 31):02}'
    t = y + pick(r, ['-', '-', '-', '-', '/', '']) + mo + pick(r, ['-', '-', '-', '-', '.']) + d
    shape = r.random()
    if shape < 0.15:
        pass
    else:
        h, mi = (f'{r.randint(0, 23):02}', f'{r.randint(0, 59):02}') if r.random() < 0.7 else (two(r), two(r))
        t += pick(r, ['T', 'T', ' ', 't', 'x', '_']) + h + pick(r, [':', ':', ':', '.']) + mi
        if r.random() < 0.5:
            t += ':' + (f'{r.randint(0, 59):02}' if r.random() < 0.7 else two(r))
            if r.random() < 0.5:
                t += '.' + pick(r, ['', '5', '50', '500', '123', '1234', '999999', '0', '05', '1234567890'])
        elif r.random() < 0.1:
            t += '.' + pick(r, ['5', '123'])
        if r.random() < 0.75:
            t += pick(r, ['Z', 'z', '+09:00', '+0900', '-05:00', '-0500', '+00:00', '-00:00', '+23:59', '+24:00',
                          '+23:60', '+9:00', '+09:0', '+09', '+09:00:00', 'UTC', '+14:00', '-12:00', '+05:45', ' Z',
                          'Zz', '+0960', '-2400', '+09500', '-09_30', f'+{r.randint(0, 30):02}:{r.randint(0, 70):02}',
                          f'-{r.randint(0, 30):02}{r.randint(0, 70):02}'])
    if r.random() < 0.3:
        t = pick(r, ['', ' ', '  ', '\t', '\n', ' \r\n', pick(r, UWS)]) + t + pick(r, ['', ' ', '\n', '\t ', pick(r, UWS), 'x'])
    if r.random() < 0.08:
        k = r.randrange(len(t) + 1)
        t = t[:k] + t[k + 1:]
    return t


def canonical_like(r):
    base = datetime.datetime(1970, 1, 1) + datetime.timedelta(milliseconds=r.randint(0, 10 ** 13))
    t = base.strftime('%Y-%m-%dT%H:%M:%S.') + f'{base.microsecond // 1000:03}Z'
    if r.random() < 0.5:
        k = r.randrange(24)
        t = t[:k] + pick(r, ['a', '0', '9', 't', 'z', ' ', '-', ':', '.', '٣']) + t[k + 1:]
    if r.random() < 0.1:
        t = pick(r, [' ', '', 'x']) + t + pick(r, ['', ' ', '\n', '0'])
    return t


FIXED = ['', ' ', 'soon', 'null', '2026-12-01T14:59:00.000Z', '2026-12-01T14:59:00.000z', '2026-12-01t14:59:00.000Z',
         ' 2026-12-01T14:59:00.000Z', '2026-12-01T14:59:00.000Z\n', '2026-12-01T23:59:00+09:00', '2026-12-01T23:59+0900',
         '2026-12-01 23:59', '2026-12-01T23:59', '2026-12-01t23:59', '2026-12-01', ' 2026-12-01 ', '2026-02-29',
         '2024-02-29', '1900-02-29', '2000-02-29', '2026-04-31', '2026-13-01', '2026-00-10', '2026-01-00',
         '2026-12-01 24:00', '2026-12-01 23:60', '2026-12-01T23:59:60Z', '2026-12-01T23:59:59.9999Z',
         '1000-01-01T00:00:00.000Z', '1000-01-01T00:00Z', '1000-01-01T00:00+00:01', '1000-01-01T00:00-00:01',
         '0999-12-31T23:59:59.999Z', '0999-12-31T23:59-00:01', '9999-12-31T23:59:59.999Z', '9999-12-31T23:59:59.999+00:00',
         '9999-12-31T23:59:59.999-00:01', '9999-12-31', '9999-12-31 23:59', '1000-01-01', '0999-12-31', '0100-03-01',
         '0099-12-31T00:00Z', '0100-01-01T00:00Z', '2026-03-08 02:30', '2026-03-08 03:30', '2026-11-01 01:30',
         '2026-10-04 02:15', '2026-04-05 01:45', '1500-06-01 12:00', '1900-01-01', '1908-04-01 00:00', '2026-12-01T23:59:00.5+09:00',
         '2026-12-01T23:59:00.+09:00', '2026-12-01T23:59.5Z', '2026-12-01T23:59:00 Z', '2026-12-01T23:59:00+24:00',
         '2026-12-01T23:59:00+23:60', '2026-12-01T23:59:00+23:59', '2026-12-01T23:59:00-00:00', '　2026-12-01　',
         '﻿2026-12-01T23:59Z', '2026-12-01 ', '\t2026-12-01 23:59\n', '2026-12-01  23:59', '2026-12-0123:59',
         '٢٠٢٦-12-01', '2026-12-01T23:59+09000', '2026-12-01T23:59+09x00', '2026-12-01T23:59:00-05.30',
         '2026-12-01T23:59+0900:', '2026-12-01T23:59+09:000']


def gen_cases():
    r = random.Random(args.seed)
    n = args.random
    texts = FIXED + [text(r) for _ in range(n)] + [canonical_like(r) for _ in range(n // 3)]
    cases = []
    for v in texts:
        for p in ('C', 'Z', 'P'):
            cases.append({'p': p, 'v': v})
        cases.append({'p': 'F', 'v': v, 'tz': TZS[0]})
    for v in FIXED + texts[len(FIXED):len(FIXED) + n // 2]:
        for tz in TZS[1:]:
            cases.append({'p': 'F', 'v': v, 'tz': tz})
    for ms in [MIN_MS - 1, MIN_MS, MIN_MS + 1, MAX_MS - 1, MAX_MS, MAX_MS + 1, 0, -1, 1, 951782400000, 4107542400000,
               -62167219200000, 253402300800000 + 86400000, -8640000000000000, 8640000000000000]:
        cases.append({'p': 'T', 'ms': ms})
    for _ in range(n):
        cases.append({'p': 'T', 'ms': r.randint(MIN_MS - 10 ** 12, MAX_MS + 10 ** 12)})
    return cases


def judged_cases():
    lair = lair_copy()
    pieces, lines = check_cuts(lair)
    print(f'judge: {pieces} pieces, {lines} lines, each a run of lines of the Lair copy at {LAIR_COMMIT}')
    cases = gen_cases()
    groups = {}
    for i, cs in enumerate(cases):
        groups.setdefault(cs.get('tz', 'UTC'), []).append(i)
    for tz, idx in groups.items():
        path = WORK / f"cases-{tz.replace('/', '_')}.json"
        path.write_text(json.dumps([cases[i] for i in idx]))
        ts = node(lair, path, tz=tz).split('\n')[:-1]
        sp = node(lair, path, '--spec', tz=tz).split('\n')[:-1]
        assert len(ts) == len(idx) == len(sp), (tz, len(ts), len(idx), len(sp))
        for i, t, s in zip(idx, ts, sp):
            cs = cases[i]
            if cs['p'] == 'F':
                t, cs['host_ms'], cs['host_same'] = t.split('\t')
                s = s.split('\t')[0]
            cs['ts'], cs['spec'] = t, s
    (WORK / 'cases.txt').write_text('\n'.join(host_line(cs) for cs in cases) + '\n')
    return cases


# ---------------------------------------------------------------- build and compare
def build(backend, src, tag):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, ['--manifest', str(Path(src).parent / 'pruv.json')])
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if backend == 'llvm':
        extra, err = g.build_llvm_objects(built['ll'], 'memexpiry', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'memexpiry.rs')))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def compare(exe, cases, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=900)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.splitlines()
    if len(got) != len(cases):
        return None, f'runner printed {len(got)} lines for {len(cases)} cases'
    diffs, kd = [], {}
    for cs, line in zip(cases, got):
        h, s = line.split('|')
        res = {'hand': h, 'pruv': s}
        if h != s and 'hand' in lanes and 'pruv' in lanes:
            diffs.append(('code', cs['p'], h, s, json.dumps(cs)[:200]))
        for lane in lanes:
            if res[lane] == cs['ts']:
                continue
            if res[lane] == cs['spec']:
                if lane == 'pruv':
                    kd[cs['p']] = kd.get(cs['p'], 0) + 1
                continue
            diffs.append((lane, cs['p'], cs['ts'], res[lane], json.dumps(cs)[:240]))
    return (diffs, kd), None


def show_err(err):
    for e in (err if isinstance(err, list) else [err]):
        print('  ', json.dumps(e)[:400] if not isinstance(e, dict) else
              f"{e.get('line')} {e.get('code')} {e.get('message', '')[:110]} {json.dumps(e.get('counterexample', {}))[:240]}")


def run_cases(cases):
    failed = False
    by_piece = {}
    for cs in cases:
        by_piece[cs['p']] = by_piece.get(cs['p'], 0) + 1
    ts_spec = sum(1 for cs in cases if cs['ts'] != cs['spec'])
    for _, backend in c.PAIRS:
        exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed:'); failed = True; show_err(err)
            continue
        res, err = compare(exe, cases)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        print(f'rs/{backend}: {len(cases)} cases {by_piece}, {len(diffs)} unexplained differences; TS and spec judge '
              f'differ on {ts_spec}; differing from TS but equal to the spec judge (KD rows): {kd}')
        for d in diffs[:15]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants
# (name, [(old, new, count)]) on root.pruv: every occurrence of `old` is replaced; `count` pins how many there are.
MUTANTS = [
    ('zoned_no_lower_t', [('(sep != 84 && sep != 116 && sep != 32)', '(sep != 84 && sep != 32)', 1)]),
    ('zoned_frac_one_unscaled', [('frac = frac * 100;', 'frac = frac * 1;', 1)]),
    ('zoned_frac_two_unscaled', [('      frac = frac * 10;\n', '      frac = frac * 1;\n', 1)]),
    ('zoned_frac_empty_ok', [('      if q == p + 1 {\n        return None;\n      }\n', '', 1)]),
    ('zoned_offset_hour_24', [('oh > 23', 'oh > 24', 1)]),
    ('zoned_offset_min_60', [('om > 59', 'om > 60', 1)]),
    ('zoned_offset_sign', [('    if c == 45 {\n      off = 0 - off;', '    if c == 43 {\n      off = 0 - off;', 1)]),
    ('zoned_second_60', [('|| sec > 59 {', '|| sec > 60 {', 1)]),
    ('zoned_z_tail', [('    if p + 1 != e {\n      return None;\n    }\n', '', 1)]),
    ('zoned_offset_any_colon', [('if e - p == 6 && s[p + 3] == 58 {', 'if e - p == 6 {', 1)]),
    ('zoned_no_lower_z', [('if c == 90 || c == 122 {', 'if c == 90 {', 1)]),
    ('local_lower_t', [('    if (s[a + 10] != 84 && s[a + 10] != 32) || s[a + 13] != 58 || h < 0 || mi < 0 {',
                        '    if (s[a + 10] != 84 && s[a + 10] != 32 && s[a + 10] != 116) || s[a + 13] != 58 || h < 0 || mi < 0 {', 1)]),
    ('local_parts_hour_0', [('  let mut h: i64 = 23;\n  let mut mi: i64 = 59;\n  if e - a == 16 {',
                             '  let mut h: i64 = 0;\n  let mut mi: i64 = 59;\n  if e - a == 16 {', 1)]),
    ('local_parts_no_trim', [('  let a: i64 = trim_start(text);\n  let e: i64 = trim_end(text, a);\n  if !local_ok(text, a, e) {',
                              '  let a: i64 = 0;\n  let e: i64 = len(text);\n  if !local_ok(text, a, e) {', 1)]),
    ('valid_year_0', [('  return y >= 100 && 1 <= m', '  return y >= 0 && 1 <= m', 1)]),
    ('month_len_no_400', [('    if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) {\n      return 29;',
                           '    if y % 4 == 0 && y % 100 != 0 {\n      return 29;', 1)]),
    ('canonical_text_open_min', [('  if ms < min_ms() || ms > max_ms() {', '  if ms <= min_ms() || ms > max_ms() {', 1)]),
    ('is_canonical_minute_any', [('two(text, 14) >= 0', 'two(text, 14) >= -1', 1)]),
    ('fix_row_no_canonical_skip', [('  if is_canonical(text) {\n    return None;\n  }\n', '', 1)]),
    ('fix_row_ignore_same', [('  if !local_ok(text, a, e) || !local_same {', '  if !local_ok(text, a, e) {', 1)]),
    ('trim_no_tab', [('  return c == 32 || (c >= 9 && c <= 13);', '  return c == 32 || (c >= 10 && c <= 13);', 1)]),
]


def run_mutants(cases):
    mdir = WORK / 'mutants'
    mdir.mkdir(parents=True, exist_ok=True)
    (mdir / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    results = []
    for name, edits in MUTANTS:
        if args.mutant and args.mutant not in name:
            continue
        m = (HERE / 'root.pruv').read_text()
        for old, new, count in edits:
            assert m.count(old) == count, (name, old, m.count(old))
            m = m.replace(old, new)
        (mdir / 'root.pruv').write_text(m)
        exe, err = build('rust', mdir / 'root.pruv', f'mut_{name}')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, lanes=('pruv',))
            status = ('detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED')
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- structure (fn names, order, loops / ifs / returns)
# Copied unchanged from bench/l3/lib/isotime.pruv (brief rule): compared as names / order only.
COPIED = {'days_from_civil', 'iso_from_ms'}


def run_structure():
    """The same fns in the same order and, per fn, the same count of loops, ifs and returns (a tail expression in the
    hand Rust is a `return` in Pruv)."""
    hand = (HERE / 'hand/memexpiry.rs').read_text()
    root = (HERE / 'root.pruv').read_text()
    hf = re.findall(r'^(?:pub )?fn (\w+)', hand, re.M)
    rf = re.findall(r'^(?:pub )?fn (\w+)', root, re.M)
    diffs = 0 if hf == rf else 1
    print(f'fns {len(hf)} hand / {len(rf)} root, name and order diff {diffs}')

    def body(src, name):
        i = src.index(f'fn {name}(')
        i = src.index('\n{', i) if '\n{' in src[i:src.find('\n}', i)] else src.index('{', i)
        return src[i:src.index('\n}', i)]
    for f in hf if hf == rf else []:
        if f in COPIED:
            continue
        hb, rb = body(hand, f), body(root, f)
        tail = 0 if re.search(r'return [^;]*;\s*$', hb) else 1
        h = (hb.count('while '), len(re.findall(r'\bif ', hb)), hb.count('return ') + tail)
        r = (rb.count('while '), len(re.findall(r'\bif ', rb)), rb.count('return '))
        if h != r:
            print(f'  {f}: hand loops/ifs/returns {h}, root {r}')
            diffs += 1
    print(f'structure diff vs hand: {diffs}')
    return bool(diffs)


# ---------------------------------------------------------------- perf
def run_perf():
    sizes = args.sizes.split(',')
    for _, backend in c.PAIRS:
        exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {json.dumps(err)[:500]}'); continue
        p = subprocess.run([str(exe), 'perf', str(args.rounds), *sizes], capture_output=True, text=True, timeout=1800)
        if p.returncode:
            print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); continue
        rows = dict(line.split() for line in p.stdout.splitlines())
        print(f'rs/{backend} perf, smoke (loaded host), median ns over {args.rounds} rounds, ratio = Pruv / hand')
        for k, v in rows.items():
            if k.endswith('_pruv'):
                h = float(rows[k[:-5] + '_hand'])
                print(f'  {k[:-5]}: hand {h:.0f} pruv {float(v):.0f} ratio {float(v) / h:.2f}')


if __name__ == '__main__':
    bad = False
    if args.only in (None, 'cases', 'mutants'):
        cases = judged_cases()
        if args.only in (None, 'cases'):
            bad |= run_cases(cases)
        if args.only in (None, 'mutants'):
            bad |= run_mutants(cases)
    if args.only in (None, 'structure'):
        bad |= run_structure()
    if args.only in (None, 'perf'):
        run_perf()
    sys.exit(1 if bad else 0)
