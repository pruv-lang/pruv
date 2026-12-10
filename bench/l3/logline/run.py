"""LMAP-BI runner: generated cases (boundaries + random) judged by Node on the Lair source at a82308fe
(src/backend/runtime-log.ts whole, with the keyredact / diagredact pieces of its two callees), hand Rust and Pruv
compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; a structure check; a perf cell (M/L)
against hand. Params are str / Vec<String> / bool / i64; results String / str / bool / i64.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'a82308fe'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--cells', default='M,L', help='perf cells: M (300 B line, 1 message) and L (1 MB text, 10,000 messages)')
ap.add_argument('--lair-copy', help='a folder holding the three src/backend files at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/logline.rs'

# ---------------------------------------------------------------- the lair copy
LOG = 'src/backend/runtime-log.ts'
PROV = 'src/backend/provider-accounts.ts'
DIAG = 'src/backend/diagnostics.ts'
# runtime-log.ts: the whole file (lines 1-74), asserted by line count and sha256 of the text; the two import lines are
# then pointed at the callee copies (Node needs the `.ts` suffix; the copies hold only the judged pieces).
LOG_LINES, LOG_SHA = 74, '08cb980e18a9d2ba'
IMPORTS = ("import { redact } from './diagnostics';\nimport { redactProviderKeys } from './provider-accounts';",
           "import { redact, setHome } from './diagnostics.ts';\nimport { redactProviderKeys, setKeys } from './provider.ts';")
LOG_EXPORTS = 'export { EXPECTED_REFUSALS, setHome, setKeys };'
# provider-accounts.ts: the ranges bench/l3/keyredact judges (number, first line, sha256 prefix), and its glue
PROV_RANGES = [
    (15, 16, '401869718bf376a6', '/** 공통 가림 등록부에 넣을 수 있는 값 길이(OAuth 토큰·MCP 비밀). */'),
    (27, 27, '4bca5ed072db02f7', "export const REDACTED = '<redacted>';"),
    (171, 186, 'a47ce6df4592547d', '/** 이 프로세스가 한 번이라도 받은 키(8자 이상). 바뀌거나 지워져도 앱이 끝날 때까지 가린다. 디스크에 쓰지 않는다. */'),
    (210, 216, 'f1ce1dc04bdb77a8', '/**'),
    (238, 330, 'bf3c25a568c697c7', '/** 메모리에 든 연결 계정 키(8자 이상)를 글자 그대로 "<redacted>"로 바꾼다. 패턴 가림보다 앞에 건다(논쟁 1). */'),
]
PROV_GLUE = '''const tablesOf = (form: string) => ({ fail: failureTable(form) });
export function setKeys(keys: string[], escaped: string[]): void {
  everKeys.clear(); everKeysEscaped.clear();
  for (const k of keys) everKeys.add(k);
  for (const e of escaped) everKeysEscaped.add(e);
}'''
# diagnostics.ts: the ranges asserted here (LMAP-AZ ranges at a82308fe: the marks, `Redactions`, `redact` with its doc
# comment; (first, last, sha256 of the lines joined by '\n')), and a `homedir` stand-in: `redact(text)` is called with one
# arg, so the default `home = homedir()` is evaluated here.
DIAG_RANGES = [
    (11, 14, 'ea911a75e92f4de0548f344c82473fc3ef8770b9bd4a6544f4fe33f292973494'),
    (47, 47, 'd478547d4dc5d6980b0d74f881926c7ada2adbd49d32f8dfbc2e25518d9ed159'),
    (249, 280, '5a63c13347154dce21402a8ef8e44fa01bf94ac5ac3288031cf0905b855bd4f5'),
]
DIAG_GLUE = '''let homeDir = '';
function homedir(): string { return homeDir; }
export function setHome(home: string): void { homeDir = home; }'''
# spec1.ts: KD-1, `trim()` is ASCII 9..13 and 32. spec.ts: + KD-3, the cut keeps whole code points.
TRIM = "replace(/^[\\t\\n\\v\\f\\r ]+|[\\t\\n\\v\\f\\r ]+$/g, '')"
KD1 = ('.find(item => item.trim())?.trim() ??', f'.find(item => item.{TRIM})?.{TRIM} ??')
KD3 = ('`${line.slice(0, maximum)}…`',
       '`${line.slice(0, maximum - (maximum > 0 && /[\\uD800-\\uDBFF]/.test(line[maximum - 1]) ? 1 : 0))}…`')


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    # runtime-log.ts
    log = source_text(LOG)
    lines = log.split('\n')
    assert len(lines) == LOG_LINES + 1 and lines[-1] == '', len(lines)
    assert hashlib.sha256(log.encode()).hexdigest()[:16] == LOG_SHA, hashlib.sha256(log.encode()).hexdigest()[:16]
    assert log.count(IMPORTS[0]) == 1
    s = log.replace(IMPORTS[0], IMPORTS[1]) + '\n' + LOG_EXPORTS + '\n'
    (dst / 'lair.ts').write_text(s)
    for name, edits in (('spec1.ts', [KD1]), ('spec.ts', [KD1, KD3])):
        t = s
        for old, new in edits:
            assert t.count(old) == 1, old
            t = t.replace(old, new)
        (dst / name).write_text(t)
    # provider-accounts.ts
    plines = source_text(PROV).split('\n')
    parts = []
    for a, b, h, first in PROV_RANGES:
        w = '\n'.join(plines[a - 1:b])
        assert plines[a - 1] == first, (a, plines[a - 1][:60])
        assert hashlib.sha256((w + '\n').encode()).hexdigest()[:16] == h, (a, b)
        parts.append(w)
    (dst / 'provider.ts').write_text('\n'.join(parts) + '\n' + PROV_GLUE + '\n')
    # diagnostics.ts
    dlines = source_text(DIAG).split('\n')
    pieces = []
    for a, b, h in DIAG_RANGES:
        w = '\n'.join(dlines[a - 1:b])
        assert hashlib.sha256(w.encode()).hexdigest() == h, (DIAG, a, b)
        pieces.append(w)
    (dst / 'diagnostics.ts').write_text('\n\n'.join(pieces) + '\n\n' + DIAG_GLUE + '\n')
    print(f'source: {LAIR_COMMIT} {LOG} {LOG_LINES} lines (sha256 {LOG_SHA}); {PROV} '
          f'{sum(b - a + 1 for a, b, _, _ in PROV_RANGES)} lines in {len(PROV_RANGES)} ranges; {DIAG} '
          f'{sum(b - a + 1 for a, b, _ in DIAG_RANGES)} lines in {len(pieces)} ranges')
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


def build(backend, tag, root=None):
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    flags = ['--manifest', str(manifest(root))] + (['--no-verify'] if args.no_verify else [])
    sol = g.compile_pruv('rs', str(root), str(out), backend, flags)
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'logline', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUTIMPL if extra else ''))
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
    rows = [line.split('\t') for line in p.stdout.split('\n')[:-1]]
    assert len(rows) == len(cases), (len(rows), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs, row[3]) for cs, row in zip(cases, rows)) + '\n')
    kd = {}
    for row in rows:
        kd[row[2]] = kd.get(row[2], 0) + 1
    by_p = {}
    for cs in cases:
        by_p[cs['p']] = by_p.get(cs['p'], 0) + 1
    print(f'judge: {len(cases)} cases {by_p}; kd column {kd}')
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
    for _, backend in c.PAIRS:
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
    ('table_entry', 'return "LAIR_NOTE_MISSING";', 'return "LAIR_NOTE_MISSNG";'),
    ('has_entry', 'if string_eq(code, "broad-scope-ai") {', 'if string_eq(code, "broad-scope-a") {'),
    ('head_no_underscore', '((m[i] >= 65 && m[i] <= 90) || m[i] == 95)', '(m[i] >= 65 && m[i] <= 90)'),
    ('head_space_end', '(i == len(m) || m[i] == 58)', '(i == len(m) || m[i] == 58 || m[i] == 32)'),
    ('code_unchecked', 'if has_code && is_expected(code) {', 'if has_code {'),
    ('head_any_value', 'if is_error {\n    let head', 'if true {\n    let head'),
    ('head_text_whole', 'string_from(subview(message, 0, lair_head(message)))', 'string_from(message)'),
    ('pending_text', 'string_from("receipt-pending")', 'string_from("receipt_pending")'),
    ('cut_astral_one', 'if n + 2 > maximum {', 'if n + 1 > maximum {'),
    ('cut_at_equal', 'if units(line) <= maximum {', 'if units(line) < maximum {'),
    ('ellipsis', 'out = string_push_str(move out, "…");', 'out = string_push_str(move out, "...");'),
    ('first_line_empty', 'if lo < hi {\n      return (lo, hi);', 'if lo <= hi {\n      return (lo, hi);'),
    ('trim_space_only', 'while lo < e && is_ws(t[lo])', 'while lo < e && t[lo] == 32'),
    ('trim_no_tail', 'while hi > lo && is_ws(t[hi - 1])', 'while hi > lo && t[hi - 1] == 10'),
    ('keys_unused', 'redact_provider_keys(subview(text, lo, hi), keys, escaped)', 'redact_provider_keys(subview(text, lo, hi), escaped, escaped)'),
    ('no_redact', 'let line: String = redact_text(keyed, home);', 'let line: String = redact_text(keyed, "");'),
    ('stack_flip', 'if has_stack {', 'if !has_stack {'),
    ('notice_mark', '"실행부 알림 · "', '"실행부 알림 - "'),
    ('refusal_mark', '"요청 거절 · "', '"요청 거절 ·"'),
    ('default_299', 'ensures result == 300\n{\n  return 300;', 'ensures result == 299\n{\n  return 299;'),
]


def run_mutants(cases, rows):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    sel = MUTANTS
    if args.mutants:
        a, b = args.mutants.split(':')
        sel = MUTANTS[int(a or 0):int(b) if b else None]
    for name, old, new in sel:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, rows, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res)} cases)' if res else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for cell in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), cell], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns per round over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<8} {n:<2} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {[(a, b) for a, b in zip(pv, hd) if a != b][:5]}'))
    return pv != hd


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, rows = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, rows)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, rows)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
