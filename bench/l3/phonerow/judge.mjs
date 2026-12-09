// LMAP-WY judge: Lair src/remote/phone-shapes.ts at dc75b4738 (cut 37, put 44-46, putI18n 49-52, ROW_STATUS 64-67, statusText 177-180, rowOf 182-242 with its
// doc comment) and src/shared/i18n/wire.ts isWireText (39-46), exact line cuts run as Lair. Output rows: spec<TAB>lair<TAB>packet, packet = "<tag> r <fields>".
// The answer is the JSON.stringify text of the rowOf object. Host scope (both lanes alike): the `names` lookups (`origin_name`, `Listed`: no map, not listed, name),
// the `isWireText` check of previewI18n / lockedReasonI18n (a value that fails it is `-` in the packet; Lair gets the raw value), counts as `?? 0` integers, `=== true`
// flags as booleans, `branch?.rootId`, `worktreeOriginProjectId` as n (absent) / u (null) / p<id>. Pruv decides everything else. The spec lane makes the answer well
// formed (toWellFormed); the lair lane is the raw Lair text. They differ only where `cut` slices the summary inside a surrogate pair (Lair keeps the lone
// surrogate, Pruv texts are UTF-8 and write U+FFFD, KD-TN1): those rows carry the tag KD-TN1; every other row must agree.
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
expect(PS, 37, 'const cut = (text: string, max = 200) =>');
expect(PS, 44, 'function put(target: Json, key: string, value: unknown): void {'); expect(PS, 46, '}');
expect(PS, 49, 'export function putI18n('); expect(PS, 52, '}');
expect(PS, 64, 'const ROW_STATUS: Record<string, string> = {'); expect(PS, 67, '};');
expect(PS, 177, 'function statusText('); expect(PS, 180, '}');
expect(PS, 182, '/**'); expect(PS, 185, 'export function rowOf('); expect(PS, 242, '}');
expect(WT, 39, 'export function isWireText(value: unknown): value is WireText {'); expect(WT, 46, '}');
const CUTS = [[PS, 37, 37], [PS, 44, 46], [PS, 49, 52], [PS, 64, 67], [PS, 177, 180], [PS, 182, 242], [WT, 39, 46]];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([f, a, b]) => [f, cut(f, a, b)])));
  process.exit(0);
}
const code = CUTS.map(([f, a, b]) => cut(f, a, b)).join('\n').replace(/^export /gm, '');
const LAIR = new Function('scrubWireArgs', `${stripTypeScriptTypes(code)}\nreturn {rowOf, isWireText};`)(() => { throw new Error('scrubArgs is never set by rowOf'); });
const wf = v => typeof v === 'string' ? v.toWellFormed() : v;

// ---- packet tokens ----
const T = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const B = v => (v ? '1' : '0');
const OT = v => (v === undefined || v === null ? '-' : T(v));
const wireTok = v => {
  if (!LAIR.isWireText(v)) return '-';
  const args = v.args ? Object.entries(v.args) : [];
  return `W ${T(v.key)} ${B(v.args !== undefined)} ${args.length}${args.map(([k, a]) => ` ${T(k)} ${typeof a === 'string' ? 's ' + T(a) : 'n ' + T(String(a))}`).join('')}`;
};
const rowTok = (row, names, rev, cleared) => {
  const id = row.projectId;
  const origin = row.worktreeOriginProjectId;
  const listed = !names ? 'N' : id !== undefined && names.has(id) ? `K ${T(names.get(id))}` : 'M';
  const marks = row.scheduleMarks ?? [];
  return ['r', T(row.id), T(row.title), B(row.pinned === true), T(row.projectPath), T(row.model), T(row.updatedAt), row.status, B(row.unread === true), row.queued ?? 0,
    row.held ?? 0, B(row.compacting === true), B(row.summarizing === true), B(row.asking === true), row.delegating ?? 0, T(row.preview), OT(row.folderId), OT(row.tagId),
    OT(row.parentId), B(row.openQuestion === true), B(row.browserWait === true), row.commentCount ?? 0, OT(row.syncForeign), row.delegatingCommands ?? 0, OT(row.chatFolderPath),
    `${marks.length}${marks.map(m => ` ${T(m.id)} ${T(m.name)} ${m.kind} ${OT(m.nextAt)} ${B(m.paused)}`).join('')}`,
    row.runAs ? `R ${T(row.runAs.personId)} ${T(row.runAs.name)}` : '-', OT(row.branch?.rootId),
    origin === undefined ? 'n' : origin === null ? 'u' : `p ${T(origin)}`, origin === undefined || origin === null ? '-' : OT(names?.get(origin)),
    OT(id), listed, OT(row.engine), OT(row.account), OT(row.createdAt), OT(row.workingSince), row.previewKind ?? '-', wireTok(row.previewI18n), row.approval ?? '-',
    OT(row.effort), OT(row.lockedReason), wireTok(row.lockedReasonI18n),
    row.terminal ? `X ${row.terminal.state ?? '-'} ${row.terminal.started === undefined ? '-' : B(row.terminal.started)} ${OT(row.terminal.doneAt)}` : '-',
    T(rev.epoch), rev.n, B(cleared)].join(' ');
};
function rowCase(row, names, rev = {epoch: 'e-1', n: 7}, cleared = false) {
  const out = LAIR.rowOf(row, rev, names, cleared);
  // JSON.stringify writes a lone surrogate as \\udXXX, so the spec lane makes the summary (the only cut text) well formed before stringifying.
  const lair = JSON.stringify(out);
  const spec = JSON.stringify({...out, summary: wf(out.summary)});
  return {spec, lair, tag: spec === lair ? '-' : 'KD-TN1', packet: rowTok(row, names, rev, cleared)};
}

// ---- random inputs (xorshift, seeded) ----
let st = BigInt(Number(values.seed) * 2654435761 + 1) & 0xffffffffffffffffn;
const rnd = () => { st ^= (st << 13n) & 0xffffffffffffffffn; st ^= st >> 7n; st ^= (st << 17n) & 0xffffffffffffffffn; return Number(st % 1000003n) / 1000003; };
const int = n => Math.floor(rnd() * n);
const pick = list => list[int(list.length)];
const CH = ['a', 'Z', '1', ' ', '\n', '\t', '"', "'", ':', '=', ',', '/', '\\', '~', '.', '-', '#', '*', '가', '😀', 'é', '\u0000', '\u001f', '\u007f',
  ' ', ' ', '　', '﻿', '</script>'];
const word = n => { let s = ''; for (let i = 0; i < n; i++) s += pick(CH); return s; };
const text = () => pick(['', 'plain', 'x"y\\z', '한글 제목', '😀', 'a\nb', word(int(8)), word(int(40)), word(int(120)), word(int(300))]);
const optText = (p = 0.5) => (rnd() < p ? undefined : text());
const count = () => pick([undefined, 0, 1, 2, 7, 42, 1500, 1234567890123, 9007199254740991]);
const STATUSES = ['idle', 'running', 'waiting-approval', 'stopping', 'completed', 'failed', 'interrupted', 'unknown'];
const PKINDS = ['reply', 'approval', 'question', 'sub', 'tool', 'progress', 'working', 'failed', 'stopping', 'interrupted', 'unknown', 'prompt'];
const APPROVALS = ['ask', 'workspace', 'full'];
const TSTATES = ['working', 'waiting', 'asking', 'ended'];
const ANAMES = ['a', 'b', 'name', '한글', 'x"y', 'k\nl', 'Key', 'with space', 'e1'];
const ANUMS = [0, 1, -5, 0.1, 1e21, 1e-7, -0, 123456789012345680000, 3.5];
const wireValue = () => {
  const r = rnd();
  if (r < 0.1) return undefined;
  if (r < 0.2) return pick([{key: ''}, {key: 1}, [], 'str', null, 5, {key: 'k', args: []}, {key: 'k', args: null}, {key: 'k', args: {a: true}}, {key: 'k', args: {a: NaN}},
    {key: 'k', args: {a: Infinity}}, {key: 'k', args: {a: null}}, {key: 'k'.repeat(201)}, {args: {a: 'x'}}, {key: 'k', args: 'x'}]);
  const v = {key: pick(['k', 'row.preview', 'x"y', '키', 'k'.repeat(200), 'a.b.c', '😀'.repeat(100)])};
  if (rnd() < 0.7) {
    v.args = {};
    for (const name of ANAMES.filter(() => rnd() < 0.4)) v.args[name] = rnd() < 0.5 ? text() : pick(ANUMS);
  }
  if (rnd() < 0.2) v.extra = 'dropped';
  return v;
};
const mark = () => {
  const m = {id: pick(['m1', '', '마크', text()]), name: text(), kind: pick(['same', 'new'])};
  if (rnd() < 0.5) m.nextAt = pick(['2026-12-11T09:00:00.000Z', '', text()]);
  if (rnd() < 0.5) m.paused = pick([true, true, false, undefined]);
  return m;
};
const termValue = () => {
  const t = {};
  if (rnd() < 0.6) t.state = pick(TSTATES);
  if (rnd() < 0.6) t.started = pick([true, false]);
  if (rnd() < 0.5) t.doneAt = pick(['2026-12-10T01:00:00.000Z', '', text()]);
  return t;
};
const base = () => ({id: 's1', title: 't', projectPath: '/p', model: 'm', updatedAt: '2026-12-10T00:00:00.000Z', status: 'idle', preview: 'pv'});
const rowOver = o => { const r = base(); for (const [k, v] of Object.entries(o)) if (v !== undefined) r[k] = v; return r; };
const randomNames = () => {
  const r = rnd();
  if (r < 0.2) return undefined;
  const m = new Map();
  for (const id of ['proj-1', 'proj-2', '', 'p"3', '한글']) if (rnd() < 0.6) m.set(id, pick(['이름', '', 'n"x', '😀', text()]));
  return m;
};
const randomRow = () => rowOver({
  id: pick(['s1', 'sess-😀', '', text()]), title: pick([text(), text(), 'a'.repeat(int(260)), '😀'.repeat(int(130)), '가'.repeat(int(260))]),
  pinned: pick([true, false, undefined]), projectPath: text(), model: pick(['gpt-6', '', text()]), updatedAt: pick(['2026-12-10T00:00:00.000Z', '', text()]),
  status: pick(STATUSES), unread: pick([true, false, undefined]), queued: count(), held: count(), compacting: pick([true, false, undefined]),
  summarizing: pick([true, false, undefined]), asking: pick([true, false, undefined]), delegating: count(), preview: text(),
  folderId: optText(), tagId: optText(), parentId: optText(), openQuestion: pick([true, undefined]), browserWait: pick([true, undefined]), commentCount: count(),
  syncForeign: optText(), delegatingCommands: count(), chatFolderPath: optText(),
  scheduleMarks: rnd() < 0.4 ? undefined : Array.from({length: int(7)}, mark), runAs: rnd() < 0.6 ? undefined : {personId: pick(['p1', '', text()]), name: text()},
  branch: rnd() < 0.6 ? undefined : {rootId: pick(['r1', '', text()]), fromSessionId: 'f', atTurnId: 'a', kind: 'fork'},
  worktreeOriginProjectId: pick([undefined, null, 'proj-1', 'proj-2', 'proj-x', '', '한글']),
  projectId: pick([undefined, 'proj-1', 'proj-2', 'proj-x', '', 'p"3', '한글']), engine: optText(0.6), account: optText(0.6), createdAt: optText(0.6), workingSince: optText(0.6),
  previewKind: rnd() < 0.5 ? undefined : pick(PKINDS), previewI18n: wireValue(), approval: rnd() < 0.5 ? undefined : pick(APPROVALS),
  effort: pick([undefined, null, 'high', '', text()]), lockedReason: optText(0.6), lockedReasonI18n: wireValue(), terminal: rnd() < 0.5 ? undefined : termValue(),
});

const rows = [];
const emit = c => rows.push([JSON.stringify(c.spec), JSON.stringify(c.lair), `${c.tag} ${c.packet}`].join('\t'));
const NAMES = new Map([['proj-1', '프로젝트'], ['proj-2', ''], ['', 'empty-id']]);
// ---- fixed boundaries ----
emit(rowCase(rowOver({})));
for (const status of STATUSES) for (const asking of [undefined, true, false]) emit(rowCase(rowOver({status, asking})));
// always-written slots: every flag / count / null slot absent, true, false
for (const key of ['pinned', 'unread', 'compacting', 'summarizing', 'asking', 'openQuestion', 'browserWait']) for (const v of [undefined, true, false]) emit(rowCase(rowOver({[key]: v})));
for (const key of ['queued', 'held', 'delegating', 'commentCount', 'delegatingCommands']) for (const v of [undefined, 0, 1, 9007199254740991]) emit(rowCase(rowOver({[key]: v})));
for (const key of ['tagId', 'parentId', 'syncForeign', 'chatFolderPath', 'folderId', 'engine', 'account', 'createdAt', 'workingSince', 'lockedReason'])
  for (const v of [undefined, '', 'v', 'x"\n한😀']) emit(rowCase(rowOver({[key]: v})));
for (const v of [undefined, null, '', 'low', 'x"y']) emit(rowCase(rowOver({effort: v})));
for (const v of [undefined, {rootId: 'r'}, {rootId: ''}]) emit(rowCase(rowOver({branch: v})));
for (const v of [undefined, {personId: 'p', name: 'n'}, {personId: '', name: ''}]) emit(rowCase(rowOver({runAs: v})));
// schedule marks
emit(rowCase(rowOver({scheduleMarks: []})));
for (const kind of ['same', 'new']) for (const nextAt of [undefined, '', '2026-12-11T09:00:00.000Z']) for (const paused of [undefined, true, false])
  emit(rowCase(rowOver({scheduleMarks: [{id: 'm', name: 'n', kind, ...(nextAt === undefined ? {} : {nextAt}), ...(paused === undefined ? {} : {paused})}]})));
emit(rowCase(rowOver({scheduleMarks: Array.from({length: 9}, (_, i) => ({id: `m${i}`, name: `예약 ${i}`, kind: i % 2 ? 'new' : 'same', ...(i % 3 ? {nextAt: `t${i}`} : {}), ...(i % 2 ? {paused: true} : {})}))})));
// worktree origin x names
for (const origin of [undefined, null, 'proj-1', 'proj-2', 'proj-x', '']) for (const names of [undefined, NAMES, new Map()]) emit(rowCase(rowOver({worktreeOriginProjectId: origin}), names));
// project membership x names x cleared
for (const projectId of [undefined, '', 'proj-1', 'proj-2', 'proj-x']) for (const names of [undefined, NAMES, new Map()]) for (const cleared of [false, true])
  emit(rowCase(rowOver({projectId}), names, undefined, cleared));
// preview / locked i18n
const W = [undefined, {key: 'k'}, {key: 'k', args: {}}, {key: 'k', args: {a: 'x', b: 3}}, {key: 'k', args: {'x"y': 'q"\n', e1: 1e21, c: -0, d: 0.1}}, {key: ''}, {key: 1}, [], 'str', null,
  {key: 'k', args: {a: true}}, {key: 'k', args: {a: NaN}}, {key: 'k', args: []}, {key: 'k', args: null}, {key: 'k'.repeat(200)}, {key: 'k'.repeat(201)}, {key: '😀'.repeat(100)}, {key: '😀'.repeat(101)}];
for (const w of W) { emit(rowCase(rowOver({previewI18n: w}))); for (const lockedReason of [undefined, '', 'r']) emit(rowCase(rowOver({lockedReason, lockedReasonI18n: w}))); }
// preview kinds / approval / terminal
for (const k of [undefined, ...PKINDS]) emit(rowCase(rowOver({previewKind: k})));
for (const a of [undefined, ...APPROVALS]) emit(rowCase(rowOver({approval: a})));
for (const state of [undefined, ...TSTATES]) for (const started of [undefined, true, false]) for (const doneAt of [undefined, '', 'd'])
  emit(rowCase(rowOver({terminal: {...(state ? {state} : {}), ...(started === undefined ? {} : {started}), ...(doneAt === undefined ? {} : {doneAt})}})));
emit(rowCase(rowOver({terminal: undefined})));
// the summary cut (200 units): title + ' · ' + status text; crossing points for each status and unit
for (const status of STATUSES) for (const asking of [undefined, true]) for (let n = 170; n <= 205; n += 1) for (const unit of ['a', '😀', '가', '😀a', 'a😀'])
  emit(rowCase(rowOver({status, asking, title: unit.repeat(Math.ceil(n / unit.length))})));
for (const n of [0, 1, 3, 100, 190, 195, 196, 197, 198, 199, 200, 201, 250, 1000]) emit(rowCase(rowOver({title: 'x'.repeat(n)})));
emit(rowCase(rowOver({title: '😀'.repeat(300), status: 'waiting-approval', asking: true})));
// revs
for (const rev of [{epoch: '', n: 0}, {epoch: 'e"x', n: 9007199254740991}, {epoch: '한글😀', n: 1}]) emit(rowCase(rowOver({}), undefined, rev));
// ---- fixed cases random generators rarely make (GAPS LMAPWXWY-T1) ----
const SPECIAL = [...Array.from({length: 32}, (_, i) => String.fromCharCode(i)), '"', '\\', ' ', ' '];
for (const ch of SPECIAL) {
  const v = `a${ch}b`;
  for (const key of ['id', 'title', 'projectPath', 'model', 'updatedAt', 'preview', 'folderId', 'tagId', 'parentId', 'syncForeign', 'chatFolderPath', 'engine', 'account',
    'createdAt', 'workingSince', 'lockedReason', 'effort']) emit(rowCase(rowOver({[key]: v})));
  // names values, looked up by the origin id and by the project id
  emit(rowCase(rowOver({worktreeOriginProjectId: v}), new Map([[v, v]])));
  emit(rowCase(rowOver({worktreeOriginProjectId: 'proj-1'}), new Map([['proj-1', v]])));
  emit(rowCase(rowOver({projectId: v}), new Map([[v, v]])));
  emit(rowCase(rowOver({projectId: 'proj-1'}), new Map([['proj-1', v]])));
  for (const key of ['id', 'name', 'nextAt']) emit(rowCase(rowOver({scheduleMarks: [{id: 'm', name: 'n', kind: 'same', nextAt: 't', [key]: v}]})));
  for (const key of ['personId', 'name']) emit(rowCase(rowOver({runAs: {personId: 'p', name: 'n', [key]: v}})));
  emit(rowCase(rowOver({branch: {rootId: v}})));
  emit(rowCase(rowOver({terminal: {doneAt: v}})));
  for (const w of [{key: v}, {key: 'k', args: {[v]: 'x'}}, {key: 'k', args: {a: v}}]) {
    emit(rowCase(rowOver({previewI18n: w})));
    emit(rowCase(rowOver({lockedReason: 'r', lockedReasonI18n: w})));
  }
  emit(rowCase(rowOver({}), undefined, {epoch: v, n: 1}));
  // control character around the 200-unit summary cut
  for (const n of [199, 200, 201]) emit(rowCase(rowOver({title: 'x'.repeat(n) + ch})));
}
// flag-only rows: empty lists with every flag true, then every flag false or absent with no optional text
const FLAGS = ['pinned', 'unread', 'compacting', 'summarizing', 'asking', 'openQuestion', 'browserWait'];
for (const status of STATUSES) {
  const allTrue = Object.fromEntries(FLAGS.map(k => [k, true]));
  const empty = {key: 'k', args: {}};
  for (const names of [undefined, new Map()]) {
    emit(rowCase(rowOver({...allTrue, status, scheduleMarks: [], previewI18n: empty, lockedReasonI18n: empty, terminal: {started: true}}), names, undefined, true));
    emit(rowCase(rowOver({...Object.fromEntries(FLAGS.map(k => [k, false])), status, scheduleMarks: [], terminal: {started: false}}), names, undefined, false));
    emit(rowCase(rowOver({status}), names, undefined, false));
  }
}
// ---- random ----
for (let i = 0, total = Number(values.random); i < total; i++) {
  const names = randomNames();
  emit(rowCase(randomRow(), names, {epoch: pick(['e-1', '', text()]), n: pick([0, 1, 99, 1234567890123])}, rnd() < 0.3));
}
process.stdout.write(rows.join('\n') + '\n');
