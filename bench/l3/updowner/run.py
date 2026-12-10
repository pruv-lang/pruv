"""LMAP-ES runner: generated cases (boundaries + random) judged by Node on the Lair owner.ts lines at 5ee126a9, hand Rust
and Pruv compared on rs/rust and rs/llvm; mutants of the Pruv source; structure against hand; smoke perf cells.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, math, random, re, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '5ee126a9'
LAIR_FILES = ['src/desktop/update/owner.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=800, help='random cases per piece')
ap.add_argument('--mutant', help='run only the mutants whose name holds this text')
ap.add_argument('--rounds', type=int, default=7)
ap.add_argument('--sizes', default='100000,10000,100000', help='perf L calls: mac_start_ms, btime_of, linux_claim_code')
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


def node(lair, path, flag=None):
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(path)] + ([flag] if flag else []),
                       capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return p.stdout


# ---------------------------------------------------------------- the host reading
SAFE = 2 ** 53 - 1
I64_MAX, I64_MIN = 2 ** 63 - 1, -2 ** 63
PLATS = {'darwin': 0, 'win32': 1, 'linux': 2}
ERRS = {None: 0, 'ENOENT': 1, 'EBUSY': 2, 'EPERM': 3}
STATS = {'alive': 0, 'gone': 1}
CLAIMS = ['held', 'free', 'absent', 'unknown']
HELPERS = ['running', 'starting', 'unverified', 'gone']
SPECIAL = {'nan': math.nan, 'inf': math.inf, '-inf': -math.inf}


def no_constant(x):
    raise ValueError(x)


def loads(text):
    """The host's JSON.parse: Python json without the NaN / Infinity extensions; (False, None) when it throws."""
    try:
        return True, json.loads(text, parse_constant=no_constant)
    except (ValueError, RecursionError):
        return False, None


def jsnum(v):
    """A JSON number as the JS double (a huge integer is Infinity); None for a non-number."""
    if isinstance(v, bool) or not isinstance(v, (int, float)):
        return None
    try:
        return float(v)
    except OverflowError:
        return math.inf if v > 0 else -math.inf


def is_int(f):
    return f is not None and math.isfinite(f) and f.is_integer()


def clamp(f):
    """An integral double to i64 (the host's clamp)."""
    if not is_int(f):
        return 0
    return max(I64_MIN, min(I64_MAX, int(f)))


def num_text(v):
    return jsnum(SPECIAL[v]) if v in SPECIAL else jsnum(loads(v)[1])


def hx(v):
    return 'x' + v.encode('utf-8').hex()


def b(x):
    return '1' if x else '0'


def err(code):
    return ERRS.get(code, 4)


def claim_tokens(text):
    """The claim fields of `JSON.parse(text)`: parsed, has_pid, pid, has_start, start_safe, start."""
    ok, o = loads(text) if isinstance(text, str) else (False, None)
    d = o if isinstance(o, dict) else {}
    pid, start = jsnum(d.get('pid')), jsnum(d.get('start'))
    safe = is_int(start) and abs(start) <= SAFE
    return [b(ok), b(is_int(pid)), str(clamp(pid)), b(start is not None), b(safe), str(int(start) if safe else 0)]


def linux_tokens(stat, proc):
    return [str(STATS.get(stat.get('result'), 3)), hx(stat.get('start', '')), b(proc is not None), hx(proc or '')]


def host_line(cs):
    p = cs['p']
    if p == 'L':
        return ' '.join(['L'] + linux_tokens(cs['stat'], cs['proc']))
    if p == 'C':
        look = cs['look']
        live = look['ms'] if look['kind'] == 'start' else -1 if look['kind'] == 'gone' else -2
        return ' '.join(['C'] + claim_tokens(cs['v']) + [str(live)])
    if p == 'A':
        f = num_text(cs['v'])
        return f"A {b(is_int(f))} {clamp(f)} {err(cs['kill'])}"
    if p == 'S':
        return f"S {math.trunc(cs['a'])} {math.trunc(cs['b'])} {PLATS.get(cs['plat'], -1)}"
    if p == 'M':
        e = cs['err']
        code = e.get('code') if e else None
        x = code if isinstance(code, int) and not isinstance(code, bool) else -1
        return f"M {b(e)} {x} {b(e and e.get('killed'))} {b(e and e.get('signal'))} {hx(cs['out'])}"
    if p == 'W':
        return f"W {b(cs['err'])} {hx(cs['out'])}"
    if p == 'R':
        f = num_text(cs['v'])
        return f"R {PLATS.get(cs['plat'], -1)} {b(is_int(f))} {clamp(f)}"
    if p == 'K':
        read = cs['read']
        text = read if isinstance(read, str) else None
        status = cs['status']
        return ' '.join(['K', str(PLATS.get(cs['plat'], -1)), str(0 if text is not None else err(read['code']))]
                        + claim_tokens(text) + linux_tokens(cs['stat'], cs['proc'])
                        + [b(cs['exists']), str(err(cs['open'])), str(-1 if status is None else status)])
    if p == 'H':
        f = num_text(cs['v'])
        return f"H {CLAIMS.index(cs['claim'])} {b(cs['stage'] == 'helper-started')} {b(is_int(f))} {clamp(f)} {err(cs['kill'])}"
    raise ValueError(p)


def kind(code, names):
    n = int(code)
    return names[n]


def answer(cs, code):
    """The judge's answer form from the harness output."""
    p = cs['p']
    if p == 'L':
        n = int(code)
        return f'start:{n}' if n >= 0 else 'gone' if n == -1 else 'unknown'
    if p in ('C', 'K'):
        return CLAIMS[int(code)]
    if p in ('A', 'S'):
        return code
    if p in ('M', 'W'):
        if code.startswith('0:'):
            return 'start:' + code[2:]
        return ['start', 'gone', 'foreign', 'unknown'][int(code)]
    if p == 'R':
        return ['unknown', 'mac', 'win', 'linux'][int(code)]
    if p == 'H':
        return HELPERS[int(code)]
    raise ValueError(p)


# ---------------------------------------------------------------- case generation
UWS = [' ', ' ', ' ', '　', '﻿', ' ', ' ', ' ']
TICKS = ['0', '1', '123', '', '12a', ' 1', '1 ', '1\n', '99999999999999999999', '9007199254740992', '900719925474099',
         '٣', '00', '0001', '+1', '-1', '1.0']
BTIME = ['btime 1764900000', 'btime\t1', 'btime  12 ', 'btime 12\t', 'btime12', 'btime 12x', ' btime 1', 'btime ',
         'xbtime 1', 'btime 99999999999999999999', 'btime 9007199254', 'btime 0', 'btime 9007199254740', 'Btime 1',
         'btime \x0b7', 'btime 7\x0c', 'btime 5', 'btime 5 ', 'btime 5 　', 'btime 5 ', 'btime 5 x',
         'btime 1 2', 'btime 0001']
OTHER = ['cpu  10132153 290696 3084719 46828483', 'intr 1462898 0 0', 'ctxt 115315', 'processes 2340', '', ' ',
         'procs_running 6', 'btimes 1', 'softirq 1 2 3']


def proc_text(r):
    lines = [r.choice(OTHER) for _ in range(r.randint(0, 4))]
    for _ in range(r.choice([0, 1, 1, 1, 2])):
        lines.insert(r.randint(0, len(lines)), r.choice(BTIME))
    seps = [r.choice(['\n', '\n', '\r\n', '\r', ' ', '\n\n', ' \n']) for _ in lines]
    text = ''.join(x + s for x, s in zip(lines, seps))
    return text if r.random() < 0.7 else text.rstrip('\n\r')


def stat_value(r):
    res = r.choice(['alive', 'alive', 'alive', 'gone', 'zombie', 'error'])
    return {'result': res, 'start': r.choice(TICKS + [str(r.randint(0, 10 ** 9))])} if res == 'alive' else {'result': res}


MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec']


def mac_text(r):
    def sep():
        return r.choice([' ', ' ', ' ', '  ', '\t', '', ' ', ' \n '])
    t = (r.choice(['Sat', 'Mon', 'Sat', 'sat', 'SAT', 'Xyz', 'Sa', 'Äbc']) + sep()
         + r.choice(MONTHS * 3 + ['jan', 'JAN', 'Jnu', 'Xxx', 'Ja', 'Sept']) + sep()
         + r.choice(['1', '5', '05', '31', '0', '99', '123', '', 'a', '٣', str(r.randint(0, 99))]) + sep()
         + r.choice(['07:15:42', '00:00:00', '23:59:59', '99:99:99', '7:15:42', '07:15:4', '07-15-42', '07:15:42x',
                     f'{r.randint(0, 99):02}:{r.randint(0, 99):02}:{r.randint(0, 99):02}']) + sep()
         + r.choice(['2026', '0000', '0099', '0100', '1970', '9999', '202', '20260', '1969', '0001', '2024', 'x026',
                     f'{r.randint(0, 9999):04}']))
    return r.choice(['', '', ' ', '\n', '  \t', '　']) + t + r.choice(['', '', '\n', ' \r\n', ' ', 'x'])


WIN = ['start 1', 'start 0', 'start 007', 'start 1764900000000', f'start {SAFE}', f'start {SAFE + 1}', 'start',
       'start ', 'start  1', 'Start 1', 'start 1x', 'start -1', 'start 99999999999999999999', 'gone', 'denied', 'error',
       'Gone', 'gone\n', '  denied \r\n', '', ' ', 'gone gone', 'start 1\nstart 2', 'denied ', '　gone',
       'start ١', 'start\t1', 'deny', 'gonee', '﻿start 5']
CLAIM_TEXTS = ['{"pid":42,"start":1764900000000}', '{"pid":42,"start":1764900000010}', '{"pid":0,"start":1}',
               '{"pid":-1,"start":1}', '{"pid":42.5,"start":1}', '{"pid":"42","start":1}', '{"pid":42}',
               '{"pid":42,"start":"1"}', '{"pid":42,"start":1.5}', '{"pid":42,"start":1e400}', '{"pid":1e400,"start":1}',
               '{"pid":42,"start":9007199254740993}', '{"pid":42,"start":-0.0}', '{"pid":42.0,"start":1764900000000.0}',
               'null', '[]', '1', '""', '', '{', 'NaN', '{"pid":42,"start":NaN}', '{"pid":true,"start":1}',
               '{"pid":42,"start":null}', '{"pid":1' + '0' * 30 + ',"start":5}', ' {"pid":3,"start":5} ',
               '{"pid":3,"start":5,"pid":4}', '﻿{"pid":3,"start":5}', '{"pid":3,"start":5e0}']
NUMS = ['1', '42', '0', '-1', '1.5', 'nan', 'inf', '-inf', '"5"', 'null', '2147483648', '1e300', 'true', '[]', '1.0',
        '-0', '9007199254740993', '4194304']
KILLS = [None, None, 'ESRCH', 'EPERM', 'EINVAL', 'ENOENT']
STAGES = ['helper-started', 'helper-started', 'downloaded', '', 'Helper-started', None]


def gen_cases():
    r = random.Random(args.seed)
    n = args.random
    cases = []
    # L: boundaries of the safe ms (btime 9007199254740 * 1000 + ticks * 10 around 2^53 - 1), then random
    for bt, tk in [('9007199254740', '99'), ('9007199254740', '100'), ('9007199254741', '0'), ('0', '0'),
                   ('9007199254740', '0'), ('0', '900719925474099'), ('0', '900719925474100'), ('1', '900719925474098')]:
        cases.append({'p': 'L', 'stat': {'result': 'alive', 'start': tk}, 'proc': f'btime {bt}\n'})
    for st in [{'result': 'gone'}, {'result': 'error'}, {'result': 'alive', 'start': ''}]:
        cases.append({'p': 'L', 'stat': st, 'proc': 'btime 5\n'})
    cases.append({'p': 'L', 'stat': {'result': 'alive', 'start': '5'}, 'proc': None})
    for x in BTIME:
        cases.append({'p': 'L', 'stat': {'result': 'alive', 'start': '5'}, 'proc': x})
        cases.append({'p': 'L', 'stat': {'result': 'alive', 'start': '5'}, 'proc': 'cpu 1\n' + x + '\nctxt 2'})
    for _ in range(n):
        cases.append({'p': 'L', 'stat': stat_value(r), 'proc': None if r.random() < 0.05 else proc_text(r)})
    # C
    for t in CLAIM_TEXTS:
        for look in [{'kind': 'start', 'ms': 1764900000000}, {'kind': 'gone'}, {'kind': 'unknown'}]:
            cases.append({'p': 'C', 'v': t, 'look': look})
    for _ in range(n):
        ms = r.choice([0, 5, 1764900000000, SAFE])
        look = r.choice([{'kind': 'start', 'ms': ms}, {'kind': 'start', 'ms': r.choice([0, 5, SAFE, 1764900000000])},
                         {'kind': 'gone'}, {'kind': 'unknown'}])
        cases.append({'p': 'C', 'look': look, 'v': r.choice(CLAIM_TEXTS + [json.dumps({
            'pid': r.choice([1, 42, 0, -3, 2 ** 31, 2 ** 63, 1.5]), 'start': r.choice([ms, ms + 1, ms - 1, float(ms), 0])})])})
    # A, S, R, H
    for v in NUMS:
        for k in KILLS[1:] + [None]:
            cases.append({'p': 'A', 'v': v, 'kill': k})
    for plat in ['darwin', 'win32', 'linux', 'freebsd', '']:
        for a, bb in [(0, 0), (0, 999), (0, 1000), (999, 0), (1000, 0), (0, -999), (0, -1000), (5, 5), (5, 6),
                      (0.5, 1000.4), (1.5, 1.2), (999.9, 0), (SAFE, -SAFE), (-SAFE, SAFE), (SAFE, SAFE - 999)]:
            cases.append({'p': 'S', 'plat': plat, 'a': a, 'b': bb})
        for v in NUMS:
            cases.append({'p': 'R', 'plat': plat, 'v': v})
    for _ in range(n):
        cases.append({'p': 'S', 'plat': r.choice(['darwin', 'win32', 'linux', 'aix']), 'a': r.randint(-3000, 3000),
                      'b': r.choice([r.randint(-3000, 3000), r.uniform(-3000, 3000)])})
    for cl in CLAIMS:
        for st in STAGES:
            for v in ['42', '0', '"5"', '1.5']:
                for k in [None, 'EPERM', 'ESRCH']:
                    cases.append({'p': 'H', 'claim': cl, 'stage': st, 'v': v, 'kill': k})
    # M, W
    errs = [None, None, {'code': 1}, {'code': 1, 'killed': True}, {'code': 1, 'signal': 'SIGTERM'}, {'code': 2},
            {'code': 'ENOENT'}, {'code': None, 'killed': True, 'signal': 'SIGTERM'}, {'code': 1, 'killed': False, 'signal': None}]
    for e in errs:
        for out in ['', ' \n', 'Sat Dec  5 07:15:42 2026\n', '　', 'x']:
            cases.append({'p': 'M', 'err': e, 'out': out})
    for mon in MONTHS:
        cases.append({'p': 'M', 'err': None, 'out': f'Sat {mon} 31 23:59:59 2026\n'})
    for y in ['0000', '0001', '0099', '0100', '1969', '1970', '9999']:
        cases.append({'p': 'M', 'err': None, 'out': f'Sat Feb 29 00:00:00 {y}'})
    for d in ['0', '00', '99', '9']:
        cases.append({'p': 'M', 'err': None, 'out': f'Sat Dec {d} 99:99:99 2026'})
    for _ in range(n * 2):
        cases.append({'p': 'M', 'err': r.choice([None] * 6 + errs), 'out': mac_text(r)})
    for e in [False, True]:
        for out in WIN:
            cases.append({'p': 'W', 'err': e, 'out': out})
    for _ in range(n):
        out = r.choice(WIN) if r.random() < 0.5 else (r.choice(['', ' ', '\r\n']) + 'start ' + str(r.choice(
            [r.randint(0, 10 ** 13), r.randint(0, 10 ** 20), SAFE, SAFE + 1, SAFE - 1])) + r.choice(['', '\n', ' ', 'x']))
        cases.append({'p': 'W', 'err': r.random() < 0.1, 'out': out})
    # K
    for _ in range(n):
        plat = r.choice(['linux', 'linux', 'darwin', 'win32', 'freebsd'])
        read = r.choice(CLAIM_TEXTS[:4] + ['{"pid":42,"start":1764900000005}', '{"pid":42,"start":5}']) if r.random() < 0.8 \
            else {'code': r.choice(['ENOENT', 'EACCES', 'EISDIR'])}
        cases.append({'p': 'K', 'plat': plat, 'read': read, 'exists': r.random() < 0.8,
                      'open': r.choice([None, None, 'EBUSY', 'ENOENT', 'EPERM', 'EACCES']),
                      'status': r.choice([0, 2, 1, 5, None, 0, 2]), 'stat': r.choice([
                          {'result': 'alive', 'start': '0'}, {'result': 'alive', 'start': '50'}, {'result': 'gone'},
                          {'result': 'error'}, stat_value(r)]),
                      'proc': r.choice(['btime 1764900000\n', 'btime 1764899999\n', None, proc_text(r)])})
    return cases


def judged_cases():
    lair = lair_copy()
    pieces, lines = check_cuts(lair)
    print(f'judge: {pieces} pieces, {lines} lines, each a run of lines of the Lair copy at {LAIR_COMMIT}')
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    ts = node(lair, WORK / 'cases.json').splitlines()
    sp = node(lair, WORK / 'cases.json', '--spec').splitlines()
    assert len(ts) == len(cases) == len(sp), (len(ts), len(cases), len(sp))
    (WORK / 'cases.txt').write_text('\n'.join(host_line(cs) for cs in cases) + '\n')
    for cs, t, s in zip(cases, ts, sp):
        cs['ts'] = t
        cs['spec'] = s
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
        extra, err = g.build_llvm_objects(built['ll'], 'updowner', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'updowner.rs')))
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
        res = {'hand': answer(cs, h), 'pruv': answer(cs, s)}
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
    ('btime_no_ws', [('  if q == k + 5 {\n    return -1;\n  }\n', '', 1)]),
    ('btime_any_tail', [('  if e < len(s) && !term(s[e]) {\n    return -1;\n  }\n', '', 1)]),
    ('btime_ws_crosses_line', [('  while e < len(s) && ws(s[e]) && !term(s[e])', '  while e < len(s) && ws(s[e])', 1)]),
    ('btime_any_line_start', [('    if k == 0 || term(s[k - 1]) {', '    if k >= 0 {', 1)]),
    ('ticks_empty_ok', [('  if len(s) == 0 {\n    return -1;\n  }\n  let mut k: i64 = 0;\n  while k < len(s)\n'
                         '    invariant 0 <= k && k <= len(s)\n    invariant forall j in 0..k: s[j] >= 48',
                         '  if len(s) == 0 {\n    return 0;\n  }\n  let mut k: i64 = 0;\n  while k < len(s)\n'
                         '    invariant 0 <= k && k <= len(s)\n    invariant forall j in 0..k: s[j] >= 48', 1)]),
    # ms is a multiple of 10 and 2^53 - 1 is not, so `>=` would be an equivalent mutant; the next lower multiple is the edge.
    ('linux_safe_edge', [('  if ms > safe_max() {\n    return -2;', '  if ms > safe_max() - 10 {\n    return -2;', 1)]),
    ('linux_ticks_ms_1', [('  let ms: i64 = btime * 1000 + ticks * 10;', '  let ms: i64 = btime * 1000 + ticks;', 1)]),
    ('claim_unknown_free', [('  if live == -1 {\n    return 1;\n  }\n  return 3;', '  if live == -1 {\n    return 1;\n  }\n  return 1;', 1)]),
    ('claim_unsafe_start_held', [('    if start_safe && start == live {', '    if start == live {', 1)]),
    ('alive_eperm_dead', [('  return kill_err == 0 || kill_err == 3;', '  return kill_err == 0;', 1)]),
    ('same_start_le', [('  return a - b < 1000 && b - a < 1000;', '  return a - b <= 1000 && b - a <= 1000;', 1)]),
    ('same_start_linux_window', [('  if platform == 2 {\n    return a == b;', '  if platform == 3 {\n    return a == b;', 1)]),
    ('month_swap', [('  if a == 74 && b == 117 && c == 110 {\n    return 5;', '  if a == 74 && b == 117 && c == 110 {\n    return 6;', 1)]),
    ('mac_day_one_digit', [('  if digit(s[r]) {\n    r = r + 1;\n  }', '  if digit(s[r]) && r < 0 {\n    r = r + 1;\n  }', 1)]),
    ('mac_year_any_ws', [('  if !ws(s[t + 8]) {\n    return no_ms();\n  }\n', '', 1)]),
    ('mac_gone_with_text', [('    if exit_code == 1 && !killed && !signaled && e == a {', '    if exit_code == 1 && !killed && !signaled {', 1)]),
    ('win_denied_gone', [('    && s[a + 5] == 100 {\n    return 2;', '    && s[a + 5] == 100 {\n    return 1;', 1)]),
    ('win_unsafe_ok', [('  if v > safe_max() {\n    return -1;\n  }\n  return v;', '  return v;', 1)]),
    ('route_other_linux', [('  if platform == 2 {\n    return 3;\n  }\n  return 0;', '  return 3;', 1)]),
    ('read_err_any_absent', [('  ensures err != 1 ==> result == 3\n{\n  if err == 1 {\n    return 2;\n  }\n  return 3;',
                              '  ensures err != 1 ==> result == 3\n{\n  return 2;', 1)]),
    ('win_claim_err_any_absent', [('  if err == 2 {\n    return 0;\n  }\n  if err == 1 {\n    return 2;\n  }\n  return 3;',
                                   '  if err == 2 {\n    return 0;\n  }\n  return 2;', 1)]),
    ('claim_mac_status_1', [('    if mac_status == 2 {\n      return 0;', '    if mac_status == 1 {\n      return 0;', 1)]),
    ('helper_starting_no_stage', [('    if stage_started && alive {', '    if alive {', 1)]),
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
def run_structure():
    """The same fns in the same order and, per fn, the same count of loops, ifs and returns (a tail expression in the
    hand Rust is a `return` in Pruv)."""
    hand = (HERE / 'hand/updowner.rs').read_text()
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
