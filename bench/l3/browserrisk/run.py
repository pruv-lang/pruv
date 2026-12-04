"""LMAP-AK runner: generated cases (boundaries + random) judged by Node on the Lair sources at 657ef63e, hand Rust and
Pruv compared on rs/rust and rs/llvm. On rs/llvm the full root stops at the exact `codegen/unsupported_type` error
(`grants_cover` takes a `Vec<String>`: LG-13), so the G cells print `wait`; a copy where that entry is not `pub`
builds and every other cell runs. Mutants of root.pruv; a small perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--sizes M,L] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, itertools, json, random, re, shutil, struct, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '657ef63e'
SCHED, ORIG, RISK = 'src/shared/schedule-lists.ts', 'src/shared/browser-origins.ts', 'src/desktop/browser/action-risk.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='2000,50000', help='perf n (element texts) for the M and L cells')
ap.add_argument('--lair-copy', help='a folder holding the three files at LAIR_COMMIT under src/ (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
SRC, MANIFEST = HERE / 'root.pruv', HERE / 'pruv.json'
# The exact rs/llvm refusal: an entry with a `Vec<String>` param has no C ABI (LG-13).
LLVM_WAIT = 'host entry crate::grants_cover has owned collections in its signature, which have no C ABI'
GRANTS_PUB = 'pub fn grants_cover(origin: str, risks: Vec<i64>, has_grants: bool, grants: Vec<String>, modes: Vec<i64>) -> bool'
OUT_LLVM = ('impl Codes for sol::pruv_owned::PruvOwned<i64> { fn codes(&self) -> &[i64] { self.as_slice() } }\n'
            'impl Text for sol::pruv_owned::PruvOwned<u8> { fn text(&self) -> &[u8] { self.as_slice() } }')

# The exact source lines judged (asserted once each): the fixed tables and the ported functions.
SCHED_LINES = [
    "export const BROWSER_ACTION_RISKS = ['payment', 'delete', 'send', 'account', 'submit', 'unknown', 'credential', 'upload'] as const;",
]
ORIG_LINES = [
    'export type BrowserActionRisk = typeof BROWSER_ACTION_RISKS[number];',
    "export const BROWSER_RISK_MODES = ['ask', 'site', 'allow'] as const;\nexport type BrowserRiskMode = typeof BROWSER_RISK_MODES[number];",
    "export const BROWSER_ALWAYS_ASK_RISKS: ReadonlySet<BrowserActionRisk> = new Set(['payment']);",
    "export const BROWSER_RISK_MODE_DEFAULTS: Readonly<Record<BrowserActionRisk, BrowserRiskMode>> = {\n  payment: 'ask', delete: 'site', send: 'site', account: 'ask', submit: 'site', upload: 'site', unknown: 'ask', credential: 'ask',\n};",
    'export type BrowserRiskModes = Partial<Record<BrowserActionRisk, BrowserRiskMode>>;',
]
RISK_LINES = [
    'const SAFE_ORDER: readonly BrowserActionRisk[] = BROWSER_ACTION_RISKS;',
    "const WORDS: ReadonlyArray<readonly [BrowserActionRisk, RegExp]> = [\n  ['payment', /결제|구매|주문|구독|\\b(?:pay(?:ments?)?|purchase|buy|checkout|check out|place (?:an |your )?order|order now|subscribe|subscription|donate)\\b|決済|購入|注文|支払|購読|定期購入|支付|付款|结算|結算|购买|購買|下单|下單|订阅|訂閱/i],\n  ['delete', /삭제|탈퇴|\\b(?:delete|deleting|deactivate|close (?:my |your )?account|remove (?:my |your )?account|erase|destroy|terminate)\\b|削除|退会|解約|删除|刪除|注销|註銷|销户|銷戶/i],\n  ['send', /보내|전송|게시|답글|답장|발송|댓글 ?(?:등록|작성)|\\b(?:send|post|publish|reply|tweet|broadcast)\\b|送信|投稿|返信|発信|发送|發送|发布|發佈|发表|發表|回复|回覆/i],\n  ['account', /로그아웃|비밀번호|암호|이메일|메일 주소|권한|소유권|계정 ?(?:연결|연동|전환)|\\b(?:log ?out|sign ?out|password|e-?mail|permissions?|ownership|transfer ownership|two-factor|2fa)\\b|ログアウト|サインアウト|パスワード|メールアドレス|権限|所有権|登出|退出登录|退出登錄|密码|密碼|邮箱|郵箱|電子郵件|电子邮件|权限|權限|所有权|所有權/i],\n];",
    'export function classifyWords(text: string): BrowserActionRisk[] {\n  if (!text) return [];\n  const found: BrowserActionRisk[] = [];\n  for (const [kind, pattern] of WORDS) if (pattern.test(text)) found.push(kind);\n  return found;\n}',
    'const ordered = (found: ReadonlySet<BrowserActionRisk>): BrowserActionRisk[] => SAFE_ORDER.filter(kind => found.has(kind));',
    'export interface RiskFacts {\n  empty: boolean;\n  tag: string; role: string; name: string; type: string; secret: boolean;\n  inForm: boolean; isSubmit: boolean; isButton: boolean; textual: boolean;\n  method: string; formOrigin: string; dest: string;\n  /** 서명용 목적지(query 포함, 300자). 카드에는 싣지 않는다. */\n  destKey: string;\n  inDialog: boolean; context: string; isSearch: boolean;\n  frameUrl: string; frameOrigin: string;\n  rect?: { x: number; y: number; w: number; h: number };\n  view?: { w: number; h: number };\n}',
    "export function judgeFacts(facts: RiskFacts | null, how: { implicit?: boolean } = {}): BrowserActionRisk[] {\n  if (!facts) return ['unknown'];\n  if (facts.empty) return [];\n  const submits = facts.isSubmit || (how.implicit === true && facts.inForm);\n  const found = new Set<BrowserActionRisk>(classifyWords(facts.name));\n  if (submits || facts.inForm || facts.inDialog) for (const kind of classifyWords(facts.context)) found.add(kind);\n  if (found.size) return ordered(found);\n  if (submits) {\n    if (facts.method === 'post') return ['submit'];\n    if (facts.formOrigin !== '' && facts.formOrigin !== facts.frameOrigin && !facts.isSearch) return ['submit'];\n  }\n  if (facts.name === '' && (submits || (facts.isButton && (facts.inForm || facts.inDialog)))) return ['unknown'];\n  return [];\n}",
    "export function judgeUpload(facts: RiskFacts | null, button: boolean): BrowserActionRisk[] {\n  const found = new Set<BrowserActionRisk>(['upload']);\n  if (!facts) found.add('unknown');\n  else if (button) for (const kind of judgeFacts(facts)) found.add(kind);\n  return ordered(found);\n}",
    "export function judgePress(facts: RiskFacts | null, kind: 'enter' | 'space'): BrowserActionRisk[] {\n  if (!facts) return ['unknown'];\n  if (facts.empty) return [];\n  if (facts.isButton) return judgeFacts(facts);\n  if (kind === 'enter' && facts.inForm && facts.textual) return judgeFacts(facts, { implicit: true });\n  // Enter 로 여는 링크도 클릭과 같은 낱말 판정을 받는다(감사 6beaa2da 필수 3).\n  if (kind === 'enter' && (facts.tag === 'a' || facts.role === 'link')) return judgeFacts(facts);\n  return [];\n}",
    "export function judgeDialog(type: string, message: string): BrowserActionRisk[] {\n  if (type === 'alert') return [];\n  const text = message.trim();\n  if (!text) return ['unknown'];\n  return ordered(new Set(classifyWords(text)));\n}",
    "export function grantsCover(origin: string, risks: readonly BrowserActionRisk[], grants: readonly string[] | undefined, modes: BrowserRiskModes | undefined): boolean {\n  if (!risks.length) return false;\n  return risks.every(kind => {\n    if (BROWSER_ALWAYS_ASK_RISKS.has(kind)) return false;\n    const mode = modes?.[kind] ?? BROWSER_RISK_MODE_DEFAULTS[kind];\n    if (mode === 'allow') return true;\n    return mode === 'site' && grants !== undefined && grants.includes(`${origin}|${kind}`);\n  });\n}",
    "export function summarizeText(text: string, secret: boolean): string | undefined {\n  if (secret) return undefined;\n  const flat = text.replace(/\\s+/g, ' ').trim().slice(0, 120);\n  return flat || undefined;\n}",
    'const unit = (value: number): number => Math.min(1, Math.max(0, value));',
    'export function rectRatio(facts: RiskFacts): { x: number; y: number; width: number; height: number } | undefined {\n  const { rect, view } = facts;\n  if (!rect || !view || view.w <= 0 || view.h <= 0 || rect.w <= 0 || rect.h <= 0) return undefined;\n  const left = unit(rect.x / view.w);\n  const top = unit(rect.y / view.h);\n  const width = unit((rect.x + rect.w) / view.w) - left;\n  const height = unit((rect.y + rect.h) / view.h) - top;\n  return width > 0 && height > 0 ? { x: left, y: top, width, height } : undefined;\n}',
    'export const dialogSignature = (type: string, message: string): string => `dialog|${type}|${message.trim().slice(0, 200)}`;',
]


# ---------------------------------------------------------------- cases
def lair_copy():
    """risk.ts: the judged lines of the three files as of LAIR_COMMIT (git show, or --lair-copy)."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    out = []
    for f, wanted in ((SCHED, SCHED_LINES), (ORIG, ORIG_LINES), (RISK, RISK_LINES)):
        if args.lair_copy:
            text = (Path(args.lair_copy) / f).read_text()
        else:
            text = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                                  check=True).stdout
        lines = text.split('\n')
        for w in wanted:
            n = w.count('\n') + 1
            hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
            assert hits == 1, (f, w[:50], hits)
            out.append(w)
    (dst / 'risk.ts').write_text('\n'.join(out) + '\n')
    return dst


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


def cjk_words():
    w = [x for x in RISK_LINES if x.startswith('const WORDS')][0]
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


def gen_cases():
    """Each case is (harness line, judge object)."""
    r = random.Random(args.seed)
    cjk = cjk_words()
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
        line = ' '.join(['G', hexw(origin), b01(has), ','.join(map(str, risks)) or '-', ','.join(map(str, m))]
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
    return cases


def compile_pkg(backend, out, src=SRC):
    return g.compile_pruv('rs', str(src), str(out), backend, ['--manifest', str(Path(src).parent / 'pruv.json')])


def build(backend, tag, src=SRC):
    """Returns (exe, err, wait). On rs/llvm the exact refusal for `grants_cover` is checked, then a copy where it
    is not `pub` is built with the G cells printing `wait`."""
    out = WORK / tag
    out.mkdir(exist_ok=True)
    r = compile_pkg(backend, out, src)
    wait = None
    if r['rc']:
        errs = r['errors']
        if not (backend == 'llvm' and errs and errs[0].get('stage') == 'codegen'
                and errs[0].get('code') == 'unsupported_type' and errs[0].get('message') == LLVM_WAIT):
            return None, errs or r['stderr'], None
        wait = errs[0]['message']
        text = Path(src).read_text()
        assert text.count(GRANTS_PUB) == 1
        cp = out / 'nogrants'
        cp.mkdir(exist_ok=True)
        (cp / 'pruv.json').write_text(MANIFEST.read_text())
        (cp / 'root.pruv').write_text(text.replace(GRANTS_PUB, GRANTS_PUB[4:]))
        r = compile_pkg(backend, out, cp / 'root.pruv')
        if r['rc']:
            return None, r['errors'] or r['stderr'], None
    harness = out / 'main.rs'
    grants = 'None' if wait else 'Some(sol::grants_cover(origin, risks, has, grants, modes))'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', r['rs'])
                       .replace('@HAND@', str(HERE / 'hand/browserrisk.rs')).replace('@SOLGRANTS@', grants)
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
    return exe, None, wait


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.txt').write_text('\n'.join(cs[0] for cs in cases) + '\n')
    (WORK / 'cases.json').write_text(json.dumps([cs[1] for cs in cases]))
    lair = lair_copy()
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
    diffs, kd, waits = [], [], 0
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('|')
        ts, want = e.split('|')
        if ts != want:                    # only KD-1 / KD-2 make the spec column differ (judge.mjs)
            kd.append(cs)
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if lane == 'pruv' and s == 'wait':
                waits += 1
                continue
            if res[lane] != want:
                diffs.append((lane, cs[0][:160], want[:80], res[lane][:80]))
    return (diffs, kd, waits), None


def run_cases(cases, expect):
    failed = False
    ops = {}
    for cs in cases:
        ops[cs[1]['p']] = ops.get(cs[1]['p'], 0) + 1
    for _, backend in c.PAIRS:
        exe, err, wait = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd, waits = res
        by, kby = {}, {}
        for _, line, _, _ in diffs:
            by[line[0]] = by.get(line[0], 0) + 1
        for cs in kd:
            kby[cs[1]['p']] = kby.get(cs[1]['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {ops}, {len(diffs)} unexplained differences {by}; KD-1/KD-2 judged by '
              f'spec: {len(kd)} {kby}; pruv wait: {waits}'
              + (f' (LG-13: codegen/unsupported_type "{wait}")' if wait else ''))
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
    ('space_enter', '  if kind == 0 && in_form && textual {', '  if in_form && textual {'),
    ('payment_site', '  if kind == PAYMENT {\n    return false;', '  if kind == 6 {\n    return false;'),
    ('pair_one_unit', '  if b >= 240 {\n    return 2;', '  if b >= 240 {\n    return 1;'),
    ('sig_cut_201', '  let end: i64 = cut_units(message, lo, hi, 200);', '  let end: i64 = cut_units(message, lo, hi, 201);'),
    ('unit_no_clamp', '      return v;\n    }\n    return 1.0;', '      return v;\n    }\n    return v;'),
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
        exe, err, _ = build('rust', f'mut_{name}', d / 'root.pruv')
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


# ---------------------------------------------------------------- perf
def run_perf():
    for _, backend in c.PAIRS:
        exe, err, wait = build(backend, f'rs_{backend}')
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
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)'
              + (' grants: wait (LG-13)' if wait else ''))
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<10} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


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
