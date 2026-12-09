// LMAP-WM judge: Lair src/remote/phone-shapes.ts at 473016308 (put, putI18n, putI18nList, scrubWireArgs, scrub, docLocOf, webEvidenceOf,
// evidenceOf, evidenceOpenOf, replacePreviewOf, replacedOf) and src/shared/i18n/wire.ts (isWireText), exact line cuts run as Lair.
// Output rows: spec<TAB>lair<TAB>packet, packet = "<tag> <kind> <fields>". The answer is the JSON.stringify text of the shaped object.
// The spec lane makes every string well formed (toWellFormed); the lair lane is the raw Lair text. No cut here slices inside a surrogate
// pair, so the lanes agree on every generated row (a row where they differ would carry the tag KD-?).
// Host scope (both lanes alike): the record field types of src/shared/evidence-types.ts, contracts.ts (EvidenceOpen) and
// project-files-types.ts. The packet carries text fields as UTF-8, counts as integers, enums as codes, `*?: true` flags as booleans
// (false is absent). Each `fooI18n` value arrives after the host's typeof reads of isWireText (`-` when it is not an object with a string
// key and a plain-object `args`); a `fooI18n` list arrives as `-` (not an array) or `L <n> <slot>*` with a slot `n` (null), `b` (anything the
// typeof reads refuse) or a wire token. Pruv decides the empty key, the key length, the argument value types, the list length, every and some.
// Not generated (documented): `dropped` keys in another order than searches, sources, cited (the typed object is written in that order),
// and sourceReadOf / projectRelative / sourceListOf / documentViewOf / projectsOf (PLAN-118, host).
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
const PS = 'src/remote/phone-shapes.ts', WT = 'src/shared/i18n/wire.ts', PIN = '473016308';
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
expect(PS, 55, 'export function putI18nList('); expect(PS, 62, '}');
expect(PS, 1185, 'const PATH_START ='); expect(PS, 1187, 'export function scrubWireArgs('); expect(PS, 1191, 'export function scrub(text: string): string {'); expect(PS, 1213, '}');
expect(PS, 1215, 'function docLocOf('); expect(PS, 1220, '}');
expect(PS, 1222, 'function webEvidenceOf('); expect(PS, 1239, '}');
expect(PS, 1242, 'export function evidenceOf('); expect(PS, 1264, '}');
expect(PS, 1309, 'export function evidenceOpenOf('); expect(PS, 1316, '}');
expect(PS, 1322, 'export function replacePreviewOf('); expect(PS, 1331, '}');
expect(PS, 1334, 'export function replacedOf('); expect(PS, 1339, '}');
expect(WT, 39, 'export function isWireText(value: unknown): value is WireText {'); expect(WT, 46, '}');
const CUTS = [[PS, 44, 46], [PS, 49, 52], [PS, 55, 62], [PS, 1185, 1213], [PS, 1215, 1220], [PS, 1222, 1239], [PS, 1242, 1264], [PS, 1309, 1316],
  [PS, 1322, 1331], [PS, 1334, 1339], [WT, 39, 46]];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([f, a, b]) => [f, cut(f, a, b)])));
  process.exit(0);
}

const code = CUTS.map(([f, a, b]) => cut(f, a, b)).join('\n').replace(/^export /gm, '');
const EXPORTS = 'return {evidenceOf, evidenceOpenOf, replacePreviewOf, replacedOf};';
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
// A `fooI18n` list: `-` when it is not an array, else the slots (n null, b refused by the typeof reads, or a wire token).
const slotTok = x => (x === null ? 'n' : wireTok(x) === '-' ? 'b' : wireTok(x));
const listTok = v => (Array.isArray(v) ? `L ${v.length}${v.map(x => ' ' + slotTok(x)).join('')}` : '-');
const strs = list => `${list.length}${list.map(t => ' ' + T(t)).join('')}`;
const KIND = {pdf: 'p', docx: 'd', xlsx: 'x', csv: 'c', text: 't', image: 'i', unknown: 'u', unsupported: 's'};
const ORIGIN = {request: 'r', project: 'p'};
const MODE = {full: 'f', search: 's'};
const CONTROL = {enforced: 'e', 'search-only': 's', none: 'n'};
const STATUS = {ok: 'o', empty: 'e', failed: 'f', unknown: 'u'};
const STATE = {opened: 'o', listed: 'l', 'open-failed': 'f', 'open-unknown': 'u', 'same-host': 's', trimmed: 't', unknown: 'k'};
const REASON = {changed: 'c', missing: 'm', removed: 'r', unavailable: 'u'};
const locTok = l => {
  switch (l.kind) {
    case 'page': return `P ${l.page}`;
    case 'block': return `B ${l.from} ${l.to}`;
    case 'cells': return `C ${T(l.sheet)} ${T(l.range)} ${l.row1} ${l.row2} ${l.col1} ${l.col2}`;
    case 'lines': return `L ${l.from} ${l.to}`;
    case 'image': return 'I';
    default: throw new Error('loc');
  }
};
const sourceTok = s => [s.n, T(s.name), KIND[s.kind], ORIGIN[s.origin], OT(s.attachmentId), OT(s.projectId), OT(s.sourceId), MODE[s.mode], s.included, s.total,
  strs(s.omitted ?? []), listTok(s.omittedI18n), strs(s.notes ?? []), listTok(s.notesI18n)].join(' ');
const citeTok = c => [c.s, c.c, locTok(c.loc), OT(c.turnId)].join(' ');
const skippedTok = k => [T(k.name), ORIGIN[k.origin], T(k.reason), wireTok(k.reasonI18n)].join(' ');
const searchTok = s => [s.i, T(s.q), STATUS[s.status], OT(s.error)].join(' ');
const wsourceTok = s => [s.n, T(s.url), T(s.host), OT(s.title), B(s.outOfScope)].join(' ');
const wciteTok = c => [T(c.url), STATE[c.state], c.ref ? `R ${c.ref.n} ${OT(c.ref.turnId)}` : '-', B(c.outOfScope)].join(' ');
const droppedTok = d => (d ? `D ${OI(d.searches)} ${OI(d.sources)} ${OI(d.cited)}` : '-');
const webTok = w => (w ? ['V', B(w.policy.off === true), w.policy.sites ? `1 ${strs(w.policy.sites)}` : '0', CONTROL[w.policy.control],
  w.searches.length, ...w.searches.map(searchTok), w.sources.length, ...w.sources.map(wsourceTok), w.cited.length, ...w.cited.map(wciteTok), droppedTok(w.dropped)].join(' ') : '-');
const evidenceTok = e => ['e', e.sources.length, ...e.sources.map(sourceTok), e.cited.length, ...e.cited.map(citeTok), strs(e.unknown), OI(e.citedDropped), OI(e.itemsDropped),
  OI(e.sourcesDropped), (e.skipped ?? []).length, ...(e.skipped ?? []).map(skippedTok), webTok(e.web)].join(' ');
const openTok = o => ['o', o.s, o.c, T(o.name), KIND[o.kind], ORIGIN[o.origin], locTok(o.loc), T(o.definedIn), B(o.match), o.reason ? REASON[o.reason] : '-', OT(o.reasonText),
  OT(o.excerpt), o.excerptAt ? `A ${o.excerptAt.offset} ${OI(o.excerptAt.line)}` : '-'].join(' ');
const matchTok = m => [m.line, m.start, m.end, T(m.text), T(m.after), T(m.lineText), OI(m.lineOffset)].join(' ');
const previewTok = p => ['p', p.files.length, ...p.files.flatMap(f => [T(f.path), T(f.version), f.matches.length, ...f.matches.map(matchTok)]), p.skipped.length,
  ...p.skipped.map(k => [T(k.path), T(k.reason), wireTok(k.reasonI18n)].join(' ')), B(p.truncated), OT(p.truncatedReason), wireTok(p.truncatedReasonI18n)].join(' ');
const replacedTok = r => ['d', r.files.length, ...r.files.map(f => `${T(f.path)} ${f.count}`), r.skipped.length,
  ...r.skipped.map(k => [T(k.path), OI(k.line), T(k.reason), wireTok(k.reasonI18n)].join(' '))].join(' ');

function shaped(fn, item, packet) {
  const out = fn(item);
  const lair = JSON.stringify(out), spec = JSON.stringify(wf(out));
  return {spec, lair, tag: spec === lair ? '-' : /\\ud[89a-f][0-9a-f]{2}/i.test(lair) ? 'KD-TN1' : 'KD-?', packet};
}
const evidenceCase = e => shaped(LAIR.evidenceOf, e, evidenceTok(e));
const openCase = o => shaped(LAIR.evidenceOpenOf, o, openTok(o));
const previewCase = p => shaped(LAIR.replacePreviewOf, p, previewTok(p));
const replacedCase = r => shaped(LAIR.replacedOf, r, replacedTok(r));

// ---- random inputs (xorshift, seeded) ----
let st = BigInt(Number(values.seed) * 2654435761 + 1) & 0xffffffffffffffffn;
const rnd = () => { st ^= (st << 13n) & 0xffffffffffffffffn; st ^= st >> 7n; st ^= (st << 17n) & 0xffffffffffffffffn; return Number(st % 1000003n) / 1000003; };
const int = n => Math.floor(rnd() * n);
const pick = list => list[int(list.length)];
const CH = ['a', 'Z', '1', ' ', '\n', '\t', '"', "'", '(', ')', ':', '=', '[', ',', '/', '\\', '~', '.', '-', '+', '#', '**', '가', '😀', 'é', '\u0000', '\u001f',
  '\u007f', ' ', ' ', ' ', '　', '﻿', '{', '}', 'http://', 'C:\\', '/Users/'];
const word = n => { let s = ''; for (let i = 0; i < n; i++) s += pick(CH); return s; };
const PATHY = ['/abs/path', '파일 /Users/me/a b.txt 를 못 씀', '(/Users/me/x (y)/z) 뒤', '"/a/b" 뒤', "'C:\\Users\\x' 뒤", 'see https://example.com/a?b=1 now', 'at ~/x/y',
  'a / b', 'a/b', '//host/share', '\\\\srv\\share', 'x:/y', 'k=/v', '[/p]', ',/p', ':/p', '(/p', '(/p(q)', '"/p', 'a "/p" b "/q" c', '/', ' / ', 'a /b c', 'ftp://x',
  '1:// y', 'a+b.c://z', '/p'.repeat(30) + ' tail', Array.from({length: 25}, (_, i) => `("/p${i}")`).join(' ')];
const text = () => pick(['', 'plain', 'x"\\\n', '😀', 'k'.repeat(300), word(int(8)), word(int(40)), pick(PATHY), pick(PATHY), pick(PATHY), pick(PATHY), 'pre ' + pick(PATHY) + ' post']);
const optText = () => (rnd() < 0.35 ? pick([undefined, null]) : text());
const optU = () => (rnd() < 0.5 ? undefined : text());
const count = () => pick([0, 1, 7, 42, 1500, 9007199254740991, 1234567890123]);
const WIRE_KEYS = ['wire.k', 'k', '', 'a'.repeat(200), 'a'.repeat(201), '😀'.repeat(100), '😀'.repeat(101), '가'.repeat(200)];
const ARG_VALUES = ['s', '', '😀"\\', '/Users/me/x', '(/a/b) c', '"/p" q', 0, -0, 1.5, 1e21, 1e-7, NaN, Infinity, -Infinity, null, true, {}, [], undefined, 'a'.repeat(150), 'x '.repeat(20) + '/p'];
const wireValue = () => {
  const r = rnd();
  if (r < 0.25) return undefined;
  if (r < 0.32) return pick([null, 'k', 3, ['k'], {args: {}}, {key: 5}, {key: 'k', args: null}, {key: 'k', args: ['x']}, {key: 'k', args: 'x'}]);
  const v = {key: pick(WIRE_KEYS)};
  if (rnd() < 0.65) {
    const args = {};
    for (let i = 0, n = int(4); i < n; i++) args[pick(['n', 'path', '2', '0', 'b"', '😀', 'x' + i])] = pick(ARG_VALUES);
    v.args = args;
  }
  if (rnd() < 0.1) v.extra = 'dropped';
  return v;
};
const wireOrNull = () => (rnd() < 0.3 ? null : wireValue());
// A `fooI18n` list for a raw list of length n: usually the same length, sometimes not, sometimes absent or not an array.
const i18nList = n => {
  const r = rnd();
  if (r < 0.25) return undefined;
  if (r < 0.3) return pick([null, 'x', {}, 7]);
  const len = r < 0.45 ? Math.max(0, n + pick([-1, 1, 2])) : n;
  return Array.from({length: len}, () => wireOrNull());
};
const locs = () => pick([{kind: 'page', page: count()}, {kind: 'block', from: count(), to: count()}, {kind: 'lines', from: count(), to: count()}, {kind: 'image'},
  {kind: 'cells', sheet: text(), range: pick(['A1:B2', '', 'a"b']), row1: count(), row2: count(), col1: count(), col2: count()}]);
const mkSource = n => {
  const s = {n, name: text(), kind: pick(Object.keys(KIND)), origin: pick(Object.keys(ORIGIN)), sourceVersion: 'v', version: 'w', mode: pick(Object.keys(MODE)), included: count(), total: count(),
    omitted: Array.from({length: int(4)}, text), notes: Array.from({length: int(4)}, text)};
  for (const k of ['attachmentId', 'projectId', 'sourceId']) if (rnd() < 0.5) s[k] = optText();
  const oi = i18nList(s.omitted.length), ni = i18nList(s.notes.length);
  if (oi !== undefined) s.omittedI18n = oi;
  if (ni !== undefined) s.notesI18n = ni;
  return s;
};
const cite = () => { const c = {s: count(), c: count(), loc: locs()}; if (rnd() < 0.5) c.turnId = optText(); if (c.turnId === undefined) delete c.turnId; return c; };
const skipped = () => { const k = {name: text(), origin: pick(Object.keys(ORIGIN)), reason: text()}; const w = wireValue(); if (w !== undefined) k.reasonI18n = w; return k; };
const web = () => {
  const w = {policy: {control: pick(Object.keys(CONTROL))}, searches: [], sources: [], cited: []};
  if (rnd() < 0.4) w.policy.off = true;
  if (rnd() < 0.5) w.policy.sites = Array.from({length: int(4)}, text);
  for (let i = 0, n = int(4); i < n; i++) { const s = {i: i + 1, q: text(), status: pick(Object.keys(STATUS))}; if (rnd() < 0.5) s.error = optU(); if (s.error === undefined) delete s.error; w.searches.push(s); }
  for (let i = 0, n = int(4); i < n; i++) {
    const s = {n: i + 1, url: text(), host: text(), from: [1]};
    if (rnd() < 0.5) s.title = optU();
    if (s.title === undefined) delete s.title;
    if (rnd() < 0.3) s.outOfScope = true;
    w.sources.push(s);
  }
  for (let i = 0, n = int(4); i < n; i++) {
    const c = {url: text(), state: pick(Object.keys(STATE))};
    if (rnd() < 0.5) { c.ref = {n: count()}; if (rnd() < 0.5) c.ref.turnId = optText(); if (c.ref.turnId === undefined) delete c.ref.turnId; }
    if (rnd() < 0.3) c.outOfScope = true;
    w.cited.push(c);
  }
  if (rnd() < 0.5) { w.dropped = {}; for (const k of ['searches', 'sources', 'cited']) if (rnd() < 0.5) w.dropped[k] = count(); }
  return w;
};
const evidence = () => {
  const e = {sources: Array.from({length: int(4)}, (_, i) => mkSource(i + 1)), items: [], cited: Array.from({length: int(4)}, cite), unknown: Array.from({length: int(3)}, text)};
  for (const k of ['citedDropped', 'itemsDropped', 'sourcesDropped']) if (rnd() < 0.3) e[k] = count();
  if (rnd() < 0.6) e.skipped = Array.from({length: int(4)}, skipped);
  if (rnd() < 0.5) e.web = web();
  return e;
};
const open = () => {
  const o = {s: count(), c: count(), name: text(), kind: pick(Object.keys(KIND)), origin: pick(Object.keys(ORIGIN)), loc: locs(), definedIn: text(), match: rnd() < 0.5};
  if (rnd() < 0.5) o.reason = pick(Object.keys(REASON));
  if (rnd() < 0.5) o.reasonText = optU();
  if (rnd() < 0.5) o.excerpt = optU();
  if (rnd() < 0.5) { o.excerptAt = {offset: count()}; if (rnd() < 0.5) o.excerptAt.line = count(); }
  return o;
};
const match = () => { const m = {line: count(), start: count(), end: count(), text: text(), after: text(), lineText: text()}; if (rnd() < 0.4) m.lineOffset = count(); return m; };
const preview = () => {
  const p = {files: Array.from({length: int(3)}, () => ({path: text(), version: pick(['v', '', 'a'.repeat(64)]), matches: Array.from({length: int(3)}, match)})),
    skipped: Array.from({length: int(3)}, () => { const k = {path: text(), reason: text()}; const w = wireValue(); if (w !== undefined) k.reasonI18n = w; return k; }), truncated: rnd() < 0.5};
  if (rnd() < 0.5) p.truncatedReason = optU();
  if (rnd() < 0.5) { const w = wireValue(); if (w !== undefined) p.truncatedReasonI18n = w; }
  return p;
};
const replaced = () => ({files: Array.from({length: int(3)}, () => ({path: text(), count: count()})),
  skipped: Array.from({length: int(3)}, () => { const k = {path: text(), reason: text()}; if (rnd() < 0.5) k.line = count(); const w = wireValue(); if (w !== undefined) k.reasonI18n = w; return k; })});

const rows = [];
const emit = c => rows.push([JSON.stringify(c.spec), JSON.stringify(c.lair), `${c.tag} ${c.packet}`].join('\t'));
// ---- fixed boundaries ----
const S0 = {n: 1, name: 'n', kind: 'pdf', origin: 'request', sourceVersion: 'v', version: 'w', mode: 'full', included: 1, total: 2, omitted: [], notes: []};
const E0 = {sources: [], items: [], cited: [], unknown: []};
const W1 = {key: 'k'}, W2 = {key: 'k', args: {a: 1, b: '/x/y'}};
emit(evidenceCase(E0));
for (const kind of Object.keys(KIND)) for (const origin of Object.keys(ORIGIN)) for (const mode of Object.keys(MODE)) emit(evidenceCase({...E0, sources: [{...S0, kind, origin, mode}]}));
for (const extra of [{attachmentId: 'a'}, {projectId: 'p', sourceId: 's'}, {attachmentId: ''}, {attachmentId: null, projectId: undefined}, {attachmentId: 'a', projectId: 'p', sourceId: 's'}])
  emit(evidenceCase({...E0, sources: [{...S0, ...extra}]}));
// omitted / notes with every i18n list shape
const LISTS = [undefined, null, 'x', {}, [], [null], [W1], [null, W1], [W1, null], [null, null], [W1, W2], [W1, {key: ''}], [W1, 5], [W1, undefined], [W1, 'k'], [W1, {key: 'k', args: {a: NaN}}],
  [W1, {key: 'k', args: {a: null}}], [W1, {key: 'k', args: {a: '/p/q'}}], [{key: 'a'.repeat(201)}], [{key: 'a'.repeat(200)}], [W1, ['k']], [W1, {args: {}}], [W1, {key: 'k', args: []}],
  [{key: 'k', args: {p: '(/Users/x) y', q: 2}}, null]];
for (const field of ['omitted', 'notes']) for (const raw of [[], ['a'], ['a', 'b'], ['/p/q', '(/x/y) z', 'k'], ['', '']]) for (const list of LISTS)
  emit(evidenceCase({...E0, sources: [{...S0, [field]: raw, [`${field}I18n`]: list}]}));
for (const raw of [['a'], ['a', 'b']]) for (const list of [[W1], [W1, W2], [null, W1]]) emit(evidenceCase({...E0, sources: [{...S0, omitted: raw, omittedI18n: list, notes: raw, notesI18n: list}]}));
emit(evidenceCase({...E0, sources: [{...S0, omitted: ['a'], omittedI18n: [W1]}, {...S0, n: 2, notes: ['b'], notesI18n: [null]}, {...S0, n: 3, omitted: ['c'], notes: ['d'], omittedI18n: [null], notesI18n: [W1]}]}));
for (const loc of [{kind: 'page', page: 0}, {kind: 'page', page: 9007199254740991}, {kind: 'block', from: 1, to: 2}, {kind: 'lines', from: 0, to: 0}, {kind: 'image'},
  {kind: 'cells', sheet: '', range: '', row1: 1, row2: 2, col1: 3, col2: 4}, {kind: 'cells', sheet: 'Sheet "1"', range: 'A1:C9', row1: 1, row2: 9, col1: 1, col2: 3}])
  for (const turnId of [undefined, null, '', 't']) {
    emit(evidenceCase({...E0, cited: [{s: 1, c: 2, loc, turnId}]}));
    emit(openCase({s: 1, c: 2, name: 'n', kind: 'pdf', origin: 'request', loc, definedIn: 'd', match: true}));
  }
for (const unknown of [[], ['S9-1'], ['a"b', '', '😀']]) emit(evidenceCase({...E0, unknown}));
for (const extra of [{}, {citedDropped: 0}, {itemsDropped: 3}, {sourcesDropped: 1}, {citedDropped: 1, itemsDropped: 2, sourcesDropped: 3}, {citedDropped: null, itemsDropped: undefined}])
  emit(evidenceCase({...E0, ...extra}));
const SK = {name: 'n', origin: 'request', reason: 'r'};
for (const skippedList of [undefined, [], [SK], [{...SK, reason: ''}], [{...SK, reason: '파일 /Users/me/a b.txt 를 못 씀', reasonI18n: W2}], [{...SK, reasonI18n: W1}, {...SK, origin: 'project'}],
  [{...SK, reasonI18n: {key: ''}}], [{...SK, reasonI18n: {key: 'k', args: {a: Infinity}}}], [{...SK, reasonI18n: null}], [{...SK, reasonI18n: {key: 'k', args: {p: '"/a/b" c'}}}]])
  emit(evidenceCase({...E0, skipped: skippedList}));
// scrub shapes in every scrubbed slot
for (const t of PATHY) {
  emit(evidenceCase({...E0, sources: [{...S0, omitted: [t], notes: [t]}], skipped: [{...SK, reason: t, reasonI18n: {key: 'k', args: {p: t}}}]}));
  emit(openCase({s: 1, c: 1, name: t, kind: 'text', origin: 'project', loc: {kind: 'image'}, definedIn: t, match: false, reason: 'changed', reasonText: t, excerpt: t}));
  emit(previewCase({files: [], skipped: [{path: t, reason: t, reasonI18n: {key: 'k', args: {p: t}}}], truncated: true, truncatedReason: t, truncatedReasonI18n: {key: 'k', args: {p: t}}}));
  emit(replacedCase({files: [], skipped: [{path: t, line: 3, reason: t, reasonI18n: {key: 'k', args: {p: t}}}]}));
}
// web
const WB = {policy: {control: 'enforced'}, searches: [], sources: [], cited: []};
for (const control of Object.keys(CONTROL)) for (const off of [undefined, true]) for (const sites of [undefined, [], ['a.com'], ['a.com', '', '"x"']])
  emit(evidenceCase({...E0, web: {...WB, policy: {control, off, sites}}}));
for (const s of [{i: 1, q: 'q', status: 'ok'}, {i: 2, q: '', status: 'failed', error: ''}, {i: 3, q: 'q"', status: 'empty', error: 'oops /Users/me/x'}, {i: 4, q: 'q', status: 'unknown', error: '(/a/b) c'},
  {i: 5, q: '😀', status: 'failed', error: undefined}, {i: 6, q: 'q', status: 'failed', error: null}])
  emit(evidenceCase({...E0, web: {...WB, searches: [s]}}));
for (const s of [{n: 1, url: 'u', host: 'h'}, {n: 2, url: 'u', host: 'h', title: ''}, {n: 3, url: 'u"', host: 'h', title: 't', outOfScope: true}, {n: 4, url: '', host: '', title: null}, {n: 5, url: 'u', host: 'h', outOfScope: undefined}])
  emit(evidenceCase({...E0, web: {...WB, sources: [s]}}));
for (const state of Object.keys(STATE)) for (const ref of [undefined, {n: 1}, {n: 2, turnId: 't'}, {n: 3, turnId: ''}, {n: 4, turnId: null}]) for (const outOfScope of [undefined, true])
  emit(evidenceCase({...E0, web: {...WB, cited: [{url: 'u', state, ref, outOfScope}]}}));
for (const dropped of [undefined, {}, {searches: 1}, {sources: 2}, {cited: 3}, {searches: 1, sources: 2}, {searches: 1, cited: 3}, {sources: 2, cited: 3}, {searches: 0, sources: 0, cited: 0},
  {searches: 1, sources: undefined, cited: 3}])
  emit(evidenceCase({...E0, web: {...WB, dropped}}));
emit(evidenceCase({...E0, web: {...WB, searches: [{i: 1, q: 'a', status: 'ok'}, {i: 2, q: 'b', status: 'failed', error: 'e'}], sources: [{n: 1, url: 'u', host: 'h'}, {n: 2, url: 'v', host: 'g', title: 't'}],
  cited: [{url: 'u', state: 'opened'}, {url: 'v', state: 'trimmed', ref: {n: 2}}], dropped: {cited: 1}}, sources: [S0], cited: [{s: 1, c: 1, loc: {kind: 'image'}}]}));
// open
const O0 = {s: 1, c: 2, name: 'n', kind: 'pdf', origin: 'request', loc: {kind: 'page', page: 1}, definedIn: 'd', match: true};
for (const extra of [{}, {match: false}, {reason: 'changed'}, {reason: 'missing'}, {reason: 'removed'}, {reason: 'unavailable'}, {reason: undefined}, {reasonText: ''}, {reasonText: 'r'}, {reasonText: null},
  {reasonText: 'gone /Users/me/x'}, {excerpt: ''}, {excerpt: 'e /Users/me/x'}, {excerpt: null}, {excerptAt: {offset: 0}}, {excerptAt: {offset: 5, line: 0}}, {excerptAt: {offset: 5, line: 9}}, {excerptAt: {offset: 5, line: undefined}},
  {match: false, reason: 'changed', reasonText: 'x', excerpt: 'y', excerptAt: {offset: 1, line: 2}}])
  emit(openCase({...O0, ...extra}));
for (const kind of Object.keys(KIND)) for (const origin of Object.keys(ORIGIN)) emit(openCase({...O0, kind, origin}));
// preview / replaced
const M0 = {line: 1, start: 0, end: 3, text: 'abc', after: 'xyz', lineText: 'abc def'};
for (const extra of [{}, {lineOffset: 0}, {lineOffset: 12}, {lineOffset: undefined}])
  emit(previewCase({files: [{path: 'a.txt', version: 'v', matches: [{...M0, ...extra}]}], skipped: [], truncated: false}));
for (const files of [[], [{path: 'a', version: 'v', matches: []}], [{path: 'a', version: 'v', matches: [M0, {...M0, line: 2}]}, {path: 'b"', version: '', matches: [M0]}]])
  for (const truncated of [false, true]) emit(previewCase({files, skipped: [], truncated}));
for (const truncatedReason of [undefined, null, '', 'too many', '(/a/b) cut', 'x /Users/y']) for (const truncatedReasonI18n of [undefined, W1, W2, {key: ''}, {key: 'k', args: {a: NaN}}, null])
  emit(previewCase({files: [], skipped: [], truncated: true, truncatedReason, truncatedReasonI18n}));
for (const skippedList of [[], [{path: 'p', reason: 'r'}], [{path: 'p', reason: '', reasonI18n: W1}], [{path: 'p', reason: '/Users/x y', reasonI18n: W2}, {path: 'q', reason: 'r', reasonI18n: {key: ''}}]])
  emit(previewCase({files: [], skipped: skippedList, truncated: false}));
for (const files of [[], [{path: 'a', count: 0}], [{path: 'a"', count: 3}, {path: 'b', count: 9007199254740991}]])
  for (const skippedList of [[], [{path: 'p', reason: 'r'}], [{path: 'p', line: 0, reason: 'r'}], [{path: 'p', line: 7, reason: '', reasonI18n: W2}], [{path: 'p', line: null, reason: 'r', reasonI18n: {key: 'k', args: {a: 'x'}}}],
    [{path: 'p', reason: 'r', reasonI18n: {key: ''}}, {path: 'q', line: 2, reason: 'r2'}]])
    emit(replacedCase({files, skipped: skippedList}));
// ---- random ----
for (let i = 0, total = Number(values.random); i < total; i++) {
  const r = rnd();
  emit(r < 0.5 ? evidenceCase(evidence()) : r < 0.65 ? openCase(open()) : r < 0.85 ? previewCase(preview()) : replacedCase(replaced()));
}
process.stdout.write(rows.join('\n') + '\n');
