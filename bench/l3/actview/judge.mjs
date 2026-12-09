// LMAP-WT judge: Lair src/remote/phone-shapes.ts at dc75b4738 (put, putI18n, the plan constants, putAnsweredBy, appActionOf), src/shared/i18n/wire.ts
// (isWireText) and src/logic/answered-source.ts (LEGACY_LOCAL_ANSWER, answeredSource), exact line cuts run as Lair. Output rows:
// spec<TAB>lair<TAB>packet, packet = "<tag> <fields>". `a` rows answer the JSON.stringify text of appActionOf(info); `b` rows answer the
// JSON.stringify text of the `out` object after putAnsweredBy(out, item) (`{}` or `{"answeredBy":{...}}`). Host scope (both lanes alike): the
// Approval walk; `fromI18n` / `toI18n` / `undoI18n` / `detailsI18n` travel as their JSON.stringify text (null / undefined = absent) and are
// written in place; a step `problemI18n` / `resultI18n` that is not an object with a string key (and plain-object args) travels as absent
// (`-`: the host's typeof reads of isWireText); Pruv decides the empty key, the key length and the argument value types. `previewI18n` is put in
// some inputs (Lair never writes it). The spec lane is the well-formed (toWellFormed) text; a cut inside a surrogate pair is KD-TN1 (Lair keeps
// a lone surrogate, UTF-8 text writes U+FFFD).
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
const PS = 'src/remote/phone-shapes.ts', WT = 'src/shared/i18n/wire.ts', AS = 'src/logic/answered-source.ts', PIN = 'dc75b4738';
const SHA = {
  [PS]: '4df598f679db5901cfeb8adbb99be446febc92a0f2f29288a903771149c64c59',
  [WT]: '22c11805f4389ccf19c39683332e55212c1fd8f6bee85bdce210b4204ba2a3ad',
  [AS]: '9ede9b3a486ccb494e963665131e60a2959b83b3e96a07e80256dedb750edd4d',
};
const read = path => source
  ? readFileSync(pathJoin(source, path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || pathJoin(homedir(), 'Projects/lair'), 'show', `${PIN}:${path}`],
    {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 1 << 26});
const texts = Object.fromEntries([PS, WT, AS].map(f => [f, read(f)]));
for (const [f, text] of Object.entries(texts)) {
  const sha = createHash('sha256').update(text).digest('hex');
  if (sha !== SHA[f]) throw new Error(`${f} sha256 ${sha} is not the pinned ${SHA[f]}`);
}
const files = Object.fromEntries(Object.entries(texts).map(([f, t]) => [f, t.split('\n')]));
const cut = (f, a, b = a) => files[f].slice(a - 1, b).join('\n');
const expect = (f, n, text) => { if (!files[f][n - 1].includes(text)) throw new Error(`${f}:${n} is not ${text}`); };
expect(PS, 44, 'function put(target: Json, key: string, value: unknown): void {'); expect(PS, 46, '}');
expect(PS, 49, 'export function putI18n('); expect(PS, 52, '}');
expect(PS, 78, 'const PLAN_STEPS_MAX = 30;'); expect(PS, 79, 'const PLAN_STEP_LINE_MAX = 300;');
expect(PS, 94, 'const PLAN_PREVIEW_STEP_MAX = 600;');
expect(PS, 107, 'const PLAN_KEEP_STEP = /^request\\.(worktree-merge|add-project)$/;');
expect(PS, 671, 'function putAnsweredBy(out: Json, item: Approval): void {'); expect(PS, 676, '}');
expect(PS, 682, 'const APP_ACTION_DETAILS_MAX = 2000;'); expect(PS, 683, 'const APP_ACTION_PREVIEW_LINE_MAX = 200;');
expect(PS, 684, 'function appActionOf(info: NonNullable<Approval[\'appAction\']>): Json {'); expect(PS, 750, '}');
expect(WT, 39, 'export function isWireText(value: unknown): value is WireText {'); expect(WT, 46, '}');
expect(AS, 4, "export const LEGACY_LOCAL_ANSWER ="); expect(AS, 13, 'export function answeredSource('); expect(AS, 18, '}');
const CUTS = [[PS, 44, 46], [PS, 49, 52], [PS, 78, 79], [PS, 94, 94], [PS, 107, 107], [PS, 671, 676], [PS, 682, 750], [WT, 39, 46], [AS, 4, 4], [AS, 13, 18]];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([f, a, b]) => [f, cut(f, a, b)])));
  process.exit(0);
}

const code = CUTS.map(([f, a, b]) => cut(f, a, b)).join('\n').replace(/^export /gm, '');
const EXPORTS = 'return {appActionOf, putAnsweredBy};';
const LAIR = new Function(`${stripTypeScriptTypes(code)}\n${EXPORTS}`)();
const wf = v => typeof v === 'string' ? v.toWellFormed()
  : Array.isArray(v) ? v.map(wf)
  : v && typeof v === 'object' ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, wf(x)])) : v;

// ---- packet tokens ----
const T = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const OT = v => (v === undefined || v === null ? '-' : T(v));
const OB = v => (v === undefined || v === null ? '-' : v ? '1' : '0');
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
const stepTok = s => [T(s.action), T(s.title), OT(s.target), OB(s.irreversible), OT(s.problem), wireTok(s.problemI18n), s.status, OT(s.result), wireTok(s.resultI18n),
  pad(s.preview ?? [], T)].join(' ');
const planTok = p => (p ? ['P', T(p.id), T(p.title), p.state, OB(p.stopRequested), OT(p.summary), pad(p.steps, stepTok)].join(' ') : '-');
const chainTok = c => (c ? ['H', c.count, c.limit, c.extend, pad(c.path, T), OT(c.next)].join(' ') : '-');
const changeTok = c => (c ? ['C', T(c.from), T(c.to), OJ(c.fromI18n), OJ(c.toI18n)].join(' ') : '-');
const actTok = i => [T(i.action), T(i.title), i.targets ? 'G ' + pad(i.targets, T) : '-', changeTok(i.change), OT(i.undo), OJ(i.undoI18n), OB(i.irreversible), OB(i.external),
  OT(i.details), OJ(i.detailsI18n), planTok(i.plan), chainTok(i.chain)].join(' ');

function shaped(out, packet) {
  const lair = JSON.stringify(out), spec = JSON.stringify(wf(out));
  return {spec, lair, tag: spec === lair ? '-' : 'KD-TN1', packet};
}
const actCase = info => shaped(LAIR.appActionOf(info), `a ${actTok(info)}`);
const FROMS = {local: 'local', device: 'device'};
const answeredCase = item => {
  const out = {};
  LAIR.putAnsweredBy(out, item);
  return shaped(out, `b ${Object.hasOwn(FROMS, item.answeredFrom) ? FROMS[item.answeredFrom] : '-'} ${OT(item.answeredBy)} ${OT(item.answeredDevice)}`);
};

// ---- random inputs (xorshift, seeded) ----
let st = BigInt(Number(values.seed) * 2654435761 + 1) & 0xffffffffffffffffn;
const rnd = () => { st ^= (st << 13n) & 0xffffffffffffffffn; st ^= st >> 7n; st ^= (st << 17n) & 0xffffffffffffffffn; return Number(st % 1000003n) / 1000003; };
const int = n => Math.floor(rnd() * n);
const pick = list => list[int(list.length)];
const CH = ['a', 'Z', '1', ' ', '\n', '\t', '"', "'", '\\', '/', '.', '-', '가', '😀', 'é', '\u0000', '\u001f', '\u007f', ' ', ' ', ' ', '</', '{', '}'];
const word = n => { let s = ''; for (let i = 0; i < n; i++) s += pick(CH); return s; };
const text = () => pick(['', 'a', '대화 만들기', 'x"y\\z\n', '😀', word(int(8)), word(int(40)), word(int(120))]);
// A text of exactly `n` UTF-16 units; `at` puts a 😀 (2 units) so that its two units straddle index `at` (a cut at `at + 1` splits the pair).
const exact = (n, at = -1) => {
  if (at >= 0 && at + 2 <= n) return pick(['a', '가']).repeat(at) + '😀' + pick(['b', '나']).repeat(n - at - 2);
  return pick(['a', '가', 'x"']).repeat(n).slice(0, n);
};
// Around a limit `max`: the unit count is max-2 .. max+3 and a 😀 sits at or near the cut point max-2 (0-based index max-2 .. max-1 is the cut).
const near = max => {
  const n = max + int(6) - 2;
  const r = rnd();
  return r < 0.5 ? exact(n, max - 2 - int(2)) : r < 0.7 ? exact(n, int(max)) : exact(n);
};
const optText = () => (rnd() < 0.35 ? pick([undefined, null]) : text());
const optBool = () => pick([undefined, undefined, true, false]);
const WIRE_KEYS = ['plan.problem.x', 'k', '', 'a'.repeat(200), 'a'.repeat(201), '😀'.repeat(100), '😀'.repeat(101), '가'.repeat(200), '가'.repeat(201)];
const ARG_VALUES = ['s', '', '😀"\\', '/Users/me/x', 0, -0, 1.5, 1e21, 1e-7, NaN, Infinity, -Infinity, null, true, {}, [], undefined];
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
const wireList = () => (rnd() < 0.4 ? undefined : Array.from({length: int(4)}, () => pick(['text', '', '😀"', wireValue() ?? {key: 'k'}, {key: 'a.b', args: {n: 3}}])));
// A value `put` copies as-is (undoI18n): any JSON value, sometimes not a WireText at all.
const anyJson = () => pick([undefined, undefined, null, {key: 'undo.x'}, {key: 'undo.x', args: {n: 1, s: '/p'}}, {key: ''}, {key: 5}, 'plain', 3, true, ['a', {key: 'k'}], [], {}, wireValue()]);
const STATUSES = ['pending', 'running', 'done', 'failed', 'skipped', 'not-run'], STATES = ['waiting', 'running', 'stopped', 'finished', 'rejected'];
const ACTIONS = ['request.worktree-merge', 'request.add-project', 'request.worktree-merge ', 'request.worktree-merge\n', 'xrequest.add-project', 'request.add-project2', 'request.send',
  'request.other', 'Request.add-project', '', 'request.worktree-merge'];
const previewLines = max => Array.from({length: int(10)}, () => pick([() => text(), () => near(max), () => exact(99), () => exact(100), () => exact(199), () => exact(200), () => exact(201)])());
const step = () => {
  const s = {action: pick(ACTIONS), title: text(), status: pick(STATUSES)};
  if (rnd() < 0.5) s.target = text();
  if (rnd() < 0.5) s.irreversible = pick([true, false]);
  if (rnd() < 0.5) s.problem = rnd() < 0.4 ? near(300) : text();
  if (rnd() < 0.5) s.problemI18n = wireValue();
  if (rnd() < 0.5) s.result = rnd() < 0.4 ? near(300) : text();
  if (rnd() < 0.5) s.resultI18n = wireValue();
  if (rnd() < 0.7) s.preview = previewLines(200);
  if (rnd() < 0.2) s.previewI18n = [['x', {key: 'p'}]];
  return s;
};
const plan = () => {
  const p = {id: text(), title: text(), steps: Array.from({length: pick([0, 1, 2, 5, 12, 29, 30, 31, 32, 45, int(8)])}, step), state: pick(STATES)};
  if (rnd() < 0.5) p.stopRequested = pick([true, false]);
  if (rnd() < 0.5) p.summary = rnd() < 0.4 ? near(300) : text();
  return p;
};
const chain = () => {
  const c = {count: pick([0, 1, 7, 42, 1500, 9007199254740991]), limit: pick([0, 3, 10, 9007199254740991]), extend: pick([0, 5, 10, 123456789]), path: Array.from({length: int(6)}, text)};
  if (rnd() < 0.6) c.next = rnd() < 0.4 ? near(300) : text();
  return c;
};
const info = () => {
  const i = {action: pick(['request.send', 'x', '', 'request.worktree-merge', text()]), title: text()};
  if (rnd() < 0.5) i.targets = Array.from({length: int(5)}, text);
  if (rnd() < 0.5) {
    i.change = {from: text(), to: text()};
    if (rnd() < 0.5) i.change.fromI18n = wireList();
    if (rnd() < 0.5) i.change.toI18n = wireList();
  }
  if (rnd() < 0.4) i.undo = text();
  if (rnd() < 0.4) i.undoI18n = anyJson();
  if (rnd() < 0.3) i.irreversible = pick([true, false]);
  if (rnd() < 0.3) i.external = pick([true, false]);
  if (rnd() < 0.5) i.details = rnd() < 0.4 ? near(2000) : text();
  if (rnd() < 0.6) i.detailsI18n = wireList();
  if (rnd() < 0.6) i.plan = plan();
  if (rnd() < 0.4) i.chain = chain();
  if (rnd() < 0.1) i.extraField = 'dropped';
  return i;
};
const FROMV = [undefined, 'local', 'device', 'bogus'];
const answered = () => {
  const o = {};
  const from = pick(FROMV);
  if (from !== undefined) o.answeredFrom = from;
  if (rnd() < 0.7) o.answeredBy = pick(['', '호스트 창', '폰', '호스트 창 ', 'x"y', text()]);
  if (rnd() < 0.6) o.answeredDevice = pick(['', 'dev-1', '😀', text()]);
  return o;
};

const rows = [];
const emit = c => rows.push([JSON.stringify(c.spec), JSON.stringify(c.lair), `${c.tag} ${c.packet}`].join('\t'));
const base = {action: 'request.send', title: '메시지 보내기'};
// ---- fixed boundaries: answered ----
for (const answeredFrom of FROMV) for (const answeredBy of [undefined, '', '호스트 창', 'x', '호스트 창 ']) for (const answeredDevice of [undefined, '', 'd1'])
  emit(answeredCase({...(answeredFrom ? {answeredFrom} : {}), ...(answeredBy !== undefined ? {answeredBy} : {}), ...(answeredDevice !== undefined ? {answeredDevice} : {})}));
emit(answeredCase({answeredFrom: 'device', answeredBy: '폰 "1"\n', answeredDevice: 'id\\1'}));
// ---- fixed boundaries: plain approval ----
emit(actCase(base));
emit(actCase({...base, targets: []}));
emit(actCase({...base, targets: ['a', '"b"', '😀', '']}));
emit(actCase({...base, change: {from: '', to: ''}}));
emit(actCase({...base, change: {from: 'a', to: 'b', fromI18n: ['x', {key: 'k', args: {n: 1}}], toI18n: []}}));
emit(actCase({...base, change: {from: 'a', to: 'b', fromI18n: undefined, toI18n: null}}));
emit(actCase({...base, undo: '', undoI18n: {key: 'u'}, irreversible: false, external: false}));
emit(actCase({...base, undo: 'u', undoI18n: {key: ''}, irreversible: true, external: true}));
for (const v of [undefined, null, {key: 'k'}, {key: 'k', args: {a: 'b'}}, 'plain', 3, true, [], {}, {key: 5}, 'q"\\\n']) emit(actCase({...base, undoI18n: v}));
// details: the clip point, the i18n gate
for (const n of [0, 1, 1999, 2000, 2001, 2002, 2003, 3000]) {
  emit(actCase({...base, details: exact(n), detailsI18n: ['x']}));
  emit(actCase({...base, details: exact(n)}));
  emit(actCase({...base, details: exact(n, 1997), detailsI18n: []}));
}
emit(actCase({...base, detailsI18n: ['x']}));
emit(actCase({...base, details: '', detailsI18n: [{key: 'd'}]}));
// ---- plans ----
const s0 = {action: 'request.send', title: 't', status: 'pending'};
const p0 = {id: 'p1', title: 'plan', steps: [], state: 'waiting'};
emit(actCase({...base, plan: p0}));
for (const state of STATES) for (const stopRequested of [undefined, true, false]) emit(actCase({...base, plan: {...p0, state, stopRequested}}));
for (const n of [1, 2, 29, 30, 31, 32, 45]) emit(actCase({...base, plan: {...p0, steps: Array.from({length: n}, (_, i) => ({...s0, title: `s${i}`, status: STATUSES[i % 6]}))}}));
for (const status of STATUSES) emit(actCase({...base, plan: {...p0, steps: [{...s0, status}]}}));
for (const n of [298, 299, 300, 301, 302, 400]) {
  for (const key of ['summary']) emit(actCase({...base, plan: {...p0, [key]: exact(n)}}));
  emit(actCase({...base, plan: {...p0, summary: exact(n, 298)}}));
  emit(actCase({...base, plan: {...p0, steps: [{...s0, problem: exact(n), problemI18n: {key: 'p'}, result: exact(n), resultI18n: {key: 'r', args: {n: 1}}}]}}));
  emit(actCase({...base, plan: {...p0, steps: [{...s0, problem: exact(n, 298), result: exact(n, 297)}]}}));
  emit(actCase({...base, chain: {count: 1, limit: 2, extend: 3, path: [], next: exact(n)}}));
  emit(actCase({...base, chain: {count: 1, limit: 2, extend: 3, path: [], next: exact(n, 298)}}));
}
// step i18n gates: absent text with a valid / invalid wire, "" text, clipped text
for (const v of [undefined, {key: 'k'}, {key: ''}, {key: 'k', args: {a: 1, b: '/x'}}, {key: 'k', args: {a: NaN}}, {key: 'a'.repeat(201)}, {key: '😀'.repeat(100)}, {key: '😀'.repeat(101)}]) {
  emit(actCase({...base, plan: {...p0, steps: [{...s0, problemI18n: v, resultI18n: v}]}}));
  emit(actCase({...base, plan: {...p0, steps: [{...s0, problem: '', problemI18n: v, result: 'r', resultI18n: v}]}}));
  emit(actCase({...base, plan: {...p0, steps: [{...s0, problem: exact(301), problemI18n: v, result: 'r', resultI18n: v}]}}));
}
emit(actCase({...base, plan: {...p0, steps: [{...s0, target: '', irreversible: false, problem: '', result: ''}]}}));
emit(actCase({...base, plan: {...p0, steps: [{...s0, target: '대화', irreversible: true}]}}));
// preview: keep / budget
const lines = (n, len, at) => Array.from({length: n}, (_, i) => exact(len, at));
for (const action of ['request.worktree-merge', 'request.add-project', 'request.send', 'request.worktree-merge2', 'request.worktree-merge\n', 'Request.add-project']) {
  for (const [n, len] of [[1, 5], [6, 99], [7, 99], [5, 100], [6, 100], [7, 100], [3, 199], [3, 200], [3, 201], [4, 250], [40, 200], [40, 10], [10, 0], [2, 598], [0, 0]]) {
    emit(actCase({...base, plan: {...p0, steps: [{...s0, action, preview: lines(n, len)}]}}));
  }
  emit(actCase({...base, plan: {...p0, steps: [{...s0, action, preview: [exact(201, 198), exact(201, 199), exact(150), exact(150), exact(150), exact(150), exact(150)]}]}}));
  emit(actCase({...base, plan: {...p0, steps: [{...s0, action, preview: [exact(300), exact(99), exact(99), exact(99), exact(99), exact(99), exact(1), exact(1)]}]}}));
  emit(actCase({...base, plan: {...p0, steps: [{...s0, action, preview: ['', '', '']}]}}));
}
// two steps: the room is per step
emit(actCase({...base, plan: {...p0, steps: [{...s0, preview: lines(8, 99)}, {...s0, preview: lines(8, 99)}]}}));
// ---- chain ----
emit(actCase({...base, chain: {count: 0, limit: 0, extend: 0, path: []}}));
emit(actCase({...base, chain: {count: 9007199254740991, limit: 10, extend: 5, path: ['a', 'b"', '😀'], next: '다음'}}));
emit(actCase({...base, chain: {count: 3, limit: 10, extend: 5, path: ['a'], next: ''}}));
// ---- everything together ----
emit(actCase({action: 'a', title: 't', targets: ['x'], change: {from: 'f', to: 't', fromI18n: ['a'], toI18n: ['b']}, undo: 'u', undoI18n: {key: 'u'}, irreversible: true, external: false,
  details: 'd', detailsI18n: ['d'], plan: {id: 'p', title: 'T', steps: [{...s0, target: 'x', irreversible: true, problem: 'p', problemI18n: {key: 'p'}, result: 'r', resultI18n: {key: 'r'}, preview: ['l1', 'l2']}],
  state: 'running', stopRequested: true, summary: 's'}, chain: {count: 1, limit: 2, extend: 3, path: ['p'], next: 'n'}}));
// ---- random ----
for (let i = 0, total = Number(values.random); i < total; i++) {
  if (rnd() < 0.85) emit(actCase(info())); else emit(answeredCase(answered()));
}
process.stdout.write(rows.join('\n') + '\n');
