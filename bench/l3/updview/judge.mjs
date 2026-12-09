// LMAP-WP judge: Lair src/remote/phone-shapes.ts at dc75b4738 (put, putI18n, clone, withoutNullAccounts, settingsMetaOf, updateViewOf;
// scrubWireArgs / scrub / PATH_START ride along because putI18n and the shapers name them) and src/shared/i18n/wire.ts (isWireText),
// exact line cuts run as Lair. Output rows: spec<TAB>lair<TAB>packet, packet = "<tag> <fields>". `u` rows answer the JSON.stringify text
// of updateViewOf(update); `m` rows answer the JSON.stringify text of {engineLogins?, sync?, update?} read out of settingsMetaOf(settings)
// (engineLogins, sync and about.update, in that order, each only when Lair keeps it). Host scope (both lanes alike): the settings
// members outside these three (never put in the cases), `withoutNullAccounts` (contract 1 here), the `typeof item?.name === 'string'` /
// `=== true` reads (the packet carries a name only when it is a string and a flag only when it is `true`), the `Object.entries` order of
// `engineLogins`, and the `typeof` reads of isWireText (a non-object, an array, a non-string key or `args` that is not a plain object is
// `-`). Pruv decides the empty key, the key length and the argument value types. `error` / `disabledReason` / `lastError` are strings or
// absent (null is outside the Lair types; scrub(null) would answer null). The spec lane is the well-formed (toWellFormed) text; scrub
// does not cut in UTF-16 units, so the two lanes always agree (the judge still checks it).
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
expect(PS, 1713, 'export function withoutNullAccounts('); expect(PS, 1715, '}');
expect(PS, 1723, 'export function settingsMetaOf('); expect(PS, 1760, '}');
expect(PS, 1766, 'export function updateViewOf('); expect(PS, 1790, '}');
expect(WT, 39, 'export function isWireText(value: unknown): value is WireText {'); expect(WT, 46, '}');
const CUTS = [[PS, 44, 46], [PS, 49, 52], [PS, 1185, 1185], [PS, 1187, 1189], [PS, 1191, 1213], [PS, 1624, 1624], [PS, 1713, 1715],
  [PS, 1723, 1760], [PS, 1766, 1790], [WT, 39, 46]];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([f, a, b]) => [f, cut(f, a, b)])));
  process.exit(0);
}

const code = CUTS.map(([f, a, b]) => cut(f, a, b)).join('\n').replace(/^export /gm, '');
const EXPORTS = 'return {settingsMetaOf, updateViewOf};';
const LAIR = new Function(`${stripTypeScriptTypes(code)}\n${EXPORTS}`)();
const wf = v => typeof v === 'string' ? v.toWellFormed()
  : Array.isArray(v) ? v.map(wf)
  : v && typeof v === 'object' ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, wf(x)])) : v;

// ---- packet tokens ----
const T = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const B = v => (v ? '1' : '0');
const OT = v => (v === undefined || v === null ? '-' : T(v));
const OI = v => (v === undefined || v === null ? '-' : String(v));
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
const availTok = a => (a ? `A ${a.release} ${T(a.build)} ${T(a.version)} ${T(a.publishedAt)} ${T(a.notes)} ${a.size} ${B(a.storeChanges)} ` +
  `${a.changes ? `C ${T(a.changes.version)} ${pad(a.changes.items, n => `${n.kind} ${T(n.ko)} ${T(n.en)}`)}` : '-'} ${a.linkReason ?? '-'}` : '-');
const progTok = p => (p ? `P ${p.received} ${p.total}` : '-');
const lastTok = r => (r ? `L ${T(r.jobId)} ${r.outcome} ${T(r.fromBuild)} ${T(r.toBuild)} ${T(r.at)} ${OT(r.reason)}` : '-');
const updTok = u => [u.phase, B(u.autoCheck), B(u.canApply), T(u.current.build), OI(u.current.release), OT(u.disabledReason), wireTok(u.disabledReasonI18n),
  OT(u.lastCheckedAt), OT(u.lastError), u.failed ?? '-', u.startupUpdate ?? '-', u.waiting ?? '-', availTok(u.available), progTok(u.progress), lastTok(u.lastResult)].join(' ');
const devTok = d => [T(d.id), T(d.name), d.kind, OT(d.writtenAt), B(d.self), B(d.excluded)].join(' ');
const syncTok = s => (s ? ['S', s.state, OT(s.folder), OT(s.vaultId), OT(s.deviceId), OT(s.deviceName), B(s.items.records), B(s.items.attachments), B(s.items.settings),
  OT(s.lastPushAt), OT(s.lastPullAt), s.pending, s.missingBlobs, B(s.running), OT(s.error), wireTok(s.errorI18n), s.failures, pad(s.devices, devTok), s.keyStorage,
  B(s.vaultTooNew === true)].join(' ') : '-');
const loginTok = ([engine, item]) => [T(engine), typeof item?.name === 'string' ? T(item.name) : '-', B(item?.removed === true), B(item?.creditUse === true)].join(' ');

function shaped(out, packet) {
  const lair = JSON.stringify(out), spec = JSON.stringify(wf(out));
  return {spec, lair, tag: spec === lair ? '-' : 'KD-?', packet};
}
const updateCase = u => shaped(LAIR.updateViewOf(u), `u ${updTok(u)}`);
// The three projected members, in the Lair positions: engineLogins, sync, about.update.
const metaCase = (settings, aboutHasUpdate = false) => {
  const out = LAIR.settingsMetaOf(settings);
  const parts = {};
  if (out.engineLogins !== undefined) parts.engineLogins = out.engineLogins;
  if (out.sync !== undefined) parts.sync = out.sync;
  if (out.about && 'update' in out.about) parts.update = out.about.update;
  const entries = Object.entries(settings.engineLogins ?? {});
  const hasUpdate = !!settings.about && 'update' in settings.about;
  return shaped(parts, `m ${pad(entries, loginTok)} ${syncTok(settings.sync)} ${B(hasUpdate)} ${settings.about?.update ? 'U ' + updTok(settings.about.update) : '-'}`);
};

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
const nat = () => pick([0, 1, 2, 7, 42, 1500, 123456789, 9007199254740991]);
const small = () => pick([0, 1, 2, 3, 10, 50]);
const list = (f, n = 4) => Array.from({length: int(n)}, f);
const optStr = () => (rnd() < 0.5 ? undefined : text());
const PHASES = ['off', 'idle', 'checking', 'available', 'downloading', 'verifying', 'ready', 'applying', 'error'];
const FAILED = ['check', 'download'], STARTUP = ['observing', 'confirmed'], WAITING = ['install', 'other'], LINKS = ['deb', 'sandbox'];
const KINDS = ['notice', 'new', 'improved', 'fixed'], OUTCOMES = ['updated', 'rolled-back', 'held', 'unknown'];
const SSTATES = ['off', 'on', 'paused', 'needs-rejoin', 'locked'], DKINDS = ['desktop', 'server'], KEYSTORES = ['secure', 'file', 'none'];
const releaseNum = () => pick([0, 1, 42, -3, 1234, 9007199254740991, -9007199254740991]);
const note = () => ({kind: pick(KINDS), ko: text(), en: text()});
const available = () => {
  const a = {release: releaseNum(), build: pick(['b1', '', '빌드😀']), version: pick(['1.2.3', '', 'v"x']), publishedAt: pick(['2026-12-10T00:00:00.000Z', '']), notes: text(),
    size: nat(), storeChanges: rnd() < 0.5};
  if (rnd() < 0.5) a.changes = {version: pick(['1.2.3', '']), items: list(note, 6)};
  if (rnd() < 0.4) a.linkReason = pick(LINKS);
  if (rnd() < 0.2) a.downloadUrl = 'https://x/y';
  if (rnd() < 0.2) a.savedPath = '/Users/me/dl';
  return a;
};
const lastResult = () => {
  const r = {jobId: pick(['j1', '', 'j😀']), outcome: pick(OUTCOMES), fromBuild: pick(['a', '']), toBuild: pick(['b', '']), at: pick(['2026-12-10', ''])};
  optSet(r, 'reason', optStr());
  if (rnd() < 0.2) r.logPath = '/x/y.log';
  return r;
};
const update = () => {
  const u = {phase: pick(PHASES), autoCheck: rnd() < 0.5, canApply: rnd() < 0.5, current: {build: pick(['b0', '', '빌드']), release: rnd() < 0.3 ? null : releaseNum()}};
  optSet(u, 'disabledReason', optStr());
  if (rnd() < 0.5) u.disabledReasonI18n = wireValue();
  optSet(u, 'lastCheckedAt', rnd() < 0.5 ? undefined : pick(['2026-12-10T00:00:00.000Z', '', '/Users/me/at x', 'at "/tmp/a"']));
  optSet(u, 'lastError', optStr());
  if (rnd() < 0.3) u.failed = pick(FAILED);
  if (rnd() < 0.3) u.startupUpdate = pick(STARTUP);
  if (rnd() < 0.3) u.waiting = pick(WAITING);
  if (rnd() < 0.5) u.available = available();
  if (rnd() < 0.4) u.progress = {received: nat(), total: nat()};
  if (rnd() < 0.4) u.lastResult = lastResult();
  if (rnd() < 0.15) u.currentNotes = {version: '1', date: 'd', items: []};
  return u;
};
const device = () => {
  const d = {id: pick(['d1', '', '😀']), name: pick(['PC', '', 'x"y', text()]), kind: pick(DKINDS), self: rnd() < 0.5, excluded: rnd() < 0.5};
  if (rnd() < 0.5) d.writtenAt = pick(['2026-12-10T00:00:00.000Z', '']);
  return d;
};
const sync = () => {
  const s = {state: pick(SSTATES), items: {records: rnd() < 0.5, attachments: rnd() < 0.5, settings: rnd() < 0.5}, pending: nat(), missingBlobs: nat(), running: rnd() < 0.5,
    failures: small(), devices: list(device, 5), keyStorage: pick(KEYSTORES)};
  for (const k of ['folder', 'vaultId', 'deviceId', 'deviceName', 'lastPushAt', 'lastPullAt']) optSet(s, k, rnd() < 0.5 ? undefined : text());
  optSet(s, 'error', optStr());
  if (rnd() < 0.5) s.errorI18n = wireValue();
  if (rnd() < 0.3) s.vaultTooNew = true;
  return s;
};
const ENGINE_KEYS = ['claude', 'codex', 'grok', 'x"y', '', '에이전트', '2', '10', 'a b', '😀'];
const login = () => {
  const l = {};
  if (rnd() < 0.5) l.name = pick(['a', '', 'me /Users/me/x', '"q"', text()]);
  else if (rnd() < 0.2) l.name = pick([null, 5, true, undefined]);
  if (rnd() < 0.4) l.removed = pick([true, false, 'true', 1, undefined]);
  if (rnd() < 0.4) l.creditUse = pick([true, false, 'yes', 0, undefined]);
  return l;
};
const logins = () => {
  const o = {};
  for (let i = 0, n = int(5); i < n; i++) o[pick(ENGINE_KEYS)] = login();
  return o;
};
const settingsRec = () => {
  const s = {other: 1};
  if (rnd() < 0.6) s.engineLogins = logins();
  if (rnd() < 0.6) s.sync = sync();
  if (rnd() < 0.7) { s.about = {version: '1'}; if (rnd() < 0.8) s.about.update = rnd() < 0.8 ? update() : undefined; }
  return s;
};

const rows = [];
const emit = c => rows.push([JSON.stringify(c.spec), JSON.stringify(c.lair), `${c.tag} ${c.packet}`].join('\t'));
const u0 = {phase: 'idle', autoCheck: true, canApply: false, current: {build: 'b', release: null}};
// ---- fixed boundaries: update view ----
emit(updateCase(u0));
emit(updateCase({...u0, current: {build: 'b', release: 0}}));
emit(updateCase({...u0, current: {build: 'b', release: -7}}));
for (const phase of PHASES) for (const autoCheck of [false, true]) emit(updateCase({...u0, phase, autoCheck, canApply: !autoCheck}));
for (const failed of [undefined, ...FAILED]) for (const startupUpdate of [undefined, ...STARTUP]) for (const waiting of [undefined, ...WAITING])
  emit(updateCase({...u0, failed, startupUpdate, waiting}));
for (const v of [undefined, null, 'k', 7, ['k'], {}, {key: ''}, {key: 5}, {key: 'k'}, {key: 'k', args: undefined}, {key: 'k', args: null}, {key: 'k', args: {}},
  {key: 'k', args: []}, {key: 'k', args: 'x'}, {key: 'k', args: {a: 's'}}, {key: 'k', args: {a: 1, b: '/x'}}, {key: 'k', args: {a: NaN}}, {key: 'k', args: {a: Infinity}},
  {key: 'k', args: {a: null}}, {key: 'k', args: {a: true}}, {key: 'k', args: {a: {}}}, {key: 'k', args: {a: -0}}, {key: 'k', args: {a: 1e21}}, {key: 'k', extra: 1},
  {key: 'k', args: {a: '/Users/me/x y', b: 'open (/a/b) 실패', c: 'C:\\x'}}, {key: 'a'.repeat(200)}, {key: 'a'.repeat(201)}, {key: '😀'.repeat(100)}, {key: '😀'.repeat(100) + 'a'},
  {key: '"\\\n\u0001'}]) {
  emit(updateCase({...u0, disabledReason: 'r', disabledReasonI18n: v}));
  emit(updateCase({...u0, disabledReasonI18n: v}));
  emit(updateCase({...u0, disabledReason: '', disabledReasonI18n: v, lastError: '/etc/passwd'}));
  emit(metaCase({sync: {...syncBase(), error: 'e', errorI18n: v}}));
  emit(metaCase({sync: {...syncBase(), errorI18n: v}}));
}
function syncBase() { return {state: 'on', items: {records: true, attachments: false, settings: true}, pending: 0, missingBlobs: 0, running: false, failures: 0, devices: [], keyStorage: 'secure'}; }
for (const text of ['', 'plain', '/Users/me/x', 'open "C:\\Users\\me\\x.txt" failed', 'see https://example.com/x then retry', "copy ('/tmp/a (1)/b') 실패", '/a '.repeat(21), '(/a', 'a /', 'k=/v,[/w]'])
  for (const key of ['disabledReason', 'lastError']) emit(updateCase({...u0, [key]: text}));
for (const reason of [undefined, '', 'x', '/p/q', '"/a" b']) for (const outcome of OUTCOMES)
  emit(updateCase({...u0, phase: 'error', lastResult: {jobId: 'j', outcome, fromBuild: 'a', toBuild: 'b', at: 't', reason}}));
emit(updateCase({...u0, progress: {received: 0, total: 0}}));
emit(updateCase({...u0, progress: {received: 9007199254740991, total: 9007199254740991}}));
const av0 = {release: 5, build: 'bb', version: '1.0', publishedAt: 'p', notes: 'n', size: 0, storeChanges: false};
emit(updateCase({...u0, available: av0}));
emit(updateCase({...u0, available: {...av0, storeChanges: true, size: 9007199254740991, release: -1, linkReason: 'deb'}}));
for (const linkReason of LINKS) emit(updateCase({...u0, available: {...av0, linkReason}}));
emit(updateCase({...u0, available: {...av0, changes: {version: 'v', items: []}}}));
emit(updateCase({...u0, available: {...av0, changes: {version: '', items: KINDS.map(kind => ({kind, ko: '한글 "x"', en: 'a\\b\n'}))}}}));
emit(updateCase({...u0, available: {...av0, changes: {version: 'v', items: Array.from({length: 40}, (_, i) => ({kind: KINDS[i % 4], ko: `k${i}`, en: `e${i}`}))}}}));
// ---- settings meta: engineLogins pick ----
emit(metaCase({}));
emit(metaCase({engineLogins: {}}));
emit(metaCase({engineLogins: {claude: {}}}));
emit(metaCase({engineLogins: {claude: {removed: false, creditUse: false}}}));
emit(metaCase({engineLogins: {claude: {name: ''}}}));
emit(metaCase({engineLogins: {claude: {name: 'a'}, codex: {removed: true}, grok: {creditUse: true}, x: {name: '/u/me', removed: true, creditUse: true}}}));
emit(metaCase({engineLogins: {claude: {removed: 'true', creditUse: 1}, codex: {name: null}, grok: {name: 5}}}));
emit(metaCase({engineLogins: {'2': {name: 'two'}, '10': {removed: true}, b: {creditUse: true}, a: {name: 'a'}}}));
emit(metaCase({engineLogins: {codex: {name: 'me at /Users/me/a b.txt', removed: true}}}));
// ---- sync view ----
emit(metaCase({sync: syncBase()}));
for (const state of SSTATES) for (const keyStorage of KEYSTORES) emit(metaCase({sync: {...syncBase(), state, keyStorage}}));
emit(metaCase({sync: {...syncBase(), folder: '/Users/me/vault', vaultId: 'v', deviceId: 'd', deviceName: 'PC', lastPushAt: 't1', lastPullAt: 't2', pending: 9007199254740991,
  missingBlobs: 3, running: true, failures: 2, vaultTooNew: true, error: 'failed at /Users/me/x', devices: [{id: 'a', name: 'n', kind: 'desktop', self: true, excluded: false},
  {id: 'b', name: 'm', kind: 'server', writtenAt: 'w', self: false, excluded: true}]}}));
emit(metaCase({sync: {...syncBase(), folder: '', vaultId: '', error: ''}}));
emit(metaCase({sync: {...syncBase(), devices: Array.from({length: 30}, (_, i) => ({id: `d${i}`, name: `n${i}`, kind: DKINDS[i % 2], self: i === 0, excluded: i % 3 === 0}))}}));
// ---- about.update replace ----
emit(metaCase({about: {}}));
emit(metaCase({about: {update: undefined}}));
emit(metaCase({about: {update: u0}}));
emit(metaCase({about: {version: 'x', update: {...u0, phase: 'ready', lastError: '/a/b'}}}));
emit(metaCase({engineLogins: {claude: {name: 'a'}}, sync: syncBase(), about: {update: u0}}));
emit(metaCase({sync: syncBase(), about: {update: u0}}));
emit(metaCase({engineLogins: {claude: {}}, about: {update: u0}}));
// ---- random ----
for (let i = 0, total = Number(values.random); i < total; i++) {
  if (rnd() < 0.55) emit(updateCase(update())); else emit(metaCase(settingsRec()));
}
process.stdout.write(rows.join('\n') + '\n');
