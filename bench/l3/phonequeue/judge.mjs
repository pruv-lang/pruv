// LMAP-VZ judge: Lair src/remote/phone-shapes.ts at 9a9c5b848 (cut, firstLine, put, putI18n, RUN_STATUS, attachmentOf,
// TASK_WAIT_WORD, waitKindOf, queueOf, compactionOf, relocationOf) and src/shared/i18n/wire.ts (isWireText), exact line
// cuts run as Lair. Output rows: spec<TAB>lair<TAB>packet, packet = "<tag> <kind> <fields>". The answer is the
// JSON.stringify text of the shaped object.
// lair lane: the cuts as they are. spec lane: the same object with every string made well formed (`toWellFormed()`):
// `cut` slices UTF-16 units, so a cut inside a surrogate pair leaves a lone surrogate that JSON.stringify writes as
// `\udXXX`; Pruv texts are UTF-8 and write U+FFFD there (KD-TN1, as in bench/l3/phonetext). Rows where the lanes differ
// carry the tag KD-TN1; every other row must agree.
// Host scope (both lanes alike): the record field types. The packet carries text fields as UTF-8, numbers as integers,
// enums as their names and every `*I18n` value as the host's typeof reads of isWireText (not an object, an array, a
// non-string key or `args` that is not a plain object is `-`); Pruv decides the empty key, the key length and the
// argument value types (string, finite number). `RUN_STATUS[status]` is not looked up with Object.prototype names.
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
const PS = 'src/remote/phone-shapes.ts', WT = 'src/shared/i18n/wire.ts', PIN = '9a9c5b848';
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
expect(PS, 37, 'const cut = (text: string, max = 200) =>');
expect(PS, 39, 'export function firstLine('); expect(PS, 42, '}');
expect(PS, 44, 'function put(target: Json, key: string, value: unknown): void {'); expect(PS, 46, '}');
expect(PS, 49, 'export function putI18n('); expect(PS, 52, '}');
expect(PS, 160, 'const RUN_STATUS: Record<string, string> = {'); expect(PS, 162, '};');
expect(PS, 244, 'export function attachmentOf(item: Attachment): Json {'); expect(PS, 250, '}');
expect(PS, 253, "const TASK_WAIT_WORD = '작업 대기';");
expect(PS, 256, 'function waitKindOf('); expect(PS, 263, '}');
expect(PS, 265, 'export function queueOf(item: QueuedRequest): Json {'); expect(PS, 287, '}');
expect(PS, 289, 'export function compactionOf(item: Compaction): Json {'); expect(PS, 303, '}');
expect(PS, 305, 'export function relocationOf(item: Relocation): Json {'); expect(PS, 310, '}');
expect(WT, 39, 'export function isWireText(value: unknown): value is WireText {'); expect(WT, 46, '}');
const CUTS = [[PS, 37, 37], [PS, 39, 42], [PS, 44, 46], [PS, 49, 52], [PS, 160, 162], [PS, 244, 250], [PS, 253, 253],
  [PS, 256, 263], [PS, 265, 310], [WT, 39, 46]];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([f, a, b]) => [f, cut(f, a, b)])));
  process.exit(0);
}

// putI18n's scrubWireArgs is not reached (scrubArgs stays false in these shapers).
const STUBS = "const scrubWireArgs = () => { throw new Error('scrubWireArgs reached'); };";
const code = CUTS.map(([f, a, b]) => cut(f, a, b)).join('\n').replace(/^export /gm, '');
const EXPORTS = 'return {attachmentOf, queueOf, compactionOf, relocationOf};';
const LAIR = new Function(`${STUBS}\n${stripTypeScriptTypes(code)}\n${EXPORTS}`)();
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
const STATE = {pending: 'p', held: 'h', waiting: 'w'};
const wfTok = w => (w ? ['F', T(w.sessionId), T(w.title), wireTok(w.titleI18n), B(w.prep), OT(w.stuck), wireTok(w.stuckI18n),
  OT(w.admin), B(w.engineUpdate), B(w.children)].join(' ') : '-');
const queueTok = q => ['q', T(q.id), T(q.text), T(q.createdAt), STATE[q.state], OT(q.heldReason), wireTok(q.heldReasonI18n),
  q.delivery ? `1 ${q.delivery.length}${q.delivery.map(d => ' ' + T(d)).join('')}` : '0 0', OT(q.continuation),
  String(q.attachments?.length ?? 0), ...(q.attachments ?? []).map(attTok), wfTok(q.waitingFor)].join(' ');
const STATUS = {running: 'R', completed: 'C', failed: 'F', interrupted: 'I', unknown: 'U', timeout: 'T', stopped: 'S'};
const SOURCE = {thread: 't', record: 'r'}, DOC = {attachment: 'a', result: 'r', project: 'p'};
const restartTok = r => (r ? ['R', String(r.documents.length),
  ...r.documents.map(d => `${T(d.name)} ${T(d.path)} ${DOC[d.source]} ${d.mode ? MODE[d.mode] : '-'}`),
  OB(r.auto), OT(r.reason), B(r.newWork)].join(' ') : '-');
const compactionTok = c => ['c', T(c.id), T(c.engine), T(c.model), STATUS[c.status] ?? 'X ' + T(c.status), T(c.createdAt),
  c.trigger ? 'a' : '-', c.kind ? 's' : '-', c.source ? SOURCE[c.source] : '-', OT(c.completedAt), OI(c.preTokens),
  OI(c.postTokens), OB(c.hasSummary), OI(c.summaryChars), OT(c.error), wireTok(c.errorI18n), OT(c.afterTurnId),
  OI(c.durationMs), restartTok(c.restart)].join(' ');
const relocationTok = r => ['r', T(r.id), T(r.from), T(r.to), T(r.at), OT(r.afterTurnId), OT(r.deliveredTurnId)].join(' ');

function shaped(fn, item, packet) {
  const out = fn(item);
  const lair = JSON.stringify(out), spec = JSON.stringify(wf(out));
  return {spec, lair, tag: spec === lair ? '-' : 'KD-TN1', packet};
}
const attachmentCase = a => shaped(LAIR.attachmentOf, a, 'a ' + attTok(a));
const queueCase = q => shaped(LAIR.queueOf, q, queueTok(q));
const compactionCase = c => shaped(LAIR.compactionOf, c, compactionTok(c));
const relocationCase = r => shaped(LAIR.relocationOf, r, relocationTok(r));

// ---- random inputs (xorshift, seeded) ----
let st = BigInt(Number(values.seed) * 2654435761 + 1) & 0xffffffffffffffffn;
const rnd = () => { st ^= (st << 13n) & 0xffffffffffffffffn; st ^= st >> 7n; st ^= (st << 17n) & 0xffffffffffffffffn; return Number(st % 1000003n) / 1000003; };
const int = n => Math.floor(rnd() * n);
const pick = list => list[int(list.length)];
const CH = ['a', 'b', 'Z', '1', ' ', '  ', '\n', '\t', '#', '# ', '- ', '* ', '> ', '1. ', '**', '*', '"', '\\', '가', '😀', 'é',
  '\u0000', '\u001f', '\u007f', '\u2028', '\u00a0', '\u3000', '\ufeff', '\r\n', '/'];
const word = n => { let s = ''; for (let i = 0; i < n; i++) s += pick(CH); return s; };
const text = () => pick(['', 'hello', '첫 줄\n둘째', '# 제목\n본문', '**굵게** 글', '  \n\n  - 목록 항목', word(int(8)), word(int(40)),
  word(150 + int(120)), 'a'.repeat(148 + int(4)) + '😀'.repeat(3) + 'tail', '😀'.repeat(95 + int(10))]);
const optText = () => (rnd() < 0.4 ? pick([undefined, null]) : text());
const smallInt = () => pick([0, 1, -1, 42, 1500, 9007199254740991, -9007199254740991, 1234567890123]);
const optInt = () => (rnd() < 0.4 ? undefined : smallInt());
const WIRE_KEYS = ['remote.held', 'k', '', 'a'.repeat(200), 'a'.repeat(201), '😀'.repeat(100), '😀'.repeat(101), '가'.repeat(200), '가'.repeat(201)];
const ARG_VALUES = ['s', '', '😀"\\', 0, -0, 1.5, 1e21, 1e-7, NaN, Infinity, -Infinity, null, true, {}, [], undefined];
const wireValue = () => {
  const r = rnd();
  if (r < 0.3) return undefined;
  if (r < 0.36) return pick([null, 'remote.held', 3, ['k'], {args: {}}, {key: 5}, {key: 'k', args: null}, {key: 'k', args: ['x']}, {key: 'k', args: 'x'}]);
  const v = {key: pick(WIRE_KEYS)};
  if (rnd() < 0.6) {
    const args = {};
    for (let i = 0, n = int(4); i < n; i++) args[pick(['n', 'name', '2', '0', 'b"', '😀', 'x' + i])] = pick(ARG_VALUES);
    v.args = args;
  }
  if (rnd() < 0.1) v.extra = 'dropped';
  return v;
};
const scene = () => ({clipId: pick(['c1', '', '😀']), ms: smallInt(), kind: pick(['start', 'change', 'interval', 'end']), durationMs: smallInt()});
const attachment = () => {
  const a = {id: pick(['a1', '', 'att-😀']), name: pick(['x.png', '', 'n"\\\n']), path: pick(['/tmp/x.png', '', 'C:\\p']), size: smallInt(),
    mode: pick(['reference', 'copy']), createdAt: pick(['2026-12-09T00:00:00Z', ''])};
  if (rnd() < 0.4) a.scene = scene();
  if (rnd() < 0.4) a.durationMs = smallInt();
  return a;
};
const waitingFor = () => {
  const w = {sessionId: pick(['s1', '', 'wt-😀']), title: text()};
  if (rnd() < 0.3) w.titleI18n = wireValue();
  if (rnd() < 0.25) w.prep = rnd() < 0.8;
  const stuck = optText(); if (stuck !== undefined) w.stuck = stuck;
  if (rnd() < 0.3) w.stuckI18n = wireValue();
  if (rnd() < 0.3) w.admin = pick(['', 'gc', 'admin-😀']);
  if (rnd() < 0.25) w.engineUpdate = rnd() < 0.8;
  if (rnd() < 0.25) w.children = rnd() < 0.8;
  return w;
};
const queued = () => {
  const q = {id: pick(['q1', '', 'q-😀"']), text: text(), createdAt: pick(['2026-12-09T00:00:00Z', '']), state: pick(['pending', 'held', 'waiting'])};
  const held = optText(); if (held !== undefined) q.heldReason = held;
  if (rnd() < 0.3) q.heldReasonI18n = wireValue();
  if (rnd() < 0.35) q.delivery = Array.from({length: int(4)}, () => pick(['d1', '', 'd-😀']));
  const cont = optText(); if (cont !== undefined) q.continuation = cont;
  if (rnd() < 0.4) q.attachments = Array.from({length: int(3)}, attachment);
  if (rnd() < 0.6) q.waitingFor = waitingFor();
  return q;
};
const STATUS_NAMES = ['running', 'completed', 'failed', 'interrupted', 'unknown', 'timeout', 'stopped', 'queued', '', 'Running', '😀"'];
const compaction = () => {
  const c = {id: pick(['c1', '', 'c-😀']), engine: pick(['claude', 'codex', '']), model: pick(['opus', '']), status: pick(STATUS_NAMES),
    createdAt: pick(['2026-12-09T00:00:00Z', ''])};
  if (rnd() < 0.5) c.trigger = 'auto';
  if (rnd() < 0.5) c.kind = 'summary';
  if (rnd() < 0.5) c.source = pick(['thread', 'record']);
  for (const k of ['completedAt', 'error', 'afterTurnId']) { const v = optText(); if (v !== undefined) c[k] = v; }
  for (const k of ['preTokens', 'postTokens', 'summaryChars', 'durationMs']) { const v = optInt(); if (v !== undefined) c[k] = v; }
  if (rnd() < 0.5) c.hasSummary = rnd() < 0.5;
  if (rnd() < 0.3) c.errorI18n = wireValue();
  if (rnd() < 0.4) {
    const r = {documents: Array.from({length: int(4)}, () => {
      const d = {name: pick(['n', '', 'doc-😀']), path: pick(['/p', '', 'p"\\']), source: pick(['attachment', 'result', 'project'])};
      if (rnd() < 0.5) d.mode = pick(['reference', 'copy']);
      return d;
    })};
    if (rnd() < 0.5) r.auto = rnd() < 0.5;
    const reason = optText(); if (reason !== undefined) r.reason = reason;
    if (rnd() < 0.5) r.newWork = rnd() < 0.7;
    c.restart = r;
  }
  return c;
};
const relocation = () => {
  const r = {id: pick(['r1', '']), from: pick(['/a', '', '😀']), to: pick(['/b', '"\\']), at: pick(['2026-12-09T00:00:00Z', ''])};
  const a = optText(); if (a !== undefined) r.afterTurnId = a;
  const d = optText(); if (d !== undefined) r.deliveredTurnId = d;
  return r;
};

const rows = [];
const emit = c => rows.push([JSON.stringify(c.spec), JSON.stringify(c.lair), `${c.tag} ${c.packet}`].join('\t'));
// ---- fixed boundaries ----
const base = {id: 'q1', text: '요청 글', createdAt: 't', state: 'pending'};
for (const state of ['pending', 'held', 'waiting']) {
  emit(queueCase({...base, state}));
  emit(queueCase({...base, state, text: ''}));
  emit(queueCase({...base, state, text: '\n  \n'}));
  emit(queueCase({...base, state, heldReason: ''}));
  emit(queueCase({...base, state, heldReason: '# 이유\n둘째'}));
  emit(queueCase({...base, state, heldReason: null}));
  emit(queueCase({...base, state, delivery: []}));
  emit(queueCase({...base, state, delivery: ['d1', 'd2']}));
  emit(queueCase({...base, state, delivery: ['d1'], heldReason: 'r'}));
  emit(queueCase({...base, state, attachments: []}));
  emit(queueCase({...base, state, attachments: [{id: 'a', name: 'n', path: 'p', size: 3, mode: 'copy', createdAt: 't'}]}));
  emit(queueCase({...base, state, continuation: ''}));
  for (const flags of [{}, {prep: true}, {children: true}, {engineUpdate: true}, {admin: 'gc'}, {admin: ''}, {prep: true, children: true},
    {children: true, engineUpdate: true, admin: 'x'}, {engineUpdate: true, admin: 'x'}, {prep: false, children: false}])
    for (const extra of [{}, {stuck: ''}, {stuck: '막힘\n둘째'}, {sessionId: ''}, {sessionId: '', admin: ''}, {title: ''}])
      emit(queueCase({...base, state, waitingFor: {sessionId: 's1', title: '# 제목', ...flags, ...extra}}));
  emit(queueCase({...base, state, delivery: ['d'], waitingFor: {sessionId: 's1', title: 't'}}));
}
for (const v of [undefined, null, 'k', 7, ['k'], {}, {key: ''}, {key: 5}, {key: 'k'}, {key: 'k', args: undefined}, {key: 'k', args: null},
  {key: 'k', args: {}}, {key: 'k', args: []}, {key: 'k', args: 'x'}, {key: 'k', args: {a: 's'}}, {key: 'k', args: {a: 1, b: 'x'}},
  {key: 'k', args: {a: NaN}}, {key: 'k', args: {a: Infinity}}, {key: 'k', args: {a: -Infinity}}, {key: 'k', args: {a: null}},
  {key: 'k', args: {a: true}}, {key: 'k', args: {a: {}}}, {key: 'k', args: {b: 1, 2: 'two', a: 'x', 1: 1}}, {key: 'k', args: {a: -0}},
  {key: 'k', args: {a: 1e21}}, {key: 'k', args: {a: 1.5e-7}}, {key: 'k', extra: 1}, {key: 'a'.repeat(200)}, {key: 'a'.repeat(201)},
  {key: '😀'.repeat(100)}, {key: '😀'.repeat(100) + 'a'}, {key: '"\\\n\u0001'}]) {
  emit(queueCase({...base, heldReasonI18n: v}));
  emit(queueCase({...base, state: 'waiting', waitingFor: {sessionId: 's', title: 't', titleI18n: v, stuck: 'x', stuckI18n: v}}));
  emit(compactionCase({id: 'c', engine: 'e', model: 'm', status: 'failed', createdAt: 't', errorI18n: v}));
}
// cut / firstLine edges: 200-unit summaries, 150 / 60 / 80 unit first lines, a surrogate pair at the cut point (KD-TN1)
for (let n = 140; n <= 210; n += 1) {
  emit(queueCase({...base, text: 'a'.repeat(n)}));
  emit(queueCase({...base, text: 'a'.repeat(n - 1) + '😀😀'}));
  emit(queueCase({...base, state: 'held', heldReason: 'b'.repeat(n - 100) + '😀😀', text: 'a'.repeat(n)}));
  emit(queueCase({...base, state: 'waiting', text: 'a'.repeat(n), waitingFor: {sessionId: 's', title: '😀'.repeat(n - 100)}}));
  emit(compactionCase({id: 'c', engine: 'e', model: 'm', status: 'x'.repeat(n), createdAt: 't', error: 'e'.repeat(n - 60) + '😀'}));
}
for (const status of [...STATUS_NAMES, 'stopped ', 'Timeout'])
  for (const shape of [{}, {kind: 'summary'}, {restart: {documents: []}}, {restart: {documents: []}, kind: 'summary'}, {error: ''},
    {error: '\n\n# 실패 이유'}, {error: null}])
    emit(compactionCase({id: 'c', engine: 'e', model: 'm', status, createdAt: 't', ...shape}));
emit(compactionCase({id: 'c', engine: 'e', model: 'm', status: 'completed', createdAt: 't', trigger: 'auto', kind: 'summary', source: 'thread',
  completedAt: 't2', preTokens: 100, postTokens: 0, hasSummary: false, summaryChars: 0, error: '', afterTurnId: 'u1', durationMs: -5,
  restart: {documents: [{name: 'a', path: 'b', source: 'result', mode: 'copy'}, {name: 'c', path: 'd', source: 'project'}], auto: false, reason: '', newWork: false}}));
emit(compactionCase({id: 'c', engine: 'e', model: 'm', status: 'completed', createdAt: 't', restart: {documents: [], auto: true, reason: 'r', newWork: true}}));
for (const a of [{}, {scene: {clipId: 'c', ms: 0, kind: 'end', durationMs: 0}}, {durationMs: 0}, {durationMs: null},
  {scene: {clipId: '', ms: -1, kind: 'start', durationMs: 9007199254740991}, durationMs: 12}])
  emit(attachmentCase({id: 'a', name: 'n"', path: 'p\\', size: 0, mode: 'reference', createdAt: 't', ...a}));
for (const r of [{}, {afterTurnId: ''}, {deliveredTurnId: 'd'}, {afterTurnId: null, deliveredTurnId: '😀'}])
  emit(relocationCase({id: 'r', from: '/a', to: '/b', at: 't', ...r}));
// ---- random ----
for (let i = 0, total = Number(values.random); i < total; i++) {
  const r = rnd();
  if (r < 0.55) emit(queueCase(queued()));
  else if (r < 0.8) emit(compactionCase(compaction()));
  else if (r < 0.9) emit(attachmentCase(attachment()));
  else emit(relocationCase(relocation()));
}
process.stdout.write(rows.join('\n') + '\n');
