"""LMAP-AU runner: generated cases (boundaries + random) judged by Node on the Lair source at b90b6c53, hand Rust and
Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; perf cells (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = 'b90b6c53'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--cells', default='65536:64,4194304:10000', help='perf cells <prompt bytes>:<servers> (M, L)')
ap.add_argument('--lair-copy', help='a folder holding the two src/ files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/mcpgate.rs'

# The exact source lines judged, per file, in order; each asserted once against the file at LAIR_COMMIT:
# mcp-mention.ts lines 6-12 (the mention grammar) and mcp-gateway.ts lines 12-67 (constants, GatewayReason,
# GatewayWhere, gatewayReason, pinnedServerIds, matchServer, onlyMatch) and 155-159 (firstLineOf). The types the
# gateway lines name (McpServerConfig, EngineId) sit in type positions only and are stripped. firstLineOf is not
# exported, so lair.ts appends one export line for it (EXPORTS).
MENTION = 'src/shared/mcp-mention.ts'
GATEWAY = 'src/backend/mcp-gateway.ts'
PIECES = [
    (MENTION, r'''export const MCP_MENTION_SCHEME = 'mcp';

/** 서버 번호 꼴(mcp-registry 저장 검사와 같은 `[A-Za-z0-9-]{8,64}`). */
export const MCP_MENTION_ID = '[A-Za-z0-9-]{8,64}';

/** 지정 하나의 정규식 원문. 1번 묶음은 이스케이프된 이름, 2번 묶음은 서버 번호다. 쓰는 쪽이 `new RegExp(MCP_MENTION_SOURCE, 'g')` 로 만든다. */
export const MCP_MENTION_SOURCE = `@\\[((?:\\\\[\\\\\\[\\]]|[^\\\\\\[\\]\\n])*)\\]\\(${MCP_MENTION_SCHEME}:(${MCP_MENTION_ID})\\)`;'''),
    (GATEWAY, r'''/** 관문 서버 목록·도구 설명에 싣는 후보 이름 수 한도(도구 설명 글). */
export const GATEWAY_NAME_LIMIT = 20;
/** 도구 목록 한 줄 설명 길이(첫 줄 기준). */
export const GATEWAY_DESCRIPTION_CHARS = 200;
/** 한 번의 도구 목록에 싣는 도구 수 한도. 넘으면 omitted 로 알리고 query 로 거르게 한다(이어 읽기는 만들지 않는다). */
export const GATEWAY_TOOL_LIMIT = 100;

/** 서버를 이 대화·엔진에서 못 쓰는 까닭(코드 값). */
export type GatewayReason = 'disabled' | 'engine-off' | 'chat-off' | 'out-of-scope' | 'not-found';

/** 관문이 서버를 쓸 수 있는지 볼 때 보는 대화·요청 쪽 값. */
export interface GatewayWhere {
  engine: Exclude<EngineId, 'agy'>;
  /** 이 대화에서 끈 서버 번호(session.mcpOff). */
  mcpOff: readonly string[];
  projectId: string | undefined;
}

/** 옛 mcpRelaysFor 의 후보 조건 그대로: enabled·엔진 칸·대화별 끄기·범위. 쓸 수 있으면 undefined, 아니면 까닭. 비밀 누락은 후보에 둔다(부를 때 알린다). */
export function gatewayReason(server: McpServerConfig | undefined, where: GatewayWhere): GatewayReason | undefined {
  if (!server) return 'not-found';
  if (!server.enabled) return 'disabled';
  if (!server.engines[where.engine]) return 'engine-off';
  if (where.mcpOff.includes(server.id)) return 'chat-off';
  if (server.scope.kind !== 'all' && !(where.projectId !== undefined && server.scope.projectId === where.projectId)) return 'out-of-scope';
  return undefined;
}

/** 사용자 글의 `@[이름](mcp:서버번호)` 지정에서 서버 번호를 글에 나온 순서로, 겹침 없이 읽는다. 관문이 불릴 때만 부른다. */
export function pinnedServerIds(prompt: string | undefined): string[] {
  if (!prompt) return [];
  const found: string[] = [];
  for (const match of prompt.matchAll(new RegExp(MCP_MENTION_SOURCE, 'g'))) {
    const id = match[2];
    if (id !== undefined && !found.includes(id)) found.push(id);
  }
  return found;
}

/**
 * 서버 지정 글(번호 또는 이름)로 후보 안에서 서버를 찾는다. 정확한 꼴(번호 → 이름 → slug → 대소문자 무시 이름)은 등록된 전체 목록에서 먼저 찾고,
 * 그 서버가 후보가 아니면(꺼짐·금지·범위 밖) 다른 서버로 바꾸지 않는다. 정확한 서버가 없을 때만 후보 중 이름 일부가 하나뿐인 서버를 고른다.
 */
export function matchServer<T extends Pick<McpServerConfig, 'id' | 'label' | 'slug'>>(reference: string, candidates: readonly T[], all: readonly Pick<McpServerConfig, 'id' | 'label' | 'slug'>[]): T | undefined {
  const lower = reference.toLowerCase();
  const exact = all.find(item => item.id === reference) ?? all.find(item => item.label === reference) ?? all.find(item => item.slug === reference)
    ?? all.find(item => item.label.toLowerCase() === lower);
  if (exact) return candidates.find(item => item.id === exact.id);
  return onlyMatch(candidates, item => item.label.toLowerCase().includes(lower));
}

/** 조건에 맞는 서버가 하나뿐일 때만 그 서버(모델이 이름 일부만 적은 경우, 둘 이상이면 고르지 않는다). */
function onlyMatch<T>(servers: readonly T[], test: (item: T) => boolean): T | undefined {
  const found = servers.filter(test);
  return found.length === 1 ? found[0] : undefined;
}'''),
    (GATEWAY, r'''/** 도구 설명의 첫 줄을 GATEWAY_DESCRIPTION_CHARS 자 안으로. */
function firstLineOf(description: string): string {
  const line = description.split(/\r?\n/).find(item => item.trim()) ?? '';
  return line.trim().slice(0, GATEWAY_DESCRIPTION_CHARS);
}'''),
]
EXPORTS = 'export { firstLineOf };'
# spec.ts: the port's rules. KD-1 `trim()` of the ASCII white space only (JS also trims NBSP, U+2028, BOM, U+3000,
# ...); KD-2 `toLowerCase()` of A-Z only (JS folds every cased letter); KD-3 a surrogate pair `slice` cuts is left out
# (JS keeps the lone high half).
ASCII_TRIM = r".replace(/^[\t\n\v\f\r ]+|[\t\n\v\f\r ]+$/g, '')"
ASCII_LOWER = '.replace(/[A-Z]+/g, m => m.toLowerCase())'
SPEC_EDITS = [
    ('const lower = reference.toLowerCase();', f'const lower = reference{ASCII_LOWER};'),
    ('item.label.toLowerCase() === lower', f'item.label{ASCII_LOWER} === lower'),
    ('item.label.toLowerCase().includes(lower)', f'item.label{ASCII_LOWER}.includes(lower)'),
    ('find(item => item.trim())', f'find(item => item{ASCII_TRIM})'),
    ('return line.trim().slice(0, GATEWAY_DESCRIPTION_CHARS);',
     f'return (s => /[\\uD800-\\uDBFF]$/.test(s) ? s.slice(0, -1) : s)(line{ASCII_TRIM}.slice(0, GATEWAY_DESCRIPTION_CHARS));'),
]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts (the judged lines as of LAIR_COMMIT + EXPORTS), spec.ts (lair.ts + SPEC_EDITS)"""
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
    s = '\n\n'.join(w for _, w in PIECES) + '\n\n' + EXPORTS + '\n'
    (dst / 'lair.ts').write_text(s)
    for old, new in SPEC_EDITS:
        assert s.count(old) == 1, old
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex()


def hd(s):
    return hx(s) or '-'


def recipe(chunks):
    """a text as (piece, count) chunks -> the case form `<hex>*<count>` joined by `,` (harness.rs text_of)"""
    chunks = [(p, k) for p, k in chunks if p and k]
    return ','.join(f'{hx(p)}*{k}' for p, k in chunks) or '-'


def m(name, id):
    return f'@[{name}](mcp:{id})'


ID8, ID9 = 'abcdefgh', 'srv-0001-x'
# pinnedServerIds prompts: the id length bounds 7/8/64/65, the id byte set, each escape and the bytes a name cannot
# hold, the scheme's case, gaps, adjacent and repeated mentions (first-seen order), a failed start inside another,
# non-ASCII names and text
P_PINS = [
    '', 'a', '@', '@[', m('', ID8), m('', ID8[:7]), m('a', 'A' * 64), m('a', 'A' * 65), m('a', '0' * 63),
    m('x', 'abc_defgh'), m('x', 'abc.defgh'), m('x', 'ABCDEFGH-'), m('x', '--------'), m('x', 'ab cdefgh'),
    m('a\\]b', ID8), m('a\\[b', ID8), m('a\\\\', ID8), m('a\\b', ID8), m('a\\', ID8), m('a\nb', ID8), m('a[b', ID8),
    m('a]b', ID8), '@[a\\]](mcp:abcdefgh)', '@[a](MCP:abcdefgh)', '@[a](Mcp:abcdefgh)', '@[a](ncp:abcdefgh)', '@[a](mCp:abcdefgh)', '@[a](mcP:abcdefgh)', '@[a](mcp;abcdefgh)', '@[a]{mcp:abcdefgh)', '@[a] (mcp:abcdefgh)', '@[a](mcp: abcdefgh)',
    '@ [a](mcp:abcdefgh)', '@[a](mcp:abcdefgh', '@[a](mcp:abcdefgh )', m('a', ID8) + m('b', ID9) + m('c', ID8),
    m('a', ID9) + ')' + m('b', ID8), '@' + m('a', ID8), '@[@[a](mcp:abcdefgh)', '@[x' + m('a', ID8),
    '@[a](mcp:' + m('b', ID8), m('서버 😀', ID8), '글 ' + m('Docs \\[beta\\]', ID9) + ' 그리고 ' + m('é', ID8) + '.',
    m('a', ID8) * 3, m('a', 'x' * 8) + '\n' + m('b', 'X' * 8), m('a\r\tb', ID8), m('\x00', ID8), m('a', ID8)[:-1],
    m('a', ID8) + m('a', ID8.upper()), '\\' + m('a', ID8), m('\\\\\\]', ID8), m('\\\\\\', ID8),
]
P_ALPHA = ['@[', '@', '[', ']', '](mcp:', '(mcp:', 'mcp:', ')', '\\', '\\]', '\\[', '\\\\', '\n', '\r', ' ', 'a', 'Z',
           '-', '_', '9', '가', '😀', 'é', '(', 'MCP:', 'Mcp:', 'mcP:']
ID_POOL = [ID8, ID9, 'X' * 8, 'Z' * 64, 'a-b-c-d-e', 'Srv12345', 'abcdefghi']


def r_id(r):
    if r.random() < 0.6:
        return r.choice(ID_POOL)
    n = r.choice([6, 7, 8, 9, 63, 64, 65, r.randint(1, 70)])
    return ''.join(r.choice('aZ09-' + ('_.' if r.random() < 0.1 else '')) for _ in range(n))


def r_prompt(r):
    parts = []
    for _ in range(r.randint(0, 12)):
        k = r.random()
        if k < 0.45:
            name = ''.join(r.choice(['a', 'Z', ' ', '\\]', '\\[', '\\\\', '서', '😀', '(', ')', '@']) for _ in range(r.randint(0, 5)))
            if r.random() < 0.15:
                name += r.choice(['\\', '\n', '[', ']', '\\a'])
            parts.append(m(name, r_id(r)))
        else:
            parts.append(''.join(r.choice(P_ALPHA) for _ in range(r.randint(1, 6))))
    return ''.join(parts)


# matchServer: servers by (id, label, slug); references hit each exact form, the folded label, a part of one label or
# of two, nothing, '' ('' is a part of every label); an exact server that is not a candidate; a candidate twice;
# non-ASCII case (KD-2: É/é, Σ/σ, İ/i̇, ß has no upper case)
def srv(id, label, slug):
    return [hx(id), hx(label), hx(slug)]


M_ALL = [('srv-docs-01', 'Docs', 'docs'), ('srv-git-002', 'GitHub', 'github'), ('srv-lin-003', 'Linear Tasks', 'linear'),
         ('srv-uni-004', 'Éclair Σ', 'eclair'), ('srv-ist-005', 'İstanbul', 'istanbul'), ('srv-str-006', 'Straße', 'strasse')]


def m_case(ref, cands, all_):
    return {'p': 'M', 'ref': hd(ref), 'cands': [[hx(i), hx(l)] for i, l, _ in cands], 'all': [srv(*s) for s in all_]}


def m_pins():
    out = []
    refs = ['srv-docs-01', 'Docs', 'docs', 'DOCS', 'GitHub', 'github', 'GITHUB', 'Git', 'git', 'hub', 'Tasks', 's', 'S',
            '', 'zzz', 'linear', 'Linear', 'éclair', 'ÉCLAIR Σ', 'éclair σ', 'clair', 'İstanbul', 'istanbul', 'i̇stanbul',
            'stan', 'STRASSE', 'straße', 'STRAßE', 'ß', 'srv-', 'SRV-DOCS-01']
    for ref in refs:
        out.append(m_case(ref, M_ALL, M_ALL))
        out.append(m_case(ref, M_ALL[1:4], M_ALL))
        out.append(m_case(ref, M_ALL[:1], []))
        out.append(m_case(ref, M_ALL, []))
    # same id twice in the candidates (the first wins), an id equal to another's label, a slug equal to a label
    tw = [('dup-id-0001', 'One', 'one'), ('dup-id-0001', 'Two', 'two'), ('lbl-0000003', 'dup-id-0001', 'three')]
    for ref in ('dup-id-0001', 'Two', 'two', 'TWO', 'three', 'o', 'w'):
        out.append(m_case(ref, tw, tw))
        out.append(m_case(ref, tw[::-1], tw))
    out += [m_case('', [], []), m_case('x', [], M_ALL), m_case('', M_ALL[:1], M_ALL[1:2]), m_case('', M_ALL[:2], [])]
    return out


M_LABELS = ['Docs', 'docs', 'DOCS', 'Git', 'GitHub', 'git hub', 'é', 'É', 'Σ', 'σ', 'İ', 'i', 'ß', 'SS', '', 'a', 'A b',
            'x-y', '서버']
M_IDS = ['srv-00000001', 'srv-00000002', 'srv-00000003', 'Docs', 'git', 'A', '']


def r_match(r):
    n = r.choice([0, 1, 2, 3, 4, 6, 9])
    all_ = [(r.choice(M_IDS + [f'srv-{k:08}']), r.choice(M_LABELS) + r.choice(['', '', ' x', 'Hub', 'É']),
             r.choice(['', 'docs', 'git', 'a', r.choice(M_LABELS)])) for k in range(n)]
    cands = [s for s in all_ if r.random() < 0.6]
    if r.random() < 0.2:
        cands.append((r.choice(M_IDS), r.choice(M_LABELS), ''))
    if cands and r.random() < 0.1:
        cands.insert(r.randrange(len(cands) + 1), r.choice(cands))
    r.shuffle(cands)
    pool = [x for s in all_ for x in s] + M_LABELS + ['', 'zz', 'G', 'h']
    ref = r.choice(pool)
    k = r.random()
    if k < 0.2 and ref:
        a = r.randrange(len(ref))
        ref = ref[a:r.randint(a + 1, len(ref))]
    elif k < 0.35:
        ref = ref.upper()
    elif k < 0.45:
        ref = ref.lower()
    return m_case(ref, cands, all_)


# gatewayReason: each reason alone, then the earlier one wins; projectId '' (a project) against undefined; the
# server's id in mcpOff among others or as '' ; every engine slot
def g_case(has=1, enabled=1, engines=None, id='srv-00000001', scope=0, sp='', engine=1, off=(), hp=0, project=''):
    engines = engines if engines is not None else [1] * 9
    return {'p': 'G', 'has': has, 'enabled': enabled, 'engines': engines, 'id': hd(id), 'scope': scope, 'sp': hd(sp),
            'engine': engine, 'off': [hx(o) for o in off], 'hasProject': hp, 'project': hd(project)}


def g_pins():
    out = [g_case(), g_case(has=0), g_case(has=0, enabled=0, engines=[0] * 9), g_case(enabled=0),
           g_case(enabled=0, engines=[0] * 9, off=['srv-00000001'], scope=1)]
    for e in range(9):
        out.append(g_case(engine=e, engines=[int(k != e) for k in range(9)]))
        out.append(g_case(engine=e, engines=[int(k == e) for k in range(9)]))
    for off in ([], ['srv-00000001'], ['x', 'srv-00000001'], ['srv-0000000'], ['SRV-00000001'], [''], ['', 'y']):
        out.append(g_case(off=off))
        out.append(g_case(off=off, id=''))
        out.append(g_case(off=off, scope=1))
    for sp, hp, project in (('', 0, ''), ('', 1, ''), ('p1', 1, 'p1'), ('p1', 1, 'p2'), ('p1', 0, ''), ('p1', 0, 'p1'),
                            ('P1', 1, 'p1'), ('프로젝트', 1, '프로젝트'), ('a', 1, 'a ')):
        for scope in (0, 1):
            out.append(g_case(scope=scope, sp=sp, hp=hp, project=project))
    return out


def r_gate(r):
    ids = ['srv-00000001', 'srv-00000002', '', 'x']
    id = r.choice(ids)
    return g_case(has=int(r.random() < 0.9), enabled=int(r.random() < 0.85),
                  engines=[int(r.random() < 0.8) for _ in range(9)], id=id, scope=r.randint(0, 1),
                  sp=r.choice(['', 'p1', 'p2']), engine=r.randrange(9),
                  off=[r.choice(ids) for _ in range(r.choice([0, 0, 1, 2, 3]))], hp=r.randint(0, 1),
                  project=r.choice(['', 'p1', 'p2']))


# firstLineOf: blank lines of each ASCII space and of the Unicode spaces (KD-1), CRLF, a lone CR, the 200-unit bound
# in ASCII, 2/3-byte chars and pairs (a 4-byte char is two units, a pair cut at 199/200 is KD-3)
E = '😀'
F_PINS = [
    [], [('\n', 1)], [('\r\n', 3)], [(' ', 5)], [('\t\x0b\x0c\r \n', 3)], [('  \n  x  ', 1)], [('\r\n\r\nabc\r\n', 1)],
    [('a\rb', 1)], [('\r', 1)], [('abc\r', 1)], [('\n', 2), ('z', 1)], [('x', 1), ('\n', 1)], [('a', 200)], [('a', 201)],
    [('a', 199)], [(' ', 3), ('a', 200), (' ', 3)], [('a', 199), (E, 1)], [('a', 198), (E, 1)], [('a', 198), (E, 2)],
    [(E, 100)], [(E, 101)], [('a', 1), (E, 100)], [('가', 200)], [('가', 201)], [('é', 250)], [('\U0010ffff', 150)],
    [(' ', 1)], [(' ', 1), ('\n', 1), ('ok', 1)], [('　x　', 1)], [(' ', 1), ('\n', 1), ('b', 1)],
    [('﻿hi', 1)], [('​zw', 1)], [('\x85', 1), ('\n', 1), ('n', 1)], [('\x1c', 1)], [('\x00', 1)],
    [('line one\nline two', 1)], [('   \n\t\n', 1), ('a', 300), ('\nb', 1)], [('a', 199), (' ', 1), (E, 1)],
    [(' ', 1), ('a', 199), (E, 1)], [('a', 197), ('　', 1), (E, 1)],
]
F_ALPHA = ['a', 'Z', ' ', '\t', '\n', '\r', '\r\n', '\x0b', '\x0c', ' ', '　', ' ', '﻿', 'é', '가', E,
           '\U0010ffff', 'abc', '.', '\x00', '​']


def r_desc(r):
    chunks = []
    lines = r.choice([1, 1, 2, 3, 5])
    for _ in range(lines):
        if r.random() < 0.4:
            chunks.append((r.choice([' ', '\t', ' ', '　', '\r', '']), r.randint(0, 3)))
        else:
            target = r.choice([r.randint(0, 20), r.randint(190, 210), r.randint(0, 400)])
            units = 0
            while units < target:
                p = r.choice(F_ALPHA)
                u = len(p.encode('utf-16-le')) // 2
                k = r.randint(1, max(1, min(r.choice([1, 3, 50]), (target - units) // u + 1)))
                chunks.append((p, k))
                units += u * k
        chunks.append((r.choice(['\n', '\r\n', '\n']), 1))
    if r.random() < 0.5:
        chunks.pop()
    return chunks


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'C'}]
    cases += [{'p': 'P', 'prompt': recipe([(s, 1)])} for s in P_PINS]
    cases += m_pins()
    cases += g_pins()
    cases += [{'p': 'F', 'text': recipe(ch)} for ch in F_PINS]
    for _ in range(args.random):
        k = r.random()
        if k < 0.35:
            cases.append({'p': 'P', 'prompt': recipe([(r_prompt(r), 1)])})
        elif k < 0.65:
            cases.append(r_match(r))
        elif k < 0.8:
            cases.append(r_gate(r))
        else:
            cases.append({'p': 'F', 'text': recipe(r_desc(r))})
    return cases


def recs(items):
    return '/'.join(':'.join(f) for f in items) or '-'


def harness_line(cs):
    p = cs['p']
    t = [p]
    if p == 'P':
        t.append(cs['prompt'])
    elif p == 'M':
        t += [cs['ref'], recs(cs['cands']), recs(cs['all'])]
    elif p == 'G':
        t += [str(cs['has']), str(cs['enabled']), ''.join(str(x) for x in cs['engines']), cs['id'], str(cs['scope']),
              cs['sp'], str(cs['engine']), '/'.join('x' + o for o in cs['off']) or '-', str(cs['hasProject']), cs['project']]
    elif p == 'F':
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
        extra, err = g.build_llvm_objects(sol['ll'], 'mcpgate', str(out))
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
    """the KD row a case belongs to when lair.ts and spec.ts differ: M is KD-2, F KD-3 when the TS line ends in the
    lone high half (EF BF BD once encoded), else KD-1; anything else is unexplained"""
    if cs['p'] == 'M':
        return 'KD-2'
    if cs['p'] == 'F':
        return 'KD-3' if ts.endswith('efbfbd') else 'KD-1'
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
    ('name_limit', 'ensures result == 20\n{\n  return 20;', 'ensures result == 20\n{\n  return 21;'),
    ('reason_off_id', 'if includes(mcp_off, id) {', 'if includes(mcp_off, project) {'),
    ('scope_has', '!(has_project && string_eq(scope_project, project))', '!(string_eq(scope_project, project))'),
    ('scope_eq', '!(has_project && string_eq(scope_project, project))', '!(has_project && string_eq(scope_project, id))'),
    ('includes_eq', '    if string_eq(vec_get::<String>(list, k), s) {\n      return true;',
     '    if len(vec_get::<String>(list, k)) == len(s) {\n      return true;'),
    ('id_dash', 'return (b >= 65 && b <= 90) || (b >= 97 && b <= 122) || (b >= 48 && b <= 57) || b == 45;',
     'return (b >= 65 && b <= 90) || (b >= 97 && b <= 122) || (b >= 48 && b <= 57) || b == 95;'),
    ('esc_open', 'p[k + 1] == 92 || p[k + 1] == 91 || p[k + 1] == 93', 'p[k + 1] == 92 || p[k + 1] == 93'),
    ('esc_any', 'if k + 1 < len(p) && (p[k + 1] == 92', 'if k + 1 < len(p) && (true || p[k + 1] == 92'),
    ('name_nl', '} else if b == 91 || b == 10 {', '} else if b == 91 {'),
    ('id_min', 'if k - i >= 8 && k < len(p)', 'if k - i >= 7 && k < len(p)'),
    ('id_max', 'while k < len(p) && k - i < 64 &&', 'while k < len(p) && k - i < 65 &&'),
    ('restart', 'i = j + 1;\n            continue;', 'i = j + 2;\n            continue;'),
    ('dedupe', 'if !includes(found, subview(prompt, e + 6, j)) {', 'if true {'),
    ('scheme_m', '&& prompt[e + 2] == 109', '&& prompt[e + 2] >= 77'),
    ('exact_id', 'let mut exact: i64 = find_eq(all_ids, reference);', 'let mut exact: i64 = find_eq(all_labels, reference);'),
    ('exact_slug', 'exact = find_eq(all_slugs, reference);', 'exact = find_eq(all_ids, reference);'),
    ('exact_fold', 'exact = find_fold(all_labels, reference);', 'exact = find_eq(all_labels, reference);'),
    ('cand_map', 'return find_eq(cand_ids, vec_get::<String>(all_ids, exact));', 'return find_eq(cand_ids, reference);'),
    ('contains_fold', 'lower(t[i + j]) == lower(pat[j])', 't[i + j] == lower(pat[j])'),
    ('eq_fold', 'if lower(a[k]) != lower(b[k]) {', 'if a[k] != b[k] {'),
    ('only_first', '      if found >= 0 {\n        return -1;\n      }\n      found = k;',
     '      if found >= 0 {\n        return -1;\n      }\n      found = 0;'),
    ('trim_lo', 'while lo < hi && is_space(description[lo])', 'while lo < hi && description[lo] == 32'),
    ('space_cr', 'return b == 32 || (b >= 9 && b <= 13);', 'return b == 32 || (b >= 9 && b <= 12);'),
    ('blank_line', 'if end == n {\n      return string_new();', 'if end <= n {\n      return string_new();'),
    ('astral', 'if c >= 240 {\n        u = 2;', 'if c >= 240 {\n        u = 1;'),
    ('cont_byte', 'if c < 128 || c >= 192 {', 'if c < 128 || c >= 128 {'),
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
            nbytes, servers = cell.split(':')
            p = subprocess.run([str(exe), 'perf', str(args.rounds), nbytes, servers], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns per call over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<7} {n:<16} pruv {j['per_call_ns']:>14} hand {h['per_call_ns']:>14} "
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
