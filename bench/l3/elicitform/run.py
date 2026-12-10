"""LMAP-AQ runner: generated cases (boundaries + random) judged by Node on the Lair form checks at 6b68cbdf, hand Rust
and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a small perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '6b68cbdf'
LAIR_FILES = ['src/logic/elicitation.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=2000, help='random cases per check')
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,1000000', help='perf M (values) and L (bytes)')
ap.add_argument('--lair-copy', help='a dir that already holds LAIR_FILES at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
FLAGS = ['--manifest', str(HERE / 'pruv.json')]


# ---------------------------------------------------------------- cases
def lair_copy():
    """The Lair file as of LAIR_COMMIT, read with git show (the judge cuts the pieces out of it)."""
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


def rnd_text(r, pieces, k=12):
    return ''.join(r.choice(pieces) for _ in range(r.randint(0, k)))


NON_ASCII = ['é', '한', '😀', '\u00a0', '\u0660', '\uff11', '\u2028', '\ufeff', 'ｅ']


def kd_cases():
    """KD-1 lane: lone surrogates (a JS string can hold one, a str cannot). The port gets the UTF-8 of the string with
    each lone surrogate as U+FFFD; the spec judge says every answer is the same as on the JS string."""
    out = []
    for lone in ([0xD800], [0xDBFF], [0xDC00], [0xDFFF]):
        for p, before, after in [('P', 'ab', ''), ('P', '', 'x' * 3), ('D', '2024-01-0', ''), ('E', 'a', '@b.cd'),
                                 ('E', 'ab@c.', ''), ('U', 'http://x/', ''), ('T', '2024-01-01T00:00:00', '')]:
            out.append({'p': p, 'u': u(before) + lone + u(after), 'kd': 1})
        out.append({'p': 'X', 'u': u('x' * 3999) + lone, 'min': -1, 'max': -1, 'f': 0, 'kd': 1})
        out.append({'p': 'X', 'u': u('x' * 4000) + lone, 'min': -1, 'max': -1, 'f': 0, 'kd': 1})
        out.append({'p': 'X', 'u': u('ab') + lone, 'min': 3, 'max': 3, 'f': 0, 'kd': 1})
    return out


def points_cases(r):
    t = ['', 'a', 'é', '한', '😀', 'a😀b', '\u0000', '\U0010ffff', '\ud7ff\ue000', 'x' * 4000, '😀' * 4000]
    t += NON_ASCII
    return [{'p': 'P', 't': x} for x in t] + [{'p': 'P', 't': rnd_text(r, NON_ASCII + ['a', 'bc', ' '], 20)}
                                              for _ in range(args.random)]


def calendar_cases(r):
    out = []
    # year >= 0: the only caller passes `Number` of four digits (0..9999); Pruv `%` needs a dividend >= 0
    years = [0, 1, 4, 100, 400, 1900, 1996, 2000, 2001, 2004, 2023, 2024, 2100, 2400, 9999, 2 ** 40, 2 ** 40 + 100]
    for y in years:
        for m in [-1, 0, 1, 2, 3, 4, 6, 9, 11, 12, 13, 99]:
            for d in [-1, 0, 1, 27, 28, 29, 30, 31, 32, 99]:
                out.append({'p': 'C', 'y': y, 'm': m, 'd': d})
    for _ in range(args.random):
        out.append({'p': 'C', 'y': r.randint(0, 10000), 'm': r.randint(-1, 14), 'd': r.randint(-1, 33)})
    return out


def date_texts():
    out = []
    for y in ['0000', '1900', '2000', '2100', '2024', '2023', '9999']:
        for m in ['00', '01', '02', '04', '12', '13', '99']:
            for d in ['00', '01', '28', '29', '30', '31', '32']:
                out.append(f'{y}-{m}-{d}')
    out += ['', '2024-1-01', '2024-01-1', '24-01-01', '2024/01/01', '2024-01-01 ', ' 2024-01-01', '2024-01-01\n',
            '\n2024-01-01', '2024-01-011', '20240-01-01', '２０２４-01-01', '2024-0١-01', 'abcd-ef-gh', '2024-01-01x',
            '2024_01_01', '2024--1-01', '+024-01-01']
    return out


def date_cases(r):
    out = [{'p': 'D', 't': x} for x in date_texts()]
    for _ in range(args.random):
        x = f'{r.randint(0, 9999):04d}-{r.randint(0, 13):02d}-{r.randint(0, 32):02d}'
        if r.random() < 0.3:
            i = r.randrange(len(x))
            x = x[:i] + r.choice(['', '-', 'x', '1', '١', ' ', '\n']) + x[i + 1:]
        out.append({'p': 'D', 't': x})
    return out


def date_time_texts():
    base = ['2024-02-29', '2023-02-29', '2000-02-29', '1900-02-29', '0000-02-29', '2100-02-29', '2024-13-01', '2024-00-10',
            '2024-12-32', '2024-04-30', '2024-04-31']
    times = ['00:00:00', '23:59:59', '24:00:00', '23:60:00', '23:59:60', '99:99:99', '0:00:00', '00:0:00']
    fracs = ['', '.', '.0', '.123456789', '.1x', '..1', '.٣']
    zones = ['Z', 'z', '+00:00', '-00:00', '+23:59', '-24:00', '+23:60', '+0900', '+09', '+09:00:00', '', 'ZZ', 'Z\n',
             ' Z', '+9:00', 'UTC']
    out = []
    for d in base:
        out += [f'{d}T{t}Z' for t in times]
    for f in fracs:
        for z in zones:
            out += [f'2024-02-29T12:34:56{f}{z}', f'2024-02-29t12:34:56{f}{z}']
    out += ['', '2024-02-29', '2024-02-29T12:34:56', '2024-02-29 12:34:56Z', '2024-02-29T12:34Z', 'T12:34:56Z',
            '2024-02-29T12:34:56.Z', '\n2024-02-29T12:34:56Z', '2024-02-29X12:34:56Z', '2024-02-29T12:34:56+09:00x']
    return out


def date_time_cases(r):
    out = [{'p': 'T', 't': x} for x in date_time_texts()]
    for _ in range(args.random):
        x = (f'{r.randint(0, 9999):04d}-{r.randint(0, 13):02d}-{r.randint(0, 32):02d}{r.choice("Tt ")}'
             f'{r.randint(0, 25):02d}:{r.randint(0, 61):02d}:{r.randint(0, 61):02d}'
             f'{r.choice(["", "", "." + str(r.randint(0, 10 ** r.randint(0, 9))), "."])}'
             f'{r.choice(["Z", "z", "", "+" + f"{r.randint(0, 25):02d}:{r.randint(0, 61):02d}", "-" + f"{r.randint(0, 25):02d}:{r.randint(0, 61):02d}", "+0900"])}')
        if r.random() < 0.2:
            i = r.randrange(len(x))
            x = x[:i] + r.choice(['', ':', 'x', '1', '١', ' ', '.']) + x[i + 1:]
        out.append({'p': 'T', 't': x})
    return out


ATEXT = "!#$%&'*+/=?^_`{|}~-"


def email_texts():
    t = ['', '@', 'a@', '@b.c', 'a@b', 'a@b.c', 'a@b.cd', 'a@@b.cd', 'a@b@c.de', 'a.b@c.de', '.a@b.cd', 'a.@b.cd',
         'a..b@c.de', 'a@b..cd', 'a@.b.cd', 'a@b.cd.', 'a@-b.cd', 'a@b-.cd', 'a@b-c.de', 'a@b_c.de', 'a b@c.de',
         '"a"@b.cd', 'a@[1.2.3.4]', 'a@b.c-d', 'a@1.2', 'A@B.CD', 'a\n@b.cd', 'a@b.cd\n']
    t += [ATEXT + '@x.yz'] + [f'a{ch}b@x.yz' for ch in ATEXT + '"(),:;<>[\\] .@']
    t += ['x' * 64 + '@a.bc', 'x' * 65 + '@a.bc', 'a@' + 'b' * 63 + '.cd', 'a@' + 'b' * 64 + '.cd',
          'a@b.' + 'c' * 63, 'a@b.' + 'c' * 64, 'a@' + 'b-' * 31 + 'b.cd', 'a@' + 'b' + '-' * 61 + 'b.cd',
          'a@' + 'b' + '-' * 62 + 'b.cd', 'a@' + '.'.join(['b'] * 200)]
    # non-ASCII: the regexes take none of it, and local.length counts UTF-16 units
    t += ['é@b.cd', 'a@é.cd', 'a@b.cé', 'é' * 32 + '@b.cd', 'é' * 33 + '@b.cd', '😀' * 16 + '@b.cd', 'x' * 63 + 'é@a.bc',
          '한@b.cd', 'a@b.한국', 'a\u00a0@b.cd', 'ａ@b.cd', 'a@xn--3e0b707e.kr']
    return t


def email_cases(r):
    out = [{'p': 'E', 't': x} for x in email_texts()]
    pieces = ['a', 'Z', '9', '.', '@', '-', '_', '+', 'x' * 30, 'é', '😀', ' ', '"', '..', 'b.c', 'b' * 62]
    for _ in range(args.random):
        if r.random() < 0.6:
            x = (rnd_text(r, ['a', 'b.', '.', '+', '_', '!', '9', 'é', 'x' * 20], 6) + '@'
                 + rnd_text(r, ['a', 'b-', '-', '.', '9', 'c' * 30, 'é', '_'], 8))
        else:
            x = rnd_text(r, pieces, 10)
        out.append({'p': 'E', 't': x})
    return out


URI_OK = "-._~:/?#[]@!$&'()*+,;=%"


def uri_texts():
    t = ['', ':', 'a:', 'a', '1a:', '+a:', 'a1+.-:x', 'a_:', 'http://x', 'https://example.com/p?q=1#f',
         'http://x/#a#b', 'http://[::1]/', 'http://[::1/', 'http://]::1[/', 'http://x/%', 'http://x/%2', 'http://x/%2g',
         'http://x/%20', 'http://x/%Ff', 'http://x/%%20', 'http://x/a%', 'x:%41%4', 'mailto:a@b.c', 'urn:isbn:123',
         'http://x/ a', 'http://x/"', 'http://x/<>', 'http://x/{}', 'http://x/|', 'http://x/\\', 'http://x/^', 'http://x/`',
         'http://x/é', 'http://x/한', 'http://x/😀', 'http://x/\n', 'a:\n', 'HTTP://X', 'h:' + '[' * 3, 'h:[[]]',
         'h:##', 'h:#', 'a:%']
    t += [f'x:{ch}' for ch in URI_OK] + [f'x:{chr(i)}' for i in range(0, 128)] + [f'{chr(i)}:' for i in range(32, 127)]
    return t


def uri_cases(r):
    out = [{'p': 'U', 't': x} for x in uri_texts()]
    for _ in range(args.random):
        x = r.choice(['http:', 'a+b.c-d:', 'x:', '1:', ':', '', 'h']) + rnd_text(
            r, ['a', '/', '%', '%4', '%41', '%zz', '#', '[', ']', '?', '=', '&', ' ', 'é', '"', '~', ':'], 10)
        out.append({'p': 'U', 't': x})
    return out


def text_cases(r):
    out = []
    bodies = ['', 'a', 'x' * 4000, 'x' * 4001, '😀' * 4000, '😀' * 4001, 'é' * 3999 + '😀', 'abc', 'a@b.cd', 'a@b',
              'http://x', 'x', '2024-02-29', '2023-02-29', '2024-02-29T12:00:00Z', '2024-02-29T25:00:00Z', '한글',
              'x' * 64 + '@a.bc']
    for b in bodies:
        n = len(b.encode('utf-16-le')) // 2
        cps = len(b)
        for mn in sorted({-1, 0, 1, cps - 1, cps, cps + 1, n} - {-2}):
            for mx in sorted({-1, 0, cps - 1, cps, cps + 1, 4000, 5000} - {-2}):
                if mn < -1 or mx < -1:
                    continue
                for f in range(5):
                    out.append({'p': 'X', 't': b, 'min': mn, 'max': mx, 'f': f})
    for _ in range(args.random):
        b = r.choice(bodies[7:] + [rnd_text(r, NON_ASCII + ['a', '@', '.', ':', '-', '1'], 12)])
        out.append({'p': 'X', 't': b, 'min': r.choice([-1, 0, r.randint(0, 20)]), 'max': r.choice([-1, r.randint(0, 20)]),
                    'f': r.randint(0, 4)})
    return out


def gen_cases():
    r = random.Random(args.seed)
    return ([{'p': 'K'}] + points_cases(r) + calendar_cases(r) + date_cases(r) + date_time_cases(r) + email_cases(r)
            + uri_cases(r) + text_cases(r) + kd_cases())


def utf8(cs):
    """UTF-8 bytes for the port: a lone surrogate (KD-1 lane) becomes U+FFFD, as in any UTF-8 boundary."""
    if 'u' in cs:
        b = b''.join(x.to_bytes(2, 'little') for x in cs['u'])
        return b.decode('utf-16-le', 'replace').encode('utf-8')
    return cs['t'].encode('utf-8')


def harness_line(cs):
    p = cs['p']
    if p == 'K':
        return 'K'
    if p == 'C':
        return f"C {cs['y']} {cs['m']} {cs['d']}"
    if p == 'X':
        return f"X x{utf8(cs).hex()} {cs['min']} {cs['max']} {cs['f']}"
    return f"{p} x{utf8(cs).hex()}"


def build(backend, src, tag, flags=None):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, flags or FLAGS)
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, err = g.build_llvm_objects(built['ll'], 'elicitform', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'elicitform.rs')))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return exe, None


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.splitlines()
    if len(got) != len(cases):
        return None, f'runner printed {len(got)} lines for {len(cases)} cases'
    diffs = []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('|')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != e:
                diffs.append((lane, cs['p'], json.dumps(cs, ensure_ascii=False)[:160], e, res[lane]))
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
    kd = sum(1 for cs in cases if cs.get('kd'))
    for _, backend in c.PAIRS:
        exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed:'); failed = True; show_err(err)
            continue
        diffs, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for d in diffs:
            by[f'{d[0]}:{d[1]}'] = by.get(f'{d[0]}:{d[1]}', 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {by_piece}, {len(diffs)} unexplained differences {by}; '
              f'KD-1 lane (lone surrogate as U+FFFD): {kd} cases, all in the totals above')
        for d in diffs[:12]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
# (name, [(old, new, count)]): every occurrence of `old` is replaced; `count` pins how many there are.
MUTANTS = [
    ('points_count_cont', [('if value[k] < 128 || value[k] >= 192 {', 'if value[k] < 128 || value[k] >= 128 {', 1)]),
    ('leap_no_400', [('let leap: bool = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);',
                      'let leap: bool = year % 4 == 0 && year % 100 != 0;', 1)]),
    ('month_13', [('if month < 1 || month > 12 || day < 1 {', 'if month < 1 || month > 13 || day < 1 {', 1)]),
    ('april_31', [('let days: [i64; 12] = [31, feb, 31, 30,', 'let days: [i64; 12] = [31, feb, 31, 31,', 1)]),
    ('date_len_11', [('return len(value) == 10 && date_at(value, 0);', 'return len(value) >= 10 && date_at(value, 0);', 1)]),
    ('time_no_lower_t', [('(value[10] != 84 && value[10] != 116)', '(value[10] != 84)', 1)]),
    ('time_hour_24', [('if two(value, 11) > 23 ||', 'if two(value, 11) > 24 ||', 1)]),
    ('time_frac_empty', [('    if k == from {\n      return false;', '    if k == from - 1 {\n      return false;', 1)]),
    ('zone_hour_24', [('two(value, k + 1) <= 23', 'two(value, k + 1) <= 24', 1)]),
    ('email_local_65', [('|| at > 64 {', '|| at > 65 {', 1)]),
    ('email_two_ats', [('    if value[k] == 64 {\n      return false;', '    if value[k] == 65 {\n      return false;', 1)]),
    ('email_one_label', [('return labels >= 2;', 'return labels >= 1;', 1)]),
    ('dot_atom_double', [('      if dot {\n        return false;', '      if false {\n        return false;', 1)]),
    ('atext_no_tick', [(' || c == 96 ||', ' ||', 1)]),
    ('label_64', [('hi - lo > 63 ||', 'hi - lo > 64 ||', 1)]),
    ('label_end_dash', [('|| !is_alnum(s[hi - 1]) {', '{', 1)]),
    ('uri_scheme_digit', [('if n == 0 || !is_alpha(value[0]) {', 'if n == 0 || !is_alnum(value[0]) {', 1)]),
    ('uri_percent_one', [('i + 2 < n && is_hex(value[i + 1]) && is_hex(value[i + 2])', 'i + 1 < n && is_hex(value[i + 1])', 1)]),
    ('uri_two_hashes', [('return hashes <= 1 &&', 'return hashes <= 2 &&', 1)]),
    ('uri_no_pipe_check', [(' || c == 59 || c == 61 || c == 37;', ' || c == 59 || c == 61 || c == 37 || c == 124;', 1)]),
    ('text_limit_4001', [('  ensures result == 4000\n{\n  return 4000;', '  ensures result == 4001\n{\n  return 4001;', 1)]),
    ('text_min_le', [('min != -1 && points(value) < min {', 'min != -1 && points(value) <= min {', 1)]),
    ('text_uri_as_email', [('} else if format == 2 && !valid_uri(value) {', '} else if format == 2 && !valid_email(value) {', 1)]),
]


def run_mutants(cases, expect):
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
        exe, err = build('rust', mdir / 'root.pruv', f'mut_{name}', ['--manifest', str(mdir / 'pruv.json')])
        if err:
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else str(err)[:60]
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
    m, l = args.sizes.split(',')
    for _, backend in c.PAIRS:
        exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {json.dumps(err)[:500]}'); continue
        p = subprocess.run([str(exe), 'perf', str(args.rounds), m, l], capture_output=True, text=True, timeout=1800)
        if p.returncode:
            print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); continue
        rows = {j['lane']: j for j in map(json.loads, p.stdout.splitlines())}
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for lane, j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[lane[:-5] + '_hand']
                ok = 'same' if j['check'] == h['check'] else 'CHECK DIFFERS'
                print(f"  {lane[:-5]:<6} n={j['n']:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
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
