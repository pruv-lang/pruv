"""LMAP-BO runner: generated cases (boundaries + random) judged by Node on the Lair source at 62c32494
(src/backend/agy-login.ts and src/backend/claude-login.ts, the login terminal texts), hand Rust and Pruv compared on
rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; a structure check; perf cells (M/L) against hand.
Params are str / bool / i64; results String / bool / i64.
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
LAIR_COMMIT = '62c32494'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--cells', default='M,L', help='perf cells: M (4 KB / 4 KB / 2 KB) and L (1 MB / 256 KB / 16 KB)')
ap.add_argument('--lair-copy', help='a folder holding the two src/backend files at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/logintext.rs'

# ---------------------------------------------------------------- the lair copy
AGY = 'src/backend/agy-login.ts'
CLAUDE = 'src/backend/claude-login.ts'
AGY_LINES, CLAUDE_LINES = 326, 224
# whole-line ranges copied as written: (first, last, sha256 prefix of the lines + '\n')
AGY_RANGES = [(29, 32, None), (79, 105, None)]
CLAUDE_RANGES = [(14, 16, None), (58, 64, None), (67, 71, None), (74, 74, None)]
# lines inside the start* closures, copied verbatim into glue fns (each asserted to occur once in the source)
Q_LINES = '''      const scan = queryTail + raw;
      for (const match of scan.matchAll(QUERY)) {
        if ((match.index ?? 0) + match[0].length <= queryTail.length) continue;
        pty.write(replyTo(match[0]));
      }
      queryTail = scan.slice(-QUERY_OVERLAP);'''
P_LINES = '''      const held = PARTIAL.exec(raw);
      if (held && held[0].length > 0 && held[0].length <= HOLD_MAX) { rawPending = held[0]; raw = raw.slice(0, held.index); }'''
U_LINES = '''      for (const match of region.matchAll(URL_AT)) {
        if (!settled && (match.index ?? 0) + match[0].length >= region.length) continue;
        if (isAgyLoginPage(match[0])) { found(match[0]); return; }
      }'''
K_LINES = '''      if (!urlFound && raw.includes('\\u001b]8;')) {
        for (const match of raw.matchAll(LINK_TARGET)) if (isAgyLoginPage(match[1])) { found(match[1]); break; }
      }'''
M_LINES = "region.includes('Select login method') && METHOD_SCREEN.test(region)"
D_LINES = "      if (!CODE.test(code) || code.length > CODE_MAX) throw new WireError(wire('wireEngine.login.agyBadCode'));"
V_LINES = "        const found = /https:\\/\\/\\S+/.exec(output.slice(output.indexOf('visit:') >= 0 ? output.indexOf('visit:') : 0));"
# `isAgyLoginPage` (host, src/logic) is a stand-in that records every candidate and accepts none, so the loops visit
# all matches; the port returns the match list and the host applies isAgyLoginPage.
AGY_GLUE = f'''class WireError extends Error {{}}
const wire = (key: string) => key;
let seen: string[] = [];
const isAgyLoginPage = (url: string) => {{ seen.push(url); return false; }};
const found = (_url: string) => {{ throw new Error('found'); }};
export function constants(): number[] {{ return [BOUNDARY, HOLD_MAX, CODE_MAX, QUERY_OVERLAP]; }}
export function judgeQuery(tail: string, raw: string): [string, string] {{
  const out: string[] = [];
  const pty = {{ write: (s: string) => {{ out.push(s); }} }};
  let queryTail = tail;
{Q_LINES}
  return [out.join(''), queryTail];
}}
export function judgePartial(chunk: string): number {{
  let rawPending = '';
  let raw = chunk;
{P_LINES}
  return rawPending ? held.index : -1;
}}
export function judgeClean(raw: string): string {{ return clean(raw); }}
// the method screen test without the case-sensitive `includes` prefilter (the regex is the judged part)
export function judgeMethod(region: string): boolean {{ return METHOD_SCREEN.test(region); }}
export function judgeUrls(region: string, settled: boolean): string[] {{
  seen = [];
  (() => {{
{U_LINES}
  }})();
  return seen;
}}
export function judgeLinks(raw: string): string[] {{
  seen = [];
  const urlFound = false;
{K_LINES}
  return seen;
}}
export function judgeCode(code: string): boolean {{
  try {{
{D_LINES}
    return true;
  }} catch {{ return false; }}
}}
'''
CLAUDE_GLUE = f'''import {{ basename, dirname }} from 'node:path';
class WireError extends Error {{}}
const wire = (key: string) => key;
export function judgePage(url: string): boolean {{ return CLAUDE_LOGIN_PAGE.test(url); }}
export function judgeGuard(cfg: string | undefined, home: string, id: string): boolean {{
  try {{ guard(cfg === undefined ? {{}} : {{ CLAUDE_CONFIG_DIR: cfg }}, {{ home, id }} as AccountRef); return true; }} catch {{ return false; }}
}}
export function judgeLast(text: string): string {{ return lastLines(text); }}
export function judgeWrong(text: string): boolean {{ return WRONG_CODE.test(text); }}
export function judgeLogin(output: string): string | undefined {{
{V_LINES}
  return found ? found[0] : undefined;
}}
'''
# spec1: KD-1, `\s` / `\S` / `trim()` are ASCII 9..13 and 32. `[\s\S]` (any char) is unchanged.
WS = r'\t\n\v\f\r '
TRIM = r".replace(/^[\t\n\v\f\r ]+|[\t\n\v\f\r ]+$/g, '')"
# spec: + KD-3 (lastLines' cut keeps whole code points) + KD-4 (the query tail does not start inside a pair)
KD3 = (".slice(0, 300);\n}", ".slice(0, 300).replace(/[\\uD800-\\uDBFF]$/, '');\n}")
KD4 = ("queryTail = scan.slice(-QUERY_OVERLAP);", "queryTail = scan.slice(-QUERY_OVERLAP).replace(/^[\\uDC00-\\uDFFF]/, '');")


def ascii_ws(t):
    t = t.replace(r'[\s\S]', '@ANY@').replace(r'[^\u0007\u001b\s]', '[^\\u0007\\u001b' + WS + ']')
    t = t.replace(r'[^\s\u0000', '[^' + WS + r'\u0000')
    t = t.replace(r'(?<!\S)', '(?<![^' + WS + '])').replace(r'\S', '[^' + WS + ']').replace(r'\s', '[' + WS + ']')
    return t.replace('.trim()', TRIM).replace('@ANY@', r'[\s\S]')


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def ranges(src, total, rs):
    lines = src.split('\n')
    assert len(lines) == total + 1 and lines[-1] == '', len(lines)
    return '\n'.join('\n'.join(lines[a - 1:b]) for a, b, _ in rs)


SHAS = {AGY: '473f284771c00efc', CLAUDE: '248d67d157f2c1e3'}


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    agy, claude = source_text(AGY), source_text(CLAUDE)
    for path, s in ((AGY, agy), (CLAUDE, claude)):
        h = hashlib.sha256(s.encode()).hexdigest()[:16]
        assert h == SHAS[path], (path, h)
    for snip in (Q_LINES, P_LINES, U_LINES, K_LINES, M_LINES, D_LINES):
        assert agy.count(snip) == 1, snip[:60]
    assert claude.count(V_LINES) == 1
    a = ranges(agy, AGY_LINES, AGY_RANGES) + '\n\n' + AGY_GLUE
    cl = (ranges(claude, CLAUDE_LINES, CLAUDE_RANGES) + '\n\n' + CLAUDE_GLUE
          + "type AccountRef = { home: string; id: string };\n")
    (dst / 'agy.ts').write_text(a)
    (dst / 'claude.ts').write_text(cl)
    a1, c1 = ascii_ws(a), ascii_ws(cl)
    (dst / 'spec1.agy.ts').write_text(a1)
    (dst / 'spec1.claude.ts').write_text(c1)
    assert a1.count(KD4[0]) == 1 and c1.count(KD3[0]) == 1
    (dst / 'spec.agy.ts').write_text(a1.replace(*KD4))
    (dst / 'spec.claude.ts').write_text(c1.replace(*KD3))
    print(f'source: {LAIR_COMMIT} {AGY} {AGY_LINES} lines (sha256 {SHAS[AGY]}), lines '
          f'{", ".join(f"{x}-{y}" for x, y, _ in AGY_RANGES)} + 7 verbatim snippets; {CLAUDE} {CLAUDE_LINES} lines '
          f'(sha256 {SHAS[CLAUDE]}), lines {", ".join(f"{x}-{y}" for x, y, _ in CLAUDE_RANGES)} + line 193')
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


def u16(s):
    return len(s.encode('utf-16-le')) // 2


def tail16(s):
    """the port's query tail: the last <= 16 UTF-16 units on a code point boundary"""
    out, n = '', 0
    for ch in reversed(s):
        w = 2 if ord(ch) > 0xFFFF else 1
        if n + w > 16:
            break
        out, n = ch + out, n + w
    return out


E = '\x1b'
USPACES = ['\u00a0', '\ufeff', '\u2028', '\u2029', '\u3000', '\u1680', '\u2000', '\u200a', '\u202f', '\u205f']
NEAR = ['\u0085', '\u200b', '\u180e', '\x80', '\x9f']
QUERIES = [E + '[c', E + '[0c', E + '[>c', E + '[>0c', E + '[6n', E + '[?u', E + ']10;?\x07', E + ']11;?\x07',
           E + ']10;?' + E + '\\', E + ']11;?' + E + '\\']
QNEAR = [E + '[00c', E + '[>>c', E + '[?c', E + '[6', E + '[5n', E + '[u', E + ']12;?\x07', E + ']10;x\x07', E + ']10;?',
         E + ']10?\x07', E + ']1;?\x07', E + ']10;?' + E, E + '[>0', E + ']11;', E + '[', E]
ANSIS = [E + '[1;2H', E + '[f', E + '[A', E + '[2B', E + '[E', E + '[F', E + '[3d', E + '[5C', E + '[G', E + '[m',
         E + '[0;1;32m', E + '[K', E + '[2J', E + '[@', E + '[~', E + '[?25l', E + '[ q', E + '[1 @', E + '[<1;2M',
         E + ']0;title\x07', E + ']0;t' + E + '\\', E + ']8;;https://x' + E + '\\', E + ']unterminated', E + ']a' + E,
         E + 'M', E + '\\', E + '_', E + '`', E + 'a', E + '7', E + '@', E + 'Z', E + '[', E, E + E, E + '[\x01m',
         E + '[1;2', E + '[1;2' + E + '[3C', E + ']' + E + '\\', E + '[h', E + '[H']
CTRLS = [chr(i) for i in list(range(0, 32)) + [127]] + ['\r\n', '\r\r\n', '\n\r', '\r\n\n']
TXT = ['x', ' ', 'abc', '로그인', 'é', '😀', '\t', '\n', 'Select login method', '> 1. Google OAuth', '…']
GURL = 'https://accounts.google.com/o/oauth2/auth?client_id=1.apps&redirect_uri=http%3A%2F%2F127.0.0.1%3A4&scope=a+b'
URL_TAILS = ['', 'x', '#frag', '[]@!$&()*+,;=%', '~.-_:/?', '"', '<', '^', '{', '|', '`', '\\', 'é', '😀']
CURL = 'https://claude.ai/oauth/authorize?code=true&client_id=9d1c&response_type=code&state=a.b~c-d+e%20'


def pick(r, pool, n):
    return ''.join(r.choice(pool) for _ in range(r.randint(0, n)))


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'C'}]
    add = lambda p, text, **kw: cases.append({'p': p, 'text': hx(text), **kw})
    # Q: terminal queries split across chunks (the tail is the port's code point tail of the earlier text)
    pre = ['', 'abc', 'x' * 20, '😀' * 9, 'a' + '😀' * 8, '한' * 16, '\r\n']
    for q in QUERIES + QNEAR:
        for p in pre:
            add('Q', q, tail=hx(tail16(p)))
            add('Q', 'x' + q + 'y' + q, tail=hx(tail16(p)))
        for k in range(1, len(q)):
            for p in ('', 'ab', '😀' * 7):
                prev = p + q[:k]
                add('Q', q[k:] + 'z', tail=hx(tail16(prev)))
        add('Q', q, tail=hx(tail16(q)))   # the whole query already in the tail: answered before
        add('Q', '', tail=hx(tail16('ab' + q)))
    # P: held tails
    ps = ['', 'abc', E, 'a' + E, E + '[', E + '[12;3', E + '[1 ', E + '[1m', E + '[1;2 /', E + '[?', E + '[1 2',
          E + ']8;;https://x', E + ']8;;x' + E, E + ']8;;x\x07', E + ']0;t' + E + '\\', E + E, E + '[' + E, E + ']a' + E,
          E + ']' + E + 'x', E + '[1;2' + E, E + 'X', 'x' + E + 'X' + E, '😀' + E + '[', '한글' + E + ']8;', 'a\x07' + E + ']',
          E + ']' + 'a' * 16382, E + ']' + 'a' * 16383, E + ']' + 'a' * 16381 + E, E + ']' + 'a' * 16382 + E,
          E + ']' + '😀' * 8191, E + ']' + '😀' * 8191 + 'a', '😀' * 3 + E + '[' + '1' * 16382, E + '[' + '1' * 16383,
          E + '[' + '😀', E + ']\x07' + E + '[', E + ']ab' + E + E]
    for t in ps:
        for p in ('', 'q', '😀', 'é' + E + '[1m'):
            add('P', p + t)
    # A: clean
    for a in ANSIS + CTRLS + NEAR + USPACES:
        for ctx in (('', ''), ('ab', 'cd'), ('한', '😀'), ('\r', '\n')):
            add('A', ctx[0] + a + ctx[1])
    # M: the method screen
    marks = ['>', '❯', '›', '»', '']
    gaps = ['', '\n', ' ', 'x' * 299, 'x' * 300, 'x' * 301, '😀' * 150, '😀' * 149 + 'x', '😀' * 150 + 'x', '\n  ', 'é' * 300]
    seps = ['', ' ', '  ', '\t', '\n', '\r\n'] + USPACES[:4] + NEAR[:2]
    heads = ['Select login method', 'select LOGIN method', 'Select login  method', 'Select login metho']
    tails = ['Google OAuth', 'google oauth', 'GOOGLE OAUTH', 'Google  OAuth', 'Google OAut', 'Google OAuthX']
    for hd in heads:
        for m in marks:
            add('M', hd + '\n  ' + m + ' 1. ' + tails[0])
    for gp in gaps:
        add('M', 'Select login method' + gp + '> 1. Google OAuth')
    for s1 in seps:
        for s2 in seps:
            add('M', 'Select login method\n❯' + s1 + '1.' + s2 + 'Google OAuth')
    for tl in tails:
        add('M', 'Select login method:\n › 1. ' + tl)
    for t in ['Select login method 2. Google OAuth', 'Select login method > 1 Google OAuth', 'Select login method >1.Google OAuth',
              'Select login method > 2. Other > 1. Google OAuth', 'xSelect login method>1.Google OAuthy',
              'Select login method' + 'x' * 400 + 'Select login method > 1. Google OAuth', '> 1. Google OAuth Select login method',
              'Select login method > > 1. Google OAuth', '']:
        add('M', t)
    # U: URL_AT with the settled rule
    befores = ['', ' ', '\n', '\t', 'x', '(', '"', '\u00a0', '\u3000', '\u2028', '\x85', 'é', '😀', 'visit: ']
    for bf in befores:
        for tl in URL_TAILS:
            for st in (0, 1):
                add('U', bf + GURL + tl, settled=st)
                add('U', bf + GURL + tl + ' after', settled=st)
    for t in [GURL[:-len('client_id=1.apps&redirect_uri=http%3A%2F%2F127.0.0.1%3A4&scope=a+b')],
              GURL[:-len('client_id=1.apps&redirect_uri=http%3A%2F%2F127.0.0.1%3A4&scope=a+b')] + ' ',
              GURL.replace('auth?', 'auth'), GURL.upper(), GURL.replace('https', 'http'), GURL + ' ' + GURL,
              GURL + GURL, GURL + '\n' + GURL + 'x', 'https://accounts.google.com/o/oauth2/auth?', 'x' * 5000 + ' ' + GURL]:
        for st in (0, 1):
            add('U', t, settled=st)
    # K: OSC 8 link targets
    ends = ['\x07', E + '\\', E, '', ' ', E + 'x']
    lurls = ['https://accounts.google.com/', 'https://accounts.google.com/x', GURL, 'https://accounts.google.co/x',
             'https://accounts.google.com/a b', 'https://accounts.google.com/a\u00a0b', 'https://accounts.google.com/a\u3000',
             'https://accounts.google.com/한', 'https://accounts.google.com/😀', 'https://accounts.google.com/\t',
             'HTTPS://accounts.google.com/x']
    for params in ('', 'id=1', 'a;b', 'x\x07', 'é'):
        for u in lurls:
            for en in ends:
                add('K', E + ']8;' + params + ';' + u + en)
    for t in [E + ']8;;' + GURL + '\x07text' + E + ']8;;\x07 ' + E + ']8;;' + GURL + E + '\\', E + ']8;' + E + ']8;;' + GURL + '\x07',
              E + '8;;' + GURL + '\x07', E + ']9;;' + GURL + '\x07', E + ']8;;;' + GURL + '\x07', E + ']8',
              E + ']8;;https://accounts.google.com/x' + E + ']8;;https://accounts.google.com/y\x07']:
        add('K', t)
    # D: the code check (the host trims)
    for t in ['', 'abc', ' abc ', 'a b', '4/0AeaYSHB-x_y.z', 'é', '😀', '한글', 'x' * 2048, 'x' * 2049, '😀' * 1024,
              '😀' * 1024 + 'x', 'é' * 2048, 'é' * 2049, '\x7f', 'a\x7fb', '~!@#$%^&*()']:
        add('D', t)
    for ch in USPACES + NEAR + CTRLS[:33] + ['\u00a1', '\u0100', '\uffff']:
        add('D', 'a' + ch + 'b')
        add('D', ch + 'ab' + ch)
    # W: CLAUDE_LOGIN_PAGE
    for t in [CURL, CURL.replace('claude.ai', 'claude.com'), 'https://claude.ai/oauth/authorize?a', 'https://claude.ai/oauth/authorize?',
              'https://claude.ai/v1/oauth/authorize?a=1', 'https://claude.ai/xoauth/authorize?a', 'https://claude.ai/oauth/authorize/oauth/authorize?a',
              'https://claude.ai//..//oauth/authorize?a', 'https://claude.ai/o-a_u.th/oauth/authorize?a', 'https://claude.ai/oauth/authorizex?a',
              'https://claude.ai/oauth/authorize?a b', 'https://claude.ai/oauth/authorize?a#b', 'https://claude.ai/oauth/authorize?a\n',
              'https://claude.ai/oauth/authorize?a?b', 'https://claude.ai/oauth/authorize?é', 'https://CLAUDE.ai/oauth/authorize?a',
              'http://claude.ai/oauth/authorize?a', 'https://claude.ai.evil/oauth/authorize?a', 'https://claude.aioauth/authorize?a',
              'https://claude.ai/oauth/Authorize?a', ' https://claude.ai/oauth/authorize?a', 'https://claude.ai/é/oauth/authorize?a',
              'https://claude.org/oauth/authorize?a', 'https://claude.com/', 'https://claude.ai/oauth/authorize?a=%2F&b=~.+-_',
              'https://claude.ai/oauth/authorize?a;b', 'https://claude.ai/oauth/authorize?a/b', 'https://claude.ai/oauth/authorize']:
        add('W', t)
    # G: guard
    homes = ['/u/.lair/engine-homes/claude/acc1', '/engine-homes/claude/acc1', 'engine-homes/claude/acc1',
             '/u/engine-homes/claude/acc1/', '/u/engine-homes/codex/acc1', '/u/engine-home/claude/acc1', '/claude/acc1',
             '/u/engine-homes/claude/acc1/x', '/u/engine-homes/claude/', '/', '', 'acc1', '/u/Engine-homes/claude/acc1',
             '/u/engine-homes/claude/계정', '/u/engine-homes//claude//acc1', 'C:\\u\\engine-homes\\claude\\acc1']
    for h in homes:
        for cfg in ('?', '', h, h + '/', '/other'):
            for i in ('acc1', 'acc2', '', '계정', 'x'):
                cases.append({'p': 'G', 'cfg': '?' if cfg == '?' else hx(cfg), 'home': hx(h), 'id': hx(i)})
    # T: lastLines
    notices = ['Opening browser to sign in', 'Opening browser to sign in...', 'Opening browser to sign in…', 'opening BROWSER to sign in.…',
               "If the browser didn't open, visit: https://claude.ai/oauth/authorize?a", "If the browser didn't open, visit:https://x",
               "if the browser didn't open, visit:\n\nhttps://x", "If the browser didn't open, visit: (주소)",
               "If the browser didn't open, visit:\u00a0https://x", "If the browser didn’t open, visit: https://x",
               'Paste code here if prompted >', 'Paste code here if prompted\n\t>', 'Paste code here if prompted>', 'PASTE CODE HERE IF PROMPTED  >',
               'Paste code here if prompted\u00a0>', 'Paste code here if prompted', 'Opening browser to sign i']
    lines = ['error: x', '  a  ', '', ' ', '\t\n', '\r', 'https://', 'https://a', 'see https://a.b/c?d done', '한글 줄', '😀',
             '\u00a0nbsp\u00a0', '\u3000', 'x\u2028y', 'Login failed: invalid code', '…', '(주소)']
    for n in notices:
        for l in lines[:6]:
            add('T', l + '\n' + n + '\n' + l)
            add('T', n + l)
    for k in range(1, 6):
        for l in lines:
            add('T', '\n'.join([l] * k))
            add('T', '\n'.join(lines[:k]) + '\n' + l)
    for n in (298, 299, 300, 301):
        for fill in ('a', 'é', '😀'):
            for extra in ('', 'b'):
                add('T', 'x\n' + 'a' * (n - len(extra)) + extra)
                add('T', fill * (n // (2 if fill == '😀' else 1)) + '😀b\nq')
                add('T', 'a' * (n - 1) + '😀' + 'tail\none\ntwo')
                add('T', 'aaa\nbbb\n' + 'c' * (n - 9) + '😀😀')
    add('T', '')
    # X: WRONG_CODE
    for t in ['Login failed: x', 'login failed', 'LOGIN FAILED', 'invalid code', 'Invalid Code', 'invalid  code', 'invalidcode',
              'login faile', 'nvalid code', 'xxinvalid codexx', 'logın failed', '', 'login\nfailed', 'é login failed', 'invalid cod']:
        add('X', t)
    # V: the `visit:` URL
    for t in ['visit: https://claude.ai/x', 'https://a visit: https://b', 'https://a', 'visit:', 'https://', 'visit: https://',
              'visit:https://x y', 'Visit: https://x', 'x visit: y visit: https://z', 'https://first\nvisit:\nhttps://second',
              'https://\u00a0x', 'https://\u3000x', 'https://x\u00a0y', 'https://x\u2028y', 'https://한글 x', 'visit: http://x',
              'https:/x', 'HTTPS://x', 'https://a visit https://b', 'https://a Visit: https://b', 'https://a visits: https://b', 'visit: ' + 'https://x' * 3, '', 'visit: \x1b[1mhttps://x\x1b[0m']:
        add('V', t)
    # random
    rpool = TXT + QUERIES + QNEAR + ANSIS[:20] + CTRLS[:10] + USPACES[:3] + NEAR[:2] + [GURL, CURL, 'visit: ', 'https://',
                                                                                     ' Login failed ', E + ']8;;', '\x07']
    for _ in range(args.random):
        p = r.choice('QPAMUKDWTXV')
        t = pick(r, rpool, 12)
        if p == 'Q':
            add('Q', t, tail=hx(tail16(pick(r, rpool, 3))))
        elif p == 'U':
            add('U', t, settled=r.randint(0, 1))
        elif p == 'K':
            add('K', pick(r, [E + ']8;;', E + ']8;id=2;', 'https://accounts.google.com/', 'x', ' ', '\x07', E + '\\', E, '😀',
                              '\u00a0', GURL], 8))
        elif p == 'D':
            add('D', pick(r, ['a', 'Z', '0', '-', '/', '.', ' ', '\u00a0', '\x85', 'é', '😀', '\t'], 6))
        elif p == 'W':
            add('W', r.choice(['https://claude.ai/', 'https://claude.com/']) + pick(r, ['oauth/', 'authorize', '?', 'a', '%', '.', '/', '=', '&', ' ', 'é'], 8))
        elif p == 'M':
            add('M', pick(r, ['Select login method', 'select LOGIN method', '>', '❯', ' ', '1.', 'Google OAuth', 'x' * 100, '\n',
                              '😀', '\u00a0'], 8))
        elif p == 'T':
            add('T', pick(r, notices + lines + ['\n', '\n\n', 'word ' * 30], 8))
        else:
            add(p, t)
    return cases


def harness_line(cs, host):
    p = cs['p']
    if p == 'C':
        return 'C'
    if p == 'Q':
        return f"Q {cs['tail']} {cs['text']}"
    if p == 'U':
        return f"U {cs['settled']} {cs['text']}"
    if p == 'D':
        return f"D {host}"
    if p == 'G':
        return f"G {cs['cfg']} {cs['home']} {cs['id']} {host.replace(',', ' ')}"
    return f"{p} {cs['text']}"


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
        extra, err = g.build_llvm_objects(sol['ll'], 'logintext', str(out))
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
            if res[lane] != row[1]:          # judged by spec (the TS column differs only on KD rows)
                diffs.append((lane, cs, row, res[lane]))
    return diffs, None


def dec(h):
    try:
        return bytes.fromhex(h).decode() if h not in ('-', '') else ''
    except ValueError:
        return h


def show(cs, out):
    keep = {k: (dec(v)[:120] if isinstance(v, str) and k in ('text', 'tail', 'home', 'cfg', 'id') else v) for k, v in cs.items()}
    return f"{keep} -> {out[:300]!r}"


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
    ('ws_no_vt', 'return b == 32 || (b >= 9 && b <= 13);', 'return b == 32 || (b >= 9 && b <= 12);'),
    ('reply_6n', 'if t[e - 2] == 54 && t[e - 1] == 110 {', 'if t[e - 2] == 53 && t[e - 1] == 110 {'),
    ('reply_da2', '} else if t[s + 2] == 62 {', '} else if t[s + 2] == 63 {'),
    ('skip_eq', 'if e > sb {', 'if e >= sb {'),
    ('tail_17', 'if n + w > query_overlap() {', 'if n + w > query_overlap() + 1 {'),
    ('hold_eq', 'if units(subview(text, start, len(text))) > hold_max() {', 'if units(subview(text, start, len(text))) >= hold_max() {'),
    ('csi_no_d', 'f == 69 || f == 70 || f == 100 {', 'f == 69 || f == 70 {'),
    ('csi_no_g', 'if f == 67 || f == 71 {', 'if f == 67 {'),
    ('osc_st', 'if j + 1 < len(b) && b[j] == 27 && b[j + 1] == 92 {', 'if j + 1 < len(b) && b[j] == 27 && b[j + 1] == 91 {'),
    ('esc_range', 'if (c >= 64 && c <= 90) || (c >= 92 && c <= 95) {', 'if (c >= 64 && c <= 90) || (c >= 92 && c <= 94) {'),
    ('gap_301', 'if u > 300 {', 'if u > 301 {'),
    ('method_case', 'return fold_at(b, j, "google oauth");', 'return fold_at(b, j, "google oauti");'),
    ('url_settled', 'if !settled && e == len(t) {', 'if !settled && e + 1 == len(t) {'),
    ('url_ws_before', 'if t[i] == 104 && (i == 0 || is_ws(t[i - 1])) && same_at(t, i, w) {', 'if t[i] == 104 && same_at(t, i, w) {'),
    ('link_ws', 'while g < len(t) && t[g] != 7 && t[g] != 27 && !is_ws(t[g])', 'while g < len(t) && t[g] != 7 && t[g] != 27'),
    ('code_c1', 'code[i + 1] >= 128 && code[i + 1] <= 159 {', 'code[i + 1] >= 128 && code[i + 1] <= 158 {'),
    ('code_del', 'if c <= 32 || c == 127 {', 'if c <= 32 {'),
    ('guard_parent', 'string_eq(parent_base, "claude")', 'string_eq(parent_base, "claude") || string_eq(parent_base, "codex")'),
    ('guard_cfg', 'return len(config_dir) > 0 && string_eq(config_dir, home)', 'return string_eq(config_dir, home)'),
    ('last_300', 'let cut: i64 = cut_at(out, 300);', 'let cut: i64 = cut_at(out, 299);'),
    ('wrong_code', 'fold_at(text, i, "login failed")', 'fold_at(text, i, "login faile")'),
    ('visit_from', 'if t[i] == 118 && same_at(t, i, "visit:") {', 'if t[i] == 118 && same_at(t, i, "visit") {'),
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
