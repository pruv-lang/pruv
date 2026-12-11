"""LMAP-ADM runner (LMAP-AK folder re-pinned to Lair dc75b4738): generated cases (boundaries, fixed, random) judged by
Node on the Lair lines at LAIR_COMMIT, hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv;
structure check against the hand; a perf smoke (time, allocations, peak heap, max RSS) against hand.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--sizes M,L] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, itertools, json, random, re, shutil, struct, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
SCHED, ORIG, RISK = 'src/shared/schedule-lists.ts', 'src/shared/browser-origins.ts', 'src/desktop/browser/action-risk.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='2000,50000', help='perf n (element texts) for the M and L cells')
ap.add_argument('--lair-copy', help='a folder holding the three files at LAIR_COMMIT under src/ (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
SRC, MANIFEST = HERE / 'root.pruv', HERE / 'pruv.json'
OUT_LLVM = 'impl Text for sol::pruv_owned::PruvText { fn text(&self) -> &[u8] { self.as_slice() } }'

# The judged lines at LAIR_COMMIT: (first line, last line, sha256 of the lines joined by '\n', no final newline). They
# define BROWSER_ACTION_RISKS (schedule-lists.ts); BrowserActionRisk, BROWSER_RISK_MODES, BrowserRiskMode,
# BROWSER_RISK_MODE_DEFAULTS and BrowserRiskModes (src/shared/browser-origins.ts); and in action-risk.ts SAFE_ORDER,
# WORDS, classifyWords, ordered, RiskFacts, judgeFacts, judgeUpload, judgePress, judgeDialog, grantsCover,
# summarizeText, unit, rectRatio and dialogSignature.
RANGES = [
    (SCHED, [(28, 28, 'a42ab990e503edd3a83d6db0ad68bc56a97ca45be28b0c686466364e4f123c0c')]),
    (ORIG, [(15, 15, 'dfc1ea6355f2f8622c7ca6e5fcc0c5064437f9ebf7ae7eb1527dd4f3e099c81b'),
            (20, 21, '94884b9f9888ef1dec79f1fb50513e19806d00cc35997d1c0e2cc4e2c5d897d4'),
            (23, 25, 'fd87e2c90fa820b46e429ea972c35ba9cbe085b2f943149f46caf91649198fdf'),
            (27, 27, 'e2b19f37f76677cb34a2bb2a71353fda659301a8ffc01e130a9bb6c3e505b4f4')]),
    (RISK, [(10, 10, 'ed342ae1814a3c1ea13382616a0cd439c02fef35d3697b348d9c7dfcb8c2b002'),
            (13, 18, 'e4f457721b32fc162baaba79aaef8b5405e6b5dbba43fd2da06497c483690371'),
            (21, 26, '5da9c0a8b411e2e5472ece42240a0859b329f39eb3a872295e3bf415cdf6d30b'),
            (28, 28, '68e0498d43a6576440a7c4adbdf294295277bdc29eaa2e79eb1ccdb5ad6be5ee'),
            (146, 157, '5365608549219de62323f7edefeddca70ebaf92f494e62e3e4f7e621cb3fff5f'),
            (191, 204, '1783e962740182f03c0106d080ed3b64d8e42539cdf8c5dc940de43f146f30e5'),
            (207, 212, 'bc46a2edd8a94571f26fcbdd68076d92b1dc3247d506bec64bfd5c7fbdb3b4e4'),
            (223, 231, 'd6d5a9c5aeff5a0317db7c9b81d4c9f45010a27f505a920e8da62d5d5d41228d'),
            (234, 239, '5555362dd27372e3bbb2bf2e069eb6a3f1d6244602bfa4bdca117c6102767b63'),
            (245, 252, 'bf3f8a8e11abce5c1b5460ac7b8d03c1bcc09af818d49669d65ec85118670f76'),
            (255, 259, '62f291a5262729bb84de66aac4ea58c0bfa3877ecd35b0289200c5717d9a45db'),
            (261, 261, 'bc6715e8fb25da33143b4645a3cd577adc83a2464ca23b98797d2796c9c93fde'),
            (263, 271, 'fdd9da674b2f4ef4516c7bb64405bac95e43ec1f88c289e1e8208534fa4b5021'),
            (305, 305, 'b0a507cb25bb6e4f1a9d734b51f8b18912d6d0facffdc0bc9380a7b868f613a6')]),
]
# spec.ts = the loaded text with JS-syntax regex edits, each with its expected hit count: KD-1 (`trim()` and `\s` are
# ASCII 9..13 and 32) and KD-2 (a UTF-16 cut drops a high surrogate left at the end).
ASCII_SPACE = r'[\t\n\v\f\r ]'
SPEC_EDITS = [
    (r'\.trim\(\)', lambda m: r".replace(/^[\t\n\v\f\r ]+|[\t\n\v\f\r ]+$/g, '')", 3),
    (r'\\s', lambda m: ASCII_SPACE, 1),
    (r'\.slice\(0, (\d+)\)', lambda m: f".slice(0, {m.group(1)}).replace(/[\\uD800-\\uDBFF]$/, '')", 2),
]


# ---------------------------------------------------------------- cases
def source_text(f):
    if args.lair_copy:
        return (Path(args.lair_copy) / f).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """risk.ts: the judged ranges of the three files (asserted by number and hash); spec.ts: SPEC_EDITS applied."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    parts, count, ranges = [], 0, 0
    for f, wanted in RANGES:
        lines = source_text(f).split('\n')
        for a, b, h in wanted:
            w = '\n'.join(lines[a - 1:b])
            assert hashlib.sha256(w.encode()).hexdigest() == h, (f, a, b)
            parts.append(w)
            count, ranges = count + b - a + 1, ranges + 1
    print(f'source: {count} lines in {ranges} ranges of {LAIR_COMMIT} match (number, hash)')
    text = '\n'.join(parts) + '\n'
    (dst / 'risk.ts').write_text(text)
    spec = text
    for pat, new, hits in SPEC_EDITS:
        spec, n = re.subn(pat, new, spec)
        assert n == hits, (pat, n)
    (dst / 'spec.ts').write_text(spec)
    return dst, text


# Every WORDS alternative (the Hangul / kana / Han runs are read from the copied WORDS line), near misses, ASCII word
# neighbours for \b, mixed case, and the KD-1 Unicode spaces.
ENGLISH = ['pay', 'payment', 'payments', 'purchase', 'buy', 'checkout', 'check out', 'place order', 'place an order',
           'place your order', 'order now', 'subscribe', 'subscription', 'donate', 'delete', 'deleting', 'deactivate',
           'close account', 'close my account', 'close your account', 'remove account', 'remove my account',
           'remove your account', 'erase', 'destroy', 'terminate', 'send', 'post', 'publish', 'reply', 'tweet', 'broadcast',
           'logout', 'log out', 'signout', 'sign out', 'password', 'email', 'e-mail', 'permission', 'permissions',
           'ownership', 'transfer ownership', 'two-factor', '2fa']
NEAR = ['pays', 'paying', 'repay', 'paymentss', 'buyer', 'deleted', 'deletes', 'sends', 'sending', 'posted', 'replying',
        'log  out', 'e mail', 'e--mail', 'check  out', 'place  order', 'order', 'place', 'closeaccount', 'two factor',
        '2fas', 'emails', 'subscribed', 'ownerships', 'terminated', 'erased', 'twofactor', 'p ay', 'logouts']
SEPS = ['', ' ', '_', '-', '.', '1', 'x', 'é', '한', ' ', '\n', ',', 'ſ', 'K']
UNI_SPACES = [' ', '　', '﻿', ' ', ' ', ' ', ' ', ' ', ' ', ' ',
              '\u0085', '​']


def cjk_words(text):
    """the non-ASCII runs of the loaded WORDS table"""
    w = text[text.index('const WORDS'):text.index('export function classifyWords')]
    return sorted(set(re.findall(r'[^\x00-\x7f]+(?: ?[^\x00-\x7f|()?:]+)?', w)) | {'댓글등록', '댓글 작성', '계정연결',
                                                                               '계정 전환', '계정 연동', '메일 주소', '메일주소'})


def mixed(r, s):
    return ''.join(ch.upper() if r.random() < 0.5 else ch for ch in s)


def units(s):
    return len(s.encode('utf-16-le')) // 2


def f64(x):
    return 'f' + struct.pack('>d', x).hex()


def hexw(s):
    return 'x' + s.encode('utf-8').hex()


def b01(x):
    return '1' if x else '0'


TAGS, ROLES = ['a', 'button', 'input', 'div', '', 'A'], ['link', 'button', 'textbox', '', 'Link']
METHODS = ['post', 'get', '', 'POST', 'post ']
ORIGINS = ['', 'https://a.example', 'https://b.example']


def gen_cases(lair_text):
    """Each case is (harness line, judge object). Returns (cases, number of fixed cases at the end)."""
    r = random.Random(args.seed)
    cjk = cjk_words(lair_text)
    vocab = ENGLISH + NEAR + cjk
    cases = []

    def text(k, extra=()):
        pool = vocab + SEPS + [' ', ' ', '  '] + list(extra)
        return ''.join(r.choice(pool) for _ in range(k))

    C = lambda t: cases.append((f'C {hexw(t)}', {'p': 'C', 't': t}))
    for w in vocab:
        for a in SEPS:
            for b in ('', ' ', '_', 'é', '1', 'x'):
                C(a + w + b)
        C(w.upper())
        C(mixed(r, w))
    for t in ['', 'a', 'pa', 'pay', 'PAY', 'Pay!', '결', '결제', 'ſend', 'Kill', 'sendK']:
        C(t)
    for _ in range(args.random):
        C(text(r.randint(0, 8)))

    def facts_words(f):
        has, empty, tag, role, name, inf, sub, btn, txt, method, fo, ind, ctx, srch, fr = f
        return ' '.join([b01(has), b01(empty), hexw(tag), hexw(role), hexw(name), b01(inf), b01(sub), b01(btn), b01(txt),
                         hexw(method), hexw(fo), b01(ind), hexw(ctx), b01(srch), hexw(fr)])

    def facts_obj(f):
        return None if not f[0] else [f[1], f[2], f[3], f[4], f[5], f[6], f[7], f[8], f[9], f[10], f[11], f[12], f[13], f[14]]

    def F(f, implicit):
        cases.append((f'F {facts_words(f)} {b01(implicit)}', {'p': 'F', 'f': facts_obj(f), 'implicit': implicit}))

    def U(f, button):
        cases.append((f'U {facts_words(f)} {b01(button)}', {'p': 'U', 'f': facts_obj(f), 'button': button}))

    def P(f, kind):
        cases.append((f'P {facts_words(f)} {kind}', {'p': 'P', 'f': facts_obj(f), 'kind': kind}))

    # every boolean of judgeFacts with the name / context / method / origin shapes that change the answer
    for bools in itertools.product([False, True], repeat=7):
        has, empty, inf, sub, btn, ind, srch = bools
        for name, ctx in (('', ''), ('ok', ''), ('', 'pay now'), ('Delete', 'send')):
            for method, fo, fr in (('post', '', ''), ('get', '', ''), ('get', 'https://a.example', 'https://a.example'),
                                   ('get', 'https://a.example', 'https://b.example'), ('get', '', 'https://b.example')):
                f = (has, empty, 'button', 'button', name, inf, sub, btn, False, method, fo, ind, ctx, srch, fr)
                F(f, False)
                F(f, True)
    for _ in range(args.random):
        f = (r.random() < 0.9, r.random() < 0.1, r.choice(TAGS), r.choice(ROLES),
             text(r.randint(0, 3)) if r.random() < 0.7 else '', r.random() < 0.5, r.random() < 0.5, r.random() < 0.5,
             r.random() < 0.5, r.choice(METHODS), r.choice(ORIGINS), r.random() < 0.5, text(r.randint(0, 4)),
             r.random() < 0.3, r.choice(ORIGINS))
        F(f, r.random() < 0.5)
        U(f, r.random() < 0.6)
        P(f, r.randint(0, 1))
    for bools in itertools.product([False, True], repeat=6):
        has, empty, inf, btn, txt, button = bools
        for tag, role in (('a', ''), ('div', 'link'), ('div', ''), ('input', 'textbox')):
            for name in ('', 'Send'):
                f = (has, empty, tag, role, name, inf, False, btn, txt, 'get', '', False, 'delete', False, '')
                U(f, button)
                P(f, 0)
                P(f, 1)

    # judgeDialog / dialogSignature: types, empty and white space messages (KD-1 spaces), 200-unit cuts with pairs
    TYPES = ['alert', 'confirm', 'prompt', 'beforeunload', 'Alert', 'alert ', '', 'a|b', '한']
    msgs = ['', ' ', '\t\n', '   ', '　', '﻿', 'ok', ' Delete account? ', '정말 삭제할까요?', ' pay ',
            '  send   ', 'x' * 199 + '\U0001F980', 'x' * 198 + '\U0001F980', 'x' * 200 + ' ', ' ' + 'é' * 201,
            '\U0001F980' * 101, 'x' * 201 + '\n']
    for ty in TYPES:
        for m in msgs:
            cases.append((f'D {hexw(ty)} {hexw(m)}', {'p': 'D', 'ty': ty, 't': m}))
            cases.append((f'X {hexw(ty)} {hexw(m)}', {'p': 'X', 'ty': ty, 't': m}))
    for k in range(195, 206):
        for tail in ('\U0001F980', 'é', ' ', ' '):
            m = ' ' * (k % 3) + 'a' * (k - 1) + tail + 'zz'
            cases.append((f'X {hexw("confirm")} {hexw(m)}', {'p': 'X', 'ty': 'confirm', 't': m}))
    for _ in range(args.random):
        ty = r.choice(TYPES)
        m = text(r.randint(0, 12), UNI_SPACES + ['\U0001F980' * 30, 'x' * 60, '\t'])
        cases.append((f'D {hexw(ty)} {hexw(m)}', {'p': 'D', 'ty': ty, 't': m}))
        cases.append((f'X {hexw(ty)} {hexw(m)}', {'p': 'X', 'ty': ty, 't': m}))

    # grantsCover
    kinds = ['payment', 'delete', 'send', 'account', 'submit', 'unknown', 'credential', 'upload']

    def G(origin, risks, has, grants, modes, no_modes=False):
        m = [-1] * 8 if no_modes else modes
        line = ' '.join(['G', hexw(origin), b01(has), ','.join(map(str, risks)) or '-',
                         'u' if no_modes else ','.join(map(str, m))]      # u: modes undefined
                        + [hexw(x) for x in grants])
        cases.append((line, {'p': 'G', 'origin': origin, 'risks': risks, 'hasGrants': has, 'grants': grants,
                             'modes': m, 'noModes': no_modes}))

    for k in range(8):
        for mode in (-1, 0, 1, 2):
            modes = [-1] * 8
            modes[k] = mode
            for has, grants in ((False, []), (True, []), (True, [f'o|{kinds[k]}']), (True, [f'o|{kinds[k]} ']),
                                (True, [f'p|{kinds[k]}']), (True, ['x', f'o|{kinds[k]}']), (True, [f'o|{kinds[k].upper()}'])):
                G('o', [k], has, grants, modes)
                G('o', [k], has, grants, modes, True)
                G('o', [k, k], has, grants, modes)
    G('o', [], True, ['o|delete'], [2] * 8)
    G('', [1], True, ['|delete'], [-1] * 8)
    G('a|b', [2], True, ['a|b|send'], [-1] * 8)
    for _ in range(args.random):
        origin = r.choice(['o', 'https://a.example', '', 'é'])
        risks = [r.randrange(8) for _ in range(r.randint(0, 5))]
        grants = [f'{r.choice([origin, origin, "o2"])}|{kinds[r.randrange(8)]}' for _ in range(r.randint(0, 6))]
        G(origin, risks, r.random() < 0.8, grants, [r.randint(-1, 2) for _ in range(8)], r.random() < 0.2)

    # summarizeText: white space runs, KD-1 spaces, 120-unit cuts with pairs, secret
    def S(t, secret=False):
        cases.append((f'S {b01(secret)} {hexw(t)}', {'p': 'S', 't': t, 'secret': secret}))
    for t in ['', ' ', '\t\n\r', 'a', ' a ', 'a  b', 'a\t\n b', ' ', 'a  b', '　a　', 'é é']:
        S(t)
        S(t, True)
    for k in range(115, 126):
        for tail in ('\U0001F980', 'é', ' ', '  b', ' '):
            S('a' * (k - 1) + tail + 'zz')
            S('w ' * (k // 2) + tail + 'zz')
            S('\U0001F980' * (k // 2) + 'a' * (k % 2) + tail)
    for _ in range(args.random):
        S(text(r.randint(0, 40), UNI_SPACES + ['\U0001F980' * 20, 'x' * 50, '\t\t', '\n\n']), r.random() < 0.05)

    # rectRatio: f64 edges incl. -0, tiny and huge values, out-of-view rects
    EDGES = [0.0, -0.0, 1.0, -1.0, 0.5, 5e-324, 1e-300, 1e300, 100.0, 99.999, 3.0, 1 / 3, -50.0, 1920.0, 1080.0, 2.5,
             0.1, 0.2, 0.3, 1e-9]

    def R(hr, x, y, w, h, hv, vw, vh):
        o = {'p': 'R'}
        if hr:
            o['rect'] = [x, y, w, h]
        if hv:
            o['view'] = [vw, vh]
        cases.append((' '.join(['R', b01(hr), f64(x), f64(y), f64(w), f64(h), b01(hv), f64(vw), f64(vh)]), o))
    for hr, hv in itertools.product([False, True], repeat=2):
        R(hr, 10.0, 10.0, 50.0, 20.0, hv, 100.0, 100.0)
    for x, w, vw in itertools.product(EDGES, repeat=3):
        R(True, x, 0.5, w, 1.0, True, vw, 2.0)
    for _ in range(args.random):
        R(r.random() < 0.95, *(r.choice(EDGES) if r.random() < 0.5 else r.uniform(-200, 2200) for _ in range(4)),
          r.random() < 0.95, *(r.choice(EDGES) if r.random() < 0.5 else r.uniform(-10, 2200) for _ in range(2)))

    # ---- fixed cases (inputs the random generators rarely make), counted apart
    before = len(cases)
    none = [-1] * 8
    ASK, SITE, ALLOW = 0, 1, 2

    def only(k, mode):
        return [mode if j == k else -1 for j in range(8)]
    G('o', [0], False, [], none, True)                        # payment, no modes: covered by the default
    G('o', [0], False, [], none)                              # modes {}
    G('o', [0], True, ['o|payment'], only(0, SITE))           # payment 'site' with a grant
    G('o', [0], True, [], only(0, SITE))                      # .. without
    G('o', [0], False, [], only(0, SITE))
    G('o', [0], True, ['o|payment'], only(0, ASK))
    G('o', [1], False, [], none)                              # grants undefined vs [] and modes undefined vs {}
    G('o', [1], True, [], none)
    G('o', [1], False, [], none, True)
    G('o', [], False, [], none, True)                         # no risks
    G('o', [], True, [], none)
    for k in range(8):
        for mode in (ASK, SITE, ALLOW):
            G('o', [k], True, [f'o|{kinds[k]}'], only(k, mode))
    def facts_of(has=True, empty=False, tag='div', role='', name='', inf=False, sub=False, btn=False, txt=False,
                 method='get', fo='', ind=False, ctx='', srch=False, fr=''):
        return (has, empty, tag, role, name, inf, sub, btn, txt, method, fo, ind, ctx, srch, fr)
    for f in (facts_of(has=False), facts_of(empty=True)):
        F(f, False), F(f, True), U(f, False), U(f, True), P(f, 0), P(f, 1)
    for f in (facts_of(tag='input', inf=True, txt=True, name='Send', method='post'), facts_of(tag='a', name='Delete'),
              facts_of(role='link', name='Pay now'), facts_of(tag='a'), facts_of(role='link')):
        P(f, 0), P(f, 1)
    R(False, 0.0, 0.0, 0.0, 0.0, False, 0.0, 0.0)
    R(True, 10.0, 10.0, 50.0, 20.0, False, 0.0, 0.0)
    R(False, 0.0, 0.0, 0.0, 0.0, True, 100.0, 100.0)
    for rw, rh, vw, vh in ((0.0, 20.0, 100.0, 100.0), (50.0, 0.0, 100.0, 100.0), (-50.0, 20.0, 100.0, 100.0),
                           (50.0, -20.0, 100.0, 100.0), (50.0, 20.0, 0.0, 100.0), (50.0, 20.0, 100.0, 0.0),
                           (50.0, 20.0, -100.0, 100.0), (50.0, 20.0, 100.0, -100.0)):
        R(True, 10.0, 10.0, rw, rh, True, vw, vh)
    for x, y in ((90.0, 10.0), (10.0, 90.0), (100.0, 10.0), (-60.0, 10.0), (-10.0, -10.0)):
        R(True, x, y, 50.0, 20.0, True, 100.0, 100.0)         # past a view edge
    for edge, make in ((120, lambda m: S(m)),
                       (200, lambda m: cases.append((f'X {hexw("confirm")} {hexw(m)}', {'p': 'X', 'ty': 'confirm', 't': m})))):
        for k in (edge - 1, edge, edge + 1):
            make('a' * k)
            make('a' * (k - 1) + '\U0001F980' + 'z')            # a pair across the edge
            make('a' * (k - 2) + '\U0001F980' + 'z')
    for m in ('   ', '\t\r\n', ' \v\f '):
        for ty in ('confirm', 'alert', 'prompt'):
            cases.append((f'D {hexw(ty)} {hexw(m)}', {'p': 'D', 'ty': ty, 't': m}))
            cases.append((f'X {hexw(ty)} {hexw(m)}', {'p': 'X', 'ty': ty, 't': m}))
        S(m)
    cases.append((f'D {hexw("alert")} {hexw("delete account")}', {'p': 'D', 'ty': 'alert', 't': 'delete account'}))
    return cases, len(cases) - before


def compile_pkg(backend, out, src=SRC):
    return g.compile_pruv('rs', str(src), str(out), backend, ['--manifest', str(Path(src).parent / 'pruv.json')])


def build(backend, tag, src=SRC):
    """Returns (exe, err)."""
    out = WORK / tag
    out.mkdir(exist_ok=True)
    r = compile_pkg(backend, out, src)
    if r['rc']:
        return None, r['errors'] or r['stderr']
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', r['rs'])
                       .replace('@HAND@', str(HERE / 'hand/browserrisk.rs'))
                       .replace('@OUTIMPL@', OUT_LLVM if r.get('ll') else ''))
    extra = []
    if r.get('ll'):
        extra, error = g.build_llvm_objects(r['ll'], tag, str(out))
        if error:
            raise RuntimeError(error)
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe)] + [str(x) for x in extra],
                       capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    lair, text = lair_copy()
    cases, fixed = gen_cases(text)
    print(f'{len(cases)} cases, {fixed} of them fixed')
    (WORK / 'cases.txt').write_text('\n'.join(cs[0] for cs in cases) + '\n')
    (WORK / 'cases.json').write_text(json.dumps([cs[1] for cs in cases]))
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.splitlines()
    assert len(expect) == len(cases)
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=900)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.splitlines()
    assert len(got) == len(cases), (len(got), len(cases))
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('|')
        ts, want = e.split('|')
        if ts != want:                    # only KD-1 / KD-2 make the spec column differ (judge.mjs)
            kd.append(cs)
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs[0][:160], want[:80], res[lane][:80]))
    return (diffs, kd), None


def run_cases(cases, expect):
    failed = False
    ops = {}
    for cs in cases:
        ops[cs[1]['p']] = ops.get(cs[1]['p'], 0) + 1
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by, kby = {}, {}
        for _, line, _, _ in diffs:
            by[line[0]] = by.get(line[0], 0) + 1
        for cs in kd:
            kby[cs[1]['p']] = kby.get(cs[1]['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {ops}, {len(diffs)} unexplained differences {by}; KD-1/KD-2 judged by '
              f'spec: {len(kd)} {kby}')
        for d in diffs[:10]:
            print('  DIFF', ascii(d))
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('space_no_tab', '  return b == 32 || (b >= 9 && b <= 13);\n}', '  return b == 32 || (b >= 10 && b <= 13);\n}'),
    ('word_no_digit', '  return (b >= 48 && b <= 57) || (b >= 65', '  return (b >= 49 && b <= 57) || (b >= 65'),
    ('no_left_edge', '    if i == 0 || !is_word(t[i - 1]) {', '    if true {'),
    ('no_case_fold', '      while k < m && lower(t[i + k]) == w[k]', '      while k < m && t[i + k] == w[k]'),
    ('drop_2fa', ' || word(t, "2fa")', ''),
    ('context_only_form', '  if submits || f.in_form || f.in_dialog {', '  if f.in_form || f.in_dialog {'),
    ('implicit_any', '  let submits: bool = f.is_submit || (implicit && f.in_form);', '  let submits: bool = f.is_submit || implicit;'),
    ('search_ignored', ' && !f.is_search {', ' {'),
    ('space_enter', '      if kind == PressKey::Enter && f.in_form && f.textual {', '      if f.in_form && f.textual {'),
    ('payment_default_ask', 'Risk::Payment => { return Mode::Allow; }', 'Risk::Payment => { return Mode::Ask; }'),
    ('pair_one_unit', '  if b >= 240 {\n    return 2;', '  if b >= 240 {\n    return 1;'),
    ('sig_cut_201', '  let end: usize = cut_units(message, lo, hi, 200);', '  let end: usize = cut_units(message, lo, hi, 201);'),
    ('unit_no_clamp', '      return v;\n    }\n    return 1.0;', '      return v;\n    }\n    return v;'),
    ('mode_ignored', '        Some(x) => { mode = x; }', '        Some(x) => {}'),
    ('press_space_enter', '      if kind == PressKey::Enter && (string_eq(f.tag, "a")', '      if (string_eq(f.tag, "a")'),
]
EQUIVALENT = set()


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    src = SRC.read_text()
    results = []
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'pruv.json').write_text(MANIFEST.read_text())
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- structure
PROOF_ONLY = {'rank', 'mode_rank'}     # contract helpers: a pred cannot test an enum variant (GAPS.md LMAPADM-G1)


def check_structure():
    """root.pruv against the hand: the same fns and the same types (with their member names) in file order, and per fn
    the same count of loops and vector pushes. `pred fn`s have no code and PROOF_ONLY fns are called by contracts only."""
    hand = re.sub(r'//[^\n]*', '', (HERE / 'hand/browserrisk.rs').read_text())
    root = re.sub(r'(?m)^\s*//[^\n]*', '', SRC.read_text())

    def fns(src):
        return [n for n in re.findall(r'^(?:pub )?fn (\w+)', src, re.M) if n not in PROOF_ONLY]

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            members = [re.sub(r'^pub ', '', m.strip()).split(':')[0] for m in body.split(',') if m.strip()]
            out.append((kind, name, tuple(members)))
        return out

    def body(src, name):
        m = re.search(rf'^(?:pub )?fn {name}\b', src, re.M)
        line = src[m.start():src.index('\n', m.start())]
        if line.endswith('}'):                                  # a one-line fn
            return line
        return src[m.start():src.index('\n}', m.start())]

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
        h = tuple(len(re.findall(p, body(hand, name))) for p in (r'\bwhile ', r'\.push(?:_str)?\('))
        r = tuple(len(re.findall(p, body(root, name))) for p in (r'\bwhile ', r'vec_push::|string_push'))
        if h != r:
            diffs += 1
            print(f'  {name}: hand loops/pushes {h}, root {r}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)')
    return bool(diffs)


# ---------------------------------------------------------------- perf (smoke)
def memory(exe, n, lane):
    """allocations and peak heap of one lane run, and the max RSS (KB) of that process"""
    p = subprocess.Popen([str(exe), 'mem', str(n), lane], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    assert p.returncode == 0, (n, lane, p.returncode)
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return {**json.loads(out), 'rss_kb': rss}


def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for n in args.sizes.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke (median ns over {args.rounds} rounds; ratio = Pruv / hand; Pruv/hand allocs, '
              f'peak heap bytes, max RSS KB)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (int(kv[0][1]), kv[0][0])):
            if lane.endswith('_pruv'):
                name = lane[:-5]
                h = rows[(name + '_hand', n)]
                mp, mh = memory(exe, n, lane), memory(exe, n, name + '_hand')
                print(f"  {name:<10} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {mp['allocs']}/{mh['allocs']} "
                      f"heap {mp['peak_heap']}/{mh['peak_heap']} rss {mp['rss_kb']}/{mh['rss_kb']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


failed = False
if args.only in (None, 'structure'):
    failed |= check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
