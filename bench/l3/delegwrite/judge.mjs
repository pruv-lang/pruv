// LMAP-WD judge: Lair src/remote/phone-shapes.ts at 3a86c2288 (put, putI18n, pickSet, writeFileOf, putScrubbed, writeOpOf,
// delegationPreviewOf, delegationChangeOf, writeOf, PATH_START, scrubWireArgs, scrub) and src/shared/i18n/wire.ts
// (isWireText), exact line cuts run as Lair. Output rows: spec<TAB>lair<TAB>packet, packet = "<tag> <kind> <fields>".
// The answer is the JSON.stringify text of the shaped object. No shaper here cuts text, so the spec lane (every string
// made well formed) and the lair lane must agree on every row; a lone surrogate is never generated.
// Host scope (both lanes alike): the record field types of src/shared/delegation-types.ts. The packet carries text fields
// as UTF-8, counts as integers, enums as codes, `merged?: true` / `resultUnknown?: true` / `Boolean(place)` as flags and
// every `*I18n` value as the host's typeof reads of isWireText (not an object, an array, a non-string key or `args` that
// is not a plain object is `-`); Pruv decides the empty key, the key length and the argument value types (string,
// finite number), and runs `scrub` on the reason / error / message texts and on the string args where Lair does.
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
const PS = 'src/remote/phone-shapes.ts', WT = 'src/shared/i18n/wire.ts', PIN = '3a86c2288';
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
expect(PS, 323, 'function writeFileOf('); expect(PS, 328, '}');
expect(PS, 331, 'function putScrubbed(target: Json, key: string, value: unknown): void {'); expect(PS, 334, '}');
expect(PS, 337, 'export function writeOpOf('); expect(PS, 342, '}');
expect(PS, 345, 'export function delegationPreviewOf(preview: DelegationApplyPreview): Json {'); expect(PS, 353, '}');
expect(PS, 356, 'export function delegationChangeOf(result: DelegationChangeResult): Json {'); expect(PS, 362, '}');
expect(PS, 365, 'function writeOf(write: WriteRecord): Json {'); expect(PS, 384, '}');
expect(PS, 1185, 'const PATH_START = ');
expect(PS, 1187, 'export function scrubWireArgs('); expect(PS, 1189, '}');
expect(PS, 1191, 'export function scrub(text: string): string {'); expect(PS, 1213, '}');
expect(WT, 39, 'export function isWireText(value: unknown): value is WireText {'); expect(WT, 46, '}');
const CUTS = [[PS, 44, 46], [PS, 49, 52], [PS, 313, 317], [PS, 323, 328], [PS, 331, 334], [PS, 337, 342], [PS, 345, 353],
  [PS, 356, 362], [PS, 365, 384], [PS, 1185, 1185], [PS, 1187, 1189], [PS, 1191, 1213], [WT, 39, 46]];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([f, a, b]) => [f, cut(f, a, b)])));
  process.exit(0);
}

const code = CUTS.map(([f, a, b]) => cut(f, a, b)).join('\n').replace(/^export /gm, '');
const EXPORTS = 'return {writeFileOf, writeOpOf, delegationPreviewOf, delegationChangeOf, writeOf};';
const LAIR = new Function(`${stripTypeScriptTypes(code)}\n${EXPORTS}`)();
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
const KIND = {added: 'a', modified: 'm', deleted: 'd', unknown: 'u'};
const fileTok = f => [T(f.path), KIND[f.kind], OI(f.added), OI(f.removed), OB(f.binary), OT(f.reason), wireTok(f.reasonI18n)].join(' ');
const OPKIND = {apply: 'a', undo: 'u'}, BY = {main: 'm', user: 'u'};
const STAGE = {preparing: 'p', writing: 'w', done: 'd', partial: 'a', failed: 'f', interrupted: 'i'};
const ACTION = {write: 'w', delete: 'd'}, RESULT = {pending: 'p', written: 'w', deleted: 'd', skipped: 's', failed: 'f'};
const opTok = o => [T(o.id), OPKIND[o.kind], T(o.attemptId), STAGE[o.stage], T(o.startedAt), o.by ? BY[o.by] : '-', OT(o.undoOf),
  OT(o.completedAt), String(o.files.length),
  ...o.files.map(f => `${T(f.path)} ${ACTION[f.action]} ${RESULT[f.result]} ${B(f.merged)} ${OT(f.reason)}`), OT(o.error)].join(' ');
const PSTATE = {apply: 'a', same: 's', conflict: 'c'};
const previewTok = p => [OT(p.error), T(p.version), String(p.items.length),
  ...p.items.map(i => `${T(i.path)} ${ACTION[i.action]} ${PSTATE[i.state]} ${OT(i.reason)} ${wireTok(i.reasonI18n)}`),
  p.write, p.remove, p.same, p.conflicts, OT(p.blocked), wireTok(p.blockedI18n)].join(' ');
const OUTCOME = {applied: 'a', partial: 'p', failed: 'f', stale: 's', blocked: 'b', undone: 'u', discarded: 'd', nothing: 'n', scheduled: 'h'};
const changeTok = c => [OUTCOME[c.outcome], T(c.message), wireTok(c.messageI18n), c.op ? 'O ' + opTok(c.op) : '-'].join(' ');
const STATUS = {running: 'R', completed: 'C', failed: 'F', timeout: 'T', stopped: 'S', interrupted: 'I', unknown: 'U', preparing: 'P'};
const attemptTok = a => [T(a.id), a.index, T(a.engine), T(a.model), STATUS[a.status], T(a.startedAt), OT(a.completedAt), B(a.resultUnknown),
  OT(a.reply), OT(a.partialReply), OT(a.error), a.ignoredNew ? `L ${a.ignoredNew.length}${a.ignoredNew.map(p => ' ' + T(p)).join('')}` : '-',
  OT(a.filesError), wireTok(a.filesErrorI18n), OT(a.blocked), wireTok(a.blockedI18n), B(a.place),
  a.files ? `L ${a.files.length}${a.files.map(f => ' ' + fileTok(f)).join('')}` : '-'].join(' ');
const outcomeTok = o => (!o ? '-' : o.kind === 'applied' ? `A ${T(o.at)} ${T(o.attemptId)} ${T(o.opId)} ${o.by ? BY[o.by] : '-'}` : `D ${T(o.at)}`);
const writeTok = w => [String(w.attempts.length), ...w.attempts.map(attemptTok),
  w.ops ? `L ${w.ops.length}${w.ops.map(o => ' ' + opTok(o)).join('')}` : '-', outcomeTok(w.outcome)].join(' ');

function shaped(fn, item, packet) {
  const out = fn(item);
  const lair = JSON.stringify(out), spec = JSON.stringify(wf(out));
  return {spec, lair, tag: spec === lair ? '-' : 'KD-?', packet};
}
const fileCase = f => shaped(LAIR.writeFileOf, f, 'f ' + fileTok(f));
const opCase = o => shaped(LAIR.writeOpOf, o, 'o ' + opTok(o));
const previewCase = p => shaped(LAIR.delegationPreviewOf, p, 'p ' + previewTok(p));
const changeCase = c => shaped(LAIR.delegationChangeOf, c, 'c ' + changeTok(c));
const writeCase = w => shaped(LAIR.writeOf, w, 'w ' + writeTok(w));

// ---- random inputs (xorshift, seeded) ----
let st = BigInt(Number(values.seed) * 2654435761 + 1) & 0xffffffffffffffffn;
const rnd = () => { st ^= (st << 13n) & 0xffffffffffffffffn; st ^= st >> 7n; st ^= (st << 17n) & 0xffffffffffffffffn; return Number(st % 1000003n) / 1000003; };
const int = n => Math.floor(rnd() * n);
const pick = list => list[int(list.length)];
// Path / address starts and their boundaries (scrub), escapes and multi-byte text.
const CH = ['a', 'Z', '1', ' ', '\n', '\t', '"', "'", '(', ')', ':', '=', '[', ',', '/', '\\', '~', '.', '-', '+', 'C:', 'c:\\', '\\\\',
  '~/', 'https://', 'a+b.c-d://', '1a://', '/x', '/ ', '가', '😀', 'é', '\u0000', '\u001f', '\u007f', '\u2028', '\u00a0', '\u3000', '\ufeff'];
const word = n => { let s = ''; for (let i = 0; i < n; i++) s += pick(CH); return s; };
const SCRUB = ['', 'plain error', '/abs/path', '파일 /Users/me/a b.txt 를 못 씀', 'open "C:\\Users\\me\\x.txt" failed', "copy ('/tmp/a (1)/b') 실패",
  'see https://example.com/x then retry', 'x:/y', 'a/b 읽기/쓰기', '(~/x) and (/y)', 'at \\\\srv\\share\\f', 'k=/v,[/w]', "'/a' \"/b\" (/c)",
  'EACCES: permission denied, open \'/Users/me/.lair/x.json\'', '((/a)(b))', '(/a', '"/a', 'ftp://h/p', 'a /'];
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
const writeFile = () => {
  const f = {path: name(), kind: pick(Object.keys(KIND))};
  if (rnd() < 0.5) f.added = count();
  if (rnd() < 0.5) f.removed = count();
  if (rnd() < 0.4) f.binary = rnd() < 0.5;
  optSet(f, 'reason', optText());
  if (rnd() < 0.3) f.reasonI18n = wireValue();
  return f;
};
const ts = () => pick(['2026-12-09T03:04:05.000Z', '', 't😀']);
const op = () => {
  const o = {id: pick(['op-1', '', 'op-😀"']), kind: pick(Object.keys(OPKIND)), attemptId: pick(['a1', '', 'att-😀']), stage: pick(Object.keys(STAGE)),
    startedAt: ts()};
  if (rnd() < 0.5) o.by = pick(Object.keys(BY));
  optSet(o, 'undoOf', rnd() < 0.5 ? undefined : pick(['op-0', '']));
  optSet(o, 'completedAt', rnd() < 0.5 ? undefined : ts());
  o.files = Array.from({length: int(4)}, () => {
    const f = {path: name(), action: pick(Object.keys(ACTION)), result: pick(Object.keys(RESULT))};
    if (rnd() < 0.3) f.merged = true;
    optSet(f, 'reason', optText());
    return f;
  });
  optSet(o, 'error', optText());
  return o;
};
const preview = () => {
  const p = {version: pick(['v1', '', 'sha-😀'])};
  optSet(p, 'error', optText());
  p.items = Array.from({length: int(4)}, () => {
    const i = {path: name(), action: pick(Object.keys(ACTION)), state: pick(Object.keys(PSTATE))};
    optSet(i, 'reason', optText());
    if (rnd() < 0.3) i.reasonI18n = wireValue();
    return i;
  });
  Object.assign(p, {write: count(), remove: count(), same: count(), conflicts: count()});
  optSet(p, 'blocked', optText());
  if (rnd() < 0.35) p.blockedI18n = wireValue();
  return p;
};
const change = () => {
  const c = {outcome: pick(Object.keys(OUTCOME)), message: text()};
  if (rnd() < 0.35) c.messageI18n = wireValue();
  if (rnd() < 0.5) c.op = op();
  return c;
};
const attempt = () => {
  const a = {id: pick(['a1', '', 'att-😀']), index: pick([0, 1, 2, 17]), engine: pick(['claude', 'codex', '']), model: pick(['opus', '', 'm"']),
    status: pick(Object.keys(STATUS)), startedAt: ts()};
  optSet(a, 'completedAt', rnd() < 0.5 ? undefined : ts());
  if (rnd() < 0.3) a.resultUnknown = true;
  for (const k of ['reply', 'partialReply', 'error', 'filesError', 'blocked']) optSet(a, k, rnd() < 0.5 ? undefined : optText());
  if (rnd() < 0.35) a.ignoredNew = Array.from({length: int(4)}, name);
  if (rnd() < 0.3) a.filesErrorI18n = wireValue();
  if (rnd() < 0.3) a.blockedI18n = wireValue();
  if (rnd() < 0.5) a.place = {kind: pick(['worktree', 'copy']), dir: '/Users/me/wt'};
  if (rnd() < 0.6) a.files = Array.from({length: int(4)}, writeFile);
  return a;
};
const write = () => {
  const w = {attempts: Array.from({length: int(4)}, attempt)};
  if (rnd() < 0.5) w.ops = Array.from({length: int(3)}, op);
  const r = rnd();
  if (r < 0.4) {
    w.outcome = {kind: 'applied', attemptId: pick(['a1', '']), opId: pick(['op-1', '😀']), at: ts()};
    if (rnd() < 0.5) w.outcome.by = pick(Object.keys(BY));
  } else if (r < 0.7) w.outcome = {kind: 'discarded', at: ts()};
  return w;
};

const rows = [];
const emit = c => rows.push([JSON.stringify(c.spec), JSON.stringify(c.lair), `${c.tag} ${c.packet}`].join('\t'));
// ---- fixed boundaries ----
const file0 = {path: 'a.ts', kind: 'modified'};
for (const kind of Object.keys(KIND)) emit(fileCase({...file0, kind}));
for (const extra of [{added: 0}, {removed: 0}, {added: 3, removed: 9007199254740991}, {binary: false}, {binary: true}, {reason: ''},
  {reason: null}, {added: null, removed: null, binary: null}, {reason: '/abs'}, {path: ''}, {path: '"\\\n\u0001\u2028😀'}])
  emit(fileCase({...file0, ...extra}));
for (const reason of SCRUB) {
  emit(fileCase({...file0, reason}));
  emit(opCase({id: 'o', kind: 'apply', attemptId: 'a', stage: 'done', startedAt: 't', files: [{path: 'p', action: 'write', result: 'failed', reason}], error: reason}));
  emit(previewCase({version: 'v', items: [{path: 'p', action: 'delete', state: 'conflict', reason}], write: 0, remove: 1, same: 0, conflicts: 1,
    error: reason, blocked: reason, blockedI18n: {key: 'k', args: {p: reason}}}));
  emit(changeCase({outcome: 'failed', message: reason, messageI18n: {key: 'k', args: {p: reason, n: 2}}}));
  emit(writeCase({attempts: [{id: 'a', index: 0, engine: 'e', model: 'm', status: 'failed', startedAt: 't', error: reason, filesError: reason,
    blocked: reason, reply: reason, filesErrorI18n: {key: 'k', args: {p: reason}}, blockedI18n: {key: 'k', args: {q: reason}}}]}));
}
// scrub's 20-round guard: 19..22 closed paths in a row
for (let n = 18; n <= 22; n++) {
  const many = Array.from({length: n}, (_, i) => `(/p${i})`).join(' ');
  emit(changeCase({outcome: 'stale', message: many}));
  emit(changeCase({outcome: 'stale', message: many + ' tail /open'}));
}
for (const v of [undefined, null, 'k', 7, ['k'], {}, {key: ''}, {key: 5}, {key: 'k'}, {key: 'k', args: undefined}, {key: 'k', args: null},
  {key: 'k', args: {}}, {key: 'k', args: []}, {key: 'k', args: 'x'}, {key: 'k', args: {a: 's'}}, {key: 'k', args: {a: 1, b: '/x'}},
  {key: 'k', args: {a: NaN}}, {key: 'k', args: {a: Infinity}}, {key: 'k', args: {a: -Infinity}}, {key: 'k', args: {a: null}},
  {key: 'k', args: {a: true}}, {key: 'k', args: {a: {}}}, {key: 'k', args: {b: 1, 2: 'two', a: '(/x)', 1: 1}}, {key: 'k', args: {a: -0}},
  {key: 'k', args: {a: 1e21}}, {key: 'k', args: {a: 1.5e-7}}, {key: 'k', extra: 1}, {key: 'a'.repeat(200)}, {key: 'a'.repeat(201)},
  {key: '😀'.repeat(100)}, {key: '😀'.repeat(100) + 'a'}, {key: '"\\\n\u0001'}]) {
  emit(fileCase({...file0, reasonI18n: v}));
  emit(previewCase({version: 'v', items: [{path: 'p', action: 'write', state: 'apply', reasonI18n: v}], write: 1, remove: 0, same: 0, conflicts: 0, blockedI18n: v}));
  emit(changeCase({outcome: 'blocked', message: 'm', messageI18n: v}));
  emit(writeCase({attempts: [{id: 'a', index: 1, engine: 'e', model: 'm', status: 'completed', startedAt: 't', filesErrorI18n: v, blockedI18n: v}]}));
}
const op0 = {id: 'o', kind: 'undo', attemptId: 'a', stage: 'writing', startedAt: 't', files: []};
for (const stage of Object.keys(STAGE)) for (const kind of Object.keys(OPKIND)) emit(opCase({...op0, stage, kind}));
for (const extra of [{by: 'main'}, {by: 'user'}, {by: null}, {undoOf: ''}, {undoOf: 'o0', completedAt: 't2'}, {completedAt: null}, {error: ''}, {error: null},
  {files: [{path: 'a', action: 'write', result: 'written', merged: true}, {path: 'b', action: 'delete', result: 'deleted'}]},
  {files: Object.keys(RESULT).map(result => ({path: result, action: 'write', result, reason: ''}))}])
  emit(opCase({...op0, ...extra}));
for (const outcome of Object.keys(OUTCOME)) {
  emit(changeCase({outcome, message: ''}));
  emit(changeCase({outcome, message: '적용함', op: {...op0, by: 'user'}}));
}
emit(changeCase({outcome: 'applied', message: 'm', op: null}));
emit(previewCase({version: '', items: [], write: 0, remove: 0, same: 0, conflicts: 0}));
emit(previewCase({version: 'v', items: [], write: 0, remove: 0, same: 0, conflicts: 0, error: null, blocked: null, blockedI18n: null}));
emit(previewCase({version: 'v', items: [], write: 9007199254740991, remove: 1, same: 2, conflicts: 3, blocked: '', blockedI18n: {key: 'k', args: {p: '/abs'}}}));
const att0 = {id: 'a', index: 0, engine: 'e', model: 'm', status: 'running', startedAt: 't'};
for (const status of Object.keys(STATUS)) emit(writeCase({attempts: [{...att0, status}]}));
for (const extra of [{resultUnknown: true}, {ignoredNew: []}, {ignoredNew: ['a', '/b c']}, {files: []}, {files: [file0, {...file0, kind: 'added', added: 4}]},
  {place: {kind: 'copy', dir: '/x'}}, {completedAt: '', reply: '', partialReply: '', error: ''}, {reply: null, error: null}, {index: 9007199254740991}])
  emit(writeCase({attempts: [{...att0, ...extra}]}));
for (const extra of [{}, {attempts: []}, {ops: []}, {ops: [op0, {...op0, by: 'main'}]}, {outcome: {kind: 'discarded', at: 't'}},
  {outcome: {kind: 'applied', attemptId: 'a', opId: 'o', at: 't'}}, {outcome: {kind: 'applied', attemptId: 'a', opId: 'o', at: 't', by: 'user'}},
  {outcome: {kind: 'applied', attemptId: '', opId: '', at: '', by: 'main'}}, {ops: null, outcome: null}])
  emit(writeCase({attempts: [att0, {...att0, id: 'b', index: 1}], ...extra}));
// ---- random ----
for (let i = 0, total = Number(values.random); i < total; i++) {
  const r = rnd();
  if (r < 0.2) emit(fileCase(writeFile()));
  else if (r < 0.4) emit(opCase(op()));
  else if (r < 0.6) emit(previewCase(preview()));
  else if (r < 0.75) emit(changeCase(change()));
  else emit(writeCase(write()));
}
process.stdout.write(rows.join('\n') + '\n');
