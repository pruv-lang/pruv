// LMAP-WR judge: Lair src/remote/phone-shapes.ts at dc75b4738 (put, putI18n, clone, putLogoutNote, engineOf, enginesOf; scrubWireArgs / scrub /
// PATH_START ride along because putI18n and the shapers name them) and src/shared/i18n/wire.ts (isWireText), exact line cuts run as Lair.
// Output rows: spec<TAB>lair<TAB>packet, packet = "<tag> <fields>". `e` rows answer the JSON.stringify text of engineOf(info); `E` rows the text of
// enginesOf(engines). Host scope (both lanes alike): `clone(info[key])` of the object-valued members (the packet carries `JSON.stringify(value)`, which is
// exactly what the clone's JSON round trip prints), `null` clone values (the packet carries `-`, same as undefined), the `typeof` reads of detail /
// logoutNote (the cases give strings), the `Object.entries` order of the engines (fixed words, never integer-like keys), and the `typeof` reads of
// isWireText (a non-object, an array, a non-string key or `args` that is not a plain object is `-`). Members Lair never writes (commands, locate,
// loginCommand, providerInvalid, authBusy, compare, fromI18n, from, command, code, selfUpdates, source.path / source.update.command / text, the install
// waitingFor / tail* members) ARE put into the Lair objects so the cases prove they stay out. The spec lane is the well-formed (toWellFormed) text;
// scrub does not cut in UTF-16 units, so the two lanes always agree (the judge still checks it).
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
const PS = 'src/remote/phone-shapes.ts', WT = 'src/shared/i18n/wire.ts', PIN = 'dc75b4738';
const SHA = {
  [PS]: '4df598f679db5901cfeb8adbb99be446febc92a0f2f29288a903771149c64c59',
  [WT]: '22c11805f4389ccf19c39683332e55212c1fd8f6bee85bdce210b4204ba2a3ad',
};
const read = path => source
  ? readFileSync(pathJoin(source, path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || pathJoin(homedir(), 'Projects/lair'), 'show', `${PIN}:${path}`],
    {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 1 << 26});
const texts = Object.fromEntries([PS, WT].map(f => [f, read(f)]));
for (const [f, text] of Object.entries(texts)) {
  const sha = createHash('sha256').update(text).digest('hex');
  if (sha !== SHA[f]) throw new Error(`${f} sha256 ${sha} is not the pinned ${SHA[f]}`);
}
const files = Object.fromEntries(Object.entries(texts).map(([f, t]) => [f, t.split('\n')]));
const cut = (f, a, b = a) => files[f].slice(a - 1, b).join('\n');
const expect = (f, n, text) => { if (!files[f][n - 1].includes(text)) throw new Error(`${f}:${n} is not ${text}`); };
expect(PS, 44, 'function put(target: Json, key: string, value: unknown): void {'); expect(PS, 46, '}');
expect(PS, 49, 'export function putI18n('); expect(PS, 52, '}');
expect(PS, 1185, 'const PATH_START = ');
expect(PS, 1187, 'export function scrubWireArgs('); expect(PS, 1189, '}');
expect(PS, 1191, 'export function scrub(text: string): string {'); expect(PS, 1213, '}');
expect(PS, 1624, 'const clone = ');
expect(PS, 1629, 'function putLogoutNote('); expect(PS, 1633, '}');
expect(PS, 1639, 'function engineOf(info: EngineInfo): Json {'); expect(PS, 1705, '}');
expect(PS, 1708, 'export function enginesOf('); expect(PS, 1710, '}');
expect(WT, 39, 'export function isWireText(value: unknown): value is WireText {'); expect(WT, 46, '}');
const CUTS = [[PS, 44, 46], [PS, 49, 52], [PS, 1185, 1185], [PS, 1187, 1189], [PS, 1191, 1213], [PS, 1624, 1624], [PS, 1629, 1633], [PS, 1639, 1705],
  [PS, 1708, 1710], [WT, 39, 46]];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([f, a, b]) => [f, cut(f, a, b)])));
  process.exit(0);
}

const code = CUTS.map(([f, a, b]) => cut(f, a, b)).join('\n').replace(/^export /gm, '');
const EXPORTS = 'return {engineOf, enginesOf};';
const LAIR = new Function(`${stripTypeScriptTypes(code)}\n${EXPORTS}`)();
const wf = v => typeof v === 'string' ? v.toWellFormed()
  : Array.isArray(v) ? v.map(wf)
  : v && typeof v === 'object' ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, wf(x)])) : v;

// ---- packet tokens ----
const T = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const B = v => (v ? '1' : '0');
const OT = v => (v === undefined || v === null ? '-' : T(v));
const OB = v => (v === undefined || v === null ? '-' : B(v));
// A clone key: the host passes JSON.stringify(value) (undefined / null are `-`).
const OJ = v => (v === undefined || v === null ? '-' : T(JSON.stringify(v)));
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
const pad = (list, tok) => `${list.length}${list.map(x => ' ' + tok(x)).join('')}`;
const OE = v => (v === undefined || v === null ? '-' : v);
const providerTok = p => (p ? `V ${p.kind} ${OT(p.baseUrl)} ${OE(p.auth)} ${OE(p.api)} ${pad(p.models, T)} ${B(p.needsKey)}` : '-');
const accountTok = a => [T(a.id), T(a.engine), T(a.name), T(a.createdAt), B(a.available), a.state, T(a.detail), wireTok(a.detailI18n), a.usedBy, OT(a.logoutNote),
  wireTok(a.logoutNoteI18n), OT(a.email), OT(a.plan), OJ(a.models), OJ(a.limits), OT(a.limitResetsAt), OT(a.checkedAt), OJ(a.login), providerTok(a.provider), OB(a.hasKey),
  B(a.creditUse === true)].join(' ');
const latestTok = l => (l ? `L ${OT(l.version)} ${B(l.newer)} ${T(l.checkedAt)} ${OT(l.problem)} ${wireTok(l.problemI18n)}` : '-');
const updNoteTok = u => (u ? `U ${B(u.ok)} ${T(u.text)} ${wireTok(u.textI18n)} ${OT(u.from)} ${OT(u.to)}` : '-');
const sandboxTok = s => (s ? `S ${s.state} ${s.cause} ${T(s.text)} ${wireTok(s.textI18n)}` : '-');
const sourceTok = s => (s ? `R ${s.kind} ${T(s.label)} ${wireTok(s.labelI18n)} ${s.update.by}` : '-');
const binTok = b => (b ? `P ${T(b.path)} ${b.from}` : '-');
const installTok = i => (i ? `I ${i.phase} ${T(i.jobId)} ${B(i.action === 'update')}` : '-');
const engTok = e => [B(e.available), e.state, T(e.detail), wireTok(e.detailI18n), T(e.minimumVersion), OT(e.logoutNote), wireTok(e.logoutNoteI18n), OT(e.version),
  OJ(e.account), OJ(e.models), OT(e.defaultModel), OJ(e.capabilities), OT(e.limitResetsAt), OT(e.checkedAt), OJ(e.limits), OB(e.appLogin), OJ(e.login),
  e.accounts ? `A ${pad(e.accounts, accountTok)}` : '-', OT(e.versionFull), OE(e.channel), latestTok(e.latest), updNoteTok(e.update), sandboxTok(e.sandbox),
  sourceTok(e.source), binTok(e.binaryPath), installTok(e.install)].join(' ');

function shaped(out, packet) {
  const lair = JSON.stringify(out), spec = JSON.stringify(wf(out));
  return {spec, lair, tag: spec === lair ? '-' : 'KD-?', packet};
}
const engineCase = info => shaped(LAIR.engineOf(info), `e ${engTok(info)}`);
const enginesCase = engines => shaped(LAIR.enginesOf(engines), `E ${pad(Object.entries(engines), ([id, info]) => `${T(id)} ${engTok(info)}`)}`);

// ---- random inputs (xorshift, seeded) ----
let st = BigInt(Number(values.seed) * 2654435761 + 1) & 0xffffffffffffffffn;
const rnd = () => { st ^= (st << 13n) & 0xffffffffffffffffn; st ^= st >> 7n; st ^= (st << 17n) & 0xffffffffffffffffn; return Number(st % 1000003n) / 1000003; };
const int = n => Math.floor(rnd() * n);
const pick = list => list[int(list.length)];
// Path / address starts and their boundaries (scrub), escapes, markdown marks (firstLine) and multi-byte text.
const CH = ['a', 'Z', '1', ' ', '\n', '\t', '"', "'", '(', ')', ':', '=', '[', ',', '/', '\\', '~', '.', '-', '+', 'C:', 'c:\\', '\\\\',
  '~/', 'https://', 'a+b.c-d://', '1a://', '/x', '/ ', '#', '# ', '- ', '* ', '> ', '1. ', '**', '가', '😀', 'é', '\u0000', '\u001f', '\u007f',
  '\u2028', '\u00a0', '\u3000', '\ufeff'];
const word = n => { let s = ''; for (let i = 0; i < n; i++) s += pick(CH); return s; };
const SCRUB = ['', 'plain error', '/abs/path', '파일 /Users/me/a b.txt 를 못 씀', 'open "C:\\Users\\me\\x.txt" failed', "copy ('/tmp/a (1)/b') 실패",
  'see https://example.com/x then retry', 'x:/y', 'a/b 읽기/쓰기', '(~/x) and (/y)', 'at \\\\srv\\share\\f', 'k=/v,[/w]', "'/a' \"/b\" (/c)",
  'EACCES: permission denied, open \'/Users/me/.lair/x.json\'', '((/a)(b))', '(/a', '"/a', 'ftp://h/p', 'a /',
  '/a '.repeat(19), '/a '.repeat(20), '/a '.repeat(21), '(/a) '.repeat(22),
  '\n\n# 제목 줄\n둘째', '- 항목 **굵게** 끝', '12. 번호', '> 인용', '**', '  \n  ', '#######', '# '];
const text = () => pick([...SCRUB, word(int(8)), word(int(40)), word(int(120))]);
const optText = () => (rnd() < 0.35 ? pick([undefined, null]) : text());
const name = () => pick(['', 'a.ts', 'src/a b.ts', '경로/파일.md', 'x"\\\n', '😀.txt', word(int(10))]);
const count = () => pick([0, 1, 7, 42, 1500, 9007199254740991, 1234567890123]);
const WIRE_KEYS = ['delegation.blocked', 'k', '', 'a'.repeat(200), 'a'.repeat(201), '😀'.repeat(100), '😀'.repeat(101), '가'.repeat(200), '가'.repeat(201)];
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
const small = () => pick([0, 1, 2, 3, 10, 50]);
const list = (f, n = 4) => Array.from({length: int(n)}, f);
const optStr = () => (rnd() < 0.5 ? undefined : text());
const STATES = ['checking', 'ready', 'missing', 'unsupported-version', 'login-required', 'usage-limit', 'unknown'];
const PKINDS = ['api-key', 'custom', 'local'], AUTHS = ['bearer', 'x-api-key'], APIS = ['chat_completions', 'responses', 'messages'];
const CAUSES = ['apparmor-userns', 'apparmor-userns-maybe', 'bwrap-missing', 'bwrap-path', 'existing-policy', 'other'], SBSTATES = ['blocked', 'unchecked'];
const SRCKINDS = ['official', 'npm', 'brew', 'winget', 'desktop-app', 'explicit', 'unknown'], FROMS = ['auto', 'setting', 'env'], PHASES = ['receiving', 'installing', 'checking', 'waiting'];
const ENGINE_IDS = ['claude', 'codex', 'grok', 'gemini', 'x"y', '', '에이전트', 'a b', '😀', 'e/1'];
// A clone value: any JSON; paths stay in (clone does not scrub); undefined members drop out of the stringify.
const jsonValue = (depth = 0) => {
  const r = rnd();
  if (depth > 2 || r < 0.3) return pick([text(), small(), true, false, null, 1.5, -0, 1e21, 'a/b "c"']);
  if (r < 0.6) return list(() => jsonValue(depth + 1), 4);
  const o = {};
  for (let i = 0, n = int(4); i < n; i++) o[pick(['kind', 'email', 'plan', 'id', 'label', '2', 'b"', '😀', 'x' + i])] = rnd() < 0.1 ? undefined : jsonValue(depth + 1);
  return o;
};
const cloneVal = () => (rnd() < 0.3 ? pick([undefined, null]) : jsonValue());
const provider = () => {
  const p = {kind: pick(PKINDS), models: list(() => pick(['m1', '', 'gpt-x "q"', '모델😀', text()]), 5), needsKey: rnd() < 0.5};
  if (rnd() < 0.5) p.baseUrl = pick(['https://api.example.com/v1', '', 'http://localhost:11434', '/Users/me/sock', text()]);
  if (rnd() < 0.5) p.auth = pick(AUTHS);
  if (rnd() < 0.5) p.api = pick(APIS);
  return p;
};
const account = () => {
  const a = {id: pick(['a1', '', 'acc_😀']), engine: pick(ENGINE_IDS), name: pick(['메인', '', 'x"y', text()]), createdAt: pick(['2026-12-10T00:00:00.000Z', '']),
    available: rnd() < 0.5, state: pick(STATES), detail: text(), usedBy: pick([0, 1, 3, 250, 9007199254740991])};
  if (rnd() < 0.5) a.detailI18n = wireValue();
  if (rnd() < 0.4) a.logoutNote = text();
  if (rnd() < 0.4) a.logoutNoteI18n = wireValue();
  for (const k of ['email', 'plan', 'limitResetsAt', 'checkedAt']) if (rnd() < 0.5) a[k] = rnd() < 0.15 ? null : text();
  for (const k of ['models', 'limits', 'login']) optSet(a, k, cloneVal());
  if (rnd() < 0.5) a.provider = provider();
  if (rnd() < 0.5) a.hasKey = rnd() < 0.5;
  if (rnd() < 0.3) a.creditUse = true;
  if (rnd() < 0.2) { a.authBusy = true; a.providerInvalid = true; }
  return a;
};
const engine = () => {
  const e = {available: rnd() < 0.5, state: pick(STATES), detail: text(), minimumVersion: pick(['1.0.0', '', '0.9😀', text()])};
  if (rnd() < 0.5) e.detailI18n = wireValue();
  if (rnd() < 0.4) e.logoutNote = text();
  if (rnd() < 0.4) e.logoutNoteI18n = wireValue();
  for (const k of ['version', 'defaultModel', 'limitResetsAt', 'checkedAt']) if (rnd() < 0.5) e[k] = rnd() < 0.15 ? null : text();
  for (const k of ['account', 'models', 'capabilities', 'limits', 'login']) optSet(e, k, cloneVal());
  if (rnd() < 0.5) e.appLogin = pick([true, false, null]);
  if (rnd() < 0.5) e.accounts = list(account, 5);
  if (rnd() < 0.4) e.versionFull = text();
  if (rnd() < 0.4) e.channel = pick(['stable', 'alpha']);
  if (rnd() < 0.4) {
    e.latest = {from: pick(['1.0', '']), checkedAt: pick(['2026-12-10T00:00:00.000Z', '', '/Users/me/at']), newer: rnd() < 0.5};
    optSet(e.latest, 'version', rnd() < 0.5 ? undefined : text());
    optSet(e.latest, 'problem', optStr());
    if (rnd() < 0.5) e.latest.problemI18n = wireValue();
    if (rnd() < 0.3) { e.latest.fromI18n = wireValue(); e.latest.compare = 'newer'; }
  }
  if (rnd() < 0.4) {
    e.update = {ok: rnd() < 0.5, text: text()};
    if (rnd() < 0.5) e.update.textI18n = wireValue();
    optSet(e.update, 'from', optStr());
    optSet(e.update, 'to', optStr());
    if (rnd() < 0.3) { e.update.command = 'npm i -g x'; e.update.code = 'failed'; }
  }
  if (rnd() < 0.3) {
    e.sandbox = {state: pick(SBSTATES), cause: pick(CAUSES), text: text()};
    if (rnd() < 0.5) e.sandbox.textI18n = wireValue();
    if (rnd() < 0.4) e.sandbox.commands = ['sudo sysctl x'];
  }
  if (rnd() < 0.4) {
    e.source = {kind: pick(SRCKINDS), label: text(), path: '/usr/local/bin/x',
      update: rnd() < 0.5 ? {by: 'app', command: 'brew upgrade x', ...(rnd() < 0.5 ? {selfUpdates: true} : {})} : {by: 'guide', text: text(), command: 'x update'}};
    if (rnd() < 0.5) e.source.labelI18n = wireValue();
  }
  if (rnd() < 0.4) e.binaryPath = {path: pick(['/usr/local/bin/claude', '', 'C:\\x\\a.exe', text()]), from: pick(FROMS)};
  if (rnd() < 0.3) {
    e.install = {jobId: pick(['j1', '', 'j😀']), phase: pick(PHASES)};
    if (rnd() < 0.5) e.install.action = 'update';
    if (rnd() < 0.3) { e.install.waitingFor = 2; e.install.tail = 'x'; }
  }
  if (rnd() < 0.2) { e.loginCommand = 'claude login'; e.locate = {searched: '/a', lines: []}; e.commands = ['x']; }
  return e;
};
const engines = () => {
  const o = {};
  for (let i = 0, n = int(4); i < n; i++) o[pick(ENGINE_IDS)] = engine();
  return o;
};

const rows = [];
const emit = c => rows.push([JSON.stringify(c.spec), JSON.stringify(c.lair), `${c.tag} ${c.packet}`].join('\t'));
const e0 = () => ({available: true, state: 'ready', detail: 'ok', minimumVersion: '1.0.0'});
// ---- fixed boundaries ----
emit(engineCase(e0()));
for (const state of STATES) for (const available of [false, true]) emit(engineCase({...e0(), state, available}));
for (const detail of ['', 'plain', '/Users/me/x', 'open "C:\\Users\\me\\x.txt" failed', 'see https://example.com/x then retry', "copy ('/tmp/a (1)/b') 실패", '/a '.repeat(21), '(/a', 'a /',
  'k=/v,[/w]', 'x\n\u2028"\\'])
  { emit(engineCase({...e0(), detail})); emit(engineCase({...e0(), logoutNote: detail})); emit(engineCase({...e0(), detail: 'd', logoutNote: detail, accounts: [{...account0(), detail, logoutNote: detail}]})); }
function account0() { return {id: 'a', engine: 'claude', name: 'n', createdAt: 't', available: true, state: 'ready', detail: 'ok', usedBy: 0}; }
const VALUES = [undefined, null, 'k', 7, ['k'], {}, {key: ''}, {key: 5}, {key: 'k'}, {key: 'k', args: undefined}, {key: 'k', args: null}, {key: 'k', args: {}},
  {key: 'k', args: []}, {key: 'k', args: 'x'}, {key: 'k', args: {a: 's'}}, {key: 'k', args: {a: 1, b: '/x'}}, {key: 'k', args: {a: NaN}}, {key: 'k', args: {a: Infinity}},
  {key: 'k', args: {a: null}}, {key: 'k', args: {a: true}}, {key: 'k', args: {a: {}}}, {key: 'k', args: {a: -0}}, {key: 'k', args: {a: 1e21}}, {key: 'k', extra: 1},
  {key: 'k', args: {a: '/Users/me/x y', b: 'open (/a/b) 실패', c: 'C:\\x'}}, {key: 'a'.repeat(200)}, {key: 'a'.repeat(201)}, {key: '😀'.repeat(100)}, {key: '😀'.repeat(100) + 'a'},
  {key: '"\\\n\u0001'}];
// Every i18n slot: scrubbed args (engine detail / logoutNote, account logoutNote, latest.problem, update.text, sandbox.text) and unscrubbed (account detail, source.label).
for (const v of VALUES) {
  emit(engineCase({...e0(), detailI18n: v}));
  emit(engineCase({...e0(), logoutNote: 'n', logoutNoteI18n: v}));
  emit(engineCase({...e0(), logoutNoteI18n: v}));
  emit(engineCase({...e0(), accounts: [{...account0(), detailI18n: v, logoutNote: 'n', logoutNoteI18n: v}]}));
  emit(engineCase({...e0(), latest: {from: 'f', newer: true, checkedAt: 'c', problem: 'p', problemI18n: v}}));
  emit(engineCase({...e0(), latest: {from: 'f', newer: true, checkedAt: 'c', problemI18n: v}}));
  emit(engineCase({...e0(), update: {ok: false, text: 't', textI18n: v}}));
  emit(engineCase({...e0(), sandbox: {state: 'blocked', cause: 'other', text: 't', textI18n: v}}));
  emit(engineCase({...e0(), source: {kind: 'npm', label: 'l', labelI18n: v, path: '/p', update: {by: 'app', command: 'c'}}}));
}
// The ten engine clone keys and the account clone keys, each alone and with null / undefined.
for (const [k, v] of [['version', '1.2.3'], ['version', ''], ['account', {kind: 'chatgpt', email: 'a@b.c', plan: 'plus'}], ['account', {kind: 'none'}], ['models', [{id: 'm', label: 'M'}]], ['models', []],
  ['defaultModel', 'gpt'], ['capabilities', {effort: ['low']}], ['limitResetsAt', '2026-12-10T00:00:00.000Z'], ['checkedAt', ''], ['limits', {a: {used: 3, '/p': '/Users/me'}}], ['login', {phase: 'x', url: 'https://a/b'}],
  ['appLogin', true], ['appLogin', false], ['appLogin', null], ['version', null], ['account', null], ['models', {}], ['limits', []]])
  emit(engineCase({...e0(), [k]: v}));
emit(engineCase({...e0(), version: 'v', account: {k: 1}, models: [1], defaultModel: 'd', capabilities: {}, limitResetsAt: 'r', checkedAt: 'c', limits: {l: 1}, appLogin: false, login: {x: 1}, versionFull: 'vf',
  channel: 'alpha'}));
for (const [k, v] of [['email', 'a@b.c'], ['plan', ''], ['models', [{id: 'm'}]], ['limits', {a: 1}], ['limitResetsAt', 'r'], ['checkedAt', ''], ['login', {x: '/p'}], ['email', null]])
  emit(engineCase({...e0(), accounts: [{...account0(), [k]: v}]}));
// accounts: empty / present, providers, hasKey, creditUse
emit(engineCase({...e0(), accounts: []}));
emit(engineCase({...e0(), accounts: [account0()]}));
for (const hasKey of [undefined, true, false]) for (const creditUse of [undefined, true]) emit(engineCase({...e0(), accounts: [{...account0(), hasKey, creditUse}]}));
for (const kind of PKINDS) for (const auth of [undefined, ...AUTHS]) for (const api of [undefined, ...APIS])
  emit(engineCase({...e0(), accounts: [{...account0(), provider: {kind, ...(auth ? {auth} : {}), ...(api ? {api} : {}), models: [], needsKey: kind === 'api-key'}}]}));
for (const models of [[], ['m'], ['a', 'b"', '모델😀', ''], Array.from({length: 40}, (_, i) => `model-${i}`)])
  for (const baseUrl of [undefined, '', 'https://x/y'])
    emit(engineCase({...e0(), accounts: [{...account0(), provider: {kind: 'custom', ...(baseUrl === undefined ? {} : {baseUrl}), models, needsKey: false}}]}));
emit(engineCase({...e0(), accounts: Array.from({length: 12}, (_, i) => ({...account0(), id: `a${i}`, usedBy: i, ...(i % 2 ? {provider: {kind: 'local', models: ['x'], needsKey: false}} : {})}))}));
for (const state of STATES) emit(engineCase({...e0(), accounts: [{...account0(), state, available: state === 'ready'}]}));
// latest / update / sandbox / source / binaryPath / install
for (const version of [undefined, '', '1.2.3']) for (const newer of [false, true]) for (const problem of [undefined, '', 'p', '/Users/me/x'])
  emit(engineCase({...e0(), latest: {...(version === undefined ? {} : {version}), from: 'f', newer, checkedAt: 'c', ...(problem === undefined ? {} : {problem})}}));
emit(engineCase({...e0(), latest: {from: 'f', fromI18n: {key: 'k'}, newer: false, checkedAt: '', compare: 'same'}}));
for (const ok of [false, true]) for (const from of [undefined, '', '1.0']) for (const to of [undefined, '', '2.0'])
  emit(engineCase({...e0(), update: {ok, text: 'done /Users/me/x', ...(from === undefined ? {} : {from}), ...(to === undefined ? {} : {to}), code: 'updated', command: 'x'}}));
for (const state of SBSTATES) for (const cause of CAUSES) emit(engineCase({...e0(), sandbox: {state, cause, text: 'run (/usr/bin/bwrap) now', commands: ['a']}}));
for (const kind of SRCKINDS) for (const by of ['app', 'guide'])
  emit(engineCase({...e0(), source: {kind, label: 'L "x" /p', path: '/usr/bin/x', update: by === 'app' ? {by, command: 'c', selfUpdates: true} : {by, text: 't', command: 'c'}}}));
for (const from of FROMS) emit(engineCase({...e0(), binaryPath: {path: '/a/b c', from}}));
for (const phase of PHASES) for (const action of [undefined, 'update']) emit(engineCase({...e0(), install: {jobId: 'j', phase, ...(action ? {action} : {}), waitingFor: 1, tail: 't'}}));
emit(engineCase({...e0(), loginCommand: 'c', locate: {searched: '/a', lines: []}, commands: ['x']}));
// enginesOf
emit(enginesCase({}));
emit(enginesCase({claude: e0()}));
emit(enginesCase({claude: e0(), codex: {...e0(), state: 'missing', available: false}, grok: {...e0(), accounts: [account0()]}}));
emit(enginesCase({'x"y': e0(), '': e0(), '에이전트': e0(), '😀': e0(), 'a b': e0()}));
// ---- random ----
for (let i = 0, total = Number(values.random); i < total; i++) {
  if (rnd() < 0.5) emit(engineCase(engine())); else emit(enginesCase(engines()));
}
process.stdout.write(rows.join('\n') + '\n');
