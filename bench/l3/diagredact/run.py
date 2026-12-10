"""LMAP-AZ / LMAP-AAB runner: generated cases (boundaries + random + fixed) judged by Node on the Lair source at
dc75b4738, hand Rust and Pruv compared on rs/rust and rs/llvm (the one entry `redact` runs on both); mutants of
root.pruv; a structure check against the hand; a small perf cell (M/L) against hand. The Lair repo is $LAIR_REPO
(default ~/Projects/lair), or --lair-copy DIR.
usage: run.py [--only cases|mutants|perf|structure] [--seed N] [--random N] [--rounds N] [--lair-copy DIR] [--hand-both]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
REPO = HERE.parents[2]
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
LAIR_COMMIT = 'dc75b4738'
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf', 'structure'])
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

# The source lines judged, in order, asserted by number and sha256 (of the lines joined by '\n') at LAIR_COMMIT: the
# marks (11-14), the `Redactions` type (47) and `redact` with its doc comment (249-280). Nothing else of the file (its
# imports included) is loaded. The marks are not exported, so lair.ts appends one export line for them (EXPORTS).
DIAG = 'src/backend/diagnostics.ts'
RANGES = [
    (11, 14, 'ea911a75e92f4de0548f344c82473fc3ef8770b9bd4a6544f4fe33f292973494'),
    (47, 47, 'd478547d4dc5d6980b0d74f881926c7ada2adbd49d32f8dfbc2e25518d9ed159'),
    (249, 280, 'ce6809bf19ac9a5699564a34338ed7a6404d0ca0ea969a20d84310673488d672'),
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
    lines = source_text(DIAG).split('\n')
    parts = []
    for first, last, digest in RANGES:
        w = '\n'.join(lines[first - 1:last])
        assert hashlib.sha256(w.encode()).hexdigest() == digest, (DIAG, first, last)
        parts.append(w)
    print(f'source: {sum(b - a + 1 for a, b, _ in RANGES)} lines in {len(RANGES)} ranges match {LAIR_COMMIT}')
    (dst / 'lair.ts').write_text('\n\n'.join(parts) + '\n\n' + EXPORTS + '\n')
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


COOKIE_NAMES = ['cookie:', 'Cookie:', 'SET-COOKIE:', 'set-cookie:']


def fixed_cases():
    """inputs random generators rarely make: every C0 control in the text and in the home, empty and one-char inputs,
    and the edges of the cookie rule"""
    out = []

    def add(text, home='/Users/ann'):
        out.append({'p': 'R', 'home': hx(home) or '-', 'text': recipe([(text, 1)])})

    for k in range(32):
        ch = chr(k)
        add(f'a{ch}b /Users/ann{ch}x cookie:{ch}v{ch}w\ntoken={ch}abc{ch} a@b.cc{ch}')
        add(f'cookie{ch}: a\n{ch}cookie: b')
        add(f'/Users/a{ch}n/x /Users/a{ch}n', f'/Users/a{ch}n')
    add('', '/Users/ann')
    add('', '')
    for home in ('', '/', 'a', 'é', '\\'):
        add('a /Users/bob/x é cookie: v \\ /', home)
    for name in COOKIE_NAMES:
        for pre in ('', ' ', 'x', '_', '.', '-', '1', 'é', '漢', '(', ':'):
            add(f'{pre}{name} a=b; c=d')
        for end in ('\n', '\r', '\r\n', ''):
            add(f'{name} a=b{end}next line a=b')
            add(f'{name}{end}next line')
        for gap in ('', ' ', '   ', '\t\t', ' \t ', '\u00a0', '\u3000', '\x0b', '\x0c'):
            add(f'{name}{gap}')
            add(f'{name}{gap}v=1\nrest')
            add(f'{name}{gap}\nrest')
    for value in ('sk-' + A16, 'Bearer ' + A16, 'ann@example.com', '/Users/ann/x', '?token=abc', 'token=abc', HEX32,
                  'a\u2028b'):
        add(f'Cookie: {value}\nafter {value}')
    add('cookie: a cookie: b')
    add('cookie: a; set-cookie: b\ncookie: c')
    add('cookie: a\ncookie: b')
    for text in ('set-cookie', 'set-cooki: a', 'set-set-cookie: a', 'set_cookie: a', 'setcookie: a', 'set-xcookie: a',
                 'coo\u212aie: a', '\u017fet-cookie: a', 'cookies: a', 'cookie : a', 'my-cookie: a', 'x set-cookie: a'):
        add(text)
    return out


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
    fixed = fixed_cases()
    print(f'cases: {len(cases)} generated + {len(fixed)} fixed')
    return cases + fixed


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


OUTIMPL = 'impl Bytes for sol::pruv_owned::PruvText { fn bytes_of(&self) -> &[u8] { self.as_slice() } }'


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
            clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
            extra, err = llvm_lto.host_objects(g.RUSTC, clang, sol['ll'], REPO / 'pruvc/runtime.c', str(out), 'gen')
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
    ('home_lookahead_alnum', 'if e < len(b) && in_class(b[e], Class::Name) {',
     'if e < len(b) && in_class(b[e], Class::Alnum) {'),
    ('units_astral_one', 'units = units + 2;', 'units = units + 1;'),
    ('no_slash_home', 'if !same_at(slash, 0, home) {', 'if false {'),
    ('users_rest_paren', 'c != 96 && c != 41', 'c != 96'),
    ('emails_count_paths', 'c.emails = c.emails + i64(count);', 'c.paths = c.paths + i64(count);'),
    ('bearer_no_space_mark', '" <redacted>"', '"<redacted>"'),
    ('no_query_pass', 'value = replace_all(value, Rule::Query, home, inout c);\n', ''),
    ('cookie_no_lookbehind', 'if i > 0 && in_class(b[i - 1], Class::Name) {', 'if false {'),
    ('cookie_lookbehind_no_dot', 'if i > 0 && in_class(b[i - 1], Class::Name) {',
     'if i > 0 && in_class(b[i - 1], Class::Name) && b[i - 1] != 46 {'),
    ('cookie_lookbehind_no_dash', 'if i > 0 && in_class(b[i - 1], Class::Name) {',
     'if i > 0 && in_class(b[i - 1], Class::Name) && b[i - 1] != 45 {'),
    ('cookie_set_required', 'if !fold_at(b, word, "cookie:") {', 'if word == i || !fold_at(b, word, "cookie:") {'),
    ('cookie_exact_case', 'if !fold_at(b, word, "cookie:") {', 'if !fold_at(b, word, "cookie:") || !same_at(b, word, "cookie:") {'),
    ('cookie_gap_newline', '(b[keep] == 32 || b[keep] == 9)', '(b[keep] == 32 || b[keep] == 9 || b[keep] == 10)'),
    ('cookie_end_no_cr', 'b[end] != 13 && b[end] != 10', 'b[end] != 10'),
    ('cookie_after_secrets', '''let mut value: String = replace_all(text, Rule::Cookie, home, inout c);
  value = replace_all(value, Rule::Sk, home, inout c);''', '''let mut value: String = replace_all(text, Rule::Sk, home, inout c);
  value = replace_all(value, Rule::Cookie, home, inout c);'''),
    ('cookie_not_counted', '_ => { c.secrets = c.secrets + i64(count); }',
     'Rule::Cookie => {}\n    _ => { c.secrets = c.secrets + i64(count); }'),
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
        print(f'\nrs/{backend} perf, smoke (median ns per call over {args.rounds} alternating rounds; ratio = Pruv / hand; '
              f'Pruv/hand allocs and peak heap bytes of one round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<7} {n:<9} pruv {j['per_call_ns']:>14} hand {h['per_call_ns']:>14} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} "
                      f"heap {j['peak']}/{h['peak']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    """root.pruv against the hand: the same fns and the same types (structs / enums with their members) in file order,
    and per fn the same count of loops, string allocations and string pushes"""
    hand = re.sub(r'//[^\n]*', '', HAND.read_text())
    root = re.sub(r'(?m)^\s*//[^\n]*', '', ROOT.read_text())

    def fns(src):
        return re.findall(r'^(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            members = [re.sub(r'^pub ', '', m.strip()).split(':')[0] for m in body.split(',') if m.strip()]
            out.append((kind, name, tuple(members)))
        return out

    def body(src, name):
        i = re.search(rf'^(?:pub )?fn {name}\(', src, re.M).start()
        return src[i:src.index('\n}\n', i)]

    def shape(src, name, pats):
        b = body(src, name)
        return tuple(len(re.findall(p, b)) for p in pats)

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
        h = shape(hand, name, (r'\bwhile ', r'String::with_capacity\(', r'\.push_str\(', r'\.to_string\(\)'))
        r = shape(root, name, (r'\bwhile ', r'string_with_capacity\(', r'string_push_str\(', r'string_from\('))
        if h != r:
            diffs += 1
            print(f'  {name}: hand loops/allocs/pushes/copies {h}, root {r}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)')
    return bool(diffs)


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
