"""LMAP-DV / LMAP-ZX runner: generated cases (boundaries + random) and fixed cases judged by Node on the Lair source at
dc75b4738, hand Rust and Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; a
structure check; a smoke perf (safe_text M 64 KB / L 4 MB mixed text with 16 keys, limits_flags M 1,000 / L 100,000
windows) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--sizes M,L] [--windows M,L]
          [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LIB = HERE.parent / 'lib'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)
LANES = c.PAIRS

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000, help='random cases per entry')
ap.add_argument('--rounds', type=int, default=5)
ap.add_argument('--sizes', default='65536,4194304', help='safe_text perf text bytes (M, L)')
ap.add_argument('--windows', default='1000,100000', help='limits_flags perf windows (M, L)')
ap.add_argument('--lair-copy', help='a folder holding the three src/ files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, HAND = HERE / 'root.pruv', HERE / 'hand/aitargets.rs'

# The judged lines at LAIR_COMMIT: (file, first line, last line, sha256 prefix of the lines joined by '\n' plus a final
# '\n'), asserted by number and hash, so a different file cannot pass. PA is what bench/l3/keyredact judges.
PA = 'src/backend/provider-accounts.ts'
NOW = 'src/logic/limit-now.ts'
AIT = 'src/backend/ai-targets.ts'
RANGES = {
    'pa.ts': [
        (PA, 15, 16, '401869718bf376a6'),    # MAX_REDACTED_VALUE
        (PA, 27, 27, '4bca5ed072db02f7'),    # REDACTED
        (PA, 171, 186, 'a47ce6df4592547d'),  # everKeys .. addRedacted
        (PA, 248, 340, 'bf3c25a568c697c7'),  # redactProviderKeys .. failureTable
    ],
    'lair.ts': [
        (NOW, 3, 4, '08d51e8f29d5ec75'),     # LIMIT_STALE_MS, LIMIT_REFRESH_MS
        (NOW, 10, 10, 'd36fe5b631ecf040'),   # REQUEST_ONLY_WINDOW_IDS
        (AIT, 13, 16, 'f346a75f46345b08'),   # LIMITS_STALE_MS, LIMITS_RETRY_MS
        (AIT, 171, 246, 'cfd4c5c72d66cd7f'), # constants .. accountView
        (AIT, 287, 292, '777a119421704704'), # shouldRefreshLimits
    ],
}
# Glue (not judged): keyredact's (tablesOf = a fresh failureTable, the module sets exported and filled by setKeys);
# lair.ts imports redactProviderKeys from pa.ts (ai-targets.ts line 3 imports it from './provider-accounts') and exports
# the module-private names the judge calls. The two limit-now.ts constants come first, so ai-targets.ts 13-16 resolves
# them without its import line.
GLUE = {
    'pa.ts': ('', '''const tablesOf = (form: string) => ({ fail: failureTable(form) });
export function setKeys(keys: string[], escaped: string[]): void {
  everKeys.clear(); everKeysEscaped.clear();
  for (const k of keys) everKeys.add(k);
  for (const e of escaped) everKeysEscaped.add(e);
}'''),
    'lair.ts': ("import { redactProviderKeys } from './pa.ts';",
                'export { NAME_MAX, LABEL_MAX, NOTE_MAX, REDACTED, safeText, safeId, windowStale, limitsView, accountView };'),
}
# spec.ts = lair.ts with the port's rules. KD-1: Date.parse only on the ISO forms of R-6k-1 (NaN on other text).
# KD-2: `slice(0, max)` that would end on the high half of a surrogate pair drops that half (the port cuts before the
# whole char; the host keeps a lone surrogate).
ISO_PARSE = (r"function isoParse(s: string): number { return /^\d{4}-(0[1-9]|1[0-2])-(0[1-9]|[12]\d|3[01])"
             r"(T([01]\d|2[0-4]):[0-5]\d:[0-5]\d(\.\d{3})?(Z|[+-]([01]\d|2[0-3]):[0-5]\d))?$/.test(s) ? Date.parse(s) : NaN; }")
CUT_UNITS = (r"function cutUnits(s: string, max: number): string { const t = s.slice(0, max); "
             r"return /[\uD800-\uDBFF]$/.test(t) ? t.slice(0, -1) : t; }")
SPEC_EDITS = [('Date.parse(', 'isoParse(', 3), ('cleaned.slice(0, max)', 'cutUnits(cleaned, max)', 1)]


def source_lines(path, cache={}):
    if path not in cache:
        if args.lair_copy:
            cache[path] = (Path(args.lair_copy) / path).read_text().split('\n')
        else:
            cache[path] = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True,
                                         text=True, check=True).stdout.split('\n')
    return cache[path]


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    count = 0
    for name, ranges in RANGES.items():
        parts = []
        for path, a, b, h in ranges:
            lines = source_lines(path)
            w = '\n'.join(lines[a - 1:b])
            assert hashlib.sha256((w + '\n').encode()).hexdigest()[:16] == h, (path, a, b)
            parts.append(w)
            count += b - a + 1
        head, tail = GLUE[name]
        s = (head + '\n' if head else '') + '\n'.join(parts) + '\n' + tail + '\n'
        (dst / name).write_text(s)
        if name == 'lair.ts':
            for old, new, k in SPEC_EDITS:
                assert s.count(old) == k, old
                s = s.replace(old, new)
            (dst / 'spec.ts').write_text(s + ISO_PARSE + '\n' + CUT_UNITS + '\n')
    print(f'source: {count} lines in {sum(map(len, RANGES.values()))} ranges of 3 files match {LAIR_COMMIT} (number, hash)')
    return dst


# ---------------------------------------------------------------- cases
DAY = 86400000
JS_MAX = 8640000000000000
STALE = 30 * 60 * 1000
RETRY = 5 * 60 * 1000
T0 = 1_764_900_000_000  # 2025-12-05, where real stamps sit


def days_from_civil(y, m, d):
    y -= m <= 2
    era = y // 400
    yoe = y - era * 400
    doy = (153 * ((m + 9) % 12) + 2) // 5 + d - 1
    return era * 146097 + yoe * 365 + yoe // 4 - yoe // 100 + doy - 719468


def civil(ms):
    z = ms // DAY + 719468
    era = z // 146097
    doe = z - era * 146097
    yoe = (doe - doe // 1460 + doe // 36524 - doe // 146096) // 365
    doy = doe - (365 * yoe + yoe // 4 - yoe // 100)
    mp = (5 * doy + 2) // 153
    d = doy - (153 * mp + 2) // 5 + 1
    m = mp + 3 if mp < 10 else mp - 9
    t = ms % DAY
    return yoe + era * 400 + (m <= 2), m, d, t // 3600000, t // 60000 % 60, t // 1000 % 60, t % 1000


def iso(ms, frac=True, zone='Z'):
    y, m, d, h, mi, s, f = civil(ms)
    return f'{y:04}-{m:02}-{d:02}T{h:02}:{mi:02}:{s:02}' + (f'.{f:03}' if frac else '') + zone


def py_parse(t):
    """the port's rule (R-6k-1) in Python, used only to aim `now` at the boundaries"""
    m = re.fullmatch(r'(\d{4})-(\d\d)-(\d\d)(?:T(\d\d):(\d\d):(\d\d)(?:\.(\d{3}))?(Z|([+-])(\d\d):(\d\d)))?', t, re.A)
    if not m:
        return None
    y, mo, d = int(m[1]), int(m[2]), int(m[3])
    if not (1 <= mo <= 12 and 1 <= d <= 31):
        return None
    v = days_from_civil(y, mo, d) * DAY
    if m[4] is None:
        return v
    h, mi, s, f = int(m[4]), int(m[5]), int(m[6]), int(m[7] or 0)
    if h > 24 or mi > 59 or s > 59 or (h == 24 and (mi or s or f)):
        return None
    off = 0
    if m[8] != 'Z':
        oh, om = int(m[10]), int(m[11])
        if oh > 23 or om > 59:
            return None
        off = (oh * 60 + om) * 60000 * (-1 if m[9] == '-' else 1)
    return v + h * 3600000 + mi * 60000 + s * 1000 + f - off


# Stamps Node's Date.parse takes that the port refuses (README KD-1), stamps both refuse, and odd ones both take
KD_STAMPS = ['2025-12-05T10:00Z', '2025-12-05T10:00:00.1Z', '2025-12-05 10:00:00Z', 'Fri, 05 Dec 2025 10:00:00 GMT',
             '2025-12-05T10:00:00', '+002025-12-05T10:00:00.000Z', 'Dec 5 2025']
BAD_STAMPS = ['', 'x', 'not a date', '2025-13-01T00:00:00Z', '2025-12-05T25:00:00Z', '2025-12-05T10:00:00.000Zx']
ODD_STAMPS = ['2025-12-05', '2025-12-05T24:00:00Z', '2025-02-30T00:00:00Z', '0000-01-01T00:00:00.000Z',
              '9999-12-31T23:59:59.999Z', '2025-12-05T10:00:00+09:00', '2025-12-05T10:00:00.000-13:00']


def stamp(r, marks):
    k = r.random()
    if k < 0.75:
        ms = T0 + r.randint(-DAY, DAY)
        z = r.random()
        t = iso(ms) if z < 0.6 else iso(ms, frac=False) if z < 0.8 else iso(ms + 9 * 3600000, zone='+09:00')
    elif k < 0.85:
        t = r.choice(KD_STAMPS)
    elif k < 0.93:
        t = r.choice(BAD_STAMPS)
    else:
        t = r.choice(ODD_STAMPS)
    v = py_parse(t)
    if v is not None:
        marks.append(v)
    return t


def aim(r, marks, gap):
    if not marks or r.random() < 0.1:
        return r.choice([0, T0, JS_MAX, -JS_MAX, T0 + r.randint(-DAY, DAY)])
    return max(-JS_MAX, min(JS_MAX, r.choice(marks) + gap + r.choice([-1, 0, 0, 1, r.randint(-STALE, STALE)])))


# texts: the pattern starts, their near misses, \s and non-\s Unicode spaces, multi-byte and astral chars
FRAGS = ['a', 'b', 'Z', 'q', '0', '9', '_', '-', '.', '.', '@', '@', '/', ':', '\\', '~', "'", '"', '`', ' ', ' ', '\t',
         '\n', '\r', '\x0b', '\x0c', '\xa0', '\u1680', '\u2000', '\u200a', '\u2028', '\u2029', '\u202f', '\u205f',
         '\u3000', '\ufeff', '\x85', '\u180e', '\u200b', 'é', '한', '😀', '😀', 'sk-', 'sk_', 'xai-', 'ghp_', 'gho_',
         'github_pat_', 'AKIA', 'AIza', 'Bearer ', 'bearer ', 'SK-', '/Users/', '/home/', '~/', '/Users', 'C:\\', 'z:\\',
         '1:\\', 'x@y.z', 'a.b@c.d', 'ab@cd', 'abcdefgh', '0123456789', 'ABCDEFGHIJKLMNOP', 'claude-opus-5-5',
         'provider/model-name', 'grok-4.7']


def rtext(r, n):
    return ''.join(r.choice(FRAGS) for _ in range(n))


def run16(k, c='a'):
    return (c * k)[:k]


FIXED_TEXTS = [
    '', 'plain text', 'a@b.c', 'a@b.', '@b.c', 'a@.c', 'a@b.c.d', 'a@b..c', 'a@b@c.d', 'x a@b.c y', 'a@b.c@d.e',
    'mail:\u3000a@b.c\u3000', 'a\xa0@b.c', 'a@b\u2028.c', 'a@b.\x85c', 'é@한.😀', '..@..', 'a.@b.c', '@@a@b.c',
    '/Users/me/x.txt', '/home/u/a b', '~/p', 'a~/p', '/Users/"x', "/home/'q", '/Users/`', 'C:\\Windows\\x',
    'xC:\\a', '1C:\\a', '_C:\\a', '.C:\\a', 'é' + 'C:\\a', 'C:\\', 'C:/a', 'C:', 'see /Users/a\u3000b',
    'sk-' + run16(15), 'sk-' + run16(16), 'sk_' + run16(16), 'xsk-' + run16(16), '.sk-' + run16(16), 'ésk-' + run16(16),
    'xai-' + run16(16), 'ghp_' + run16(20), 'gho_' + run16(15), 'github_pat_' + run16(16), 'AKIA' + run16(16),
    'AIza' + run16(16), 'Bearer ' + run16(16), 'Bearer  ' + run16(16), 'Bearer\t' + run16(16), 'sk-sk-' + run16(14),
    'sk-' + run16(15) + '.' + run16(16), run16(32), run16(33), run16(34, 'Z'), run16(32) + '-', '-' + run16(32),
    run16(32) + 'é' + run16(32), run16(40, '_'), 'id ' + run16(33, '9') + ' end', 'claude-opus-5-5', 'gpt-6-astra',
    'provider/model-name', '😀' * 40, ('😀a' * 20), 'a' * 79 + '😀', 'a' * 80 + '😀', 'a' * 119 + '😀b',
    'k=supersecretvalue1 and a@b.c in /Users/me', 'abcd' * 30, '한' * 400,
]


def s_case(p, text, keys, escaped, mx=None):
    cs = {'p': p, 'value': text, 'keys': keys, 'escaped': escaped}
    if p == 'S':
        cs['max'] = mx
    return cs


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'C'}]
    keys0 = [['supersecretvalue1'], [], ['abcdefgh'], ['a@b.c'], ['pa"ssword'], ['sk-' + run16(16)]]
    for t in FIXED_TEXTS:
        units = len(t.encode('utf-16-le')) // 2
        for k in keys0[:2] + [r.choice(keys0)]:
            esc = [json.dumps(x, ensure_ascii=False)[1:-1] for x in k if json.dumps(x, ensure_ascii=False)[1:-1] != x]
            cases.append(s_case('I', t, k, esc))
            for mx in sorted({-1, 0, 1, 2, 80, 120, 300, max(0, units - 1), units, units + 1}):
                cases.append(s_case('S', t, k, esc, mx))
    for i in range(args.random):
        t = rtext(r, r.randint(0, 40))
        ks = []
        for _ in range(r.randint(0, 3)):
            if t and r.random() < 0.7:
                a = r.randrange(len(t))
                ks.append(t[a:a + r.randint(4, 12)])
            else:
                ks.append(rtext(r, r.randint(1, 3)))
        ks = [k for k in ks if k]
        esc = [json.dumps(x, ensure_ascii=False)[1:-1] for x in ks if json.dumps(x, ensure_ascii=False)[1:-1] != x]
        units = len(t.encode('utf-16-le')) // 2
        if i % 2:
            cases.append(s_case('I', t, ks, esc))
        else:
            cases.append(s_case('S', t, ks, esc, r.choice([-1, -1, r.randint(0, units + 2), r.randint(0, 6), 80])))
    # windowStale: every stamp kind, now at -1 / 0 / +1 of the 30 min edge
    for t in KD_STAMPS + BAD_STAMPS + ODD_STAMPS + [iso(T0), iso(T0, False), iso(T0 + 9 * 3600000, zone='+09:00')]:
        v = py_parse(t)
        for now in ([v + STALE + d for d in (-1, 0, 1)] if v is not None else []) + [T0 + 10 * DAY, 0, JS_MAX, -JS_MAX]:
            cases.append({'p': 'W', 'checked': t, 'now': max(-JS_MAX, min(JS_MAX, now))})
    for _ in range(args.random):
        marks = []
        t = stamp(r, marks)
        cases.append({'p': 'W', 'checked': t, 'now': aim(r, marks, STALE)})
    # limitsView: no limits / no windows / request-only windows only / polled windows, batch stamp present / "" / absent
    ids = ['five-hour', 'weekly', 'grok-free', 'grok-free', '', 'Grok-free', 'grok-free ', 'grok', '한도']
    for _ in range(args.random):
        marks = []
        app = r.random() < 0.8
        if r.random() < 0.1:
            limits = None
        else:
            limits = {'windows': []}
            for _ in range(r.choice([0, 0, 1, 1, 2, 3, 5])):
                limits['windows'].append({'id': r.choice(ids), 'usedPercent': r.randint(0, 100), 'checkedAt': stamp(r, marks)})
            k = r.random()
            if k < 0.7:
                limits['checkedAt'] = stamp(r, marks)
            elif k < 0.8:
                limits['checkedAt'] = ''
            k = r.random()
            if k < 0.3:
                limits['checking'] = True
            elif k < 0.5:
                limits['checking'] = False
            k = r.random()
            if k < 0.2:
                limits['error'] = 'boom'
            elif k < 0.3:
                limits['error'] = ''
        cases.append({'p': 'L', 'applicable': app, 'limits': limits, 'now': aim(r, marks, STALE)})
    # accountView model decisions: every own-count / allow / kind / saved shape
    for own in (None, 0, 1, 3):
        for allow in (False, True):
            for kind in (0, 1, 2):
                for saved in (None, [], ['acc_1'], ['other', 'acc_1'], ['other'], ['acc_1 '], ['']):
                    for aid in ('acc_1', ''):
                        cases.append({'p': 'A', 'models': own, 'allow': allow, 'kind': kind, 'saved': saved, 'id': aid})
    # shouldRefreshLimits: gates and the 5 min retry edge
    for t in [None, ''] + KD_STAMPS + BAD_STAMPS[1:] + ODD_STAMPS + [iso(T0), iso(T0, False)]:
        v = None if t is None else py_parse(t)
        for app in (False, True):
            for stale in (False, True):
                for chk in (False, True):
                    for now in ([v + RETRY + d for d in (-1, 0, 1)] if v is not None else [T0]):
                        cases.append({'p': 'Q', 'applicable': app, 'stale': stale, 'checking': chk, 'attempted': t, 'now': now})
    for _ in range(args.random):
        marks = []
        t = None if r.random() < 0.15 else stamp(r, marks)
        cases.append({'p': 'Q', 'applicable': r.random() < 0.85, 'stale': r.random() < 0.85, 'checking': r.random() < 0.15,
                      'attempted': t, 'now': aim(r, marks, RETRY)})
    return cases


# fixed cases (GAPS LMAPWXWY-T1): inputs the random generators rarely or never make. A lone surrogate cannot reach a
# UTF-8 `&str`, so it stays host-side.
ODD_CHARS = [chr(i) for i in range(32)] + ['"', '\\', '\u2028', '\u2029', '\ufeff']


def escaped_of(keys):
    return [e for k, e in ((k, json.dumps(k, ensure_ascii=False)[1:-1]) for k in keys) if e != k]


def fixed_cases():
    cases = []
    key = 'supersecretvalue1'
    good = iso(T0)

    def texts_of(t, keys, cuts=()):
        esc = escaped_of(keys)
        cases.append(s_case('I', t, keys, esc))
        for mx in (-1, 0) + tuple(cuts):
            cases.append(s_case('S', t, keys, esc, mx))

    def limits(windows, batch, app=True):
        lim = {'windows': [{'id': i, 'usedPercent': 1, 'checkedAt': a} for i, a in windows]}
        if batch is not None:
            lim['checkedAt'] = batch
        cases.append({'p': 'L', 'applicable': app, 'limits': lim, 'now': T0 + 1})

    for c in ODD_CHARS:
        texts_of(f'x{c}{key}{c}y {key[:8]}{c}{key[8:]}', [key])
        texts_of(f'pre {c}ab{c}cdefgh{c} post', [f'ab{c}cdefgh'])
        texts_of(f'ab{c}c@d.ef a@b{c}.cd a@b.c{c}d {c}@x.y', [])
        texts_of(f'/Users/ab{c}cd C:\\{c}x ~{c}/a /home/{c}', [])
        texts_of(f'sk-{"a" * 8}{c}{"a" * 8} sk-{"b" * 16}{c}z {c}ghp_{"c" * 16}', [])
        texts_of(f'{"a" * 20}{c}{"a" * 20} {"d" * 33}{c}{"e" * 32}{c}', [])
        texts_of(f'abc{c}def', [], cuts=(3, 4, 5))
        limits([(f'grok-free{c}', good)], None)
        limits([(f'{c}grok-free', good), ('grok-free', c)], c)
        limits([], good + c)
        cases.append({'p': 'W', 'checked': good + c, 'now': T0 + 1})
        cases.append({'p': 'W', 'checked': c + good, 'now': T0 + 1})
        cases.append({'p': 'A', 'models': 1, 'allow': True, 'kind': 2, 'saved': [f'acc{c}'], 'id': f'acc{c}'})
        cases.append({'p': 'A', 'models': 1, 'allow': False, 'kind': 0, 'saved': [f'acc{c}'], 'id': 'acc'})
        cases.append({'p': 'Q', 'applicable': True, 'stale': True, 'checking': False, 'attempted': good + c, 'now': T0 + 1})
    # empty text and empty lists, each batch stamp form, every kind
    for t in ('', key, 'a@b.c'):
        texts_of(t, [])
        texts_of(t, [key])
        cases.append(s_case('S', t, [], [key], -1))
    for batch in (None, '', good):
        for app in (False, True):
            limits([], batch, app)
            limits([('grok-free', good)], batch, app)
    for own in (None, 0, 2):
        for allow in (False, True):
            for kind in (0, 1, 2):
                cases.append({'p': 'A', 'models': own, 'allow': allow, 'kind': kind, 'saved': [], 'id': ''})
    return cases


# ---------------------------------------------------------------- harness encoding (harness.rs)
def hx(s):
    return s.encode('utf-8').hex() or '-'


def texts(v):
    return ','.join(hx(x) for x in v) if v else '_'


def b(v):
    return '1' if v else '0'


def harness_line(cs):
    p = cs['p']
    if p == 'C':
        return 'C'
    if p == 'S':
        return f"S {texts(cs['keys'])} {texts(cs['escaped'])} {hx(cs['value'])} {cs['max']}"
    if p == 'I':
        return f"I {texts(cs['keys'])} {texts(cs['escaped'])} {hx(cs['value'])}"
    if p == 'W':
        return f"W {hx(cs['checked'])} {cs['now']}"
    if p == 'L':
        lim = cs['limits'] or {}
        ws = lim.get('windows', [])
        return ' '.join(str(x) for x in [
            'L', b(cs['applicable']), texts([w['id'] for w in ws]), texts([w['checkedAt'] for w in ws]),
            b('checkedAt' in lim), hx(lim.get('checkedAt', '')), b(lim.get('checking') is True), b(lim.get('error')),
            cs['now']])
    if p == 'A':
        return f"A {cs['models'] or 0} {b(cs['allow'])} {cs['kind']} {texts(cs['saved'] or [])} {hx(cs['id'])}"
    if p == 'Q':
        t = cs['attempted']
        return f"Q {b(cs['applicable'])} {b(cs['stale'])} {b(cs['checking'])} {'0 -' if t is None else '1 ' + hx(t)} {cs['now']}"
    raise ValueError(p)


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--lib', str(LIB)])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'aitargets', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    fixed = fixed_cases()
    print(f'cases: {len(cases)} generated + {len(fixed)} fixed')
    cases += fixed
    (WORK / 'cases.json').write_text(json.dumps(cases, ensure_ascii=False))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True,
                       text=True, env={**os.environ, 'TZ': 'UTC'})
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], {}
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:
            kd[cs['p']] = kd.get(cs['p'], 0) + 1
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def run_cases(cases, expect):
    failed = False
    for _, backend in LANES:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by, per = {}, {}
        for lane, cs, _, _ in diffs:
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
        for cs in cases:
            per[cs['p']] = per.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; '
              f'host and spec differ (KD-1 Date.parse, KD-2 surrogate cut), judged by spec: {sum(kd.values())} {kd}')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, json.dumps(cs, ensure_ascii=False)[:600], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('stale_ms', 'return 30 * 60 * 1000;', 'return 30 * 60 * 999;'),
    ('token_16', 'if e - s >= 16 {', 'if e - s >= 15 {'),
    ('blob_33', 'if e - i >= 33 {', 'if e - i >= 32 {'),
    ('cut_gt', 'if w > max - units {', 'if w >= max - units {'),
    ('path_home', 'has_at(t, i, "/home/")', 'has_at(t, i, "/hom/")'),
    ('stale_gt', 'Some(t) => { return now - t > limits_stale_ms(); }', 'Some(t) => { return now - t >= limits_stale_ms(); }'),
    ('retry_gt', 'Some(t) => { return now - t > limits_retry_ms(); }', 'Some(t) => { return now - t >= limits_retry_ms(); }'),
    ('request_only', 'if !is_request_only(vec_get::<String>(window_ids, k)) {', 'if true {'),
    ('batch_empty', 'if len(at) == 0 {', 'if len(at) == 1 {'),
    ('speeds_kind', 'shown && (own || kind == AccountKind::Default);', 'shown;'),
    ('refresh_checking', '  if !applicable || !stale || checking {', '  if !applicable || !stale {'),
    ('known_polled', 'LimitsFlags { known: n > 0,', 'LimitsFlags { known: polled > 0,'),
    ('saved_reported', 'source = ModelsSource::Reported;', 'source = ModelsSource::Saved;'),
]
VERIFY_CODES = {'ensures', 'assert', 'requires', 'invariant_entry', 'invariant_preserved', 'decreases', 'call_requires'}


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        d = mdir / name
        if d.exists():
            shutil.rmtree(d)
        d.mkdir(parents=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            # only a verifier diagnostic kills; a compiler that did not run or crashed is BROKEN, not a kill
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else None
            status = f'rejected ({code})' if code in VERIFY_CODES else f'BROKEN ({str(err)[:160]})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' or r['status'].startswith('BROKEN') for r in results)


# ---------------------------------------------------------------- perf (smoke, loaded)
def run_perf():
    failed = False
    for _, backend in LANES:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        rows = {}
        for cell, sizes in (('safe_text', args.sizes), ('limits_flags', args.windows)):
            for n in sizes.split(','):
                p = subprocess.run([str(exe), 'perf', str(args.rounds), cell, n], capture_output=True, text=True, timeout=1800)
                if p.returncode:
                    print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); failed = True; break
                for line in p.stdout.splitlines():
                    j = json.loads(line)
                    rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke, loaded (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<13} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f" peak {j['peak_bytes']}/{h['peak_bytes']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")
                failed |= j['check'] != h['check']
    return failed


def signatures(path):
    """every struct / enum / fn in file order, with fields, variants, params and result in one common spelling
    (&str and &[u8] are str; &[T] and &Vec<T> are Vec<T>; &Option<T> is Option<T>; [T] is Vec<T>; `take x0` / `mut x`
    is x). The hand's `mod isotime` fns are indented, so they are not listed."""
    text = re.sub(r'//[^\n]*', '', path.read_text())
    out = []
    pat = re.compile(r'^(?:pub )?(?:(struct|enum) (\w+) \{(.*?)\}|fn (\w+)\((.*?)\)(?:\s*->\s*([^\n{!]+))?)', re.M | re.S)

    def ty(t):
        t = t.strip().replace("&'static str", 'str').replace('&[u8]', 'str').replace('&str', 'str')
        t = re.sub(r'^&(Option|Vec)<', r'\1<', t)
        return re.sub(r'^&?\[(\w+)\]$', r'Vec<\1>', t)
    for m in pat.finditer(text):
        kind, name, body, fn, params, ret = m.groups()
        if kind:
            items = [re.sub(r'^pub ', '', x.strip()) for x in body.split(',') if x.strip()]
            out.append(f'{kind} {name} {{{", ".join(items)}}}')
            continue
        ps = []
        for q in filter(None, (x.strip() for x in params.split(','))):
            n, t = q.split(':', 1)
            n = re.sub(r'0$', '', re.sub(r'^(take|mut) ', '', n.strip()))
            ps.append(f'{n}: {ty(t)}')
        out.append(f'fn {fn}({", ".join(ps)}) -> {ty(ret or "()")}')
    return out


def check_structure():
    pv, hd = signatures(ROOT), signatures(HAND)
    diff = [(a, b) for a, b in zip(pv, hd) if a != b]
    fns = sum(x.startswith('fn ') for x in pv)
    print(f'structure: {len(pv)} items ({fns} fns, {len(pv) - fns} types) in root.pruv, {len(hd)} in hand, '
          + ('same signatures in the same order' if pv == hd else f'DIFFER {diff[:6]}'))
    return pv != hd


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    failed |= run_perf()
sys.exit(1 if failed else 0)
