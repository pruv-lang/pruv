// LMAP-WQ judge: Lair src/backend/app-actions.ts at dc75b4738 (tx 282, isRecord 299, hadRunningTurn 433-435, sendStopSummary 442-488, explainReply 1010-1014,
// the class method leftoverLine 2789-2805), src/backend/inputs/common.ts (describeReceived 60-64) and src/shared/i18n/wire.ts (wire 31-34), exact line cuts run as
// Lair. `wireLocal` is a stub (the host renders catalog text): wireLocal(text, '', lang) answers "@<lang>" + the JSON of the wire text, so the judge can read the
// `base` / `baseEn` args of `sendWithHeld`. Output rows: spec<TAB>lair<TAB>packet, packet = "<tag> <kind> <fields>". Kinds:
//   `s` sendStopSummary -> `{"unchanged":true}` when the result passes through, else `{"result":{<members before message>},"i18n":<wire>[,"base":<wire>]}`
//       (for sendWithHeld the i18n keeps only `held`; the host fills `base` / `baseEn` from the picked base);
//   `h` hadRunningTurn -> `true` / `false`;
//   `e` explainReply -> `{"unchanged":true}` or the detail wire text JSON;
//   `l` leftoverLine -> `N` (undefined) or `S` + the sentence.
// Host scope (both lanes alike): the typeof reads of `args.sessionId` / `args.requestId` / `result.backupDir` / `describeReceived` (the packet carries what the
// host reads: `-` for a non-string or empty session id; a `Recv` token for describeReceived), `queue ?? []` / `steers?` (an empty list), the passthrough
// `result` / `reply` values, and `language` (only `message` uses it; leftoverLine's `language` is `ko` or `en`). A steer status is a string ('' for none).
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
const AA = 'src/backend/app-actions.ts', CM = 'src/backend/inputs/common.ts', WT = 'src/shared/i18n/wire.ts', PIN = 'dc75b4738';
const SHA = {
  [AA]: '876a3fc923b2328fb6f0ec28c1855c4a3e2ef0cc1e771fb82022c6fab3973057',
  [CM]: '2390318a7ed20ae4f9e4ecb9eae120d7f83ec3a155c09a2ccbd10cfc8c4d073f',
  [WT]: '22c11805f4389ccf19c39683332e55212c1fd8f6bee85bdce210b4204ba2a3ad',
};
const read = path => source
  ? readFileSync(pathJoin(source, path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || pathJoin(homedir(), 'Projects/lair'), 'show', `${PIN}:${path}`],
    {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 1 << 26});
const texts = Object.fromEntries([AA, CM, WT].map(f => [f, read(f)]));
for (const [f, text] of Object.entries(texts)) {
  const sha = createHash('sha256').update(text).digest('hex');
  if (sha !== SHA[f]) throw new Error(`${f} sha256 ${sha} is not the pinned ${SHA[f]}`);
}
const files = Object.fromEntries(Object.entries(texts).map(([f, t]) => [f, t.split('\n')]));
const cut = (f, a, b = a) => files[f].slice(a - 1, b).join('\n');
const expect = (f, n, text) => { if (!files[f][n - 1].includes(text)) throw new Error(`${f}:${n} is not ${text}`); };
expect(AA, 282, 'const tx = ');
expect(AA, 299, 'const isRecord = ');
expect(AA, 433, 'function hadRunningTurn('); expect(AA, 435, '}');
expect(AA, 442, 'function sendStopSummary('); expect(AA, 488, '}');
expect(AA, 1010, 'function explainReply('); expect(AA, 1014, '}');
expect(AA, 2789, 'private leftoverLine('); expect(AA, 2805, '}');
expect(CM, 60, 'export function describeReceived('); expect(CM, 64, '}');
expect(WT, 31, 'export function wire<'); expect(WT, 34, '}');
const CUTS = [[AA, 282, 282], [AA, 299, 299], [AA, 433, 435], [AA, 442, 488], [AA, 1010, 1014], [AA, 2789, 2805], [CM, 60, 64], [WT, 31, 34]];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([f, a, b]) => [f, cut(f, a, b)])));
  process.exit(0);
}

const code = CUTS.map(([f, a, b]) => cut(f, a, b)).join('\n').replace(/^export /gm, '').replace('private leftoverLine(', 'function leftoverLine(');
const EXPORTS = 'return {hadRunningTurn, sendStopSummary, explainReply, leftoverLine};';
const LAIR = new Function('wireLocal', `${stripTypeScriptTypes(code)}\n${EXPORTS}`)((text, fallback, lang) => `@${lang}${JSON.stringify(text)}`);

// ---- packet tokens ----
const T = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const B = v => (v ? '1' : '0');
const pad = (list, tok) => `${list.length}${list.map(x => ' ' + tok(x)).join('')}`;
const steerTok = s => `${T(s.id)} ${T(s.status ?? '')}`;
const turnTok = t => `${T(t.id)} ${T(t.status)} ${pad(t.steers ?? [], steerTok)}`;
const queueTok = q => `${T(q.id)} ${T(q.state)}`;
const recvTok = v => (typeof v === 'string' ? `S ${T(v)}` : Array.isArray(v) ? `A ${v.length}` : v === null ? 'N' : `K ${T(typeof v)}`);
const jsonText = (v) => JSON.stringify(v);
const wellFormed = s => { if (typeof s === 'string' && s !== s.toWellFormed()) throw new Error('lone surrogate in a case'); return s; };

const NAMES = {'request.send': 'send', 'request.stop': 'stop'};
const PASS = Object.freeze({passthrough: true});
function summaryCase(target, name, args, fallbackId, wasRunning) {
  [fallbackId, args.sessionId, args.requestId].forEach(wellFormed);
  const out = LAIR.sendStopSummary(target, name, args, fallbackId, PASS, 'ko', wasRunning);
  let text;
  if (out.result === PASS) text = '{"unchanged":true}';
  else {
    const {message, ...members} = out.result;
    if (typeof message !== 'string') throw new Error('no message');
    let i18n = out.i18n, base;
    if (i18n.key === 'wireWork.appAction.sendWithHeld') {
      base = JSON.parse(i18n.args.base.slice(3));
      if (i18n.args.baseEn !== `@en${JSON.stringify(base)}` || !i18n.args.base.startsWith('@ko')) throw new Error('base args');
      i18n = {key: i18n.key, args: {held: i18n.args.held}};
    }
    text = jsonText({result: members, i18n, ...(base ? {base} : {})});
  }
  const sid = typeof args.sessionId === 'string' && args.sessionId ? T(args.sessionId) : '-';
  const rid = typeof args.requestId === 'string' ? T(args.requestId) : '-';
  const q = target?.queue ?? [], turns = target?.turns ?? [];
  return {spec: text, lair: text, tag: '-',
    packet: `s ${B(target)} ${pad(q, queueTok)} ${pad(turns, turnTok)} ${NAMES[name] ?? 'other'} ${sid} ${rid} ${T(fallbackId)} ${B(wasRunning)}`};
}
function hadCase(turns) {
  const text = String(LAIR.hadRunningTurn({turns}));
  return {spec: text, lair: text, tag: '-', packet: `h ${pad(turns, turnTok)}`};
}
function explainCase(name, args, reply) {
  const out = LAIR.explainReply(name, args, reply);
  const text = out === reply ? '{"unchanged":true}' : jsonText(out.messageI18n);
  if (out !== reply && out.message !== `@ko${jsonText(out.messageI18n)}`) throw new Error('message');
  const kind = reply === 'aborted' ? 'aborted' : reply === 'timeout' ? 'timeout' : 'obj';
  const ok = kind === 'obj' && reply.ok ? 1 : 0;
  const key = kind === 'obj' && typeof reply.messageI18n?.key === 'string' ? T(reply.messageI18n.key) : '-';
  return {spec: text, lair: text, tag: '-', packet: `e ${T(name)} ${recvTok(args.sessionId)} ${recvTok(args.delegationId)} ${kind} ${ok} ${key}`};
}
function leftoverCase(step, outcome, result, language) {
  const out = LAIR.leftoverLine(step, outcome, result, language);
  const text = out === undefined ? 'N' : 'S' + wellFormed(out);
  const merge = step.mergeAction === 'merge' ? 'merge' : step.mergeAction === 'sync-base' ? 'sync' : 'other';
  const backup = result !== null && typeof result === 'object' && !Array.isArray(result) && typeof result.backupDir === 'string' ? T(wellFormed(result.backupDir)) : '-';
  return {spec: text, lair: text, tag: '-',
    packet: `l ${merge} ${step.basis?.preview?.dirty ?? 0} ${['partial', 'conflict'].includes(outcome) ? outcome : 'other'} ${T(step.entry.name)} ${backup} ${language}`};
}

// ---- random inputs (xorshift, seeded) ----
let st = BigInt(Number(values.seed) * 2654435761 + 1) & 0xffffffffffffffffn;
const rnd = () => { st ^= (st << 13n) & 0xffffffffffffffffn; st ^= st >> 7n; st ^= (st << 17n) & 0xffffffffffffffffn; return Number(st % 1000003n) / 1000003; };
const int = n => Math.floor(rnd() * n);
const pick = list => list[int(list.length)];
const IDS = ['a', 'b', 'c', 'q1', 'q2', 't1', 's1', '', '😀', 'x"y', '한글', 'a\\b', 'A', ' a'];
const QSTATES = ['pending', 'pending', 'held', 'held', 'waiting', 'done', 'running', 'Pending', '', 'cancelled'];
const TSTATUS = ['running', 'waiting-approval', 'stopping', 'interrupted', 'completed', 'failed', 'queued', '', 'Running'];
const SSTATUS = ['unknown', 'accepted', 'delivered', 'sending', 'pending', '', undefined, 'failed', 'Unknown'];
const reqName = () => pick(['request.send', 'request.send', 'request.stop', 'request.stop', 'request.copy-change', 'request.send ', '']);
const queue = () => Array.from({length: pick([0, 0, 1, 2, 3, 5, 9])}, () => ({id: pick(IDS), state: pick(QSTATES)}));
const steer = () => { const s = {id: pick(IDS)}; if (rnd() < 0.85) s.status = pick(SSTATUS); return s; };
const turn = () => { const t = {id: pick(IDS), status: pick(TSTATUS)}; if (rnd() < 0.5) t.steers = Array.from({length: pick([0, 1, 2, 3])}, steer); return t; };
const turns = () => Array.from({length: pick([0, 0, 1, 2, 3, 4])}, turn);
const target = () => { const t = {turns: turns()}; if (rnd() < 0.9) t.queue = queue(); return t; };
const argsRand = () => {
  const a = {};
  const s = pick(['id', 'id', 'empty', 'num', 'none']);
  if (s === 'id') a.sessionId = pick(IDS.filter(Boolean)); else if (s === 'empty') a.sessionId = ''; else if (s === 'num') a.sessionId = 5;
  const r = pick(['id', 'id', 'id', 'empty', 'num', 'none']);
  if (r === 'id') a.requestId = pick(IDS.filter(Boolean)); else if (r === 'empty') a.requestId = ''; else if (r === 'num') a.requestId = 7;
  return a;
};
const VALUES = ['', 'abc', '😀', '😀😀', '한글', 'x'.repeat(36), 'a\nb', null, undefined, 5, true, {}, {a: 1}, [], [1, 2, 3], Array(40).fill(0), () => 0, 10n, Symbol('s')];
const GONE = 'wireWork.stop.delegationGone';
const replyRand = () => pick([
  {ok: false, messageI18n: {key: GONE}}, {ok: false, messageI18n: {key: GONE}}, {ok: true, messageI18n: {key: GONE}}, {ok: false}, {ok: false, messageI18n: {key: 'wireWork.stop.other'}},
  {ok: false, messageI18n: {key: GONE + 'X'}}, {ok: false, messageI18n: {key: ''}}, {ok: true}, 'aborted', 'timeout', {ok: false, message: 'm', messageI18n: {key: GONE, args: {a: 1}}}]);

const rows = [];
const emit = ({spec, lair, tag, packet}) => rows.push(`${JSON.stringify(spec)}\t${JSON.stringify(lair)}\t${tag} ${packet}`);

// ---- fixed boundaries: sendStopSummary ----
const Q = (...items) => items.map(([id, state]) => ({id, state}));
const NAMES_ALL = ['request.send', 'request.stop', 'request.stop-delegation', 'request.x', ''];
for (const name of NAMES_ALL) for (const t of [undefined, {turns: []}, {turns: [], queue: []}]) emit(summaryCase(t, name, {sessionId: 's'}, 'fb', false));
for (const wasRunning of [false, true]) for (const queue of [[], Q(['a', 'pending']), Q(['a', 'held']), Q(['a', 'waiting']), Q(['a', 'pending'], ['b', 'held']), Q(['a', 'done']),
  Q(['a', 'pending'], ['b', 'pending'], ['c', 'held'], ['d', 'waiting'], ['e', 'other'])]) {
  emit(summaryCase({turns: [], queue}, 'request.stop', {sessionId: 's'}, 'fb', wasRunning));
  emit(summaryCase({turns: [], queue}, 'request.stop', {}, 'fb', wasRunning));
}
for (const sessionId of [undefined, '', 's', 5, null, '한글 "q"']) emit(summaryCase({turns: [], queue: []}, 'request.send', {sessionId}, 'fb', false));
for (const requestId of [undefined, '', 'q1', 5, 'zz']) emit(summaryCase({turns: [], queue: Q(['q1', 'pending'])}, 'request.send', {requestId}, 'fb', false));
for (const held of [[], Q(['h', 'held']), Q(['h', 'held'], ['h2', 'held'])]) {
  for (const state of ['pending', 'held', 'waiting', 'done']) {
    emit(summaryCase({turns: [], queue: [...held, ...Q(['q1', 'pending'], ['q2', state])]}, 'request.send', {requestId: 'q2'}, 'fb', false));
    emit(summaryCase({turns: [], queue: [...held, ...Q(['q2', state])]}, 'request.send', {requestId: 'q2'}, 'fb', true));
  }
  emit(summaryCase({turns: [{id: 't1', status: 'running'}], queue: held}, 'request.send', {requestId: 't1'}, 'fb', false));
  emit(summaryCase({turns: [{id: 't9', status: 'running', steers: []}], queue: held}, 'request.send', {requestId: 'zz'}, 'fb', false));
  for (const status of SSTATUS) emit(summaryCase({turns: [{id: 't1', status: 'running', steers: [{id: 'q1', status}]}], queue: held}, 'request.send', {requestId: 'q1'}, 'fb', false));
}
// the queue wins over a turn, a turn over a steer; the first turn / steer wins
emit(summaryCase({turns: [{id: 'q1', status: 'running'}], queue: Q(['q1', 'held'])}, 'request.send', {requestId: 'q1'}, 'fb', false));
emit(summaryCase({turns: [{id: 'q1', status: 'running', steers: [{id: 'q1', status: 'accepted'}]}], queue: []}, 'request.send', {requestId: 'q1'}, 'fb', false));
emit(summaryCase({turns: [{id: 't1', status: 'a', steers: [{id: 'z'}]}, {id: 't2', status: 'a', steers: [{id: 'x', status: 'unknown'}, {id: 'x', status: 'accepted'}]},
  {id: 't3', status: 'a', steers: [{id: 'x', status: 'delivered'}]}], queue: []}, 'request.send', {requestId: 'x'}, 'fb', false));
emit(summaryCase({turns: [], queue: Q(['q1', 'pending'], ['q1', 'held'], ['q1', 'waiting'])}, 'request.send', {requestId: 'q1'}, 'fb', false));
emit(summaryCase({turns: [], queue: Q(['a', 'pending'], ['b', 'pending'], ['c', 'pending'])}, 'request.send', {requestId: 'c'}, 'fb', false));
emit(summaryCase({turns: [], queue: Array.from({length: 120}, (_, i) => ({id: `i${i}`, state: i % 3 ? 'held' : 'pending'}))}, 'request.send', {requestId: 'i119'}, 'fb', false));
// ---- hadRunningTurn ----
emit(hadCase([]));
for (const status of TSTATUS) emit(hadCase([{id: 't', status}]));
emit(hadCase([{id: 't', status: 'completed'}, {id: 'u', status: 'stopping'}]));
emit(hadCase([{id: 't', status: 'completed'}, {id: 'u', status: 'failed'}]));
// ---- explainReply ----
for (const reply of [{ok: false, messageI18n: {key: GONE}}, {ok: true, messageI18n: {key: GONE}}, 'aborted', 'timeout', {ok: false}, {ok: false, messageI18n: {key: 'x'}}])
  for (const name of ['request.stop-delegation', 'request.stop', '', 'request.stop-delegation '])
    for (const v of VALUES.slice(0, 12)) emit(explainCase(name, {sessionId: v, delegationId: 'd1'}, reply));
for (const v of VALUES) for (const w of VALUES) emit(explainCase('request.stop-delegation', {sessionId: v, delegationId: w}, {ok: false, messageI18n: {key: GONE}}));
emit(explainCase('request.stop-delegation', {}, {ok: false, messageI18n: {key: GONE}}));
emit(explainCase('request.stop-delegation', {sessionId: 'x'.repeat(36), delegationId: '😀'.repeat(18)}, {ok: false, messageI18n: {key: GONE}}));
// ---- leftoverLine ----
const STEP = (mergeAction, name = 'request.x', dirty) => ({mergeAction, entry: {name}, ...(dirty === undefined ? {} : {basis: {preview: {dirty}}})});
for (const language of ['ko', 'en']) for (const outcome of ['partial', 'conflict', 'accepted', 'failed', '']) {
  for (const dirty of [undefined, 0, 1, 7, 9007199254740991]) {
    emit(leftoverCase(STEP('merge', 'request.merge', dirty), outcome, {}, language));
    emit(leftoverCase(STEP('sync-base', 'request.sync-base', dirty), outcome, {}, language));
  }
  for (const mergeAction of [undefined, 'other', 'Merge']) for (const name of ['request.copy-change', 'request.copy', '']) for (const result of [{backupDir: '/tmp/b "q"'}, {backupDir: ''}, {backupDir: 5}, {}, null, 'str', [], undefined, {backupDir: '한글 😀'}])
    emit(leftoverCase(STEP(mergeAction, name), outcome, result, language));
}
emit(leftoverCase({mergeAction: 'merge', entry: {name: 'm'}, basis: {}}, 'partial', {}, 'ko'));
emit(leftoverCase({mergeAction: 'merge', entry: {name: 'm'}, basis: {preview: {}}}, 'partial', {}, 'en'));
// ---- random ----
for (let i = 0, total = Number(values.random); i < total; i++) {
  const kind = rnd();
  if (kind < 0.55) emit(summaryCase(rnd() < 0.08 ? undefined : target(), reqName(), argsRand(), pick(IDS), rnd() < 0.5));
  else if (kind < 0.65) emit(hadCase(turns()));
  else if (kind < 0.8) emit(explainCase(pick(['request.stop-delegation', 'request.stop-delegation', 'request.stop', '']), {sessionId: pick(VALUES), delegationId: pick(VALUES)}, replyRand()));
  else {
    const step = STEP(pick(['merge', 'sync-base', undefined, 'other']), pick(['request.copy-change', 'request.x']), rnd() < 0.5 ? undefined : pick([0, 0, 1, 2, 100]));
    emit(leftoverCase(step, pick(['partial', 'conflict', 'accepted', 'failed']), pick([{backupDir: pick(IDS)}, {}, null, {backupDir: 3}, 'x']), pick(['ko', 'en'])));
  }
}
process.stdout.write(rows.join('\n') + '\n');
