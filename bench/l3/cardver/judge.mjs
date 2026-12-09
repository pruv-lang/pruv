// LMAP-WO judge: Lair src/remote/phone-shapes.ts at dc75b4738 (put, putI18n, pickSet, workCardOf, appActionLineOf, fileVersionListOf,
// fileVersionViewOf; scrubWireArgs / scrub / PATH_START ride along because putI18n names them) and src/shared/i18n/wire.ts
// (isWireText), exact line cuts run as Lair. Output rows: spec<TAB>lair<TAB>packet, packet = "<tag> <fields>"; the answer is the
// JSON.stringify text of the shaped object. No `cut` runs in these four shapes, so the spec and Lair lanes always agree (the judge
// still checks it). Host scope (both lanes alike): the record field types of src/shared/request-budget.ts, app-action-wire.ts and
// file-version-types.ts. The packet carries text as UTF-8, enums as their Lair names, counts as integers, `verify` / `conflicts` /
// `sources` as a flag plus a list (absent vs empty stay apart), and `detailI18n` / `reasonI18n` after the host's typeof reads of
// isWireText (not an object, an array, a non-string key or `args` that is not a plain object is `-`); Pruv decides the empty key,
// the key length and the argument value types (string, finite number).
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
expect(PS, 313, 'function pickSet(source: object, keys: readonly string[]): Json {'); expect(PS, 317, '}');
expect(PS, 423, 'function workCardOf(card: WorkCard, halted: boolean,'); expect(PS, 434, '}');
expect(PS, 437, 'function appActionLineOf(record: AppActionRecord): Json {'); expect(PS, 445, '}');
expect(PS, 979, 'export function fileVersionListOf(list: FileVersionList): Json {'); expect(PS, 1001, '}');
expect(PS, 1004, 'export function fileVersionViewOf(view: FileVersionView): Json {'); expect(PS, 1012, '}');
expect(PS, 1185, 'const PATH_START = ');
expect(PS, 1187, 'export function scrubWireArgs('); expect(PS, 1189, '}');
expect(PS, 1191, 'export function scrub(text: string): string {'); expect(PS, 1213, '}');
expect(WT, 39, 'export function isWireText(value: unknown): value is WireText {'); expect(WT, 46, '}');
const CUTS = [[PS, 44, 46], [PS, 49, 52], [PS, 313, 317], [PS, 423, 434], [PS, 437, 445], [PS, 979, 1001], [PS, 1004, 1012], [PS, 1185, 1185],
  [PS, 1187, 1189], [PS, 1191, 1213], [WT, 39, 46]];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([f, a, b]) => [f, cut(f, a, b)])));
  process.exit(0);
}

const code = CUTS.map(([f, a, b]) => cut(f, a, b)).join('\n').replace(/^export /gm, '');
const EXPORTS = 'return {workCardOf, appActionLineOf, fileVersionListOf, fileVersionViewOf};';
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
const untitledTok = u => (u ? `U ${u.delegations} ${u.children} ${u.attachments}` : '-');
const cardTok = (card, halted, auto) => [T(card.deliverable), pad(card.done, T),
  card.targets ? `G ${card.targets.confirmed} ${card.targets.candidate} ${card.targets.unknown} ${OT(card.targets.note)}` : '-',
  card.verify ? `1 ${pad(card.verify, v => `${T(v.label)} ${v.status}`)}` : '0 0',
  card.conflicts ? `1 ${pad(card.conflicts, T)}` : '0 0', card.state ?? '-', OT(card.by?.turnId), T(card.updatedAt),
  B(halted), auto ? `A ${auto.count} ${B(auto.stopped)}` : '-'].join(' ');
const recTok = r => [T(r.id), T(r.action), T(r.summary), T(r.at), B(r.ok), B(r.auto),
  r.display ? `D ${r.display.effect ?? '-'} ${r.display.outcome ?? '-'} ${OT(r.display.detail)} ${wireTok(r.display.detailI18n)}` : '-'].join(' ');
const sourceTok = s => [T(s.id), T(s.at), OT(s.sessionId), OT(s.turnId), OT(s.title), untitledTok(s.untitled), B(s.deleted)].join(' ');
const lineTok = l => [T(l.id), l.kind, T(l.at), l.state, l.fileKind ?? '-', OI(l.size), OT(l.sha256), OT(l.sessionId), OT(l.turnId), OT(l.title), OT(l.engine),
  OT(l.model), untitledTok(l.untitled), B(l.deleted), OI(l.added), OI(l.removed), l.sources ? `1 ${pad(l.sources, sourceTok)}` : '0 0', pad(l.flags, f => f)].join(' ');
const listTok = l => [T(l.name), pad(l.versions, lineTok), B(l.more), l.now.state, OI(l.now.size), OT(l.now.sha256), B(l.now.unrecorded), B(l.now.app)].join(' ');
const viewTok = v => [T(v.id), T(v.baseId), v.state, v.baseState, B(v.viewable), OT(v.reason), wireTok(v.reasonI18n), OT(v.text), OT(v.baseText), B(v.image)].join(' ');

function shaped(out, packet) {
  const lair = JSON.stringify(out), spec = JSON.stringify(wf(out));
  return {spec, lair, tag: spec === lair ? '-' : 'KD-?', packet};
}
const cardCase = (card, halted = false, auto = undefined) => shaped(LAIR.workCardOf(card, halted, auto), `c ${cardTok(card, halted, auto)}`);
const lineCase = r => shaped(LAIR.appActionLineOf(r), `p ${recTok(r)}`);
const listCase = l => shaped(LAIR.fileVersionListOf(l), `l ${listTok(l)}`);
const viewCase = v => shaped(LAIR.fileVersionViewOf(v), `v ${viewTok(v)}`);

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
const optStr = () => (rnd() < 0.5 ? undefined : text());
const optNull = () => (rnd() < 0.4 ? pick([undefined, null]) : text());
const nat = () => pick([0, 1, 2, 7, 42, 1500, 123456789, 9007199254740991]);
const small = () => pick([0, 1, 2, 3, 10, 50]);
const list = (f, n = 4) => Array.from({length: int(n)}, f);
const VSTAT = ['planned', 'done', 'skipped'], CSTATE = ['working', 'done', 'waiting-user', 'blocked'];
const EFFECTS = ['read', 'view', 'change'], OUTCOMES = ['done', 'accepted', 'blocked', 'conflict', 'partial', 'failed', 'unknown'];
const VKINDS = ['ai', 'app', 'outside', 'op', 'overlap', 'first', 'now'], VSTATES = ['present', 'absent', 'unknown', 'gone'];
const FLAGS = ['mixed', 'incomplete', 'unrecorded', 'app', 'unconfirmed'], FKINDS = ['file', 'exec', 'link'], NSTATES = ['present', 'absent', 'link', 'other'];
const ENGINES = ['claude', 'codex', 'grok', 'x"y', '', '에이전트'];
const card = () => {
  const c = {deliverable: text(), done: list(text, 5), updatedAt: pick(['2026-12-10T01:51:00.000Z', '', 't😀'])};
  if (rnd() < 0.6) { c.targets = {confirmed: nat(), candidate: nat(), unknown: pick([0, 1, 3, 100, 123456]) }; optSet(c.targets, 'note', rnd() < 0.5 ? pick([undefined, null]) : text()); }
  if (rnd() < 0.6) c.verify = list(() => ({label: text(), status: pick(VSTAT)}), 6);
  if (rnd() < 0.5) c.conflicts = list(text, 4);
  if (rnd() < 0.6) c.state = pick(CSTATE);
  if (rnd() < 0.5) c.by = {sessionId: 's', turnId: pick(['', 't1', text()])};
  return c;
};
const display = () => {
  const d = {};
  if (rnd() < 0.5) d.effect = pick(EFFECTS);
  if (rnd() < 0.5) d.outcome = pick(OUTCOMES);
  if (rnd() < 0.5) d.detail = pick(['', text()]);
  if (rnd() < 0.5) d.detailI18n = wireValue();
  return d;
};
const record = () => {
  const r = {id: pick(['a1', '', '😀"']), action: pick(['changes.commit', '', 'x']), summary: text(), at: pick(['2026-12-10', '']), ok: rnd() < 0.5, auto: rnd() < 0.5};
  if (rnd() < 0.75) r.display = display();
  return r;
};
const untitled = () => (rnd() < 0.3 ? {delegations: nat(), children: nat(), attachments: nat()} : undefined);
const sourceRec = () => {
  const s = {id: pick(['c1', '']), at: pick(['t', ''])};
  for (const k of ['sessionId', 'turnId', 'title']) optSet(s, k, rnd() < 0.5 ? pick([undefined, null]) : text());
  optSet(s, 'untitled', untitled());
  if (rnd() < 0.3) s.deleted = true;
  return s;
};
const line = () => {
  const l = {id: pick(['now', 'c9', '']), kind: pick(VKINDS), at: pick(['2026-12-10T00:00:00.000Z', '']), state: pick(VSTATES), flags: list(() => pick(FLAGS), 4)};
  if (rnd() < 0.5) l.fileKind = pick(FKINDS);
  if (rnd() < 0.5) l.size = nat();
  for (const k of ['sha256', 'sessionId', 'turnId', 'title', 'model']) optSet(l, k, rnd() < 0.5 ? pick([undefined, null]) : text());
  if (rnd() < 0.4) l.engine = pick(ENGINES);
  optSet(l, 'untitled', untitled());
  if (rnd() < 0.2) l.deleted = true;
  if (rnd() < 0.4) l.added = nat();
  if (rnd() < 0.4) l.removed = nat();
  if (rnd() < 0.4) l.sources = list(sourceRec, 5);
  return l;
};
const now = () => {
  const n = {state: pick(NSTATES), unrecorded: rnd() < 0.5, app: rnd() < 0.5};
  if (rnd() < 0.5) n.size = nat();
  if (rnd() < 0.5) n.sha256 = pick(['', 'ab12', text()]);
  return n;
};
const fileList = () => {
  const l = {name: pick(['a.ts', '', '경로/파일 "x".md', text()]), versions: list(line, 6), now: now()};
  if (rnd() < 0.4) l.more = true;
  return l;
};
const view = () => {
  const v = {id: pick(['c1', '']), baseId: pick(['c0', 'now', '']), state: pick(VSTATES), baseState: pick(VSTATES), viewable: rnd() < 0.5};
  optSet(v, 'reason', rnd() < 0.5 ? undefined : text());
  if (rnd() < 0.4) v.reasonI18n = wireValue();
  optSet(v, 'text', rnd() < 0.6 ? undefined : text());
  optSet(v, 'baseText', rnd() < 0.6 ? undefined : text());
  if (rnd() < 0.3) v.image = true;
  return v;
};

const rows = [];
const emit = c => rows.push([JSON.stringify(c.spec), JSON.stringify(c.lair), `${c.tag} ${c.packet}`].join('\t'));
const base = {deliverable: 'D', done: [], updatedAt: 'u'};
// ---- fixed boundaries: work card ----
emit(cardCase(base));
emit(cardCase({...base, done: ['a', '', '😀"\\']}, true, {count: 0, stopped: false}));
emit(cardCase(base, false, {count: 2, stopped: true}));
for (const targets of [{confirmed: 0, candidate: 0, unknown: 0}, {confirmed: 1, candidate: 2, unknown: 3, note: 'n'}, {confirmed: 1, candidate: 2, unknown: 3, note: ''},
  {confirmed: 9007199254740991, candidate: 9007199254740991, unknown: 9007199254740988}, {confirmed: 1, candidate: 2, unknown: 3, note: null}])
  for (const verify of [undefined, [], [{label: 'l', status: 'planned'}], [{label: 'a', status: 'done'}, {label: 'b', status: 'skipped'}, {label: 'c', status: 'planned'}, {label: '', status: 'planned'}]])
    emit(cardCase({...base, targets, verify}, false));
for (const state of [undefined, ...CSTATE]) for (const halted of [false, true]) for (const turnId of [undefined, '', 'turn-1'])
  emit(cardCase({...base, state, ...(turnId === undefined ? {} : {by: {sessionId: 's', turnId}}), conflicts: state ? [] : undefined, verify: halted ? [] : undefined}, halted));
for (const status of VSTAT) emit(cardCase({...base, verify: [{label: 'x', status}], targets: {confirmed: 0, candidate: 0, unknown: 5}}));
emit(cardCase({...base, conflicts: ['x', '😀', '"']}));
emit(cardCase({...base, done: Array.from({length: 60}, (_, i) => `step ${i}`), verify: Array.from({length: 40}, (_, i) => ({label: `v${i}`, status: VSTAT[i % 3]}))}));
// ---- app action line ----
const rec0 = {id: 'i', action: 'a.b', summary: 's', at: 't', ok: true, auto: false};
emit(lineCase(rec0));
emit(lineCase({...rec0, ok: false, auto: true}));
emit(lineCase({...rec0, display: {}}));
for (const effect of [undefined, ...EFFECTS]) for (const outcome of [undefined, ...OUTCOMES]) for (const detail of [undefined, '', 'd "x"'])
  emit(lineCase({...rec0, display: {...(effect ? {effect} : {}), ...(outcome ? {outcome} : {}), ...(detail === undefined ? {} : {detail})}}));
for (const v of [undefined, null, 'k', 7, ['k'], {}, {key: ''}, {key: 5}, {key: 'k'}, {key: 'k', args: undefined}, {key: 'k', args: null}, {key: 'k', args: {}},
  {key: 'k', args: []}, {key: 'k', args: 'x'}, {key: 'k', args: {a: 's'}}, {key: 'k', args: {a: 1, b: '/x'}}, {key: 'k', args: {a: NaN}}, {key: 'k', args: {a: Infinity}},
  {key: 'k', args: {a: null}}, {key: 'k', args: {a: true}}, {key: 'k', args: {a: {}}}, {key: 'k', args: {a: -0}}, {key: 'k', args: {a: 1e21}}, {key: 'k', extra: 1},
  {key: 'a'.repeat(200)}, {key: 'a'.repeat(201)}, {key: '😀'.repeat(100)}, {key: '😀'.repeat(100) + 'a'}, {key: '"\\\n\u0001'}]) {
  emit(lineCase({...rec0, display: {detailI18n: v}}));
  emit(lineCase({...rec0, display: {detail: 'd', detailI18n: v}}));
  emit(lineCase({...rec0, display: {effect: 'read', outcome: 'done', detail: 'd', detailI18n: v}}));
  emit(viewCase({id: 'a', baseId: 'b', state: 'present', baseState: 'absent', viewable: false, reasonI18n: v, reason: 'r'}));
  emit(viewCase({id: 'a', baseId: 'b', state: 'gone', baseState: 'unknown', viewable: true, reasonI18n: v}));
}
// ---- file version list / view ----
const now0 = {state: 'present', unrecorded: false, app: false};
const line0 = {id: 'c1', kind: 'ai', at: 't', state: 'present', flags: []};
emit(listCase({name: 'n', versions: [], now: now0}));
emit(listCase({name: 'n', versions: [], more: true, now: {state: 'other', unrecorded: true, app: true, size: 0, sha256: ''}}));
for (const kind of VKINDS) for (const state of VSTATES) emit(listCase({name: 'f', versions: [{...line0, kind, state}], now: now0}));
for (const flags of [[], ['mixed'], FLAGS, ['app', 'app']]) emit(listCase({name: 'f', versions: [{...line0, flags}], now: now0}));
for (const fileKind of FKINDS) emit(listCase({name: 'f', versions: [{...line0, fileKind, size: 0, added: 0, removed: 0}], now: now0}));
for (const state of NSTATES) emit(listCase({name: 'f', versions: [line0], now: {state, unrecorded: true, app: false, size: 9007199254740991, sha256: 'ff'}}));
emit(listCase({name: 'f', versions: [{...line0, sessionId: '', turnId: '', title: '', engine: '', model: '', sha256: '', deleted: true,
  untitled: {delegations: 0, children: 1, attachments: 2}, sources: []}], now: now0}));
emit(listCase({name: 'f', versions: [{...line0, sources: [{id: 's1', at: 't'}, {id: 's2', at: 't', sessionId: 'x', turnId: 'y', title: 'z', deleted: true, untitled: {delegations: 1, children: 2, attachments: 3}}]}, {...line0, id: 'c2', kind: 'now'}], now: now0}));
emit(listCase({name: 'f', versions: [{...line0, sessionId: null, title: undefined, model: null, size: undefined, sources: undefined}], now: now0}));
emit(listCase({name: 'f', versions: Array.from({length: 30}, (_, i) => ({...line0, id: `c${i}`, sources: Array.from({length: 20}, (_, j) => ({id: `s${j}`, at: 't'}))})), now: now0}));
emit(viewCase({id: 'a', baseId: 'b', state: 'present', baseState: 'present', viewable: true}));
for (const state of VSTATES) for (const baseState of VSTATES) for (const viewable of [false, true])
  emit(viewCase({id: 'a', baseId: 'b', state, baseState, viewable, text: viewable ? 't' : undefined, baseText: viewable ? '' : undefined, image: viewable ? undefined : true}));
for (const reason of [undefined, '', 'too large', '"\\\n']) for (const image of [undefined, true])
  emit(viewCase({id: 'a', baseId: 'b', state: 'unknown', baseState: 'gone', viewable: false, reason, image}));
// ---- random ----
for (let i = 0, total = Number(values.random); i < total; i++) {
  const r = rnd();
  if (r < 0.3) emit(cardCase(card(), rnd() < 0.5, rnd() < 0.5 ? undefined : {count: nat(), stopped: rnd() < 0.5}));
  else if (r < 0.5) emit(lineCase(record()));
  else if (r < 0.85) emit(listCase(fileList()));
  else emit(viewCase(view()));
}
process.stdout.write(rows.join('\n') + '\n');
