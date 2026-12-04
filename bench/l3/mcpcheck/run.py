"""LMAP-BE runner: generated cases (boundaries + random) judged by Node on the Lair source at 7afd7290, hand Rust and
Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; perf cells (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, itertools, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '7afd7290'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=6000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--cells', default='M,L', help='perf cells (harness.rs perf: M 32 tools / 4 KB / 40 chars, L 10,000 / 4 MB / 64 KB)')
ap.add_argument('--lair-copy', help='a folder holding the two src/ files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/mcpcheck.rs'

# The exact source lines judged, per file, in order; each asserted once against the file at LAIR_COMMIT:
# mcp-field-rules.ts lines 2-4; mcp-registry.ts lines 25 (MAX_SLUG), 30 (SLUG), 35-40 (McpProblem, bad, record),
# 44-57 (mcpSecretKey, mcpOAuthSecretKey, mcpSecretKeysOf), 235-251 (slugProblem, fieldNameProblem), 271-274
# (labelSlug), 438-460 (McpVerdict, McpJudgement, judgeMcpTool), 502-511 (codexTableNames). The imported names they
# use come from PRELUDE: `wire` (the i18n key and params as an object), `toolFingerprint` (the case's fingerprint: the
# port takes it as a parameter), `randomBytes` (a marker, so the judge sees when labelSlug drew the fallback). Types
# sit in type positions only and are stripped. EXPORTS exports the three private fns.
RULES = 'src/shared/mcp-field-rules.ts'
REGISTRY = 'src/backend/mcp-registry.ts'
PIECES = [
    (RULES, r'''export const ENV_NAME = /^[A-Za-z_][A-Za-z0-9_]{0,63}$/;
export const HEADER_NAME = /^[!#$%&'*+.^_`|~0-9A-Za-z-]{1,128}$/;
export const FORBIDDEN_HEADERS: ReadonlySet<string> = new Set(['host', 'content-length', 'content-type', 'accept', 'mcp-session-id', 'mcp-protocol-version']);'''),
    (REGISTRY, r'''const MAX_SLUG = 24;'''),
    (REGISTRY, r'''const SLUG = /^[a-z0-9_]{1,24}$/;'''),
    (REGISTRY, r'''/** 검사가 돌려주는 사용자 말: 기존 문장(옛 연결·로그 대체 글)과 전송 글. */
export interface McpProblem { text: string; i18n: WireText }
const bad = (text: string, i18n: WireText): McpProblem => ({ text, i18n });

type RecordValue = Record<string, unknown>;
function record(value: unknown): value is RecordValue { return value !== null && typeof value === 'object' && !Array.isArray(value); }'''),
    (REGISTRY, r'''/** 비밀 키 이름. 주 프로세스 보안 저장소와 같은 모양이다(R6). */
export function mcpSecretKey(serverId: string, kind: 'env' | 'header', name: string): string { return `${serverId}/${kind}/${name}`; }

/** OAuth 비밀 키(token·client 는 JSON 한 줄, client-secret 은 사용자 값). 주 프로세스 보안 저장소와 같은 모양이다. */
export type McpOAuthSecretPart = 'token' | 'client' | 'client-secret';
export function mcpOAuthSecretKey(serverId: string, part: McpOAuthSecretPart): string { return `${serverId}/oauth/${part}`; }

/** 서버의 비밀 칸 키 모두. */
export function mcpSecretKeysOf(server: Pick<McpServerConfig, 'id' | 'env' | 'headers'>): string[] {
  return [
    ...server.env.filter(item => item.secret).map(item => mcpSecretKey(server.id, 'env', item.name)),
    ...server.headers.filter(item => item.secret).map(item => mcpSecretKey(server.id, 'header', item.name)),
  ];
}'''),
    (REGISTRY, r'''function slugProblem(slug: string): McpProblem | undefined {
  if (!SLUG.test(slug)) return bad('엔진에 보이는 이름은 영문 소문자·숫자·밑줄 24자까지야.', wire('wireMcp.slug.format'));
  if (slug.includes('__')) return bad('엔진에 보이는 이름에는 밑줄 두 개를 쓸 수 없어.', wire('wireMcp.slug.doubleUnderscore'));
  // 엔진 도구 이름 lair_<slug>__<도구> 의 경계를 엔진 연결이 /^lair_([a-z0-9_]+?)__/ 로 읽어서, 밑줄로 시작·끝나면 경계가 어긋난다.
  if (slug.startsWith('_') || slug.endsWith('_')) return bad('엔진에 보이는 이름은 밑줄로 시작하거나 끝날 수 없어.', wire('wireMcp.slug.edgeUnderscore'));
  if (slug === 'app') return bad("엔진에 보이는 이름 'app' 은 앱이 쓰고 있어.", wire('wireMcp.slug.reserved'));
  return undefined;
}

function fieldNameProblem(name: string, header: boolean): McpProblem | undefined {
  if (header) {
    if (!HEADER_NAME.test(name)) return bad(`헤더 이름 "${name.slice(0, 40)}" 을 쓸 수 없어.`, wire('wireMcp.field.badHeaderName', { name: name.slice(0, 40) }));
    if (FORBIDDEN_HEADERS.has(name.toLowerCase())) return bad(`헤더 ${name} 은 앱이 직접 정해서 넣을 수 없어.`, wire('wireMcp.field.forbiddenHeader', { name }));
    return undefined;
  }
  return ENV_NAME.test(name) ? undefined : bad(`환경 변수 이름 "${name.slice(0, 40)}" 을 쓸 수 없어.`, wire('wireMcp.field.badEnvName', { name: name.slice(0, 40) }));
}'''),
    (REGISTRY, r'''function labelSlug(label: string): string {
  const base = label.toLowerCase().replace(/[^a-z0-9_]+/g, '_').replace(/_+/g, '_').replace(/^_+|_+$/g, '').slice(0, MAX_SLUG).replace(/_+$/g, '');
  return base && !slugProblem(base) ? base : `s${randomBytes(4).toString('hex')}`;
}'''),
    (REGISTRY, r'''export type McpVerdict = 'allow' | 'ask' | 'deny' | 'hidden';
export interface McpJudgement { verdict: McpVerdict; /** 허용으로 정한 뒤 도구 정의가 바뀌었다 */ changed?: true; /** 쓰기 확인(confirmWrites) 때문에 묻는다(전체 허용 대화에서도 카드를 연다) */ writeConfirm?: true; fingerprint: string; name: string }

/**
 * 원본 도구 하나의 판정(R3·R4·A8). 거절·숨김 → 지문 맞는 도구별 허용 → 쓰기 확인 → 서버 기본·도구 규칙.
 * 서버 기본이 deny 면 allow 로 정한 도구 말고는 hidden. 쓰기 확인은 readOnly 가 아닌 도구를 허용 규칙이 없을 때 묻는다.
 */
export function judgeMcpTool(server: Pick<McpServerConfig, 'tools' | 'defaultPolicy'> & { confirmWrites?: true }, toolRaw: RecordValue): McpJudgement {
  const name = typeof toolRaw.name === 'string' ? toolRaw.name : '';
  const fingerprint = toolFingerprint(toolRaw);
  const rule = Object.prototype.hasOwnProperty.call(server.tools, name) ? server.tools[name] : undefined;
  const base = { name, fingerprint };
  if (!name) return { ...base, verdict: 'hidden' };
  if (rule?.policy !== 'allow' && server.defaultPolicy === 'deny') return { ...base, verdict: 'hidden' };
  if (rule?.policy === 'deny') return { ...base, verdict: 'deny' };
  if (rule?.policy === 'allow' && rule.fingerprint === fingerprint) return { ...base, verdict: 'allow' };
  const changed = rule?.policy === 'allow' ? { changed: true as const } : {};
  const annotations = record(toolRaw.annotations) ? toolRaw.annotations : undefined;
  if (server.confirmWrites === true && annotations?.readOnlyHint !== true) return { ...base, verdict: 'ask', writeConfirm: true, ...changed };
  if (rule?.policy === 'allow') return { ...base, verdict: 'ask', ...changed };
  if (rule) return { ...base, verdict: 'ask' };
  return { ...base, verdict: server.defaultPolicy };
}'''),
    (REGISTRY, r'''/** config.toml 글에서 [mcp_servers.<이름>] 표 머리의 이름만 읽는다(값은 읽지 않는다). */
export function codexTableNames(text: string): string[] {
  const names = new Set<string>();
  for (const line of text.split(/\r?\n/)) {
    const match = /^\s*\[mcp_servers\.(?:"([^"]+)"|'([^']+)'|([A-Za-z0-9_-]+))(?:\.[^\]]*)?\]\s*(?:#.*)?$/.exec(line);
    const name = match?.[1] ?? match?.[2] ?? match?.[3];
    if (name) names.add(name);
  }
  return [...names];
}'''),
]
PRELUDE = r'''const wire = (key, params) => ({ key, params });
let FINGERPRINT = '';
export function setFingerprint(value) { FINGERPRINT = value; }
const toolFingerprint = (_raw) => FINGERPRINT;
export const RANDOM_FALLBACK = 's########';
const randomBytes = (n) => ({ toString: () => '#'.repeat(2 * n) });
const cut40 = (s) => (t => /[\uD800-\uDBFF]$/.test(t) ? t.slice(0, -1) : t)(s.slice(0, 40));'''
EXPORTS = 'export { slugProblem, fieldNameProblem, labelSlug };'
# spec.ts: the port's rules. KD-1 `\s` of the ASCII white space only (JS also takes NBSP, U+2028, BOM, U+3000, ...);
# KD-2 `toLowerCase()` of A-Z only (JS folds every cased letter; U+212A KELVIN SIGN lowers to `k` and U+0130 to
# `i̇`); KD-3 a surrogate pair `slice(0, 40)` cuts is left out (JS keeps the lone high half). (old, new, count)
ASCII_SPACE = r'[\t\n\v\f\r ]'
ASCII_LOWER = '.replace(/[A-Z]+/g, m => m.toLowerCase())'
SPEC_EDITS = [
    (r'/^\s*\[mcp_servers\.', f'/^{ASCII_SPACE}*\\[mcp_servers\\.', 1),
    (r'\]\s*(?:#.*)?$/', f'\\]{ASCII_SPACE}*(?:#.*)?$/', 1),
    ('label.toLowerCase()', f'label{ASCII_LOWER}', 1),
    ('name.slice(0, 40)', 'cut40(name)', 4),
]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts (PRELUDE + the judged lines as of LAIR_COMMIT + EXPORTS), spec.ts (lair.ts + SPEC_EDITS)"""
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
    s = PRELUDE + '\n\n' + '\n\n'.join(w for _, w in PIECES) + '\n\n' + EXPORTS + '\n'
    (dst / 'lair.ts').write_text(s)
    for old, new, k in SPEC_EDITS:
        assert s.count(old) == k, old
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex()


def recipe(chunks):
    """a text as (piece, count) chunks -> the case form `<hex>*<count>` joined by `,` (harness.rs text_of)"""
    chunks = [(p, k) for p, k in chunks if p and k]
    return ','.join(f'{hx(p)}*{k}' for p, k in chunks) or '-'


def t1(s):
    return recipe([(s, 1)])


E, KELVIN, IDOT = '😀', '\u212a', '\u0130'
# field names: each length bound (env 64, header 128), a digit first, every ASCII byte alone and after a letter (the
# tchar set), the six forbidden headers in mixed case and near misses, non-ASCII (Kelvin, İ fold), a surrogate pair at
# the 40-unit cut (KD-3)
N_PINS = ['', 'A', 'a', '_', '9', 'a9', '9a', '_9', 'A' * 64, 'A' * 65, 'a' * 128, 'a' * 129, '_' * 64, 'Z' * 63 + '9',
          'Host', 'HOST', 'host', 'hosT', 'Content-Length', 'CONTENT-TYPE', 'Accept', 'accept ', 'acceptx', 'accep',
          'MCP-Session-Id', 'mcp-protocol-version', 'Mcp-Protocol-Version', 'mcp_session_id', 'x-host', 'hos' + KELVIN,
          KELVIN, IDOT, 'Accept' + KELVIN, 'é', '가', E, 'a' * 39 + E, 'a' * 38 + E, 'a' * 40 + E, E * 20, E * 21,
          'a' * 39 + E + 'x' * 100, 'a' * 39 + E + '!' * 100, 'é' * 50, '가' * 41, 'a b', 'a:b', 'a\tb', '\x00']
N_PINS += [chr(b) for b in range(128)] + ['a' + chr(b) for b in range(32, 127)]
N_ALPHA = ['a', 'Z', '_', '9', '-', '!', '#', '`', '|', '~', ' ', ':', '"', '(', ',', '/', '@', '[', '{', 'é', '가', E,
           KELVIN, IDOT, '\x7f']


def r_name(r):
    n = r.choice([r.randint(0, 6), r.randint(36, 44), r.randint(60, 68), r.randint(124, 132)])
    clean = r.random() < 0.5
    return ''.join(r.choice('aZ_9-!#' if clean else N_ALPHA) if k or r.random() < 0.5 else r.choice(N_ALPHA)
                   for k in range(n))


# slugs: each code, the 24 bound, `__` vs edge `_`, `app` in case variants, near misses
L_PINS = ['', 'a', '0', '_', '__', 'a__b', 'a_b', '_a', 'a_', '_a_', '___', 'app', 'APP', 'App', 'app_', '_app', 'apps',
          'ap', 'a' * 24, 'a' * 25, '_' + 'a' * 23, 'a' * 23 + '_', 'a_' * 12, '_a' * 12, 'a-b', 'a b', 'é', 'a.b',
          '9_9', 'a__', '__a', 'x' * 23 + '__', 'Z', 'a\n', '\x00', 'app\x00']


def r_slug(r):
    return ''.join(r.choice(['a', 'p', 'z', '0', '9', '_', '_', 'A', '-', ' ', 'é']) for _ in range(r.choice(
        [r.randint(0, 5), r.randint(20, 26)])))


# labels: runs of separators and `_`, the 24 cut on and around a separator, `app`, nothing kept, KD-2 letters
B_PINS = ['', 'Docs', 'My Docs Server', 'APP', 'app', 'App!', ' app ', 'a p p', '__a__', 'a' * 24, 'a' * 25, 'a' * 23 + ' b',
          'a' * 22 + ' b', 'a' * 22 + ' bc', 'a' * 21 + ' b c', 'a' * 23 + '_', 'a' * 24 + ' b', ' ' * 5 + 'a' * 30,
          KELVIN + 'elvin', 'Lord ' + KELVIN, IDOT + 'stanbul', IDOT, KELVIN, '!!!', '가나다', 'a_b', 'a__b', '_', '-- x --',
          'x' * 30 + ' y', 'abc ' * 10, E + 'a', 'ÄÖÜ', 'Σ', 'ǅ', 'Straße', 'GitHub (beta) v2', 'a\nb', '___app___',
          'app' + KELVIN, '9', 'A-B-C', 'a ' * 13, 'ab ' * 8 + 'c']


def r_label(r):
    return ''.join(r.choice(['a', 'Z', '0', '_', ' ', '-', 'é', KELVIN, IDOT, '가', E, '.', 'app', 'Docs ', '  '])
                   for _ in range(r.choice([r.randint(0, 6), r.randint(8, 30)])))


# toolVerdict: every rule / policy / fingerprint / default / confirmWrites / annotations combination for one name,
# then random names (own-property traps, a number, absent)
POL = ['allow', 'ask', 'deny']
FP = '0123456789abcdef'
ANN_HAS = {3: 1, 4: 1, 5: 1, 6: 1}


def v_case(name, nm, has, rp, rfp, dp, cw, ann):
    return {'p': 'V', 'name': t1(name) if nm == 0 else '-', 'nm': nm, 'hasRule': has, 'rp': rp, 'rfp': rfp,
            'fp': t1(FP), 'dp': dp, 'cw': cw, 'ann': ann}


def v_pins():
    out = []
    for has, rp, rfp, dp, cw, ann in itertools.product((0, 1), range(3), ('-', t1(FP), t1('fedcba9876543210')), range(3),
                                                       (0, 1), range(8)):
        out.append(v_case('read_file', 0, has, rp, rfp, dp, cw, ann))
    return out


V_NAMES = ['', 'read_file', '__proto__', 'constructor', 'hasOwnProperty', 'toString', 'valueOf', 'a', '도구', E]


def r_verdict(r):
    rfp = r.choice(['-', t1(FP), t1(FP[:-1] + 'e'), t1('')])
    return v_case(r.choice(V_NAMES), r.choice([0, 0, 0, 0, 1, 2]), r.randint(0, 1), r.randrange(3), rfp, r.randrange(3),
                  r.randint(0, 1), r.randrange(8))


# codexTableNames: line by line; each regex part, its JS `\s` (KD-1), `.` and the line terminators, CRLF / lone CR /
# a CR at the end of the text, quoted names holding `]`, `.`, quotes and non-ASCII, duplicates (first-seen order)
T_PINS = [
    '', '\n', '[mcp_servers.a]', '[mcp_servers.a]\n', '[mcp_servers.a]\r\n[mcp_servers.b]', '[mcp_servers.a]\r',
    '[mcp_servers.a] #c\r', '[mcp_servers.a] #c\r\n', '[mcp_servers.a] #c\rx', '[mcp_servers.a]\r\r\n',
    '  [mcp_servers.a]  ', '\t[mcp_servers.a]\t# x', '[mcp_servers.a]#', '[mcp_servers.a] x', '[mcp_servers.a]]',
    '[mcp_servers.]', '[mcp_servers]', '[mcp_server.a]', '[MCP_SERVERS.a]', '[mcp_servers.a-b_C9]',
    '[mcp_servers.a b]', '[mcp_servers.a.env]', '[mcp_servers.a.]', '[mcp_servers.a.b.c]', '[mcp_servers.a.b]c]',
    '[mcp_servers."a b"]', '[mcp_servers.""]', '[mcp_servers."a"b"]', '[mcp_servers."a]b"]', '[mcp_servers."a.b".env]',
    "[mcp_servers.'q']", "[mcp_servers.'']", "[mcp_servers.'a\"b']", '[mcp_servers."a\'b"]', '[mcp_servers."서버"]',
    '[mcp_servers."😀"]', '[mcp_servers."a', '[mcp_servers."a"', '[mcp_servers.a\n]', '[mcp_servers.서버]',
    '[mcp_servers.a]\n[mcp_servers.a]\n[mcp_servers."a"]', '[mcp_servers.b]\n[mcp_servers.a]\n[mcp_servers.b]',
    '\u00a0[mcp_servers.a]', '[mcp_servers.a]\u00a0', '\ufeff[mcp_servers.a]', '[mcp_servers.a]\u3000# z',
    '\u2028[mcp_servers.a]', '[mcp_servers.a] # \u2028', '[mcp_servers.a] # \u2029x', '[mcp_servers.a] # \u0085',
    '[mcp_servers.a] # é😀', '\x0b\x0c[mcp_servers.a]\x0b', '[mcp_servers.a]\x1c', '[mcp_servers."a\rb"]',
    '[mcp_servers."a\u2028b"]', '[mcp_servers.a.\u2028]', 'x[mcp_servers.a]', '# [mcp_servers.a]', '[[mcp_servers.a]]',
    '[mcp_servers.a]\r\n\r\n[mcp_servers.b] # c\r\n', '\r\n' * 3, '[mcp_servers.a\r]', '[mcp_servers."a"\r]',
]
T_FRAG = [' ', '\t', '\u00a0', '\u3000', '\ufeff', '\r', '\x0b', '\u2028', '[mcp_servers.', '[mcp_servers.',
          '[mcp_server.', '[MCP_SERVERS.', 'a-b_C9', 'x', '', 'a.b', 'a b', '"x y"', "'q'", '""', '"a"b"', '"서버"',
          '.env', '.', '.x]', ']', ']', ']]', '# c', '#', '# \u2028', '#\r', 'é', '😀', '\u0085']


def r_config(r):
    lines = []
    for _ in range(r.randint(0, 6)):
        if r.random() < 0.6:
            line = ''.join([r.choice(['', '', ' ', '\t', r.choice(T_FRAG)]), '[mcp_servers.',
                            r.choice(['a', 'b', 'a-b_C9', '"x y"', "'q'", '"서버"', '""', 'a b', '"a]b"', r.choice(T_FRAG)]),
                            r.choice(['', '', '.env', '.', '.x]', r.choice(T_FRAG)]), r.choice([']', ']', ']]', '']),
                            r.choice(['', '', ' ', ' # c', '#', r.choice(T_FRAG)])])
        else:
            line = ''.join(r.choice(T_FRAG) for _ in range(r.randint(0, 6)))
        lines.append(line)
    seps = ['\n', '\r\n', '\n', '\r']
    return ''.join(l + r.choice(seps) for l in lines)[:None if r.random() < 0.5 else -1]


def s_case(id, env, headers):
    return {'p': 'S', 'id': t1(id), 'env': [[hx(n), s] for n, s in env], 'headers': [[hx(n), s] for n, s in headers]}


def r_fields(r):
    return [(r.choice(['', 'API_KEY', 'TOKEN', 'X-Token', 'a/b', '서버', E, 'A']), r.randint(0, 1)) for _ in range(r.randint(0, 5))]


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    for n in N_PINS:
        cases.append({'p': 'R', 'name': t1(n)})
        cases += [{'p': 'N', 'name': t1(n), 'header': h} for h in (0, 1)]
    ids = ['', 'srv-0001', '서버', 'a/b', 'srv-' + 'x' * 60]
    for id, kind, name in itertools.product(ids, (0, 1), ['', 'API_KEY', 'X-Token', E, 'a/b']):
        cases.append({'p': 'K', 'id': t1(id), 'kind': kind, 'name': t1(name)})
    cases += [{'p': 'O', 'id': t1(id), 'part': p} for id in ids for p in range(3)]
    cases += [s_case('', [], []), s_case('s', [('A', 1)], []), s_case('s', [], [('H', 1)]), s_case('s', [('A', 0)], [('H', 0)]),
              s_case('s', [('A', 1), ('B', 0), ('C', 1)], [('H', 0), ('I', 1), ('J', 1)]), s_case('s', [('A', 1), ('A', 1)], [('A', 1)])]
    cases += [{'p': 'L', 'slug': t1(s)} for s in L_PINS]
    cases += [{'p': 'B', 'label': t1(s)} for s in B_PINS]
    cases += [{'p': 'B', 'label': recipe([('ab ', 20000)])}, {'p': 'N', 'name': recipe([('a', 70000)]), 'header': 1}]
    cases += v_pins()
    cases += [{'p': 'T', 'text': t1(s)} for s in T_PINS]
    cases.append({'p': 'T', 'text': recipe([('[mcp_servers.a]\n', 3000), ('[mcp_servers."b c"] # x\r\n', 3000)])})
    for _ in range(args.random):
        k = r.random()
        if k < 0.15:
            cases.append({'p': 'R', 'name': t1(r_name(r))})
        elif k < 0.3:
            cases.append({'p': 'N', 'name': t1(r_name(r)), 'header': r.randint(0, 1)})
        elif k < 0.38:
            cases.append(s_case(r.choice(['', 's', 'srv-0001']), r_fields(r), r_fields(r)))
        elif k < 0.48:
            cases.append({'p': 'L', 'slug': t1(r_slug(r))})
        elif k < 0.63:
            cases.append({'p': 'B', 'label': t1(r_label(r))})
        elif k < 0.78:
            cases.append(r_verdict(r))
        else:
            cases.append({'p': 'T', 'text': t1(r_config(r))})
    return cases


def recs(items):
    return '/'.join(f'{h}:{s}' for h, s in items) or '-'


def harness_line(cs):
    p = cs['p']
    t = [p]
    if p == 'R':
        t.append(cs['name'])
    elif p == 'K':
        t += [cs['id'], str(cs['kind']), cs['name']]
    elif p == 'O':
        t += [cs['id'], str(cs['part'])]
    elif p == 'S':
        t += [cs['id'], recs(cs['env']), recs(cs['headers'])]
    elif p == 'L':
        t.append(cs['slug'])
    elif p == 'N':
        t += [cs['name'], str(cs['header'])]
    elif p == 'B':
        t.append(cs['label'])
    elif p == 'V':
        # a rule fingerprint that is absent crosses as '' (the tool's fingerprint is 16 hex digits, never '')
        t += [cs['name'], str(cs['hasRule']), str(cs['rp']), cs['rfp'], cs['fp'], str(cs['dp']), str(cs['cw']),
              str(int(cs['ann'] in ANN_HAS)), str(int(cs['ann'] == 4))]
    elif p == 'T':
        t.append(cs['text'])
    return ' '.join(t)


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    mf = root.parent / 'pruv.json'
    mf.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return mf


GLUE_RUST = 'fn sol_b(v: &[bool]) -> Vec<bool> { v.to_vec() }'
GLUE_LLVM = 'fn sol_b(v: &[bool]) -> sol::pruv_owned::PruvOwned<bool> { sol::pruv_owned::PruvOwned::from_slice(v) }'
OUTIMPL = 'impl Text for sol::pruv_owned::PruvOwned<u8> { fn bytes(&self) -> &[u8] { self.as_slice() } }'


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'mcpcheck', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@SOLGLUE@', GLUE_LLVM if sol['ll'] else GLUE_RUST)
                       .replace('@OUTIMPL@', OUTIMPL if sol['ll'] else ''))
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


def kd_kind(cs, ts):
    """the KD row a case belongs to when lair.ts and spec.ts differ: T is KD-1, B KD-2, N KD-3 when the shown name ends
    in the lone high half (EF BF BD once encoded); anything else is unexplained"""
    if cs['p'] == 'T':
        return 'KD-1'
    if cs['p'] == 'B':
        return 'KD-2'
    if cs['p'] == 'N' and ts.endswith('efbfbd'):
        return 'KD-3'
    return '?'


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:
            kd.append(kd_kind(cs, ts))
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by, kinds, per = {}, {}, {}
        for lane, cs, _, _ in diffs:
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        for cs in cases:
            per[cs['p']] = per.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; KD judged by spec: '
              f'{len(kd)} {kinds}')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, str(cs)[:300], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs) or '?' in kinds
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('env_digit_first', '(k > 0 && c >= 48 && c <= 57)', '(c >= 48 && c <= 57)'),
    ('env_len', 'if len(name) == 0 || len(name) > 64 {', 'if len(name) == 0 || len(name) > 65 {'),
    ('header_len', 'if len(name) == 0 || len(name) > 128 {', 'if len(name) == 0 || len(name) > 127 {'),
    ('tchar_tick', ' c == 96 || c == 124', ' c == 124'),
    ('forbidden_accept', ' || eq_fold(name, "accept")', ''),
    ('eq_fold_lower', 'if lower(a[k]) != lit[k] {', 'if a[k] != lit[k] {'),
    ('key_env', 'out = string_push_str(move out, "/env/");', 'out = string_push_str(move out, "/evn/");'),
    ('oauth_part', '"client-secret"', '"client_secret"'),
    ('keys_env_flag', 'if vec_get::<bool>(env_secret, k) &&', 'if !vec_get::<bool>(env_secret, k) &&'),
    ('keys_header_kind', 'mcp_secret_key(server_id, 1, vec_get', 'mcp_secret_key(server_id, 0, vec_get'),
    ('slug_len', 'if len(slug) == 0 || len(slug) > 24 {', 'if len(slug) == 0 || len(slug) > 25 {'),
    ('slug_double', 'if slug[j] == 95 && slug[j - 1] == 95 {', 'if slug[j] == 95 && slug[j - 1] == 96 {'),
    ('slug_edge_end', 'if slug[0] == 95 || slug[len(slug) - 1] == 95 {', 'if slug[0] == 95 {'),
    ('slug_app', 'if string_eq(slug, "app") {', 'if string_eq(slug, "apq") {'),
    ('cut_limit', 'return cut_units(name, 40);', 'return cut_units(name, 41);'),
    ('cut_pair', 'if units + u > limit {', 'if units + u >= limit {'),
    ('astral', 'if c >= 240 {\n        u = 2;', 'if c >= 240 {\n        u = 1;'),
    ('cont_byte', 'if c < 128 || c >= 192 {', 'if c < 128 || c >= 128 {'),
    ('forbidden_code', 'if forbidden_header(name) {\n      return 2;', 'if forbidden_header(name) {\n      return 1;'),
    ('label_sep_23', 'if len(out) >= 23 {', 'if len(out) >= 24 {'),
    ('label_lower', 'let c: i64 = lower(label[k]);', 'let c: i64 = label[k];'),
    ('label_sep_byte', 'out = string_push_char(move out, 95);', 'out = string_push_char(move out, 45);'),
    ('label_check', 'if len(out) == 0 || slug_problem(out) != 0 {', 'if len(out) == 0 {'),
    ('verdict_hidden', 'if !allow && default_policy == DENY {', 'if default_policy == DENY {'),
    ('verdict_fp', 'if allow && string_eq(rule_fp, fp) {', 'if allow {'),
    ('verdict_ro', 'if confirm_writes && !(has_annotations && read_only_hint) {', 'if confirm_writes {'),
    ('verdict_default', 'return default_policy;', 'return ASK;'),
    ('changed', 'return has_rule && rule_policy == ALLOW && !string_eq(rule_fp, fp);',
     'return has_rule && rule_policy == ALLOW && string_eq(rule_fp, fp);'),
    ('space_cr', 'return c == 32 || (c >= 9 && c <= 13);', 'return c == 32 || (c >= 9 && c <= 12);'),
    ('name_dash', '|| c == 95 || c == 45;', '|| c == 95;'),
    ('prefix_len', 'k = k + 13;', 'k = k + 12;'),
    ('quote_empty', 'if j == hi || j == s {', 'if j == hi {'),
    ('sub_table', 'if k < hi && t[k] == 46 {', 'if k < hi && t[k] == 47 {'),
    ('comment_cr', 'if t[k] == 13 || (t[k] == 226', 'if (t[k] == 226'),
    ('comment_hash', 'if t[k] != 35 {', 'if t[k] != 36 {'),
    ('crlf_last', 'if end < n && hi > start && text[hi - 1] == 13 {', 'if hi > start && text[hi - 1] == 13 {'),
    ('dedupe', 'if !includes(names, subview(text, sp.s, sp.e)) {', 'if true {'),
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
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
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
        print(f'\nrs/{backend} perf (median ns per call over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<8} {n:<3} pruv {j['per_call_ns']:>14} hand {h['per_call_ns']:>14} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd_ = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd_)} in hand, '
          + ('same names in the same order' if pv == hd_ else f'DIFFER {pv} != {hd_}'))
    return pv != hd_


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
