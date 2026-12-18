"""LMAP-BI runner: generated cases (boundaries + random) judged by Node on the Lair source at fc7754176
(src/backend/runtime-log.ts whole, with the keyredact / diagredact pieces of its two callees), hand Rust and Pruv
compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; a structure check; a perf cell (M/L)
against hand. Host options are Option<String>; counts and positions are usize. The wire stays in the harness.
usage: run.py [--only cases|mutants|perf|structure] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, statistics, subprocess, tempfile
from pathlib import Path
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'fc77541762ba81e87b48a98e6652b2d1523e753c'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf', 'structure'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--cells', default='M,L', help='perf cells: M (300 B line, 1 message) and L (1 MB text, 10,000 messages)')
ap.add_argument('--lair-copy', help='a folder holding the three src/backend files at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--backend', choices=['rust', 'llvm'], action='append')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

if args.only in (None, 'perf') and args.rounds < 5:
    ap.error('smoke requires five or more alternating rounds')
temp = tempfile.TemporaryDirectory(prefix='aecd_logline_')
WORK = Path(temp.name)
g, run = c.configure(WORK)
PAIRS = [(engine, backend) for engine, backend in c.PAIRS if not args.backend or backend in args.backend]
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/logline.rs'

# ---------------------------------------------------------------- the lair copy
LOG = 'src/backend/runtime-log.ts'
PROV = 'src/backend/provider-accounts.ts'
DIAG = 'src/backend/diagnostics.ts'
LOG_RANGES = [
    (1, 74, '7869a77eded11fff3494b042e14d7c5608f7555477df1c35dd79546e03fab14b'),
]
PROV_RANGES = [
    (15, 16, '38fb5824cdabdd5ade7d7161ae165b4126a81de02e8d5255d1cfbd1c9ef156ab'),
    (27, 27, 'd19d71ae39058f7c754042f4b1fb1170bdeb6841284de1f8f64554008e338fa4'),
    (171, 186, '3c6608c20884164cdbcab9d08027267e7bdd19f0962557f59cb9742c23e569ec'),
    (212, 218, 'b43810f8427b53d4ab876dc898c696dba1e8c0b218023074089c9fc24a8982c6'),
    (248, 340, 'd03682c4f3f95ee6be812d7c040f180ecda79fbb1e0b2c259e4b3e28e26a07f2'),
]
DIAG_RANGES = [
    (11, 14, 'ea911a75e92f4de0548f344c82473fc3ef8770b9bd4a6544f4fe33f292973494'),
    (47, 47, 'd478547d4dc5d6980b0d74f881926c7ada2adbd49d32f8dfbc2e25518d9ed159'),
    (249, 280, 'ce6809bf19ac9a5699564a34338ed7a6404d0ca0ea969a20d84310673488d672'),
]
PROV_GLUE = '''const tablesOf = (form: string) => ({ fail: failureTable(form) });
export function setKeys(keys: string[], escaped: string[]): void {
  everKeys.clear(); everKeysEscaped.clear();
  for (const k of keys) everKeys.add(k);
  for (const e of escaped) everKeysEscaped.add(e);
}'''
DIAG_GLUE = '''let homeDir = '';
function homedir(): string { return homeDir; }
export function setHome(home: string): void { homeDir = home; }'''
def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def ranges(path, source, manifest):
    lines = source.splitlines()
    parts = []
    for first, last, digest in manifest:
        part = '\n'.join(lines[first - 1:last])
        actual = hashlib.sha256(part.encode()).hexdigest()
        if actual != digest:
            raise ValueError(f'{path}:{first}-{last}: expected {digest}, got {actual}')
        parts.append(part)
    return parts


def edit(source, pattern, replacement, expected):
    source, hits = re.subn(pattern, lambda _: replacement, source, flags=re.M)
    if hits != expected:
        raise ValueError(f'{pattern}: expected {expected} hits, got {hits}')
    return source


def lair_copy():
    dst = WORK / 'lair'
    dst.mkdir(exist_ok=True)
    log = source_text(LOG)
    if len(log.splitlines()) != 74 or not log.endswith('\n'):
        raise ValueError(f'{LOG}: expected 74 lines with final LF')
    (log,) = ranges(LOG, log, LOG_RANGES)
    log = edit(log, r"^import\s+\{\s*redact\s*\}\s+from\s+['\"]\./diagnostics['\"];$",
               "import { redact, setHome } from './diagnostics.ts';", 1)
    log = edit(log, r"^import\s+\{\s*redactProviderKeys\s*\}\s+from\s+['\"]\./provider-accounts['\"];$",
               "import { redactProviderKeys, setKeys } from './provider.ts';", 1)
    log += '\nexport { EXPECTED_REFUSALS, setHome, setKeys };\n'
    (dst / 'lair.ts').write_text(log)
    # KD-1: ASCII trim. KD-3: keep the whole code point at the UTF-16 cut.
    ascii_trim = edit(log, r'\.trim\(\)', r".replace(/^[\t\n\v\f\r ]+|[\t\n\v\f\r ]+$/g, '')", 2)
    (dst / 'spec1.ts').write_text(ascii_trim)
    whole_point = edit(ascii_trim, r'\bline\.slice\(\s*0\s*,\s*maximum\s*\)',
                       r'line.slice(0, maximum - (maximum > 0 && /[\uD800-\uDBFF]/.test(line[maximum - 1]) ? 1 : 0))', 1)
    (dst / 'spec.ts').write_text(whole_point)
    for name, path, manifest, glue in (
        ('provider.ts', PROV, PROV_RANGES, PROV_GLUE),
        ('diagnostics.ts', DIAG, DIAG_RANGES, DIAG_GLUE),
    ):
        (dst / name).write_text('\n\n'.join([*ranges(path, source_text(path), manifest), glue]) + '\n')
    print(f'source: {LAIR_COMMIT[:9]}, {len(LOG_RANGES) + len(PROV_RANGES) + len(DIAG_RANGES)} verified ranges')
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


def lst(v):
    return ','.join('k' + s.encode('utf-8').hex() for s in v) if v else '-'


def esc(s):
    return json.dumps(s, ensure_ascii=False)[1:-1]


KEYS = ['abcdefgh', 'sk-live-0123456789', 'key"with"quote', 'back\\slash\\key', '키값한글키값한글', 'x' * 40,
        'pass word 12', '😀emoji-key😀']
SECRET = 'sk-' + 'aB3_-xY9zQ0wE7rT'
TABLE = ['send-cancelled', 'request-mode', 'no-workspace', 'engine-installing', 'share-claim-changed', 'pr-head-changed',
         'sync-foreign', 'engine-off', 'last-engine', 'LAIR_DRAFT_CONFLICT', 'LAIR_NOTE_CONFLICT', 'LAIR_STALE',
         'LAIR_NOTE_MISSING', 'rules-conflict', 'rules-revision-required', 'folder-missing', 'reply-image-unavailable',
         'file-missing', 'project-folders-missing', 'broad-scope-consent', 'broad-scope-ai']
NOT_TABLE = ['', 'receipt-pending', 'LAIR_RECEIPT_MISMATCH', 'send-cancelled ', 'Send-cancelled', 'LAIR_', 'LAIR_STAL',
             'lair_stale', 'engine-of', 'broad-scope']
# JS trim() set beyond ASCII (KD-1) and near misses
USPACES = ['\u00a0', '\ufeff', '\u2028', '\u2029', '\u3000', '\u1680', '\u2000', '\u200a', '\u202f', '\u205f']
NEAR = ['\u0085', '\u200b', '\u180e']
HOMES = ['/Users/ann', '', 'C:\\Users\\Ann', '/home/ann', '😀']
MAXES = [-1, 0, 1, 2, 3, 5, 10, 299, 300, 301]
FILL = ['x', ' ', '\t', '\r', '\n', '\n\n', '\v', '\f', 'é', '漢', '한글', '😀', 'Error: ', 'at f (/Users/ann/a.ts:1)',
        'ann@example.com', SECRET, '/Users/bob/x', 'token=abc', '…'] + USPACES + NEAR


def keyset(r):
    keys = r.sample(KEYS, r.randint(0, 4))
    return keys, [e for e in (esc(k) for k in keys) if e not in keys]


def l_case(text, mx=-1, keys=(), home='/Users/ann', p='L'):
    keys = list(keys)
    escaped = [e for e in (esc(k) for k in keys) if e not in keys]
    cs = {'p': p, 'keys': lst(keys), 'escaped': lst(escaped), 'home': hx(home), 'text': hx(text)}
    if p == 'L':
        cs['max'] = mx
    return cs


def err_fields(err, message='', code='', has_code=False, pending=0, stack=''):
    """the thrown value's fields (judge.mjs `thrown`) and the port's params read from it"""
    is_error = err in 'ETU'
    hc = err == 'O' or (is_error and has_code)
    return {'err': err, 'message': hx(message), 'code': hx(code), 'has_code': has_code, 'pending': pending,
            'stack': hx(stack), 'hc': int(hc), 'pc': hx(code) if hc else '-', 'ie': int(is_error),
            'pm': hx(message)}


def r_text(r):
    parts = []
    for _ in range(r.randint(1, 12)):
        p = r.choice(FILL + KEYS) if r.random() < 0.8 else r.choice(FILL) * r.randint(20, 160)
        parts.append(p)
    return ''.join(parts)


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'C'}]
    # logText: first line and trim
    texts = ['', '\n', '\n\n\n', '  \n\t\n', 'a', ' a ', '\ta\t', 'a\nb', '\na', '\n\n  first  \nsecond', '\r\nx', 'x\r\n',
             '\v\fx\v\f', '  \r  \nreal', 'Error: boom\n    at f (/Users/ann/a.ts:1:2)', '…', 'é', '😀']
    texts += [sp + 'x' + sp for sp in USPACES + NEAR] + [sp + '\nx' for sp in USPACES + NEAR] + [sp for sp in USPACES]
    # lengths around the cut (UTF-16 units): ASCII, 2-byte, 3-byte, astral at even and odd offsets, growth by masks
    for n in (0, 1, 2, 3, 5, 10, 298, 299, 300, 301, 302, 600):
        texts += ['a' * n, 'é' * n, '한' * n, '😀' * (n // 2 + 1), 'a' + '😀' * (n // 2 + 1), 'ab' * (n // 2) + '😀😀']
    texts += ['a' * 292 + 'abcdefgh', 'a' * 291 + ' abcdefgh', 'a' * 296 + SECRET, 'a' * 290 + ' ann@example.com',
              'a' * 280 + ' /Users/ann/x', 'a' * 299 + '😀', 'a' * 300 + '😀', 'a' * 298 + '😀b']
    texts += [k for k in KEYS] + [' ' + k + ' \nnext' for k in KEYS] + [esc(k) for k in KEYS] + ['x' + k + 'y' for k in KEYS]
    for t in texts:
        for mx in MAXES:
            cases.append(l_case(t, mx, KEYS[:3], '/Users/ann'))
        cases.append(l_case(t, -1, [], ''))
        cases.append(l_case(t, -1, KEYS, 'C:\\Users\\Ann', 'N'))
    for home in HOMES:
        cases.append(l_case(f'see {home}/x and /Users/ann', -1, KEYS[:2], home))
        cases.append(l_case(f'{home}/x', -1, [], home, 'N'))
    # refusalCode: the table codes, near misses, LAIR_ heads, the thrown value kinds, pending
    for code in TABLE + NOT_TABLE:
        for err in 'ETUOSNZ':
            for hcode in (True, False):
                for pend in (0, 1):
                    cases.append({'p': 'Q', **err_fields(err, 'boom', code, hcode, pend, 'TypeError: boom')})
    heads = [h + suf for h in [t for t in TABLE if t.startswith('LAIR_')] + ['LAIR_RECEIPT_MISMATCH', 'LAIR_', 'LAIR_A']
             for suf in ['', ':', ': x', ':x', ' x', 'X', '_', '\n', 'é', '::']]
    heads += ['XLAIR_STALE', ' LAIR_STALE', 'lair_stale', 'LAIR_STAL1:', 'LAIR_STALE:LAIR_NOTE_MISSING', 'LAIR_STALÉ',
              'LAIR-STALE', 'LAIR', 'LAI', '', 'LAIR_NOTE_MISSING\nmore']
    for m in heads:
        for err in 'ETUSO':
            for pend in (0, 1):
                cases.append({'p': 'Q', **err_fields(err, m, 'nope', r.random() < 0.3, pend, 'TypeError: ' + m)})
    # logRequestFailure: refusal and error lines
    kinds = ['send', 'notes.save', '요청', '', 'a b']
    msgs = ['boom', '', 'LAIR_STALE', 'LAIR_STALE: x', 'first\nsecond', '  \n  key abcdefgh here', 'a' * 310, '😀' * 151,
            'x $& y', "$'", '$`', '$$', 'see /Users/ann/a and ann@example.com', SECRET, '\u00a0\nnbsp first']
    stacks = lambda m: ['TypeError: ' + m + '\n    at f (/Users/ann/a.ts:1)', '', 'no message here', m + m]
    for kind in kinds:
        for m in msgs:
            for err in 'ETUSONZ':
                for st in (stacks(m) if err == 'T' else ['']):
                    cs = {'p': 'F', 'kind': hx(kind), **err_fields(err, m, 'send-cancelled', r.random() < 0.2,
                                                                   int(r.random() < 0.2), st)}
                    cs.update({k: v for k, v in l_case('', -1, KEYS[:2], '/Users/ann').items() if k in ('keys', 'escaped', 'home')})
                    cases.append(cs)
    # random
    for _ in range(args.random):
        kind = r.random()
        keys, _ = keyset(r)
        if kind < 0.5:
            cases.append(l_case(r_text(r), r.choice(MAXES + [r.randint(0, 400)]), keys, r.choice(HOMES)))
        elif kind < 0.6:
            cases.append(l_case(r_text(r), -1, keys, r.choice(HOMES), 'N'))
        elif kind < 0.8:
            m = r.choice(heads + msgs + [r_text(r)])
            cases.append({'p': 'Q', **err_fields(r.choice('ETUOSNZ'), m, r.choice(TABLE + NOT_TABLE), r.random() < 0.5,
                                                 int(r.random() < 0.3), 'TypeError: ' + m)})
        else:
            m = r.choice(msgs + [r_text(r)])
            err = r.choice('ETUOSNZ')
            st = r.choice(stacks(m)) if err == 'T' else ''
            cs = {'p': 'F', 'kind': hx(r.choice(kinds)), **err_fields(err, m, r.choice(TABLE + NOT_TABLE),
                                                                      r.random() < 0.3, int(r.random() < 0.2), st)}
            cs.update({k: v for k, v in l_case('', -1, keys, r.choice(HOMES)).items() if k in ('keys', 'escaped', 'home')})
            cases.append(cs)
    return cases


def fixed_cases():
    pairs = [
        ('\n \t\n Cookie: demo-value ', (), 'Cookie: <redacted>'),
        (' SeT-CoOkIe:\t ', (), 'SeT-CoOkIe:<redacted>'),
        ('\nSeT-CoOkIe:\tdemo-value', (), 'SeT-CoOkIe:\t<redacted>'),
        ('x-cookie: demo-value', (), 'x-cookie: demo-value'),
        ('first\nCookie: demo-value', (), 'first'),
        ('Cookie: demo-key', ('demo-key',), 'Cookie: <redacted>'),
        ('Cookie: demo-key', ('Cookie: demo-key',), '<redacted>'),
    ]
    notice = '실행부 알림 · '
    for text, keys, expected in pairs:
        yield {**l_case(text, keys=keys), 'expected': expected}
        yield {**l_case(text, keys=keys, p='N'), 'expected': notice + expected}
    replacement = 'Cookie: <redacted>'
    for maximum in (17, 18, 19):
        expected = replacement[:maximum] + '…' if len(replacement) > maximum else replacement
        yield {**l_case('Cookie: ' + 'a' * 32, maximum), 'expected': expected}
    for padding in (281, 282, 283):
        prefix = ('a ' * ((padding - 1) // 2)).ljust(padding)
        masked = prefix + replacement
        expected = masked[:300] + '…' if len(masked) > 300 else masked
        yield {**l_case(prefix + 'Cookie: ' + 'a' * 32, p='N'), 'expected': notice + expected}
    for err, expected in [('U', replacement), ('T', '')]:
        fields = {k: v for k, v in l_case('').items() if k in ('keys', 'escaped', 'home')}
        yield {'p': 'F', 'kind': hx('send'), **err_fields(err, 'Cookie: demo-value'), **fields,
               'expected': 'E|요청 처리 오류 · send · ' + expected}


def harness_line(cs, host):
    p = cs['p']
    if p == 'L':
        return f"L {cs['max']} {cs['keys']} {cs['escaped']} {cs['home']} {cs['text']}"
    if p == 'N':
        return f"N {cs['keys']} {cs['escaped']} {cs['home']} {cs['text']}"
    if p == 'Q':
        return f"Q {cs['hc']} {cs['pc']} {cs['ie']} {cs['pm']} {cs['pending']}"
    if p == 'F':
        hs, st, tx = host.split(',')
        return (f"F {cs['kind']} {cs['hc']} {cs['pc']} {cs['ie']} {cs['pm']} {cs['pending']} {hs} {st} {tx} "
                f"{cs['keys']} {cs['escaped']} {cs['home']}")
    return p


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


OUTIMPL = 'impl Text for sol::pruv_owned::PruvText { fn text(&self) -> &[u8] { self.as_slice() } }'


def build(backend, tag, root=None, memory=False):
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    flags = ['--manifest', str(manifest(root))] + (['--no-verify'] if args.no_verify else [])
    sol = g.compile_pruv('rs', str(root), str(out), backend, flags)
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra = llvm_lto.bench_link_args(os.environ.get('CLANG', 'clang'), sol['ll'],
                                        REPO / 'pruvc/runtime.c', rustc=g.RUSTC)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUTIMPL if extra else ''))
    base = [g.RUSTC, '-O', '--edition', '2021', str(harness)]
    runners = [('runner', [])]
    if memory:
        runners.append(('memory', ['--cfg', 'alloc_stats']))
    for name, options in runners:
        p = subprocess.run([*base, *options, '-o', str(out / name), *extra], capture_output=True, text=True)
        if p.returncode:
            raise RuntimeError(p.stderr[-3000:])
    return out / 'runner', None


def judged_cases():
    historical, fixed = gen_cases(), list(fixed_cases())
    cases = historical + fixed
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    rows = [line.split('\t') for line in p.stdout.split('\n')[:-1]]
    assert len(rows) == len(cases), (len(rows), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs, row[3]) for cs, row in zip(cases, rows)) + '\n')
    kd = {}
    for row in rows:
        kd[row[2]] = kd.get(row[2], 0) + 1
    by_p = {}
    for cs in cases:
        by_p[cs['p']] = by_p.get(cs['p'], 0) + 1
    print(f'judge: {len(historical)} historical cases + {len(fixed)} fixed {by_p}; kd column {kd}')
    assert 'LS' not in kd, 'a spec result holds a lone surrogate'
    return cases, rows


def compare(exe, cases, rows, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-800:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs = []
    for cs, row, line in zip(cases, rows, got):
        h, s = line.split('\t')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != row[1]:          # judged by spec.ts (the TS column differs only on KD rows)
                diffs.append((lane, cs, row, res[lane]))
    return diffs, None


def dec(h):
    try:
        return bytes.fromhex(h).decode() if h not in ('-', '') else ''
    except ValueError:
        return h


def show(cs, out):
    keep = {k: (dec(v)[:120] if isinstance(v, str) and k in ('text', 'message', 'stack', 'code', 'home', 'kind') else v)
            for k, v in cs.items() if k not in ('pc', 'pm')}
    o = out.split('|')
    return f"{keep} -> {o[0] + '|' if len(o) > 1 else ''}{dec(o[-1])[:200]!r}"


def run_cases(cases, rows):
    failed = False
    for _, backend in PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, rows)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for lane, _, _, _ in diffs:
            by[lane] = by.get(lane, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}')
        for lane, cs, row, got in diffs[:10]:
            print('  DIFF', lane, row[2], '\n    want', show(cs, row[1]), '\n    got ', show(cs, got))
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('table_entry', 'return Some(string_from("LAIR_NOTE_MISSING"));', 'return Some(string_from("LAIR_NOTE_MISSNG"));'),
    ('has_entry', 'if string_eq(code, "broad-scope-ai") {', 'if string_eq(code, "broad-scope-a") {'),
    ('head_no_underscore', '((m[i] >= 65 && m[i] <= 90) || m[i] == 95)', '(m[i] >= 65 && m[i] <= 90)'),
    ('head_space_end', '(i == len(m) || m[i] == 58)', '(i == len(m) || m[i] == 58 || m[i] == 32)'),
    ('code_unchecked', 'if is_expected(value) {', 'if true {'),
    ('head_any_value', 'if is_error {\n    match lair_head', 'if true {\n    match lair_head'),
    ('head_text_whole', 'return Some(string_from(head));', 'return Some(string_from(message));'),
    ('pending_text', 'string_from("receipt-pending")', 'string_from("receipt_pending")'),
    ('cut_astral_one', 'if n + 2 > maximum {', 'if n + 1 > maximum {'),
    ('cut_at_equal', 'if units_of(line) <= maximum {', 'if units_of(line) < maximum {'),
    ('ellipsis', 'out = string_push_str(move out, "…");', 'out = string_push_str(move out, "...");'),
    ('first_line_empty', 'if lo < hi {\n      return Some(Line', 'if lo <= hi {\n      return Some(Line'),
    ('trim_space_only', 'while lo < e && is_ws(t[lo])', 'while lo < e && t[lo] == 32'),
    ('trim_no_tail', 'while hi > lo && is_ws(t[hi - 1])', 'while hi > lo && t[hi - 1] == 10'),
    ('keys_unused', 'redact_provider_keys(raw, keys, escaped)', 'redact_provider_keys(raw, escaped, escaped)'),
    ('no_redact', 'let scanned: Redacted = redact(keyed, home);', 'let scanned: Redacted = redact(keyed, "");'),
    ('stack_flip', 'Some(value) => { out = string_push_str(move out, value); }\n    None => {\n      let line',
                   'None => {}\n    Some(value) => {\n      let line'),
    ('notice_mark', '"실행부 알림 · "', '"실행부 알림 - "'),
    ('refusal_mark', '"요청 거절 · "', '"요청 거절 ·"'),
    ('default_299', 'ensures result == 300\n{\n  return 300;', 'ensures result == 299\n{\n  return 299;'),
    ('omit_cookie', 'replace_all(text, Rule::Cookie, home, inout c)', 'string_from(text)'),
    ('cut_before_mask', '  let keyed: String = redact_provider_keys(raw, keys, escaped);',
                        '  if units_of(raw) > maximum { return cut_line(raw, maximum); }\n'
                        '  let keyed: String = redact_provider_keys(raw, keys, escaped);'),
]


def run_mutants(cases, rows):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    source = ROOT.read_text()
    selected = MUTANTS
    if args.mutants:
        a, b = args.mutants.split(':')
        selected = MUTANTS[int(a or 0):int(b) if b else None]
    failed = False
    for name, old, new in selected:
        assert source.count(old) == 1, name
        root = mdir / name / 'root.pruv'
        root.parent.mkdir(exist_ok=True)
        root.write_text(source.replace(old, new))
        for _, backend in PAIRS:
            exe, err = build(backend, f'mut_{name}_{backend}', root)
            if err:
                proof = isinstance(err, list) and all(
                    isinstance(e, dict) and e.get('stage') == 'verify' and e.get('code') not in ('verify_unknown', 'verify_resource_limit', 'verify_timeout')
                    for e in err
                )
                status = f'proof ({err[0]["code"]})' if proof else f'UNEXPECTED ({err})'
                failed |= not proof
            else:
                diffs, rerr = compare(exe, cases, rows, lanes=('pruv',))
                fixed = sum('expected' in cs for _, cs, _, _ in diffs or [])
                status = f'RUNNER ERROR ({rerr})' if rerr else f'oracle ({len(diffs)} cases, {fixed} fixed)' if diffs else 'SURVIVED'
                failed |= not diffs or (name in ('omit_cookie', 'cut_before_mask') and not fixed)
            print(f'mutant rs/{backend} {name}: {status}', flush=True)
    return failed


# ---------------------------------------------------------------- perf
def memory_sample(exe, cell, lane):
    with subprocess.Popen([str(exe), 'perf', '1', cell, lane], stdout=subprocess.PIPE, text=True) as p:
        output = p.stdout.read()
        _, status, usage = os.wait4(p.pid, 0)
        p.returncode = os.waitstatus_to_exitcode(status)
        if p.returncode:
            raise RuntimeError(f'memory runner failed for {cell}/{lane}: {p.returncode}')
    allocations, peak, checksum = map(int, output.split())
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return (allocations, peak, rss), checksum


def run_perf():
    failed = False
    for _, backend in PAIRS:
        exe, err = build(backend, f'rs_{backend}', memory=True)
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}')
            failed = True
            continue
        machine = os.uname()
        print(f'smoke machine {machine.sysname}/{machine.machine} {machine.nodename}, K={args.rounds}, '
              f'load {os.getloadavg()}', flush=True)
        for cell in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), cell], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                raise RuntimeError(f'rs/{backend}: perf failed {p.stderr[-500:]}')
            rows = {j['lane']: j for j in map(json.loads, p.stdout.splitlines())}
            for name in ('log', 'refusal'):
                lanes = [f'{name}_hand', f'{name}_pruv']
                samples = {lane: [] for lane in lanes}
                checks = {rows[lane]['check'] for lane in lanes}
                for i in range(args.rounds):
                    for lane in lanes if i % 2 == 0 else reversed(lanes):
                        sample, checksum = memory_sample(exe.with_name('memory'), cell, lane)
                        checks.add(checksum)
                        samples[lane].append(sample)
                if len(checks) != 1:
                    raise RuntimeError(f'rs/{backend} {name}-{cell}: checksum mismatch {checks}')
                medians = [(rows[lane]['median_ns'], *map(statistics.median, zip(*samples[lane]))) for lane in lanes]
                for metric, hand, pruv in zip(('ns', 'allocs', 'peak_bytes', 'rss_kib'), *medians):
                    ratio = f'{pruv / hand:.6f}' if hand else '0/0' if not pruv else 'inf'
                    print(f'smoke rs/{backend} {name}-{cell} {metric} hand {hand} pruv {pruv} ratio {ratio}')
    return failed


def check_structure():
    def shapes(source, pruv=False):
        source = re.sub(r"(?m)^ *//.*$|^\s*(?:requires|ensures|invariant|decreases)\b.*$", "", source)
        sections = re.split(r"^(?:pub )?fn (\w+)\(", source, flags=re.M)[1:]
        common = (r"\b(?:while|for)\b", r"\bif\b", r"\belse\b", r"\bmatch\b")
        hand = (r"Vec::new\(", r"Vec::with_capacity\(", r"String::new\(", r"String::with_capacity\(",
                r"\.push\((?!'\\0')", r"\.push_str\(", r"\.push\('\\0'\)|\.push_char\(", r"\.(?:to_string|to_owned)\(")
        port = (r"vec_new::", r"vec_reserve::", r"string_new\(", r"string_with_capacity\(",
                r"vec_push::", r"string_push_str\(", r"string_push_char\(", r"string_from\(")
        operations = re.compile("|".join(f"({pattern})" for pattern in (*common, *(port if pruv else hand))))
        result = []
        for name, section in zip(sections[::2], sections[1::2]):
            # Normalize equivalent syntax in the byte-checked canonical callees.
            if name == "byte_units":
                section = re.sub(r"\belse\b(?!\s+if)", "", section)
            if name == "json_escaped" and not pruv:
                section = section.replace(".push(", ".push_char(")
            if name == "failure_table" and pruv:
                section = section.replace("vec_new::<usize>()", "")
            if name == "occurrence_runs" and not pruv:
                section = re.sub(r"let Some\((?:first|next)\) = index_of\([^;]+?\) else", "match", section)
            if name == "space_len" and pruv:
                section = re.sub(r"if !three \{\s*return 0;\s*\}", "", section)
            if name == "replace_all" and not pruv:
                section = section.replace("let Some(hit) = match_at", "match match_at")
            if name in diag_functions:
                section = re.sub(r"\belse\b", "", section)
            result.append((name, tuple(m.lastindex for m in operations.finditer(section))))
        return result

    def types(source):
        return [
            (kind, name, tuple(re.sub(r"^pub ", "", field.strip()) for field in body.split(",") if field.strip()))
            for kind, name, body in re.findall(r"(?:pub )?(struct|enum) (\w+) \{([^{}]*)\}", source)
        ]

    failed = 0
    for path, provider_sha, diag_sha in (
        ('root.pruv', 'cd9475ac4c894291af7b4d9d3425a51b894a4749e203b2bf48178f799301b143', 'de119ecdf9801da6f4c8667ce1dab1377cd79babfea7a737d8df97231a778187'),
        ('hand/logline.rs', '67ade213f6e2309bb595026a2dd2d32a83ba2b5647e5989a99da2636f96a22ff', '3a13c10963cefb88e215d754696ebc11a5887c7e08598382d240e3fd599a1a71'),
    ):
        text = (HERE / path).read_text()
        provider = text.split('// Provider pieces from keyredact (Pruv f0d1bbed).\n', 1)[1]
        provider, diag = provider.split('// Diagnostic pieces from diagredact (Pruv f0d1bbed).\n', 1)
        diag = diag.split('// Runtime log pieces', 1)[0]
        for label, source, digest in (('keyredact', provider, provider_sha), ('diagredact', diag, diag_sha)):
            if hashlib.sha256(source.encode()).hexdigest() != digest:
                print(f'structure: {path} {label} differs from pinned paired source')
                failed += 1
    diag_functions = set(re.findall(r'^(?:pub )?fn (\w+)', diag, re.M))
    hand_source, pruv_source = HAND.read_text(), ROOT.read_text()
    hd, pv = shapes(hand_source), shapes(pruv_source, pruv=True)
    for a, b in zip(hd, pv):
        if a != b:
            print(f'structure mismatch: {a} != {b}')
            failed += 1
    if types(hand_source) != types(pruv_source) or len(hd) != len(pv):
        print('structure: type or function inventory differs')
        failed += 1
    print(f'structure diff vs hand: {failed} ({len(hd)} hand functions, {len(pv)} Pruv functions, '
          f'{len(types(hand_source))} types)')
    return bool(failed)


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, rows = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, rows)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, rows)
if args.only in (None, 'perf') and not failed:
    failed |= run_perf()
sys.exit(1 if failed else 0)
