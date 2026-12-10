"""LMAP-AN / LMAP-XT runner: generated cases (boundaries + random) judged by Node on the Lair text guards at dc75b4738, hand Rust
and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a small perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, base64, importlib.util, json, os, random, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
LAIR_FILES = ['src/backend/evidence.ts', 'src/backend/skills-off.ts', 'src/logic/lair-link.ts', 'src/web/util.ts',
              'src/backend/inputs/sessions.ts', 'src/backend/inputs/common.ts', 'src/desktop/browser/net-redact.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=2000, help='random cases per guard')
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,1000000', help='perf text length (UTF-8 bytes) for the M and L cells')
ap.add_argument('--lair-copy', help='a dir that already holds LAIR_FILES at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
FLAGS = ['--manifest', str(HERE / 'pruv.json')]


# ---------------------------------------------------------------- cases
def lair_copy():
    """The Lair files as of LAIR_COMMIT, read with git show (the judge cuts the pieces out of them)."""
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


# JS white space (`\s`, trim) and near misses.
JS_SPACE = ['\t', '\n', '\x0b', '\x0c', '\r', ' ', '\xa0', '\u1680', '\u2000', '\u2005', '\u200a', '\u2028', '\u2029',
            '\u202f', '\u205f', '\u3000', '\ufeff']
NOT_SPACE = ['\x85', '\u200b', '\x08', '\x0e', '\x1c', '\x1f', '\u180e', '\u200c', '\u2060', '\ufffe']
# UNSAFE_TEXT, CONTROL_CHARS and their neighbours (both sides of every range end).
EDGES = ['\x00', '\x01', '\x08', '\t', '\n', '\x0b', '\x0c', '\r', '\x0e', '\x1f', ' ', '~', '\x7f', '\x80', '\x9f',
         '\xa0', '\u061b', '\u061c', '\u061d', '\u200d', '\u200e', '\u200f', '\u2010', '\u2027', '\u2028', '\u2029',
         '\u202a', '\u202e', '\u202f', '\u2065', '\u2066', '\u2069', '\u206a', '\u0600', '\ud7ff', '\ue000', '\uffff',
         '\U00010000', '\U0001f600', '\U0010ffff', '"', '\\', '한', 'é']


def sentence_texts():
    t = ['', 'a', 'One. Two', 'One. Two.', 'One. Two [S1-2]', 'One. Two [S1-2].', 'One! Two? Three [S1-2]',
         'Hi。 Next [S1-1]', 'Line one\nline two [S3-4]', 'No stop at all [S1-1]', '[S1-1]', '[S1-1] tail',
         'A [S1-1] b [S2-2, S3-3] c', 'A [S1234567-1] b', 'A [ S1-1 , S2-2 ] b', 'x [S1-1,] y', 'x [S1-1 S2-2] y',
         'ends with spaces   ', 'ends\u3000\ufeff', ' \xa0lead and trail\u2028 ', '...', '. . .', 'a.b.c',
         'Two\u2029Three', 'x\u0085y', 'Dot then group.[S1-1]', 'group [S1-1] then dot.', '😀 emoji [S1-1]',
         'mixed 한글 문장입니다. 다음 문장 [S1-2]']
    t += ['w' * 299 + '. ' + 'x' * 301, 'y' * 700, 'z' * 650 + '. tail', '. ' + 'q' * 598, 'a ' * 400]
    out = [u(x) for x in t]
    out += [[0xD800] + u('a. b'), u('a. ') + [0xDC00] + u('b'), u('x') * 299 + [0xD83D, 0xDE00],
            u('x') * 300 + [0xD83D, 0xDE00], u('tail ') + [0xDBFF], u('😀') * 400]
    return out


def sentence_cases(r):
    cases = []
    for x in sentence_texts():
        n = len(x)
        for start in sorted({0, 1, n // 2, n - 1, n, n + 1, n + 5, 600, 601, n + 600, n + 601} - {-1}):
            if start >= 0:
                cases.append({'p': 'S', 'u': x, 'start': start})
    pieces = ['.', '!', '?', '。', '\n', ' ', '\t', '\u3000', '\ufeff', '[S1-2]', '[S3-4, S5-6]', '[S1-', '[',
              ']', ',', 'S', '-', '1', '1234567', 'word', '한', '😀', '\u2028', [0xD800], [0xDC00], 'a' * 120]
    for _ in range(args.random):
        x = []
        for _ in range(r.randint(0, 40)):
            p = r.choice(pieces)
            x += p if isinstance(p, list) else u(p)
        cases.append({'p': 'S', 'u': x, 'start': r.choice([len(x), r.randint(0, len(x) + 3), len(x) + 700])})
    return cases


def rnd_text(r, pieces, k=30):
    return ''.join(r.choice(pieces) for _ in range(r.randint(0, k)))


def toml_cases(r):
    t = ['', 'a', '"', '\\', '\\"', '\n\r\t', '\x00\x01\x1f\x7f', '\x7f\x80', 'C:\\path\\to "x"', 'é한😀',
         ''.join(chr(i) for i in range(0, 0x81)), 'tail\x0b', '\x1b[0m']
    t += EDGES
    pieces = EDGES + ['abc', ' ', 'path/to', '\\\\', '""']
    return [{'p': 'T', 't': x} for x in t] + [{'p': 'T', 't': rnd_text(r, pieces)} for _ in range(args.random)]


def strip_cases(r):
    t = ['', 'plain', '\t\n\r', 'a\x00b', '\u202eevil\u202c', 'x\u061cy\u200ez\u200fw', '\u2066\u2067\u2068\u2069',
         '\u2065\u206a', ''.join(chr(i) for i in range(0, 0xa1)), '\u0080\u009f\u00a0']
    t += EDGES
    return [{'p': 'U', 't': x} for x in t] + [{'p': 'U', 't': rnd_text(r, EDGES + ['ab', ' '])} for _ in range(args.random)]


def b64(s):
    return base64.b64encode(s.encode('utf-8')).decode()


def config_cases(r):
    enc = ['', 'a', 'ab', 'abc', 'abcd', '한', '😀', '\ufeff', '\ufeffx', 'x\ufeff', '\x00', '\u07ff\u0800\uffff',
           '\U0010ffff', '>>>???', '{"k":"v"}', 'z' * 100]
    out = []
    for x in enc:
        out += [{'p': 'E', 't': x}, {'p': 'B', 't': x}]
    for _ in range(args.random // 2):
        x = rnd_text(r, EDGES + ['ab', '>?', '~~~', '{}'])
        out += [{'p': 'E', 't': x}, {'p': 'B', 't': x}]
    dec = ['', '=', '==', 'A', 'AA', 'AAA', 'AAAA', 'AAAAA', 'QQ', 'QR', 'QQ==', 'QR==', 'QUI', 'QUJ', 'QUJD',
           'YWJj', 'YWJj=', 'YWJj===', 'YW Jj', 'YW-j', 'YW_j', 'YW+j', 'YW/j', 'YW=j', 'YWJj\n', ' YWJj', 'YWJ\t',
           '77u/', '77u/eA', '77u/77u/', '7w', '_w', '_-8', 'gA', 'wIA', '7aCA', '9JCAgA', '8J+YgA', '8J-YgA',
           '8J YgA', 'AAAA====', 'a+b/', 'a-b_', '한', 'Y', '+++', '----', '////', '____']
    dec += [b64(x) for x in enc] + [b64(x).rstrip('=').replace('+', '-').replace('/', '_') for x in enc]
    out += [{'p': 'D', 't': x} for x in dec]
    alpha = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/-_ ='
    for _ in range(args.random):
        if r.random() < 0.5:
            x = b64(rnd_text(r, EDGES + ['ab', '>?'], 12))
            if r.random() < 0.5:
                x = x.rstrip('=').replace('+', r.choice('+- ')).replace('/', r.choice('/_'))
        else:
            x = ''.join(r.choice(alpha) for _ in range(r.randint(0, 16)))
        out.append({'p': 'D', 't': x})
    return out


def title_cases(r):
    t = ['', ' ', 'a', ' a ', '\u3000a\ufeff', 'a\nb', 'a\u2028b', 'a\u2029', '\x7f', '\x80', '\x9f', '\xa0x\xa0',
         '\x85', 'tab\tin', '\u200bzero', '\u180e', 'x' * 80, 'x' * 81, ' ' + 'x' * 80 + ' ', '😀' * 40,
         '😀' * 40 + 'x', '😀' * 41, '한' * 80, '한' * 81, '\ufeff' * 3, '\u2028', 'x\u2027y', 'x\u202ay',
         'é' * 80, 'é' * 81]
    t += [sp + 'x' * 80 + sp for sp in JS_SPACE] + [sp + 'y' + sp for sp in NOT_SPACE] + [sp * 2 for sp in JS_SPACE]
    t += [e + 'x' for e in EDGES]
    # Mostly control-free titles of 0-90 units around the length limit, with a control character now and then.
    soft = [x for x in JS_SPACE[5:] if x not in '\u2028\u2029'] + ['\u200b', 'a', 'bc', 'x' * 10, '😀', '한', 'é', '\u200e']
    rnd = []
    for _ in range(args.random):
        x = rnd_text(r, soft, 40)
        if r.random() < 0.15:
            x += r.choice(EDGES[:13] + ['\u2028', '\u2029', '\x85'])
        rnd.append(x)
    return [{'p': 'Q', 't': x} for x in t] + [{'p': 'Q', 't': x} for x in rnd]


def redact_cases(r):
    t = ['', 'https://x/?password=abc', 'x?pass=1', 'x?PASS=1', 'x?Pass=1&b=2', 'x?compass=1', 'x?passes=1',
         'x?pwd=s3cret#frag', 'x?a=1&user_password=zz&b=2', 'x?MyPassCode=9', 'x?passwd=', 'x?password',
         'x?password=a=b=c&d', 'x?password==', 'x?p&password=1', 'x?&password=1', 'x??password=1',
         'x#?password=1', 'x?password=a b', 'x?password=a\u3000b', 'x?pass word=1', 'x?pa\u00a0ss=1',
         'x?pwd\u2028=1', '?password=1', '&pwd=1', 'x?password=1&password=2', 'x?password=1?pwd=2',
         'x?\u017fpwd=1', 'x?p\u017fd=1', 'x?PaSsWoRd=1', 'title ?pass=x and &pwd=y', 'x?pass=&pass=',
         'x?passwordX=1', 'x?Xpwd=1', 'x?=pwd=1', 'x?pass\t=1', 'x?password=\ufeffv', 'x?password=v\ufeffw',
         'x?pwd=한글&b', 'x?한pwd=1', 'x?pass=😀', 'x?pa#ss=1']
    pieces = ['?', '&', '#', '=', ' ', '\t', '\u3000', '\xa0', 'pass', 'Pass', 'pwd', 'PWD', 'password', 'passwd',
              'passcode', 'com', 'x', 'value', '한', '😀', '\ufeff', '\u017f']
    keys = ['pass', 'PASS', 'pwd', 'password', 'passwd', 'passcode', 'compass', 'pas', 'passes', 'xPwDy', 'user',
            'a\u3000pwd', 'p\u017fd', '']
    rnd = []
    for _ in range(args.random):
        if r.random() < 0.5:
            x = rnd_text(r, pieces, 20)
        else:
            x = 'https://h/p' + ''.join(r.choice('?&#') + r.choice(keys) + r.choice(['=', '==', '', '=']) +
                                        rnd_text(r, ['v', '1', '=', ' ', '한', '\ufeff', '?', '&'], 4)
                                        for _ in range(r.randint(1, 4)))
        rnd.append(x)
    return [{'p': 'R', 't': x} for x in t] + [{'p': 'R', 't': x} for x in rnd]


SECRET_WORDS = ['token', 'key', 'secret', 'auth', 'authorization', 'session', 'sessionid', 'sid', 'code', 'sig',
                'signature', 'credential', 'otp', 'jwt', 'password', 'passwd', 'passcode', 'pwd', 'pass', 'apikey']
COMPOUNDS = ['accesstoken', 'refreshtoken', 'idtoken', 'authcode', 'authorizationcode', 'verificationcode',
             'clientsecret']


def url_cases(r):
    """redactUrlQuery: boundary grid, then random URLs."""
    t = ['', 'https://h/p', 'token=1', 'a#b?token=1', 'a?token=1#frag', 'a?token=1#f?key=2', '#?token=1', '?#token=1',
         '?', 'a?', 'a?#', '?&&a=1', '?&&token=1&&', '?token', '?token&key=1', '?=v', '?=token', '?token=', '?token==x',
         '?token=a=b&c=d', '?token=a?b&key=?', '??token=1', '?a=1?token=2', '?a=1&token=2&b=3&key=4', 'x&token=1',
         '?to ken=1', '? token=1', '?token =1', '?token= 1', '?a b_token=1&sid=2', 'compass=1', '?compass=1',
         '?bypass=1', '?my_pass=1', '?my-pass=1', '?_pass=1', '?-pass=1', '?pass_=1', '?tokens=1', '?atoken=1',
         '?x.token=1', '?x_.token=1', '?x._token=1', '?tok\u212aen=1', '?\u212aey=1', '?\u017fid=1', '?pa\u017fs=1',
         '?%C5%BFid=1', '?%E2%84%AAey=1', '?to%6Ben=1', '?to%6ben=1', '?%74%6F%6B%65%6E=1', '?%E2%80%A8key=1',
         '?%E2%80%A8_key=1', '?a%20_key=1', '?a%5Fkey=1', '?a%2Dkey=1', '?a%26key=1', '?a%3Dkey=1', '?a%23key=1',
         '?%zzkey=1', '?key%zz=1', '?%=1', '?%_key=1', '?key%=1', '?key%2=1', '?%2_key=1', '?%C0%80_key=1',
         '?%C0%AF=1', '?%ED%A0%80_key=1', '?%E2%82_key=1', '?%E2%82=1', '?%E2_key=1', '?%80_key=1', '?%F4%90%80%80=1',
         '?%F0%9F%98%80_key=1', '?%C3%A9_key=1', '?%C3é_key=1', '?%00_key=1', '?%25_key=1', '?%2574oken=1',
         '?token%=1&key=2', 'https://u:p@h/?token=1&q=%zz#x=token', '?한_key=1', '?key_한=1', '?😀-key=1']
    for w in SECRET_WORDS + COMPOUNDS:
        for pre in ['', 'a_', 'a-', 'A9_', '_', '-', 'a', '9', 'é_', 'a b_', 'a.b_', 'x_y-']:
            t.append(f'?{pre}{w}=v1')
        t += [f'?{w.upper()}=v', f'?{w.title()}=v&x=1', f'?{w}x=v', f'?{w[:-1]}=v', f'?{w}_x=v']
    names = SECRET_WORDS + COMPOUNDS + ['q', 'page', 'compass', 'my_token', 'x-API-Key', 'to%6Ben', '%74oken',
             '%zz', '%C0%80', 'é', '', 'a b', 'tok\u3000en', 'TOKEN', '_', '-', '%E2%80%A8key', 'client_secret',
             'access_token', 'accessToken', 'mytoken']
    pieces = ['?', '&', '#', '=', '%', '_', '-', ' ', '\u3000', '\ufeff', '\xa0', 'token', 'key', 'pass', 'a', '6B', '2',
              'E2', '80', 'A8', 'C3', 'A9', '한', '😀', '\u212a', '\u017f', '.']
    for _ in range(args.random):
        if r.random() < 0.4:
            x = rnd_text(r, pieces, 24)
        else:
            x = r.choice(['', 'https://h/p', 'h']) + '?' * (r.random() < 0.95)
            for _ in range(r.randint(1, 5)):
                x += (r.choice(['', '', 'a_', 'x-', 'my', ' ', '%61_']) + r.choice(names) + r.choice(['=', '=', '=', '', '=='])
                      + rnd_text(r, ['v', '1', '=', ' ', '한', '?', '%'], 3) + r.choice(['&', '&', '&', '', '#', '&&']))
        t.append(x)
    return [{'p': 'Y', 't': x} for x in t]


# LMAPWXWY-T1 fixed cases: characters random generators rarely place, alone / leading / trailing / inside.
ODD = [chr(i) for i in range(32)] + ['\x7f', '\u2028', '\u2029', '\ufeff', '\xa0', '\u3000', '"', '\\']


def fixed_cases():
    out = []
    for ch in ODD:
        for x in [ch, ch + 'ab', 'ab' + ch, 'a' + ch + 'b']:
            for p in 'TUEBDQR':
                out.append({'p': p, 't': x})
            out.append({'p': 'S', 'u': u(x), 'start': len(u(x))})
        for x in [ch, ch + 'token', 'token' + ch, 'a_' + ch + 'key', 'to' + ch + 'ken']:
            out.append({'p': 'Y', 't': f'h?{x}=v&key=1'})
        for x in [ch, ch + 'v', 'v' + ch, 'v' + ch + 'w']:
            out.append({'p': 'Y', 't': f'h?token={x}&q={x}'})
            out.append({'p': 'R', 't': f'h?pwd={x}&q={x}'})
        out.append({'p': 'Y', 't': ch})
    for p in 'TUEBDQRY':
        out.append({'p': p, 't': ''})
    out.append({'p': 'S', 'u': [], 'start': 0})
    # lone surrogates only reach sentenceBefore (the other guards take UTF-8)
    for s in [0xD800, 0xDBFF, 0xDC00, 0xDFFF]:
        out.append({'p': 'S', 'u': [s], 'start': 1})
    return out


def gen_cases():
    r = random.Random(args.seed)
    old = (sentence_cases(r) + toml_cases(r) + strip_cases(r) + config_cases(r) + title_cases(r) + redact_cases(r))
    new, fixed = url_cases(r), fixed_cases()
    print(f'cases: {len(old)} for the seven old guards, {len(new)} for Y, {len(fixed)} fixed')
    return old + new + fixed


def harness_line(cs):
    if cs['p'] == 'S':
        return f"S x{''.join(f'{x:04x}' for x in cs['u'])} {cs['start']}"
    return f"{cs['p']} x{cs['t'].encode('utf-8').hex()}"


OUTIMPL = ('impl Out for sol::pruv_owned::PruvText '
           '{ fn text(self) -> String { String::from_utf8(self.as_slice().to_vec()).unwrap() } '
           'fn size(&self) -> usize { self.as_slice().len() } }')


def build(backend, src, tag, flags=None):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, flags or FLAGS)
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra = llvm_lto.bench_link_args(os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang', built['ll'],
                                         REPO / 'pruvc' / 'runtime.c', stem='textguards', rustc=g.RUSTC)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'textguards.rs'))
                       .replace('@OUTIMPL@', OUTIMPL if built['ll'] else ''))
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
                diffs.append((lane, cs['p'], json.dumps(cs, ensure_ascii=False)[:160], e[:120], res[lane][:120]))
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
              f'known differences: none')
        for d in diffs[:12]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
# (name, [(old, new, count)]): every occurrence of `old` is replaced; `count` pins how many there are.
MUTANTS = [
    ('space_no_feff', [(' || u == 12288 || u == 65279;', ' || u == 12288;', 1)]),
    ('space_bytes_no_nbsp', [('if c == 194 && n - i > 1 && s[i + 1] == 160 {', 'if false {', 1)]),
    ('group_digits_7', [('d - (at + 1) > 6', 'd - (at + 1) > 7', 1)]),
    ('sentence_no_newline_cut', [(' || h[lo - 1] == 10)', ')', 1)]),
    ('sentence_keep_301', [('if end - lo > 300 {', 'if end - lo > 301 {', 1)]),
    ('sentence_window_599', [('  if start > 600 {\n    a = start - 600;', '  if start > 599 {\n    a = start - 599;', 1)]),
    ('toml_keep_del', [('if c == 92 || c == 34 || c < 32 || c == 127 {', 'if c == 92 || c == 34 || c < 32 {', 1)]),
    ('toml_hex_upper', [('  return char(87 + d);', '  return char(55 + d);', 1),
                        ("ensures '0' <= result && result <= 'f'", "ensures '0' <= result && result <= 'z'", 1)]),
    ('strip_keep_tab_only', [('(c < 32 && c != 9 && c != 10 && c != 13)', '(c < 32 && c != 9 && c != 10)', 1)]),
    ('strip_no_alm', [(' || (c == 216 && s[i + 1] == 156)', '', 1)]),
    ('strip_isolates_to_6a', [('(d == 129 && 166 <= e && e <= 169)', '(d == 129 && 166 <= e && e <= 170)', 1)]),
    ('b64_no_tail2', [('  } else if n - i == 2 {\n    let x: i64 = (i64(text[i]) << 16)', '  } else if n - i == 7 {\n    let x: i64 = (i64(text[i]) << 16)', 1)]),
    ('decode_allow_mod1', [('  if n % 4 == 1 {\n    return None;', '  if n % 4 == 5 {\n    return None;', 1)]),
    ('decode_no_space', [('if c == 43 || c == 32 || c == 45 {', 'if c == 43 || c == 45 {', 1)]),
    ('decode_keep_bom', [('if m >= 3 && buf[0] == 239', 'if m >= 3 && buf[0] == 238', 1)]),
    ('title_max_81', [('units < 1 || units > SESSION_TITLE_MAX', 'units < 1 || units > SESSION_TITLE_MAX + 1', 1)]),
    ('title_astral_one', [('    if title[k] >= 240 {\n      units = units + 1;', '    if title[k] >= 248 {\n      units = units + 1;', 1)]),
    ('title_no_2028', [('(s[i + 2] == 168 || s[i + 2] == 169)', '(s[i + 2] == 169)', 1)]),
    ('redact_no_pass_alone', [(' || (q - (i + 1) == 4 && ci_at(url, i + 1, q, "pass"))', '', 1)]),
    ('redact_case', [('  if 65 <= c && c <= 90 {\n    return c + 32;', '  if 65 <= c && c <= 64 {\n    return c + 32;', 1)]),
    ('redact_value_stops_eq', [('!(key && s[k] == 61)', 's[k] != 61', 1)]),
    ('url_no_fragment_first', [('      if f < query {', '      if f < query && f > n {', 1)]),
    ('url_writes_decoded', [('        out = string_push_str(move out, subview(url, run, eq + 1));\n        out = string_push_str(move out, "***");',
                             '        out = string_push_str(move out, subview(url, run, lo));\n        match decode_name(subview(url, lo, eq)) {\n          Some(d) => { if usize(len(d)) <= eq - lo { out = string_push_str(move out, d); } }\n          None => {}\n        }\n        out = string_push_str(move out, "=***");', 1)]),
    ('url_folds_non_ascii', [
                             ('  return hi - lo == len(lit) && ci_at(s, lo, hi, lit);', '  if len(lit) == 3 && hi - lo == 4 && s[lo] == 197 && s[lo + 1] == 191 && s[lo + 2] == 105 {\n    return true;\n  }\n  return hi - lo == len(lit) && ci_at(s, lo, hi, lit);', 1)]),
    ('url_pass_without_separator', [('  let mut cut: usize = n;\n', '  let mut cut: usize = n;\n  if n > 4 && secret_word(name, n - 4, n) {\n    return true;\n  }\n', 1)]),
    ('url_empty_name_masked', [('if eq > lo && !has_space(url, lo, eq) && masked_name', 'if (eq == lo || eq > lo) && !has_space(url, lo, eq) && (eq == lo || masked_name', 1),
                               ('masked_name(subview(url, lo, eq)) {', 'masked_name(subview(url, lo, eq))) {', 1),
                               ('ensures is_some(result) ==> lo < some_val(result)', 'ensures is_some(result) ==> lo <= some_val(result)', 1)]),
    ('url_space_in_name_ok', [('eq > lo && !has_space(url, lo, eq) &&', 'eq > lo &&', 1),
                              ('|| c == 95 || c == 45;', '|| c == 95 || c == 45 || c == 32;', 1)]),
    ('url_no_percent_decode', [('match byte_pos(name, 0, len(name), 37) {', 'match byte_pos(name, 0, 0, 37) {', 1)]),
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
    for _, backend in c.PAIRS:
        exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {json.dumps(err)[:500]}'); continue
        rows = {}
        for n in args.sizes.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                ok = 'same' if j['check'] == h['check'] else 'CHECK DIFFERS'
                print(f"  {lane[:-5]:<10} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} "
                      f"peak {j['peak_heap']}/{h['peak_heap']} {ok}")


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
