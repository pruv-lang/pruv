"""LMAP-AZ runner: generated cases (boundaries + random) judged by Node on the Lair source at 5a1b2e62, hand Rust and
Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; a small perf cell (M/L) against
hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR] [--hand-both]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '5a1b2e62'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--cells', default='65536,4194304', help='perf cells: log text bytes (M, L)')
ap.add_argument('--lair-copy', help='a folder holding src/backend/diagnostics.ts at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--hand-both', action='store_true', help='cases only: put the hand in both columns (judge check of the hand)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/diagredact.rs'

# The exact source lines judged, in order; each asserted once against the file at LAIR_COMMIT: the marks (11-14), the
# `Redactions` type (47) and `redact` with its doc comment (249-280). Nothing else of the file (its imports included)
# is loaded. The marks are not exported, so lair.ts appends one export line for them (EXPORTS).
DIAG = 'src/backend/diagnostics.ts'
PIECES = [
    (DIAG, r'''/** 가림 표지. 기록 때 가림과 글을 만들 때 가림이 같은 것을 쓴다. */
const REDACTED = '<redacted>';
const EMAIL = '<email>';
const HOME = '<home>';'''),
    (DIAG, r'''export interface Redactions { secrets: number; emails: number; paths: number }'''),
    (DIAG, r'''/**
 * 비밀값 모양·이메일·사용자 폴더 경로를 가린다(6번). 순서는 비밀값 → 이메일 → 경로이고 종류별로 센다.
 * 자동 가림은 완벽하지 않아서 화면과 글 머리에 직접 확인하라고 적는다. 표지는 언어와 상관없이 고정이다.
 */
export function redact(text: string, home = homedir()): { text: string; redactions: Redactions } {
  const redactions: Redactions = { secrets: 0, emails: 0, paths: 0 };
  const secret = (replacement: string) => (...match: string[]) => { redactions.secrets++; return replacement.replace(/\$(\d)/g, (_all, index: string) => match[Number(index)] ?? ''); };
  let value = text;
  for (const pattern of [
    /\b(?:sk|rk|pk)-(?:ant-|proj-|live-|test-)?[A-Za-z0-9_-]{16,}/g,
    /\bxai-[A-Za-z0-9_-]{16,}/g,
    /\bgh[pousr]_[A-Za-z0-9]{20,}/g,
    /\bgithub_pat_[A-Za-z0-9_]{20,}/g,
    /\bAKIA[0-9A-Z]{16}\b/g,
    /\bAIza[0-9A-Za-z_-]{30,}/g,
    /\beyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}/g,
    /\b[0-9a-f]{32,}\b/gi,
  ]) value = value.replace(pattern, secret(REDACTED));
  value = value.replace(/\b(Bearer|Basic)\s+[A-Za-z0-9._~+/=-]{8,}/gi, secret(`$1 ${REDACTED}`));
  value = value.replace(/([?&](?:token|access_token|refresh_token|id_token|code|key|api_key|apikey|secret|signature|sig|auth|password)=)[^&\s"'<>#]+/gi, secret(`$1${REDACTED}`));
  value = value.replace(/\b([A-Za-z0-9_.-]*(?:token|secret|password|passwd|api[_-]?key|access[_-]?key|private[_-]?key)[A-Za-z0-9_.-]*)(\s*["']?\s*[:=]\s*)("[^"\n]*"|'[^'\n]*'|[^\s,;&"']+)/gi,
    secret(`$1$2${REDACTED}`));
  value = value.replace(/[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}/g, () => { redactions.emails++; return EMAIL; });
  // 홈 폴더는 이름이 이어지지 않는 자리에서만 바꾼다(/Users/ab가 /Users/abc 앞부분을 바꾸지 않게).
  const homes = [...new Set([home, home.replace(/\\/g, '/')])].filter(item => item.length > 1).sort((a, b) => b.length - a.length);
  for (const item of homes) {
    const escaped = item.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
    value = value.replace(new RegExp(`${escaped}(?![A-Za-z0-9._-])`, 'g'), () => { redactions.paths++; return '~'; });
  }
  value = value.replace(/(?:\/Users|\/home|\b[A-Za-z]:\\Users)[\\/][^\\/\s"'`)]+/g, () => { redactions.paths++; return HOME; });
  return { text: value, redactions };
}'''),
]
EXPORTS = 'export { REDACTED, EMAIL, HOME };'


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts: the judged lines as of LAIR_COMMIT + EXPORTS (no KD row edits the rules, so there is no spec.ts)"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    texts = {}
    for path, w in PIECES:
        if path not in texts:
            texts[path] = source_text(path).split('\n')
        lines = texts[path]
        n = w.count('\n') + 1
        hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
        assert hits == 1, (path, w[:60], hits)
    print(f'source: {sum(w.count(chr(10)) + 1 for _, w in PIECES)} lines in {len(PIECES)} pieces match {LAIR_COMMIT} once each')
    (dst / 'lair.ts').write_text('\n\n'.join(w for _, w in PIECES) + '\n\n' + EXPORTS + '\n')
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex()


def recipe(chunks):
    """a text as (piece, count) chunks -> the case form `<hex>*<count>` joined by `,` (harness.rs text_of)"""
    chunks = [(p, k) for p, k in chunks if p and k]
    return ','.join(f'{hx(p)}*{k}' for p, k in chunks) or '-'


A16, A20, A30 = 'aB3_-xY9zQ0wE7rT', 'Ab3Cd4Ef5Gh6Ij7Kl8Mn', 'aB3_-xY9zQ0wE7rTuI8oP1lK2jH4gF'
HEX32 = '0123456789abcdef0123456789abcdef'
KELVIN, LONG_S = '\u212a', '\u017f'
# JS \s beyond ASCII, and near misses (U+0085, U+180E, U+200B, U+2060 are not \s)
SPACES = ['\u00a0', '\u1680', '\u2000', '\u2005', '\u200a', '\u2028', '\u2029', '\u202f', '\u205f', '\u3000', '\ufeff']
NOT_SPACES = ['\u0085', '\u180e', '\u200b', '\u2060', '\u200d', '\u00ad']
HOMES = ['/Users/ann', '/home/ann', 'C:\\Users\\Ann', '\\\\srv\\home\\ann', '', '/', '~', 'é', '😀', 'ab', '/Users/ann/',
         '/tmp/a.b(c)[d]+$^{2}|x?*', 'D:\\a\\b', '/Users/안나', '/Users/ann.lee', 'C:/Users/Ann']

SECRET_PINS = [
    'sk-' + A16, 'sk-' + A16[:15], 'rk-ant-' + A16[:12], 'pk-proj-' + A16[:9], 'pk-live-' + A16 + A16, 'sk-test-' + A16[:8],
    'xsk-' + A16, '_sk-' + A16, '-sk-' + A16, '.sk-' + A16, 'Sk-' + A16, 'sk_' + A16, 'ok-' + A16, 'é' + 'sk-' + A16,
    'sk-' + A16 + '.x', 'sk-' + A16 + 'é', 'xai-' + A16, 'xai-' + A16[:15], 'XAI-' + A16, 'axai-' + A16,
    'ghp_' + A20, 'gho_' + A20[:19], 'ghu_' + A20, 'ghs_' + A20, 'ghr_' + A20, 'gha_' + A20, 'GHP_' + A20, 'ghp_' + A20[:10] + '_' + A20,
    'github_pat_' + A20[:10] + '_' + A20[:10], 'github_pat_' + A20[:19], 'GITHUB_PAT_' + A20, 'xgithub_pat_' + A20,
    'AKIA' + 'ABCDEFGHIJ012345', 'AKIA' + 'ABCDEFGHIJ012345' + 'a', 'AKIA' + 'ABCDEFGHIJ012345' + '_', 'AKIA' + 'ABCDEFGHIJ01234',
    'AKIA' + 'ABCDEFGHIJ01234a', 'AKIA' + 'ABCDEFGHIJ012345' + 'é', 'AKIA' + 'ABCDEFGHIJ012345' + '-', 'akia' + 'ABCDEFGHIJ012345',
    'AIza' + A30, 'AIza' + A30[:29], 'aiza' + A30, 'AIza' + A30 + '.',
    'eyJ' + 'abcdefgh.ijklmnop.qrstuvwx', 'eyJ' + 'abcdefg.ijklmnop.qrstuvwx', 'eyJ' + 'abcdefgh.ijklmno.qrstuvwx',
    'eyJ' + 'abcdefgh.ijklmnop.qrstuvw', 'eyJ' + 'abcdefgh..ijklmnop.qrstuvwx', 'eyJ' + 'ab-_efgh.ij-_mnop.qr-_uvwx.yz',
    'EYJ' + 'abcdefgh.ijklmnop.qrstuvwx', 'xeyJ' + 'abcdefgh.ijklmnop.qrstuvwx',
    HEX32, HEX32[:31], HEX32.upper(), HEX32 + 'g', HEX32 + 'é', 'x' + HEX32, '-' + HEX32 + '-', HEX32 + '_', HEX32 * 2,
    HEX32[:16] + 'G' + HEX32[:16], 'é' + HEX32,
]
KEPT_PINS = [
    'Bearer abcdefgh', 'Bearer abcdefg', 'bearer   ' + A16, 'BASIC\tabc+/=~._-x', 'Basic\n\n' + A16, 'BeArEr ' + A16,
    'xBearer ' + A16, 'Bearerabcdefghij', 'Bearer ' + A16 + '\u00e9', 'Ba' + LONG_S + 'ic ' + A16, '_Basic ' + A16,
    'Bearer: abcdefghij', 'Bearer  "abcdefghij"',
    '?token=abc', '&API_KEY=x', '?sig=1&signature=2', '?code=', '?keyx=1', '?id_token=a#b', '?password=a b',
    '?auth=é漢字', '?token="x', "?token=a'b", '?token=a<b>c', '?refresh_token=r&access_token=a', '?apikey=k', '?api_key=k',
    '?secret=s;t', '?TOKEN=Q', '?to' + KELVIN + 'en=abc', '?token=a\u200bb',
    'password=hunter2', "my.db_password: 'p w'", 'api-key = "a b"', 'API_KEY:x', 'apikey=1', 'private_key=-----',
    'accesskey=2', 'access_key\t=\t3', '"secret" : "s"', 'token"=x', "token'  : 'x'", 'token = "unterminated',
    "token = 'x\ny'", 'token=,x', 'token=;', 'x-token-secret-name=value', 'tokenizer=bpe', 'mytokenpasswordx=y',
    'a.b.c.token=1', '.token=1', '-token=1', 'é-token=1', 'token\n=\nvalue', 'token:value,more', 'token=a;b',
    'token=a&b', 'pass_wd=x', 'passwd=x', 'api__key=x', 'api-_key=x', 'apiKEY=1', 'PRIVATE-KEY: z', 'to' + KELVIN + 'en=abc',
    'my_token_secret_name=abc', 'tokensecret: x', 'secret==x', 'secret= =x', 'token=""', "token=''", 'token="a"b"',
    'token :: x', 'token = "a\nb"', 'token=\'x', 'tok.en=1', 'id_token: "abc"', '{"apiKey": "abc", "x": 1}',
    "secret='a''b'", 'token =\t"x y z"', 'token=é', 'token=x"', 'token=' + LONG_S, 'secret' + ' ' * 3,
]
EMAIL_PINS = [
    'a@b.cc', 'a@b.c', 'a@b.com.x', 'x.y+z%w-@sub.domain.org', '@b.cc', 'a@.cc', 'a@b..cc', 'a@b.c1', 'user@example.com.',
    'ann@x.co.kr', 'a@b.cc@d.ee', 'é@b.cc', 'a@b.cé', 'a@b.cc.d', 'a@b-c.de-f.gh', 'a@@b.cc', 'a@b_c.de', 'A@B.CC',
    'a.@b.cc', 'a@b.CO', 'first.last@sub-1.example.museum', 'a@b.c.d.e', 'ann@example.com/x', 'mailto:ann@ex.io?subject=x',
]
PATH_PINS = [
    '/Users/bob/x', '/home/bob', '/Users/', '/Users/"', '/homes/x', 'C:\\Users\\bob', 'c:\\Users/bob', 'xC:\\Users\\bob',
    '_C:\\Users\\x', '1C:\\Users\\x', 'éC:\\Users\\x', '/Users/bob)', '/Users/b`', '/Users/b\u00a0c', '/Users/b\u200bc',
    '/Users\\bob', 'C:\\users\\bob', '/Users//x', '/home/' + 'é' * 3, "/Users/b'c", '/Users/b c', '/users/bob', 'C:/Users/bob',
    '(/home/ann/x)', '/Users/ann', '/Users/ann/x', '/Users/anna', '/Users/ann.x', '/Users/ann-', '/Users/ann:', '/Users/ann é',
    'C:\\Users\\Ann\\x', 'C:/Users/Ann/x', 'C:\\Users\\Annex', '/home/ann_', '/tmp/a.b(c)[d]+$^{2}|x?*/y', 'D:\\a\\b\\c',
    'D:/a/b', '😀/x', 'ab', 'abc', 'xab', '~/x', '\\\\srv\\home\\ann\\x', '//srv/home/ann/x', '/Users/안나/x', '/Users/안나나',
    '/Users/ann.lee', '/Users/ann.leex',
]
MIXED_PINS = [
    'see /Users/a@b.cc/x', 'key=sk-' + A16, 'Authorization: Bearer ' + A16, '"password": "x@y.zz"', '/Users/ann/' + HEX32,
    'token=/Users/bob/x', 'ann@example.com token=abc ' + 'ghp_' + A20, '?token=' + 'sk-' + A16,
]
FILL = [' ', '\n', 'x', '=', ':', '"', "'", 'é', '\t', '&', '?', '.', '-', '_', '@', ',', ';', '/', '\\', '😀', '漢',
        KELVIN, LONG_S, 'token', 'Bearer', 'key', 'C:', 'Users', 'home', 'ann'] + SPACES + NOT_SPACES


def r_case(r):
    pool = r.choice([SECRET_PINS, KEPT_PINS, EMAIL_PINS, PATH_PINS, MIXED_PINS, FILL])
    chunks = []
    for _ in range(r.randint(1, 10)):
        p = r.choice(pool) if r.random() < 0.5 else r.choice(FILL + SECRET_PINS + KEPT_PINS + EMAIL_PINS + PATH_PINS)
        if r.random() < 0.15 and len(p) > 2:      # cut a pin at a random point
            cut = r.randint(1, len(p) - 1)
            p = p[:cut] if r.random() < 0.5 else p[cut:]
        chunks.append((p, 1 if r.random() < 0.9 else r.randint(2, 4)))
    return {'p': 'R', 'home': hx(r.choice(HOMES)) or '-', 'text': recipe(chunks)}


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'C'}]
    for pin in SECRET_PINS + KEPT_PINS + EMAIL_PINS + MIXED_PINS:
        for pre, post in (('', ''), (' ', ' '), ('x', '\n')):
            cases.append({'p': 'R', 'home': hx('/Users/ann'), 'text': recipe([(pre, 1), (pin, 1), (post, 1)])})
    for pin in KEPT_PINS:            # \s everywhere white space may stand, and the near misses
        for sp in SPACES + NOT_SPACES:
            cases.append({'p': 'R', 'home': hx('/Users/ann'), 'text': recipe([(pin.replace(' ', sp).replace('\t', sp), 1)])})
    for pin in PATH_PINS:
        for home in HOMES:
            cases.append({'p': 'R', 'home': hx(home) or '-', 'text': recipe([(pin, 1), (' ' if home else '', 1)])})
    for sp in SPACES + NOT_SPACES:   # the path rule stops at JS white space only
        cases.append({'p': 'R', 'home': '-', 'text': recipe([('/Users/b' + sp + 'c', 1)])})
    cases += [{'p': 'R', 'home': h, 'text': '-'} for h in ('-', hx('/Users/ann'))]
    for _ in range(args.random):
        cases.append(r_case(r))
    return cases


def harness_line(cs):
    if cs['p'] == 'R':
        return f"R {cs['home']} {cs['text']}"
    return cs['p']


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


OUTIMPL = 'impl Bytes for sol::pruv_owned::PruvOwned<u8> { fn bytes_of(&self) -> &[u8] { self.as_slice() } }'


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    extra = []
    if args.hand_both and root == ROOT:
        solpath = str(HAND)
    else:
        sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
        if sol['rc']:
            return None, sol['errors'] or sol['stderr']
        if sol['ll']:
            extra, err = g.build_llvm_objects(sol['ll'], 'diagredact', str(out))
            if err:
                raise RuntimeError(err)
        solpath = sol['rs']
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', solpath).replace('@HAND@', str(HAND))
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
    diffs = []
    for cs, want, line in zip(cases, expect, got):
        h, s = line.split('\t')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return diffs, None


def show(cs, out):
    """a case and an output, decoded for the eye"""
    def dec(h):
        return bytes.fromhex(h).decode() if h != '-' else ''
    t = ''.join(bytes.fromhex(ch.split('*')[0]).decode() * int(ch.split('*')[1]) for ch in cs['text'].split(',')) \
        if cs.get('text', '-') != '-' else ''
    o = out.split('|')
    return f"home={dec(cs.get('home', '-'))!r} text={t[:160]!r} -> {dec(o[0])[:160]!r} {o[1] if len(o) > 1 else ''}"


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for lane, _, _, _ in diffs:
            by[lane] = by.get(lane, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}')
        for lane, cs, want, got in diffs[:12]:
            print('  DIFF', lane, '\n    want', show(cs, want), '\n    got ', show(cs, got))
        failed |= bool(diffs)
        if args.hand_both:
            break
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('sk_len_15', 'if e - (i + 3) >= 16 {', 'if e - (i + 3) >= 15 {'),
    ('sk_no_pk', '(c != 115 && c != 114 && c != 112)', '(c != 115 && c != 114)'),
    ('boundary_after_only', 'return before != at;', 'return at;'),
    ('akia_no_tail_boundary', 'if boundary(b, i + 20) {', 'if true {'),
    ('hex_lower_only', '|| (c >= 97 && c <= 102) || (c >= 65 && c <= 70);', '|| (c >= 97 && c <= 102);'),
    ('jwt_tail_7', 'if e3 - (e2 + 1) >= 8 {', 'if e3 - (e2 + 1) >= 7 {'),
    ('space_no_nbsp', 'b[k + 1] == 160 {', 'b[k + 1] == 161 {'),
    ('space_no_feff', 'c == 239 && c1 == 187 && c2 == 191', 'c == 239 && c1 == 187 && c2 == 190'),
    ('space_no_200a', '(c2 <= 138 ||', '(c2 <= 137 ||'),
    ('space_plus_200b', '(c2 <= 138 ||', '(c2 <= 139 ||'),
    ('fold_case_exact', 'lower = c + 32;', 'lower = c;'),
    ('query_no_sig', 'fold_at(b, at, "sig=")', 'fold_at(b, at, "sag=")'),
    ('query_rest_hash', 'c != 62 && c != 35', 'c != 62'),
    ('name_quote_newline', 'b[q] != c && b[q] != 10', 'b[q] != c'),
    ('name_no_space_after_quote', 'k = skip_space(b, k + 1);', 'k = k + 1;'),
    ('keyword_no_dash', '(b[k] == 95 || b[k] == 45)', 'b[k] == 95'),
    ('email_first_dot', 'while p > d + 1', 'while p > d'),
    ('email_tld_1', 'if le - (p + 1) >= 2 {', 'if le - (p + 1) >= 1 {'),
    ('home_lookahead_alnum', 'if e < len(b) && in_class(b[e], 6) {', 'if e < len(b) && in_class(b[e], 1) {'),
    ('units_astral_one', 'units = units + 2;', 'units = units + 1;'),
    ('no_slash_home', 'if !same_at(slash, 0, home) {', 'if false {'),
    ('users_rest_paren', 'c != 96 && c != 41', 'c != 96'),
    ('emails_count_paths', 'c.emails = c.emails + count;', 'c.paths = c.paths + count;'),
    ('bearer_no_space_mark', '" <redacted>"', '"<redacted>"'),
    ('no_query_pass', 'value = replace_all(value, 9, home, inout c);\n', ''),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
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
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for nbytes in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), nbytes], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns per call over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<7} {n:<9} pruv {j['per_call_ns']:>14} hand {h['per_call_ns']:>14} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()) if ROOT.exists() else [], pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {pv} != {hd}'))
    return pv != hd


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
