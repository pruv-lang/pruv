// LMAP-WJ judge: Lair src/remote/phone-shapes.ts at f049c81ab (cut, firstLine, put, putI18n, RUN_STATUS, pickSet, TARGET_KEYS,
// writeFileOf, putScrubbed, writeOpOf, writeOf, delegationExtrasOf, delegationOf, PATH_START, scrubWireArgs, scrub) and
// src/shared/i18n/wire.ts (isWireText), exact line cuts run as Lair. Output rows: spec<TAB>lair<TAB>packet,
// packet = "<tag> <kind> <fields>". The answer is the JSON.stringify text of the shaped object. The spec lane makes every
// string well formed (toWellFormed); the lair lane is the raw Lair text. They differ only where `cut` slices inside a
// surrogate pair (the summary cut and firstLine's cut): Lair keeps the lone surrogate, Pruv texts are UTF-8 and write
// U+FFFD there (KD-TN1, as in bench/l3/phonetext). Rows where the lanes differ carry the tag KD-TN1; every other row must agree.
// Host scope (both lanes alike): the record field types of src/shared/delegation-types.ts. The packet carries text fields
// as UTF-8, counts as integers, enums as codes, `costUsd` as JS `String(n)`, `*?: true` flags as booleans (false is absent),
// `resolved.filled` as a present flag + list, `write` as a present flag + the writeOf packet, and every `*I18n` value as the
// host's typeof reads of isWireText (not an object, an array, a non-string key or `args` that is not a plain object is `-`);
// Pruv decides the empty key, the key length and the argument value types (string, finite number). A status text that is not
// one of the seven names is `O<text>` (the host passes `Other` only for such a text; the names of Object.prototype are not
// generated: `RUN_STATUS['constructor']` is a function in Lair, which the typed status never holds).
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
const PS = 'src/remote/phone-shapes.ts', WT = 'src/shared/i18n/wire.ts', PIN = 'f049c81ab';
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
expect(PS, 313, 'function pickSet(source: object, keys: readonly string[]): Json {'); expect(PS, 317, '}');
expect(PS, 319, "const TARGET_KEYS = ['engine', 'model', 'effort', 'account'] as const;");
expect(PS, 323, 'function writeFileOf('); expect(PS, 328, '}');
expect(PS, 331, 'function putScrubbed(target: Json, key: string, value: unknown): void {'); expect(PS, 334, '}');
expect(PS, 337, 'export function writeOpOf('); expect(PS, 342, '}');
expect(PS, 365, 'function writeOf(write: WriteRecord): Json {'); expect(PS, 384, '}');
expect(PS, 387, 'function delegationExtrasOf(out: Json, item: Delegation): void {'); expect(PS, 420, '}');
expect(PS, 448, 'export function delegationOf(item: Delegation, contract = 1): Json {'); expect(PS, 465, '}');
expect(PS, 1185, 'const PATH_START = ');
expect(PS, 1187, 'export function scrubWireArgs('); expect(PS, 1189, '}');
expect(PS, 1191, 'export function scrub(text: string): string {'); expect(PS, 1213, '}');
expect(WT, 39, 'export function isWireText(value: unknown): value is WireText {'); expect(WT, 46, '}');
const CUTS = [[PS, 37, 37], [PS, 39, 42], [PS, 44, 46], [PS, 49, 52], [PS, 160, 162], [PS, 313, 317], [PS, 319, 319], [PS, 323, 328],
  [PS, 331, 334], [PS, 337, 342], [PS, 365, 384], [PS, 387, 420], [PS, 448, 465], [PS, 1185, 1185], [PS, 1187, 1189], [PS, 1191, 1213],
  [WT, 39, 46]];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([f, a, b]) => [f, cut(f, a, b)])));
  process.exit(0);
}

const code = CUTS.map(([f, a, b]) => cut(f, a, b)).join('\n').replace(/^export /gm, '');
const EXPORTS = 'return {delegationOf};';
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
const ASTATUS = {running: 'R', completed: 'C', failed: 'F', timeout: 'T', stopped: 'S', interrupted: 'I', unknown: 'U', preparing: 'P'};
const attemptTok = a => [T(a.id), a.index, T(a.engine), T(a.model), ASTATUS[a.status], T(a.startedAt), OT(a.completedAt), B(a.resultUnknown),
  OT(a.reply), OT(a.partialReply), OT(a.error), a.ignoredNew ? `L ${a.ignoredNew.length}${a.ignoredNew.map(p => ' ' + T(p)).join('')}` : '-',
  OT(a.filesError), wireTok(a.filesErrorI18n), OT(a.blocked), wireTok(a.blockedI18n), B(a.place),
  a.files ? `L ${a.files.length}${a.files.map(f => ' ' + fileTok(f)).join('')}` : '-'].join(' ');
const outcomeTok = o => (!o ? '-' : o.kind === 'applied' ? `A ${T(o.at)} ${T(o.attemptId)} ${T(o.opId)} ${o.by ? BY[o.by] : '-'}` : `D ${T(o.at)}`);
const writeTok = w => [String(w.attempts.length), ...w.attempts.map(attemptTok),
  w.ops ? `L ${w.ops.length}${w.ops.map(o => ' ' + opTok(o)).join('')}` : '-', outcomeTok(w.outcome)].join(' ');

// ---- delegation packet ----
const MODE = {research: 'r', generate: 'g', command: 'c', write: 'w', check: 'k'};
const DSTATUS = {running: 'R', completed: 'C', failed: 'F', interrupted: 'I', unknown: 'U', timeout: 'T', stopped: 'S'};
const dstatusTok = s => DSTATUS[s] ?? 'O' + T(s);
const PROC = {alive: 'a', gone: 'g', unchecked: 'u'};
const usageTok = u => (u ? `U ${u.inputTokens} ${OI(u.cachedInputTokens)} ${u.outputTokens} ${OI(u.cacheWriteTokens)}` : '-');
const exitTok = c => (c === undefined ? '-' : c === null ? 'N' : `C${c}`);
const acctTok = a => (a ? `A ${OT(a.id)} ${OT(a.name)}` : '-');
const scTok = c => (c ? ['S', T(c.engine), OT(c.toEngine), OT(c.toModel), acctTok(c.fromAccount), acctTok(c.toAccount), T(c.reason), B(c.credit),
  OT(c.scope), B(c.allBlocked), OT(c.resetAt)].join(' ') : '-');
const targetTok = t => (t ? ['G', OT(t.engine), OT(t.model), OT(t.effort), OT(t.account)].join(' ') : '-');
const requestedTok = r => (r ? ['Q', OT(r.role), OT(r.mode), OT(r.folder), OI(r.timeoutMinutes), targetTok(r.target)].join(' ') : '-');
const directTok = d => (d ? ['D', OT(d.requestId), OT(d.clientRequestId), OT(d.task), OT(d.at), OT(d.approval), OT(d.role), OT(d.mode), OT(d.folder),
  OI(d.timeoutMinutes), targetTok(d.target), OT(d.continueOf)].join(' ') : '-');
const resolvedTok = r => (r ? `R ${T(r.by)} ${r.filled ? `1 ${r.filled.length}${r.filled.map(x => ' ' + T(x)).join('')}` : '0 0'}` : '-');
const pendingTok = p => (p ? ['P', T(p.id), T(p.command), T(p.cwd), T(p.reason), T(p.at)].join(' ') : '-');
const mainApplyTok = m => (m ? ['M', m.attempt, T(m.at), T(m.state), OT(m.detail), OT(m.by)].join(' ') : '-');
const handoffsTok = h => (h ? `${h.length}${h.map(e => ` ${T(e.from)} ${T(e.to)} ${T(e.reason)} ${OT(e.cause)} ${OT(e.id)} ${OT(e.at)}`).join('')}` : '0');
const activityTok = a => (a ? ['Y', a.total, a.read, a.search, a.list, a.command, a.web, a.edit, a.other, a.failed, a.unconfirmed, OB(a.capped)].join(' ') : '-');
const delegationTok = (d, contract) => [contract, T(d.id), T(d.turnId), OT(d.engine), OT(d.model), MODE[d.mode], dstatusTok(d.status), T(d.directory),
  T(d.createdAt), usageTok(d.usage), OT(d.completedAt), OB(d.hasResult), OB(d.resultTruncated), OT(d.error), wireTok(d.errorI18n),
  d.costUsd === undefined || d.costUsd === null ? '-' : T(String(d.costUsd)), OT(d.deliveredTurnId), OT(d.outcome), OT(d.unknownReason),
  wireTok(d.unknownReasonI18n), d.unknownProcess ? PROC[d.unknownProcess] : '-', OT(d.unknownReleasedAt), T(d.task), OT(d.command), OT(d.description),
  OI(d.timeoutMinutes), OT(d.role), OT(d.policySource), OT(d.effort), OT(d.fallback), OT(d.origin), OT(d.retryOf), OI(d.attempt), exitTok(d.exitCode),
  wireTok(d.fallbackI18n), scTok(d.startChoice), acctTok(d.account), requestedTok(d.requested), directTok(d.direct), resolvedTok(d.resolved),
  pendingTok(d.pendingApproval), mainApplyTok(d.mainApply), OT(d.deadlineAt), OT(d.correctedAt), OT(d.correctionDeliveredTurnId),
  handoffsTok(d.handoffs), B(d.deliveryWait), B(d.deliveryCanceled), OT(d.followupOf), OI(d.followupCount), B(d.followupAllowed),
  activityTok(d.activitySummary), d.write ? 'W ' + writeTok(d.write) : '-'].join(' ');

function shaped(fn, item, packet) {
  const out = fn(item);
  const lair = JSON.stringify(out), spec = JSON.stringify(wf(out));
  return {spec, lair, tag: spec === lair ? '-' : /\\ud[89a-f][0-9a-f]{2}/i.test(lair) ? 'KD-TN1' : 'KD-?', packet};
}
const delegationCase = (d, contract = 2) => shaped(x => LAIR.delegationOf(x, contract), d, 'd ' + delegationTok(d, contract));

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
const attempt = () => {
  const a = {id: pick(['a1', '', 'att-😀']), index: pick([0, 1, 2, 17]), engine: pick(['claude', 'codex', '']), model: pick(['opus', '', 'm"']),
    status: pick(Object.keys(ASTATUS)), startedAt: ts()};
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

// ---- delegation ----
const MODES = Object.keys(MODE), STATUSES = Object.keys(DSTATUS);
const ODD_STATUS = ['', 'queued', 'Running', '😀"', 'x'.repeat(250), ' timeout', 'unknown ', '상태', 'prep\nx'];
const IDS = ['d1', '', 'del-😀"', 'a\\b'];
const optInt = () => (rnd() < 0.4 ? pick([undefined, null]) : pick([0, 1, -1, 7, 30, 1500, 9007199254740991, -9007199254740991]));
const optStrU = () => (rnd() < 0.5 ? undefined : pick(['', 'v', 'x"y', '😀', '/Users/me/p (1)', word(int(12))]));
const optBool = () => (rnd() < 0.5 ? pick([undefined, null]) : rnd() < 0.5);
const optStr = () => (rnd() < 0.5 ? pick([undefined, null]) : pick(['', 'v', 'x"y', '😀', '/Users/me/p (1)', word(int(12))]));
const setO = (o, k, v) => { if (v !== undefined) o[k] = v; };
const targetV = () => {
  const t = {};
  for (const k of ['engine', 'model', 'effort', 'account']) setO(t, k, optStr());
  return t;
};
const COSTS = [0, 0.0123, 1.5e-7, 1e21, 12, 123456.789, NaN, Infinity, -Infinity, -0, 5e-324, 1.7976931348623157e308];
const delegation = () => {
  const d = {id: pick(IDS), turnId: pick(IDS), mode: pick(MODES), directory: pick(['/Users/me/proj', '', '/a b/ü', word(int(10))]),
    task: pick(['do it', '', '작업\n줄', word(int(30))]), status: rnd() < 0.75 ? pick(STATUSES) : pick(ODD_STATUS), createdAt: ts()};
  setO(d, 'engine', rnd() < 0.3 ? pick([undefined, null]) : pick(['claude', 'codex', '']));
  setO(d, 'model', rnd() < 0.3 ? pick([undefined, null]) : pick(['opus', '', 'm"']));
  const u = rnd();
  if (u < 0.15) d.usage = null;
  else if (u < 0.75) {
    d.usage = {inputTokens: count(), cachedInputTokens: rnd() < 0.3 ? null : count(), outputTokens: count()};
    if (rnd() < 0.4) d.usage.cacheWriteTokens = count();
  }
  setO(d, 'completedAt', rnd() < 0.5 ? undefined : ts());
  setO(d, 'hasResult', optBool());
  setO(d, 'resultTruncated', optBool());
  setO(d, 'error', optText());
  if (rnd() < 0.3) d.errorI18n = wireValue();
  if (rnd() < 0.35) d.costUsd = pick(COSTS);
  setO(d, 'deliveredTurnId', optStr());
  setO(d, 'outcome', rnd() < 0.5 ? undefined : pick(['done', 'partial', 'blocked', 'empty', 'unstructured']));
  setO(d, 'unknownReason', optText());
  if (rnd() < 0.3) d.unknownReasonI18n = wireValue();
  if (rnd() < 0.4) d.unknownProcess = pick(Object.keys(PROC));
  setO(d, 'unknownReleasedAt', rnd() < 0.7 ? undefined : ts());
  setO(d, 'command', optStr());
  setO(d, 'description', optStr());
  setO(d, 'timeoutMinutes', optInt());
  for (const k of ['role', 'policySource', 'effort', 'fallback', 'origin', 'retryOf']) setO(d, k, optStr());
  setO(d, 'attempt', optInt());
  const x = rnd();
  if (x < 0.15) d.exitCode = null; else if (x < 0.4) d.exitCode = pick([0, 1, 137, -1, 255]);
  if (rnd() < 0.3) d.fallbackI18n = wireValue();
  if (rnd() < 0.3) {
    // the host builds the object in the interface order of start-choice.ts
    const sc = {engine: pick(['claude', 'codex', ''])};
    setO(sc, 'toEngine', optStrU());
    setO(sc, 'toModel', optStrU());
    for (const k of ['fromAccount', 'toAccount']) if (rnd() < 0.6) { sc[k] = {}; setO(sc[k], 'id', optStrU()); setO(sc[k], 'name', optStrU()); }
    sc.reason = pick(['limit', 'model-limit', 'no-model']);
    if (rnd() < 0.3) sc.credit = true;
    setO(sc, 'scope', optStrU());
    if (rnd() < 0.3) sc.allBlocked = true;
    setO(sc, 'resetAt', optStrU());
    d.startChoice = sc;
  }
  if (rnd() < 0.4) d.account = {id: pick(['a1', '', 'acc-😀']), name: pick(['이름', '', 'n"'])};
  if (rnd() < 0.4) {
    d.requested = {};
    for (const k of ['role', 'mode', 'folder']) setO(d.requested, k, optStr());
    setO(d.requested, 'timeoutMinutes', optInt());
    if (rnd() < 0.5) d.requested.target = targetV();
  }
  if (rnd() < 0.4) {
    d.direct = {};
    for (const k of ['requestId', 'clientRequestId', 'task', 'at', 'approval', 'role', 'mode', 'folder', 'continueOf']) setO(d.direct, k, optStr());
    setO(d.direct, 'timeoutMinutes', optInt());
    if (rnd() < 0.5) d.direct.target = targetV();
  }
  if (rnd() < 0.4) {
    d.resolved = {by: pick(['target', 'role', 'mode-role', 'auto', 'setting', ''])};
    if (rnd() < 0.5) d.resolved.filled = Array.from({length: int(4)}, () => pick(['engine', 'model', '', '😀']));
  }
  if (rnd() < 0.25) d.pendingApproval = {id: pick(['p1', '']), command: pick(['ls', '', 'rm "x"']), cwd: pick(['/a', '']), reason: pick(['r', '']), at: ts()};
  if (rnd() < 0.3) {
    d.mainApply = {attempt: pick([1, 2, 0]), at: ts(), state: pick(['scheduled', 'done', 'conflict', 'stale', 'failed', 'partial'])};
    setO(d.mainApply, 'detail', optStr());
    setO(d.mainApply, 'by', rnd() < 0.5 ? undefined : pick(['user', 'auto']));
  }
  for (const k of ['deadlineAt', 'correctedAt', 'correctionDeliveredTurnId']) setO(d, k, rnd() < 0.7 ? undefined : ts());
  if (rnd() < 0.3) d.handoffs = Array.from({length: int(3)}, () => {
    const h = {from: pick(['codex gpt · acc', '']), to: pick(['claude opus', '😀']), reason: pick(['한도', ''])};
    setO(h, 'cause', rnd() < 0.5 ? undefined : pick(['usage-limit', 'overloaded']));
    setO(h, 'id', optStr());
    setO(h, 'at', rnd() < 0.5 ? undefined : ts());
    return h;
  });
  if (rnd() < 0.2) d.deliveryWait = true;
  if (rnd() < 0.2) d.deliveryCanceled = true;
  setO(d, 'followupOf', optStr());
  setO(d, 'followupCount', rnd() < 0.5 ? undefined : pick([1, 2]));
  if (rnd() < 0.3) d.followupAllowed = true;
  if (rnd() < 0.3) {
    d.activitySummary = {total: count(), read: count(), search: count(), list: count(), command: count(), web: count(), edit: count(), other: count(),
      failed: count(), unconfirmed: count()};
    if (rnd() < 0.4) d.activitySummary.capped = true;
  }
  if (rnd() < 0.3) d.write = write();
  return d;
};

const rows = [];
const emit = c => rows.push([JSON.stringify(c.spec), JSON.stringify(c.lair), `${c.tag} ${c.packet}`].join('\t'));
// ---- fixed boundaries ----
const d0 = {id: 'd', turnId: 't', mode: 'research', directory: '/w', task: 'x', status: 'running', createdAt: 'c'};
for (const mode of MODES) for (const status of [...STATUSES, ...ODD_STATUS]) for (const contract of [0, 1, 2, 3])
  emit(delegationCase({...d0, mode, status}, contract));
for (const contract of [-1, 0, 1, 2, 3, 100]) for (const mode of MODES) emit(delegationCase({...d0, mode, engine: 'codex', model: 'm', role: 'r'}, contract));
// summary cut: 200-unit summaries (status text), firstLine 80 units, a surrogate pair at the cut point (KD-TN1)
for (let n = 100; n <= 215; n++) {
  for (const mode of ['research', 'command', 'write']) emit(delegationCase({...d0, mode, status: 'x'.repeat(n)}, 2));
  emit(delegationCase({...d0, status: 'x'.repeat(Math.max(0, n - 20)) + '😀😀', error: 'e'}, 2));
  emit(delegationCase({...d0, status: 'failed', error: 'e'.repeat(Math.max(0, n - 120)) + '😀😀'}, 2));
  emit(delegationCase({...d0, status: 'S'.repeat(Math.max(0, n - 90)), error: 'f'.repeat(Math.max(0, n - 30)) + '😀'}, 2));
}
for (const error of [...SCRUB, null, undefined, '\n', '\n  \n x', '#\n# a', '**a** b ** c', '😀'.repeat(79) + 'ab', '😀'.repeat(80), '가'.repeat(81)])
  for (const status of ['failed', 'ghost']) emit(delegationCase({...d0, status, error, errorI18n: {key: 'k', args: {p: error ?? '/x'}}}, 2));
for (const v of [undefined, null, 'k', 7, ['k'], {}, {key: ''}, {key: 5}, {key: 'k'}, {key: 'k', args: undefined}, {key: 'k', args: null},
  {key: 'k', args: {}}, {key: 'k', args: []}, {key: 'k', args: 'x'}, {key: 'k', args: {a: 's'}}, {key: 'k', args: {a: 1, b: '/x'}},
  {key: 'k', args: {a: NaN}}, {key: 'k', args: {a: Infinity}}, {key: 'k', args: {a: null}}, {key: 'k', args: {a: true}}, {key: 'k', args: {a: {}}},
  {key: 'k', args: {a: -0}}, {key: 'k', args: {a: 1e21}}, {key: 'k', extra: 1}, {key: 'a'.repeat(200)}, {key: 'a'.repeat(201)},
  {key: '😀'.repeat(100)}, {key: '😀'.repeat(100) + 'a'}, {key: '"\\\n\u0001'}]) {
  emit(delegationCase({...d0, error: 'e', errorI18n: v, unknownReason: 'u', unknownReasonI18n: v, fallback: 'f', fallbackI18n: v}, 2));
  emit(delegationCase({...d0, error: '', errorI18n: v, unknownReason: '', unknownReasonI18n: v, fallback: '', fallbackI18n: v}, 2));
  emit(delegationCase({...d0, errorI18n: v, unknownReasonI18n: v, fallbackI18n: v}, 2));
  emit(delegationCase({...d0, error: 'e', errorI18n: v, unknownReason: 'u', unknownReasonI18n: v}, 1));
}
// number / flag / null members
for (const extra of [{}, {usage: null}, {usage: {inputTokens: 0, cachedInputTokens: null, outputTokens: 0}},
  {usage: {inputTokens: 1, cachedInputTokens: 2, outputTokens: 3, cacheWriteTokens: 0}}, {hasResult: false, resultTruncated: false},
  {hasResult: true, resultTruncated: true}, {costUsd: 0}, {costUsd: NaN}, {costUsd: -Infinity}, {costUsd: 1e21}, {costUsd: 1.5e-7}, {costUsd: -0},
  {unknownProcess: 'alive'}, {unknownProcess: 'gone'}, {unknownProcess: 'unchecked'}, {unknownReason: 'r'}, {unknownReason: ''},
  {exitCode: null}, {exitCode: 0}, {exitCode: -1}, {exitCode: 9007199254740991}, {timeoutMinutes: 0}, {timeoutMinutes: -5}, {attempt: 1},
  {followupCount: 2, followupOf: 'p'}, {role: '', policySource: '', effort: '', fallback: '', origin: '', retryOf: ''},
  {deliveryWait: true}, {deliveryCanceled: true}, {followupAllowed: true}, {deliveryWait: true, deliveryCanceled: true, followupAllowed: true},
  {deadlineAt: 'd', correctedAt: 'c', correctionDeliveredTurnId: 'x'}, {unknownReleasedAt: ''}, {command: '', description: ''}, {outcome: 'done'},
  {engine: '', model: ''}, {engine: null, model: null}, {deliveredTurnId: ''}, {completedAt: ''}])
  for (const mode of MODES) for (const contract of [1, 2]) emit(delegationCase({...d0, mode, ...extra}, contract));
// nested records
const acct = {id: 'a', name: 'n'};
for (const extra of [{account: acct}, {account: {id: '', name: ''}},
  {startChoice: {engine: 'claude', reason: 'limit'}},
  {startChoice: {engine: 'claude', toEngine: 'codex', toModel: 'm', fromAccount: {}, toAccount: {id: 'i'}, reason: 'model-limit', credit: true,
    scope: 's', allBlocked: true, resetAt: 'r'}},
  {startChoice: {engine: '', fromAccount: {name: 'n'}, toAccount: {id: '', name: ''}, reason: 'no-model'}},
  {requested: {}}, {requested: {target: {}}}, {requested: {role: 'r', mode: 'write', folder: '/f', timeoutMinutes: 0, target: {engine: 'e', model: 'm', effort: 'x', account: 'a'}}},
  {requested: {timeoutMinutes: 5}}, {requested: {target: {account: 'a'}}}, {requested: {folder: ''}},
  {direct: {}}, {direct: {target: {}}}, {direct: {continueOf: 'c'}}, {direct: {requestId: 'r', clientRequestId: 'c', task: 't', at: 'a', approval: 'ask',
    role: 'r', mode: 'write', folder: '/f', timeoutMinutes: 9, target: {engine: 'e'}, continueOf: 'p'}}, {direct: {timeoutMinutes: 3}},
  {resolved: {by: 'auto'}}, {resolved: {by: 'role', filled: []}}, {resolved: {by: 'setting', filled: ['engine', '😀']}},
  {pendingApproval: {id: 'p', command: 'c', cwd: 'w', reason: 'r', at: 't'}},
  {mainApply: {attempt: 1, at: 't', state: 'done'}}, {mainApply: {attempt: 2, at: 't', state: 'conflict', detail: 'p', by: 'auto'}},
  {mainApply: {attempt: 0, at: 't', state: 'stale', by: 'user'}},
  {handoffs: []}, {handoffs: [{from: 'a', to: 'b', reason: 'r'}]}, {handoffs: [{from: 'a', to: 'b', reason: 'r', cause: 'usage-limit', id: 'h1', at: 't'}, {from: '', to: '', reason: '', cause: 'overloaded'}]},
  {activitySummary: {total: 0, read: 0, search: 0, list: 0, command: 0, web: 0, edit: 0, other: 0, failed: 0, unconfirmed: 0}},
  {activitySummary: {total: 9, read: 1, search: 2, list: 3, command: 4, web: 5, edit: 6, other: 7, failed: 8, unconfirmed: 9, capped: true}}])
  for (const mode of ['research', 'command']) for (const contract of [1, 2]) emit(delegationCase({...d0, mode, ...extra}, contract));
// write members
const att0 = {id: 'a', index: 0, engine: 'e', model: 'm', status: 'running', startedAt: 't'};
const op0 = {id: 'o', kind: 'undo', attemptId: 'a', stage: 'writing', startedAt: 't', files: []};
for (const write of [{attempts: []}, {attempts: [att0]}, {attempts: [att0], ops: []}, {attempts: [att0], ops: [op0, {...op0, by: 'main'}]},
  {attempts: [att0], outcome: {kind: 'discarded', at: 't'}}, {attempts: [att0], outcome: {kind: 'applied', attemptId: 'a', opId: 'o', at: 't', by: 'user'}},
  {attempts: [{...att0, error: '/Users/me/x', files: [{path: 'p', kind: 'added', reason: 'open (/a/b)'}], blockedI18n: {key: 'k', args: {p: '/abs'}}}]}])
  for (const mode of ['write', 'research']) for (const contract of [1, 2]) emit(delegationCase({...d0, mode, write}, contract));
// ---- random ----
for (let i = 0, total = Number(values.random); i < total; i++) emit(delegationCase(delegation(), pick([0, 1, 2, 2, 2, 2, 3])));
process.stdout.write(rows.join('\n') + '\n');
