// LMAP-XG judge: Lair src/remote/phone-shapes.ts at dc75b4738, `turnOf` lines 1033-1049 and 1069-1072 run as function bodies (exact line cuts), with
// `cut`, `firstLine`, `put`, `putI18n`, ROW_STATUS, the attachment / steer / activity shapers and `scrub` from the same file, `isWireText` (wire.ts)
// and `nativeAgentsOf` / `chatRefsOf` (phone-chat-more.ts). Host: `displayText(turnDisplay(..))` is the packet's reply, `asyncReplyDisplay` the
// packet's display texts, costUsd travels as its JSON.stringify text. Output rows: spec<TAB>lair<TAB>packet; spec is head JSON, a newline, more JSON.
// KD-TN1: a cut inside a surrogate pair (the spec lane is well-formed text). KD-XG1: a stored usage / report / startChoice object whose key order is
// not the declared one (the spec lane writes the declared order).
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join as pathJoin } from 'node:path';
import { parseArgs } from 'node:util';

const {values, positionals: [source]} = parseArgs({
  allowPositionals: true,
  options: {seed: {type: 'string', default: '1'}, random: {type: 'string', default: '3000'}, 'print-cuts': {type: 'boolean'}},
});
const PS = 'src/remote/phone-shapes.ts', WT = 'src/shared/i18n/wire.ts', PM = 'src/remote/phone-chat-more.ts', PIN = 'dc75b4738';
const SHA = {
  [PS]: '4df598f679db5901cfeb8adbb99be446febc92a0f2f29288a903771149c64c59',
  [WT]: '22c11805f4389ccf19c39683332e55212c1fd8f6bee85bdce210b4204ba2a3ad',
  [PM]: '04d7ccd4c95bc62d8306281b1144a955f74863e76052245e392ac5b0553887ba',
};
const read = path => source
  ? readFileSync(pathJoin(source, path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || pathJoin(homedir(), 'Projects/lair'), 'show', `${PIN}:${path}`],
    {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 1 << 26});
const texts = Object.fromEntries([PS, WT, PM].map(f => [f, read(f)]));
for (const [f, text] of Object.entries(texts)) {
  const sha = createHash('sha256').update(text).digest('hex');
  if (sha !== SHA[f]) throw new Error(`${f} sha256 ${sha} is not the pinned ${SHA[f]}`);
}
const files = Object.fromEntries(Object.entries(texts).map(([f, t]) => [f, t.split('\n')]));
const cut = (f, a, b = a) => files[f].slice(a - 1, b).join('\n');
const expect = (f, n, text) => { if (!files[f][n - 1].includes(text)) throw new Error(`${f}:${n} is not ${text}`); };
expect(PS, 37, 'const cut = (text: string, max = 200)'); expect(PS, 39, 'export function firstLine('); expect(PS, 42, '}');
expect(PS, 44, 'function put(target: Json, key: string, value: unknown): void {'); expect(PS, 46, '}');
expect(PS, 49, 'export function putI18n('); expect(PS, 52, '}');
expect(PS, 64, 'const ROW_STATUS:'); expect(PS, 67, '};');
expect(PS, 163, 'const ACTIVITY_KIND: Record<string, string> = {'); expect(PS, 166, '};');
expect(PS, 244, 'export function attachmentOf(item: Attachment): Json {'); expect(PS, 250, '}');
expect(PS, 616, 'const STEER_DELIVERY_STATE: Record<Steer'); expect(PS, 617, "unknown: '전달 여부 확인 못 함' };");
expect(PS, 619, 'export function steerOf(item: Steer): Json {'); expect(PS, 624, '}');
expect(PS, 626, 'function steerBaseOf(item: Steer): Json {'); expect(PS, 637, '}');
expect(PS, 640, 'function putDetailItems(target: Json, item: Activity): void {'); expect(PS, 653, '}');
expect(PS, 655, 'export function activityOf(item: Activity): Json {'); expect(PS, 665, '}');
expect(PS, 1032, 'export function turnOf('); expect(PS, 1033, 'const status = ROW_STATUS'); expect(PS, 1049, 'if (turn.report) out.report');
expect(PS, 1069, 'if (turn.nativeAgents?.length)'); expect(PS, 1072, 'if (turn.chatRefs?.length)');
expect(PS, 1185, 'const PATH_START = ');
expect(PS, 1187, 'export function scrubWireArgs('); expect(PS, 1189, '}');
expect(PS, 1191, 'export function scrub(text: string): string {'); expect(PS, 1213, '}');
expect(WT, 39, 'export function isWireText(value: unknown): value is WireText {'); expect(WT, 46, '}');
expect(PM, 20, 'function put('); expect(PM, 22, '}');
expect(PM, 100, 'export function nativeAgentsOf('); expect(PM, 110, '}');
expect(PM, 124, 'export function chatRefsOf('); expect(PM, 133, '}');
const CODE = [[PS, 37, 37], [PS, 39, 42], [PS, 44, 46], [PS, 49, 52], [PS, 64, 67], [PS, 163, 166], [PS, 244, 250], [PS, 616, 617], [PS, 619, 624],
  [PS, 626, 637], [PS, 640, 653], [PS, 655, 665], [PS, 1185, 1185], [PS, 1187, 1189], [PS, 1191, 1213], [WT, 39, 46]];
const CHAT = [[PM, 20, 22], [PM, 100, 110], [PM, 124, 133]];
const CUTS = [...CODE, ...CHAT, [PS, 1033, 1049], [PS, 1069, 1072]];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([f, a, b]) => [f, cut(f, a, b)])));
  process.exit(0);
}
const join = cuts => cuts.map(([f, a, b]) => cut(f, a, b)).join('\n').replace(/^export /gm, '');
const CHATFNS = new Function(`${stripTypeScriptTypes(join(CHAT))}\nreturn {nativeAgentsOf, chatRefsOf};`)();
// The host's answers for the turn being shaped.
let DISPLAYS = new Map(), REPLY = '';
const body = `const STREAMING = new Set(['running']);
function turnHead(turn: any) {\n${cut(PS, 1033, 1049)}\nreturn out;\n}
function turnMore(turn: any) {\nconst out: any = {};\n${cut(PS, 1069, 1072)}\nreturn out;\n}`;
const LAIR = new Function('asyncReplyDisplay', 'displayText', 'turnDisplay', 'nativeAgentsOf', 'chatRefsOf',
  `${stripTypeScriptTypes(`${join(CODE)}\n${body}`)}\nreturn {turnHead, turnMore};`)(
  text => { if (!DISPLAYS.has(text)) throw new Error('no display for ' + JSON.stringify(text)); return DISPLAYS.get(text); },
  () => REPLY, turn => turn, CHATFNS.nativeAgentsOf, CHATFNS.chatRefsOf);
const wf = v => typeof v === 'string' ? v.toWellFormed()
  : Array.isArray(v) ? v.map(wf)
  : v && typeof v === 'object' ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, wf(x)])) : v;

// ---- packet tokens ----
const T = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const B = v => (v ? '1' : '0');
const OT = v => (v === undefined || v === null ? '-' : T(v));
const OI = v => (v === undefined || v === null ? '-' : String(v));
const OB = v => (v === undefined || v === null ? '-' : B(v));
// The host's isWireText typeof reads; the rest is Pruv's.
function wireTok(v) {
  if (!v || typeof v !== 'object' || Array.isArray(v)) return '-';
  const {key, args} = v;
  if (typeof key !== 'string') return '-';
  if (args === undefined) return `W ${T(key)} 0 0`;
  if (!args || typeof args !== 'object' || Array.isArray(args)) return '-';
  const entries = Object.entries(args).map(([name, x]) =>
    `${T(name)} ${typeof x === 'string' ? 'S ' + T(x) : typeof x === 'number' ? 'N ' + T(String(x)) : 'O'}`);
  return `W ${T(key)} 1 ${entries.length}${entries.map(e => ' ' + e).join('')}`;
}
const MODE = {reference: 'r', copy: 'c'}, SCENE = {start: 's', change: 'c', interval: 'i', end: 'e'};
const attTok = a => [T(a.id), T(a.name), T(a.path), String(a.size), MODE[a.mode], T(a.createdAt),
  a.scene ? `S ${T(a.scene.clipId)} ${a.scene.ms} ${SCENE[a.scene.kind]} ${a.scene.durationMs}` : '-', OI(a.durationMs)].join(' ');
const SSTATUS = {sending: 's', accepted: 'a', delivered: 'd', unknown: 'u'};
const steerTok = (s, display) => [T(s.id), T(s.text), T(s.createdAt), SSTATUS[s.status], T(display), B(s.cancelled),
  String(s.delivery?.length ?? 0), ...(s.delivery ?? []).map(T), String(s.attachments?.length ?? 0), ...(s.attachments ?? []).map(attTok)].join(' ');
const KINDS = ['note', 'reasoning', 'plan', 'command', 'file-change', 'tool', 'web-search', 'image', 'agent', 'notice'];
const ASTATUS = {running: 'r', completed: 'c', failed: 'f', declined: 'd'}, ACTION = {read: 'r', search: 's', list: 'l'};
// putDetailItems' typeof reads (host): only entries with a string raw, a label only when it is a string.
const itemsTok = items => {
  const kept = Array.isArray(items) ? items.filter(e => e && typeof e.raw === 'string') : [];
  return [String(kept.length), ...kept.map(e => `${T(e.raw)} ${wireTok(e.text)} ${typeof e.label === 'string' ? T(e.label) : '-'}`)].join(' ');
};
const activityTok = a => [T(a.id), String(KINDS.indexOf(a.kind)), ASTATUS[a.status], T(a.title), T(a.startedAt), a.action ? ACTION[a.action] : '-',
  OT(a.detail), OB(a.truncated), OI(a.exitCode), OI(a.durationMs), a.diffStat ? `D ${a.diffStat.added} ${a.diffStat.removed}` : '-', OT(a.completedAt),
  OB(a.searchExempt), OB(a.titleCut), OB(a.progressOnly), OT(a.imagePath), OT(a.shellDelegation), OT(a.sessionId), wireTok(a.titleI18n),
  wireTok(a.detailI18n), itemsTok(a.detailItemsI18n)].join(' ');
const ON = v => (v === undefined || v === null ? '-' : String(v));
const NAT = ['parentThreadId', 'callId', 'path', 'task', 'requestedModel', 'requestedEffort', 'model', 'configuredModel', 'configuredEffort', 'error', 'completedAt'];
const agentTok = a => [T(a.id), a.state, T(a.startedAt), ...NAT.map(k => OT(a[k])), a.hasResult === undefined ? '-' : B(a.hasResult), B(a.result), B(a.resultTruncated)].join(' ');
const refTok = r => [T(r.id), T(r.title), T(r.readAt), OT(r.excerpt), ON(r.chars), B(r.trimmed), r.missing ?? '-'].join(' ');
const ASTATES = ['starting', 'running', 'completed', 'failed', 'interrupted', 'closed', 'unconfirmed'];
const MISSING = ['not-found', 'temporary', 'self', 'over-limit', 'no-room'];

// ---- random inputs (xorshift, seeded) ----
let st = BigInt(Number(values.seed) * 2654435761 + 1) & 0xffffffffffffffffn;
const rnd = () => { st ^= (st << 13n) & 0xffffffffffffffffn; st ^= st >> 7n; st ^= (st << 17n) & 0xffffffffffffffffn; return Number(st % 1000003n) / 1000003; };
const int = n => Math.floor(rnd() * n);
const pick = list => list[int(list.length)];
// Path / address starts (scrub), markdown marks and bold (firstLine), white space, escapes and multi-byte text.
const CH = ['a', 'Z', '1', ' ', '\n', '\t', '"', "'", '(', ')', ':', '=', '[', ',', '/', '\\', '~', '.', '-', '+', '#', '*', '**', '>', '1.',
  'C:', 'c:\\', '\\\\', '~/', 'https://', '/x', '/ ', '가', '😀', 'é', '\u0000', '\u001f', '\u2028', '\u00a0', '\u3000', '\ufeff'];
const word = n => { let s = ''; for (let i = 0; i < n; i++) s += pick(CH); return s; };
const SCRUB = ['', 'plain', '/abs/path', '파일 /Users/me/a b.txt 를 못 씀', 'open "C:\\Users\\me\\x.txt" failed', "copy ('/tmp/a (1)/b') 실패",
  'see https://example.com/x then retry', 'x:/y', 'a/b 읽기/쓰기', '(~/x) and (/y)', 'at \\\\srv\\share\\f', 'k=/v,[/w]', "'/a' \"/b\" (/c)",
  '((/a)(b))', '(/a', '"/a', 'ftp://h/p', 'a /'];
const LINES = ['', '\n\n', '  # 제목 **굵게**\n둘째', '- 항목', '> 인용', '12. 번호', '####### 일곱', '**', '\u3000\ufeff a', '😀'.repeat(100),
  'a'.repeat(179) + '😀', 'a'.repeat(148) + '😀😀', 'b'.repeat(200)];
const text = () => pick([...SCRUB, ...LINES, word(int(8)), word(int(40)), word(int(220))]);
const optText = () => (rnd() < 0.4 ? pick([undefined, null]) : text());
const smallInt = () => pick([0, 1, -1, 42, 1500, 9007199254740991, -9007199254740991]);
const count = () => pick([0, 1, 7, 42, 1500, 9007199254740991]);
const ts = () => pick(['2026-12-09T03:04:05.000Z', '', 't😀']);
const WIRE_KEYS = ['activity.title', 'k', '', 'a'.repeat(200), 'a'.repeat(201), '😀'.repeat(100), '😀'.repeat(101)];
const ARG_VALUES = ['s', '', '😀"\\', '/Users/me/x', 'open (/a/b) 실패', 'C:\\x', 0, -0, 1.5, 1e21, 1e-7, NaN, Infinity, -Infinity, null, true, {}, [], undefined];
const wireValue = () => {
  const r = rnd();
  if (r < 0.3) return undefined;
  if (r < 0.36) return pick([null, 'k', 3, ['k'], {args: {}}, {key: 5}, {key: 'k', args: null}, {key: 'k', args: ['x']}, {key: 'k', args: 'x'}]);
  const v = {key: pick(WIRE_KEYS)};
  if (rnd() < 0.65) {
    const args = {};
    for (let i = 0, n = int(4); i < n; i++) args[pick(['n', 'path', '2', '0', 'b"', '😀', 'x' + i])] = pick(ARG_VALUES);
    v.args = args;
  }
  if (rnd() < 0.1) v.extra = 'dropped';
  return v;
};
const optSet = (o, k, v) => { if (v !== undefined) o[k] = v; };
const scene = () => ({clipId: pick(['c1', '', '😀']), ms: smallInt(), kind: pick(Object.keys(SCENE)), durationMs: smallInt()});
const attachment = () => {
  const a = {id: pick(['a1', '', 'att-😀']), name: pick(['x.png', '', 'n"\\\n']), path: pick(['/tmp/x.png', '', 'C:\\p']), size: smallInt(),
    mode: pick(Object.keys(MODE)), createdAt: pick(['2026-12-09T00:00:00Z', ''])};
  if (rnd() < 0.4) a.scene = scene();
  if (rnd() < 0.4) a.durationMs = pick([smallInt(), null]);
  return a;
};
const steer = () => {
  const s = {id: pick(['s1', '', 'st-😀"']), text: text(), createdAt: ts(), status: pick(Object.keys(SSTATUS))};
  if (rnd() < 0.35) s.delivery = Array.from({length: int(4)}, () => pick(['d1', '', 'del-😀', 'x"\\']));
  if (rnd() < 0.4) s.attachments = Array.from({length: int(3)}, attachment);
  if (rnd() < 0.3) s.cancelled = true;
  return s;
};
const detailItem = () => {
  const r = rnd();
  if (r < 0.08) return pick([null, 'raw', 3, {}, {raw: 5}, {raw: null, label: 'l'}]);
  const e = {raw: text()};
  if (rnd() < 0.5) e.text = wireValue();
  if (rnd() < 0.5) e.label = pick(['앞말', '', '/a/b', 5, null, 'l"']);
  return e;
};
const activity = () => {
  const a = {id: pick(['a1', '', 'act-😀']), kind: pick(KINDS), status: pick(Object.keys(ASTATUS)), title: text(), startedAt: ts()};
  if (rnd() < 0.4) a.action = pick([...Object.keys(ACTION), null]);
  optSet(a, 'detail', rnd() < 0.5 ? undefined : optText());
  for (const k of ['truncated', 'searchExempt', 'titleCut', 'progressOnly']) if (rnd() < 0.3) a[k] = pick([true, false, null]);
  for (const k of ['exitCode', 'durationMs']) if (rnd() < 0.4) a[k] = pick([smallInt(), null]);
  if (rnd() < 0.35) a.diffStat = rnd() < 0.1 ? null : {added: count(), removed: count()};
  for (const k of ['completedAt', 'imagePath', 'shellDelegation', 'sessionId']) optSet(a, k, rnd() < 0.6 ? undefined : pick([ts(), optText()]));
  if (rnd() < 0.35) a.titleI18n = wireValue();
  if (rnd() < 0.35) a.detailI18n = wireValue();
  const r = rnd();
  if (r < 0.4) a.detailItemsI18n = Array.from({length: int(4)}, detailItem);
  else if (r < 0.45) a.detailItemsI18n = pick([null, 'x', {raw: 'r'}, 3]);
  return a;
};
const agent = o => { const a = {id: 'a1', state: 'running', startedAt: '2026-12-10T00:00:00.000Z'}; for (const [k, v] of Object.entries(o)) if (v !== undefined) a[k] = v; return a; };
const randomAgent = () => {
  const o = {id: pick(['a1', '', text()]), state: pick(ASTATES), startedAt: pick(['2026-12-10T00:00:00.000Z', '', text()]),
    hasResult: pick([undefined, undefined, true, false]), result: pick([undefined, '', 'r', 'x'.repeat(5)]), resultTruncated: pick([undefined, true, false])};
  for (const k of NAT) o[k] = optText(0.6);
  return agent(o);
};
const ref = o => { const r = {id: 'r1', title: 't', readAt: '2026-12-10T00:00:00.000Z'}; for (const [k, v] of Object.entries(o)) if (v !== undefined) r[k] = v; return r; };
const randomRef = () => ref({id: pick(['r1', '', text()]), title: text(), readAt: pick(['2026-12-10T00:00:00.000Z', '', text()]), excerpt: optText(0.5),
  chars: pick([undefined, 0, 5, 20000, 9007199254740991]), trimmed: pick([undefined, true]), missing: pick([undefined, ...MISSING])});

const STATUSES = ['running', 'waiting-approval', 'stopping', 'completed', 'failed', 'interrupted', 'unknown'];
const FAILURES = ['usage-limit', 'context-window', 'retry-later', 'auth', 'policy', 'sandbox', 'other'];
const CKINDS = ['added', 'deleted', 'renamed', 'modified'];
const SREASONS = ['limit', 'model-limit', 'no-model'];
const list = (xs, f) => [String(xs?.length ?? 0), ...(xs ?? []).map(f)].join(' ');
const has = v => B(v !== undefined);
const accountTok = a => (a ? `A ${OT(a.id)} ${OT(a.name)}` : '-');
const choiceTok = c => (!c ? '-' : ['C', T(c.engine), OT(c.toEngine), OT(c.toModel), accountTok(c.fromAccount), accountTok(c.toAccount),
  SREASONS.indexOf(c.reason), B(c.credit), OT(c.scope), B(c.allBlocked), OT(c.resetAt)].join(' '));
const usageTok = u => (!u ? '-' : `U ${u.inputTokens} ${OI(u.cachedInputTokens)} ${u.outputTokens} ${OI(u.cacheWriteTokens)}`);
const headTok = (t, displays, reply) => [T(t.id), T(t.prompt), T(displays.get(t.prompt)), T(t.createdAt), T(reply), T(t.progress ?? ''),
  wireTok(t.progressI18n), STATUSES.indexOf(t.status), usageTok(t.usage), OT(t.error),
  list(t.attachments, attTok), list(t.merged, m => `${T(m.id)} ${T(m.text)} ${T(m.createdAt)}`),
  list(t.steers, s => steerTok(s, displays.get(s.text))), list(t.activity, activityTok),
  OI(t.activityDropped), OT(t.completedAt), t.failure ? FAILURES.indexOf(t.failure) : '-', OI(t.changesDropped),
  t.costUsd === undefined || t.costUsd === null ? '-' : T(JSON.stringify(t.costUsd)), t.dispatch ? t.dispatch[0] === 'p' ? 'p' : 's' : '-',
  B(t.interruption), OT(t.unknownResolvedAt), OT(t.persistenceError),
  has(t.changes), list(t.changes, c => `${T(c.path)} ${CKINDS.indexOf(c.kind)} ${c.added} ${c.removed}`),
  has(t.resultFiles), list(t.resultFiles, f => `${T(f.path)} ${f.source === 'changed' ? 'c' : 'm'}`),
  has(t.suggestions), list(t.suggestions, T), has(t.report),
  has(t.report?.verified), list(t.report?.verified, T), has(t.report?.unverified), list(t.report?.unverified, T),
  has(t.report?.remaining), list(t.report?.remaining, T),
  list(t.nativeAgents, agentTok), OT(t.continuation), choiceTok(t.startChoice), list(t.chatRefs, refTok)].join(' ');

// The declared key order of the three stored objects that Lair spreads / copies whole.
const ordered = (o, keys) => Object.fromEntries(keys.filter(k => o[k] !== undefined).map(k => [k, o[k]]));
const declared = t => {
  const d = {...t};
  if (t.usage) d.usage = ordered(t.usage, ['inputTokens', 'cachedInputTokens', 'outputTokens', 'cacheWriteTokens']);
  if (t.report) d.report = ordered(t.report, ['verified', 'unverified', 'remaining']);
  if (t.startChoice) {
    const c = ordered(t.startChoice, ['engine', 'toEngine', 'toModel', 'fromAccount', 'toAccount', 'reason', 'credit', 'scope', 'allBlocked', 'resetAt']);
    for (const k of ['fromAccount', 'toAccount']) if (c[k]) c[k] = ordered(c[k], ['id', 'name']);
    d.startChoice = c;
  }
  return d;
};
function turnCase(group, t, opts = {}) {
  const displays = new Map();
  const show = x => { if (!displays.has(x)) displays.set(x, opts.display ? opts.display(x) : x); };
  show(t.prompt);
  for (const s of t.steers ?? []) show(s.text);
  DISPLAYS = displays;
  REPLY = opts.reply ?? t.reply ?? '';
  const run = x => [LAIR.turnHead(x), LAIR.turnMore(x)];
  const raw = run(t), ord = run(declared(t));
  const text = v => v.map(x => JSON.stringify(x)).join('\n');
  const lair = text(raw), spec = text(ord.map(wf));
  const tags = [];
  if (text(ord) !== lair) tags.push('KD-XG1');
  if (spec !== text(ord)) tags.push('KD-TN1');
  return {spec, lair, tag: tags.join(',') || '-', packet: `${group} ${headTok(t, displays, REPLY)}`};
}

// ---- random turns ----
const strs = (n = 4) => Array.from({length: int(n)}, text);
const many = (f, p = 0.35, n = 4) => (rnd() < p ? Array.from({length: int(n)}, f) : undefined);
const account = () => { const a = {}; if (rnd() < 0.6) a.id = pick(['', 'acc-1', text()]); if (rnd() < 0.6) a.name = text(); return a; };
const startChoice = () => {
  const c = {engine: pick(['codex', 'claude', ''])};
  if (rnd() < 0.5) c.toEngine = pick(['claude', 'agy']);
  if (rnd() < 0.5) c.toModel = text();
  if (rnd() < 0.5) c.fromAccount = account();
  if (rnd() < 0.5) c.toAccount = account();
  c.reason = pick(SREASONS);
  if (rnd() < 0.3) c.credit = true;
  if (rnd() < 0.4) c.scope = text();
  if (rnd() < 0.3) c.allBlocked = true;
  if (rnd() < 0.4) c.resetAt = ts();
  return c;
};
const shuffled = o => Object.fromEntries(Object.entries(o).reverse());
const usage = () => {
  const u = {inputTokens: count(), cachedInputTokens: pick([null, count()]), outputTokens: count()};
  if (rnd() < 0.4) u.cacheWriteTokens = count();
  return rnd() < 0.04 ? shuffled(u) : u;
};
const report = () => {
  const r = {};
  for (const k of ['verified', 'unverified', 'remaining']) if (rnd() < 0.55) r[k] = strs();
  return rnd() < 0.04 ? shuffled(r) : r;
};
const randomTurn = () => {
  const t = {id: pick(['t1', '', 'turn-😀"', text()]), prompt: text(), createdAt: ts(), reply: text(), status: pick(STATUSES), usage: rnd() < 0.4 ? null : usage()};
  if (rnd() < 0.6) t.progress = text();
  if (rnd() < 0.3) { const w = wireValue(); if (w !== undefined) t.progressI18n = w; }
  const set = (k, v, p = 0.35) => { if (rnd() < p) t[k] = v(); };
  set('error', () => pick([text(), '', '# **실패**\n둘째 줄']), t.status === 'failed' ? 0.8 : 0.25);
  const put = (k, v) => { if (v !== undefined) t[k] = v; };
  put('attachments', many(attachment, 0.25, 3));
  put('merged', many(() => ({id: pick(['m1', '']), text: text(), createdAt: ts(), attachmentIds: ['dropped']}), 0.25, 3));
  put('steers', many(steer, 0.3, 3));
  put('activity', many(activity, 0.3, 3));
  set('activityDropped', count);
  set('completedAt', ts);
  set('failure', () => pick(FAILURES), 0.3);
  set('changesDropped', count);
  set('costUsd', () => pick([0, 1, 0.1 + 0.2, 1e-7, 1e21, 12.5, 0.4213]));
  set('dispatch', () => pick(['pending', 'sent']), 0.3);
  set('interruption', () => 'app-exit', 0.2);
  set('unknownResolvedAt', ts, 0.2);
  set('persistenceError', text, 0.2);
  put('changes', many(() => ({path: text(), kind: pick(CKINDS), added: count(), removed: count()}), 0.35));
  put('resultFiles', many(() => ({path: text(), source: pick(['changed', 'mentioned'])}), 0.35));
  put('suggestions', many(text, 0.3));
  set('report', report, 0.3);
  put('nativeAgents', many(randomAgent, 0.3, 3));
  set('continuation', text, 0.25);
  set('startChoice', startChoice, 0.25);
  put('chatRefs', many(randomRef, 0.3, 3));
  return t;
};

const rows = [];
const emit = c => rows.push([JSON.stringify(c.spec), JSON.stringify(c.lair), `${c.tag} ${c.packet}`].join('\t'));
let fixed = 0;
const fx = (t, opts) => { fixed++; emit(turnCase('f', t, opts)); };
const base = (extra = {}) => ({id: 't1', prompt: '요청 글', createdAt: 'c', reply: '답', status: 'completed', usage: null, ...extra});
const U = {inputTokens: 1, cachedInputTokens: null, outputTokens: 0};
const act0 = {id: 'a1', kind: 'command', status: 'completed', title: 'ls', startedAt: 's'};
const steer0 = {id: 's1', text: '보탠 말', createdAt: 't', status: 'accepted'};
const att0 = {id: 'at', name: 'n', path: '/p', size: 1, mode: 'copy', createdAt: 't'};
const agent0 = {id: 'g', state: 'running', startedAt: 's'};
const ref0 = {id: 'r', title: 'T', readAt: 'a'};
// flag-only heads: every optional absent; every list present and empty
fx(base());
fx(base({attachments: [], merged: [], steers: [], activity: [], changes: [], resultFiles: [], suggestions: [], report: {}, nativeAgents: [], chatRefs: []}));
fx(base({interruption: 'app-exit', report: {verified: [], unverified: [], remaining: []}, startChoice: {engine: 'codex', reason: 'limit', credit: true, allBlocked: true}}));
// each list absent / empty / one item, one key at a time
const LISTS = {attachments: att0, merged: {id: 'm', text: 'x', createdAt: 'c'}, steers: steer0, activity: act0, changes: {path: 'p', kind: 'added', added: 1, removed: 0},
  resultFiles: {path: 'p', source: 'changed'}, suggestions: '제안', nativeAgents: agent0, chatRefs: ref0};
for (const [k, v] of Object.entries(LISTS)) for (const value of [[], [v], [v, v]]) fx(base({[k]: value}));
for (const k of ['verified', 'unverified', 'remaining']) for (const value of [[], ['a'], ['a', 'b']]) fx(base({report: {[k]: value}}));
fx(base({report: {verified: ['a'], remaining: ['c']}}));
fx(base({report: {unverified: ['b'], remaining: []}}));
// each status x error absent / empty / markdown / blank first line; prompt displays with an empty first line
for (const status of STATUSES) for (const error of [undefined, '', '## **터짐** /Users/me/x\n둘째 줄', '\n\n', '**', 'e'.repeat(200), '😀'.repeat(60)])
  fx(base({status, ...(error === undefined ? {} : {error})}));
for (const prompt of ['', '\n\n', '**', '# ', '- 항목\n둘', 'a'.repeat(78) + '😀😀', 'b'.repeat(81), '😀'.repeat(60)]) for (const status of ['completed', 'failed'])
  fx(base({prompt, status, error: 'x'}));
for (const status of STATUSES) fx(base({status}), {display: () => ''});
// usage, put keys with zero / empty values, each enum
for (const usage of [null, U, {...U, cachedInputTokens: 0}, {...U, cacheWriteTokens: 0}, {inputTokens: 9007199254740991, cachedInputTokens: 5, outputTokens: 7, cacheWriteTokens: 3},
  shuffled(U)]) fx(base({usage}));
fx(base({report: {remaining: ['r'], verified: ['v']}}));
fx(base({activityDropped: 0, completedAt: '', error: '', changesDropped: 0, costUsd: 0, unknownResolvedAt: '', persistenceError: '', progress: '', continuation: ''}));
for (const costUsd of [0, 1, 0.5, 0.30000000000000004, 1e-7, 1e21]) fx(base({costUsd}));
for (const failure of FAILURES) fx(base({failure}));
for (const dispatch of ['pending', 'sent']) fx(base({dispatch}));
for (const kind of CKINDS) for (const source of ['changed', 'mentioned']) fx(base({changes: [{path: 'p', kind, added: 2, removed: 3}], resultFiles: [{path: 'p', source}]}));
for (const reason of SREASONS) for (const flags of [{}, {credit: true}, {allBlocked: true}]) for (const acct of [undefined, {}, {id: 'i'}, {name: 'n'}, {id: '', name: ''}])
  fx(base({startChoice: {engine: 'claude', ...(acct ? {fromAccount: acct, toAccount: acct} : {}), reason, ...flags}}));
// which of the four 1069-1072 keys comes first
for (let m = 0; m < 16; m++) fx(base({...(m & 1 ? {nativeAgents: [agent0]} : {}), ...(m & 2 ? {continuation: 'n'} : {}),
  ...(m & 4 ? {startChoice: {engine: 'codex', reason: 'no-model'}} : {}), ...(m & 8 ? {chatRefs: [ref0]} : {})}));
for (const progressI18n of [{key: 'k'}, {key: 'k', args: {path: '/Users/me/x', n: 1}}, {key: 'k'.repeat(201)}]) fx(base({progress: 'p', progressI18n}));
// every control character, quote, backslash and line separator in every text field
const CTRL = [...Array.from({length: 32}, (_, i) => String.fromCharCode(i)), '"', '\\', '\u2028', '\u2029'];
let ctrl = 0;
for (const ch of CTRL) for (const status of ['completed', 'failed']) {
  const t = `a${ch}b`;
  ctrl++;
  fx({id: t, prompt: t, createdAt: t, reply: t, progress: t, progressI18n: {key: t, args: {[t]: t}}, status, usage: U, error: t,
    attachments: [{id: t, name: t, path: t, size: 1, mode: 'copy', createdAt: t, scene: {clipId: t, ms: 1, kind: 'start', durationMs: 2}}],
    merged: [{id: t, text: t, createdAt: t}], steers: [{id: t, text: t, createdAt: t, status: 'sending'}, {id: t, text: 'd', createdAt: t, status: 'unknown', delivery: [t]}],
    activity: [{...act0, id: t, title: t, startedAt: t, detail: t, completedAt: t, imagePath: t, shellDelegation: t, sessionId: t, detailItemsI18n: [{raw: t, label: t}]}],
    completedAt: t, unknownResolvedAt: t, persistenceError: t, changes: [{path: t, kind: 'renamed', added: 1, removed: 1}], resultFiles: [{path: t, source: 'mentioned'}],
    suggestions: [t], report: {verified: [t], unverified: [t], remaining: [t]},
    nativeAgents: [{id: t, state: 'failed', startedAt: t, parentThreadId: t, callId: t, path: t, task: t, model: t, error: t, completedAt: t}],
    continuation: t, startChoice: {engine: t, toEngine: t, toModel: t, fromAccount: {id: t, name: t}, toAccount: {id: t, name: t}, reason: 'model-limit', scope: t, resetAt: t},
    chatRefs: [{id: t, title: t, readAt: t, excerpt: t, chars: 1}]});
}
// ---- random ----
for (let i = 0, total = Number(values.random); i < total; i++) {
  const t = randomTurn();
  const d = pick([undefined, undefined, () => text()]);
  emit(turnCase('r', t, d ? {display: d} : {}));
}
process.stderr.write(`fixed ${fixed} control ${ctrl}\n`);
process.stdout.write(rows.join('\n') + '\n');
