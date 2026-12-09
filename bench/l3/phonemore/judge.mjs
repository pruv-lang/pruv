// LMAP-XB judge: Lair src/remote/phone-chat-more.ts at dc75b4738 (put 20-22, respondFields 78-85, sendRequestId 91-93, nativeAgentsOf 100-110, autoApprovalOf
// 116-121, chatRefsOf 124-133, syncViewOf 136-143, lastCanceledOf 146-151, budgetViewOf 157-169) and src/logic/budget-display.ts (budgetShownMinutes 20-23,
// budgetDisplayParts 30-50), exact line cuts run as Lair (types stripped with stripTypeScriptTypes). Output rows: lair<TAB>spec<TAB>packet, packet = "<tag> <op> <fields>".
// The answer is the JSON.stringify text of the Lair value (a string result as is), null for undefined; both columns are JSON-encoded in the row. The spec lane is the same code with every `Date.parse(` read as `isoParse(` (KD-1 of
// bench/l3/isotime: only the two ISO forms parse); a row where the lanes differ carries the tag KD-1 and every other row must agree. Host scope (both lanes alike):
// `approvalBaseOf` (the six fields), `syncViewOf`'s `!sync`, the `waitId` truthiness (`has_wait`), the text choice of sendRequestId, the closed budget branch of the
// packet (Lair answers undefined = `-`). Texts are valid UTF-16 (a lone surrogate cannot cross the UTF-8 packet; the host never passes one).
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
const PM = 'src/remote/phone-chat-more.ts', BD = 'src/logic/budget-display.ts', PIN = 'dc75b4738';
const SHA = {
  [PM]: '04d7ccd4c95bc62d8306281b1144a955f74863e76052245e392ac5b0553887ba',
  [BD]: '667938335cd56af785b60b9ef0f683f0b20529883ff47476bd442bd74e8a488e',
};
const read = path => source
  ? readFileSync(pathJoin(source, path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || pathJoin(homedir(), 'Projects/lair'), 'show', `${PIN}:${path}`],
    {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 1 << 26});
const texts = Object.fromEntries([PM, BD].map(f => [f, read(f)]));
for (const [f, text] of Object.entries(texts)) {
  const sha = createHash('sha256').update(text).digest('hex');
  if (sha !== SHA[f]) throw new Error(`${f} sha256 ${sha} is not the pinned ${SHA[f]}`);
}
const files = Object.fromEntries(Object.entries(texts).map(([f, t]) => [f, t.split('\n')]));
const cut = (f, a, b = a) => files[f].slice(a - 1, b).join('\n');
const expect = (f, n, text) => { if (!files[f][n - 1].includes(text)) throw new Error(`${f}:${n} is not ${text}`); };
expect(PM, 20, 'function put(target: Json'); expect(PM, 22, '}');
expect(PM, 78, 'export function respondFields('); expect(PM, 85, '}');
expect(PM, 91, 'export function sendRequestId('); expect(PM, 93, '}');
expect(PM, 100, 'export function nativeAgentsOf('); expect(PM, 110, '}');
expect(PM, 116, 'export function autoApprovalOf('); expect(PM, 121, '}');
expect(PM, 124, 'export function chatRefsOf('); expect(PM, 133, '}');
expect(PM, 136, 'export function syncViewOf('); expect(PM, 143, '}');
expect(PM, 146, 'export function lastCanceledOf('); expect(PM, 151, '}');
expect(PM, 157, 'export function budgetViewOf('); expect(PM, 169, '}');
expect(BD, 20, 'export function budgetShownMinutes('); expect(BD, 23, '}');
expect(BD, 30, 'export function budgetDisplayParts('); expect(BD, 50, '}');
const CUTS = [[PM, 20, 22], [PM, 78, 85], [PM, 91, 93], [PM, 100, 110], [PM, 116, 121], [PM, 124, 133], [PM, 136, 143], [PM, 146, 151], [PM, 157, 169],
  [BD, 20, 23], [BD, 30, 50]];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([f, a, b]) => [f, cut(f, a, b)])));
  process.exit(0);
}
const code = CUTS.map(([f, a, b]) => cut(f, a, b)).join('\n').replace(/^export /gm, '');
const EXPORTS = 'return {respondFields, sendRequestId, nativeAgentsOf, autoApprovalOf, chatRefsOf, syncViewOf, lastCanceledOf, budgetViewOf};';
// KD-1 spec lane: Date.parse only on the two ISO forms (field ranges checked: V8 reads an out-of-range ISO-shaped text again as a legacy date).
const ISO = `function isoParse(s) { return /^\\d{4}-(0[1-9]|1[0-2])-(0[1-9]|[12]\\d|3[01])(T([01]\\d|2[0-4]):[0-5]\\d:[0-5]\\d(\\.\\d{3})?(Z|[+-]([01]\\d|2[0-3]):[0-5]\\d))?$/.test(s) ? Date.parse(s) : NaN; }`;
const stripped = stripTypeScriptTypes(code);
if ((stripped.match(/Date\.parse\(/g) || []).length !== 1) throw new Error('expected one Date.parse call');
const LAIR = new Function(`${stripped}\n${EXPORTS}`)();
const SPEC = new Function(`${ISO}\n${stripped.replace('Date.parse(', 'isoParse(')}\n${EXPORTS}`)();

// ---- packet tokens ----
const T = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const B = v => (v ? '1' : '0');
const OT = v => (v === undefined || v === null ? '-' : T(v));
const ON = v => (v === undefined || v === null ? '-' : String(v));
const NAT = ['parentThreadId', 'callId', 'path', 'task', 'requestedModel', 'requestedEffort', 'model', 'configuredModel', 'configuredEffort', 'error', 'completedAt'];
const ASTATES = ['starting', 'running', 'completed', 'failed', 'interrupted', 'closed', 'unconfirmed'];
const MISSING = ['not-found', 'temporary', 'self', 'over-limit', 'no-room'];
const REASONS = ['time', 'delegations', 'commands', 'reviews', 'checks'];
const BSTATES = ['open', 'halted', 'closed'];

const agentTok = a => [T(a.id), a.state, T(a.startedAt), ...NAT.map(k => OT(a[k])), a.hasResult === undefined ? '-' : B(a.hasResult), B(a.result), B(a.resultTruncated)].join(' ');
const refTok = r => [T(r.id), T(r.title), T(r.readAt), OT(r.excerpt), ON(r.chars), B(r.trimmed), r.missing ?? '-'].join(' ');
const budgetTok = (b, now) => ['b', T(b.id), T(b.openedAt), b.state, b.limits.timeMinutes, b.limits.delegations, b.limits.commands, b.limits.reviews, b.limits.checks,
  b.used.activeMs, b.used.delegations, b.used.commands, b.used.reviews, b.used.checks, b.used.tools, b.used.failures, b.used.retries, B(b.unlimited), OT(b.activeSince),
  b.halt ? `H ${b.halt.reason} ${T(b.halt.at)}` : '-', b.autoContinue ? `A ${b.autoContinue.count} ${B(b.autoContinue.stopped)}` : '-', now].join(' ');

const ans = v => (v === undefined ? null : typeof v === 'string' ? v : JSON.stringify(v));
function both(fn, packet) {
  const lair = ans(fn(LAIR)), spec = ans(fn(SPEC));
  return {lair, spec, tag: lair === spec ? '-' : 'KD-1', packet};
}
const agentsCase = list => both(m => m.nativeAgentsOf(list), `- a ${list.length}${list.map(a => ' ' + agentTok(a)).join('')}`);
const autoCase = (base, rowless) => both(m => m.autoApprovalOf(base, rowless), `- p ${T(base.id)} ${T(base.kind)} ${T(base.cwd)} ${T(base.createdAt)} ${T(base.summary)} ${OT(base.command)} ${B(rowless)}`);
const refsCase = list => both(m => m.chatRefsOf(list), `- c ${list.length}${list.map(r => ' ' + refTok(r)).join('')}`);
const syncCase = (sync, foreign) => both(m => m.syncViewOf(sync, foreign === undefined ? undefined : foreign), `- s ${T(sync.owner)} ${T(sync.ownerName)} ${OT(sync.originProjectPath)} ${B(foreign !== undefined)}`);
const canceledCase = c => both(m => m.lastCanceledOf(c), `- l ${T(c.id)} ${T(c.at)} ${T(c.title)} ${c.files} ${B(c.freshThread)} ${B(c.steer)}`);
const budgetCase = (b, now) => both(m => m.budgetViewOf(b, now), budgetTok(b, now).replace(/^/, '- '));
const respondCase = (args, more) => both(m => m.respondFields(args, more), `- r ${B(args.raiseToFull)} ${OT(args.scope)} ${B(args.handoff)} ${B(more.elicitation)} ${B(more.browser)}`);
const waitCase = (waitId, more, requestId) => both(m => m.sendRequestId(waitId, more, requestId),
  `- w ${OT(waitId)} ${B(more.browser)} ${B(more.elicitation)} ${T(requestId)}`);

// ---- random inputs (xorshift, seeded) ----
let st = BigInt(Number(values.seed) * 2654435761 + 1) & 0xffffffffffffffffn;
const rnd = () => { st ^= (st << 13n) & 0xffffffffffffffffn; st ^= st >> 7n; st ^= (st << 17n) & 0xffffffffffffffffn; return Number(st % 1000003n) / 1000003; };
const int = n => Math.floor(rnd() * n);
const pick = list => list[int(list.length)];
const CH = ['a', 'Z', '1', ' ', '\n', '\t', '"', "'", ':', '=', ',', '/', '\\', '~', '.', '-', '#', '*', '가', '😀', 'é', '\u0000', '\u001f', '\u007f', ' ', ' ', '\b', '\f', '\r', '</script>'];
const word = n => { let s = ''; for (let i = 0; i < n; i++) s += pick(CH); return s; };
const text = () => pick(['', 'plain', 'x"y\\z', '한글 제목', '😀', 'a\nb', word(int(8)), word(int(40)), word(int(120))]);
const optText = (p = 0.5) => (rnd() < p ? undefined : text());
const count = () => pick([0, 0, 1, 2, 7, 42, 1500, 1234567890123, 9007199254740991]);
const NOWS = [0, 1, 1760000000000, 1781049600000, 1893456000000, 8640000000000000, -8640000000000000];
const isoNear = now => { const d = now + pick([-90061000, -60000, -1, 0, 1, 3600000, 86400000 * 400, -86400000 * 400]); return Math.abs(d) <= 8.64e15 && d >= -62167219200000 && d <= 253402300799999 ? new Date(d).toISOString() : '2026-12-10T00:00:00.000Z'; };
const sinceText = now => pick([undefined, undefined, isoNear(now), isoNear(now), '2026-12-10', '2026-12-10T10:00:00+09:00', '2026-12-10T10:00:00.5Z', '2026-12-10T10:00Z', 'x', '', 'not a time', 'q"\n', '0001-01-32', 'x' + word(3)]);

const agent = o => { const a = {id: 'a1', state: 'running', startedAt: '2026-12-10T00:00:00.000Z'}; for (const [k, v] of Object.entries(o)) if (v !== undefined) a[k] = v; return a; };
const randomAgent = () => {
  const o = {id: pick(['a1', '', text()]), state: pick(ASTATES), startedAt: pick(['2026-12-10T00:00:00.000Z', '', text()]),
    hasResult: pick([undefined, undefined, true, false]), result: pick([undefined, '', 'r', 'x'.repeat(5)]), resultTruncated: pick([undefined, true, false])};
  for (const k of NAT) o[k] = optText(0.6);
  return agent(o);
};
const ref = o => { const r = {id: 'r1', title: 't', readAt: '2026-12-10T00:00:00.000Z'}; for (const [k, v] of Object.entries(o)) if (v !== undefined) r[k] = v; return r; };
const randomRef = () => ref({id: pick(['r1', '', text()]), title: text(), readAt: pick(['2026-12-10T00:00:00.000Z', '', text()]), excerpt: optText(0.5),
  chars: pick([undefined, 0, 5, 20000, 9007199254740991]), trimmed: pick([undefined, true]), missing: pick([undefined, ...MISSING])});
const budget = o => ({id: 'b1', openedAt: '2026-12-10T00:00:00.000Z', origin: 'user', state: 'open', limits: {timeMinutes: 120, delegations: 24, commands: 3, reviews: 2, checks: 1},
  used: {activeMs: 0, delegations: 0, commands: 0, reviews: 0, checks: 0, tools: 0, failures: 0, retries: 0}, ...o});
const randomBudget = now => {
  const b = budget({id: pick(['b1', '', text()]), openedAt: pick(['2026-12-10T00:00:00.000Z', '', text()]), state: pick(BSTATES), unlimited: pick([undefined, true]),
    limits: {timeMinutes: count(), delegations: count(), commands: count(), reviews: count(), checks: count()},
    used: {activeMs: pick([0, 1, 59999, 60000, 3600000, 281474976710656]), delegations: count(), commands: count(), reviews: count(), checks: count(), tools: count(), failures: count(), retries: count()}});
  const since = sinceText(now); if (since !== undefined) b.activeSince = since;
  if (rnd() < 0.4) b.halt = {reason: pick(REASONS), at: text(), stoppedDelegationIds: []};
  if (rnd() < 0.4) b.autoContinue = {sessionId: 's', userTurnId: 't', count: count(), ...(rnd() < 0.5 ? {stopped: true} : {})};
  return b;
};

const rows = [];
let fixed = 0;
const emit = c => rows.push([JSON.stringify(c.lair), JSON.stringify(c.spec), `${c.tag} ${c.packet.slice(2)}`].join('\t'));
const emitF = c => { fixed++; emit(c); };
// control characters (U+0000-U+001F, `"`, `\`, U+2028, U+2029, DEL) in every text field of every type
const BAD = [...Array.from({length: 32}, (_, i) => String.fromCharCode(i)), '"', '\\', ' ', ' ', '\u007f', '"\\\n'];
const wrap = c => `a${c}b`;
for (const c of BAD) {
  const w = wrap(c);
  for (const k of ['id', 'startedAt', ...NAT]) emitF(agentsCase([agent({[k]: w})]));
  for (const k of ['id', 'kind', 'cwd', 'createdAt', 'summary', 'command']) emitF(autoCase({id: 'i', kind: 'command', cwd: '/c', createdAt: 't', summary: 's', command: 'c', [k]: w}, false));
  for (const k of ['id', 'title', 'readAt', 'excerpt']) emitF(refsCase([ref({[k]: w})]));
  for (const k of ['owner', 'ownerName', 'originProjectPath']) emitF(syncCase({owner: 'o', ownerName: 'n', originProjectPath: 'p', [k]: w}, ''));
  for (const k of ['id', 'at', 'title']) emitF(canceledCase({id: 'i', at: 't', title: 'x', files: 1, [k]: w}));
  for (const k of ['id', 'openedAt', 'activeSince']) emitF(budgetCase(budget({[k]: w}), 1781049600000));
  emitF(budgetCase(budget({halt: {reason: 'time', at: w, stoppedDelegationIds: []}}), 1781049600000));
  emitF(respondCase({scope: w}, {browser: true, elicitation: true}));
  emitF(waitCase(w, {browser: true, elicitation: false}, w));
}
// empty lists, flag-only records
emitF(agentsCase([])); emitF(refsCase([]));
emitF(agentsCase([agent({})]));
emitF(agentsCase([agent({id: '', startedAt: '', ...Object.fromEntries(NAT.map(k => [k, '']))})]));
emitF(agentsCase([agent({hasResult: false, result: '', resultTruncated: false})]));
emitF(agentsCase([agent({hasResult: true, result: 'r', resultTruncated: true, ...Object.fromEntries(NAT.map(k => [k, 'v']))})]));
for (const state of ASTATES) for (const hasResult of [undefined, true, false]) for (const result of [undefined, '', 'r']) for (const resultTruncated of [undefined, true, false])
  emitF(agentsCase([agent({state, hasResult, result, resultTruncated})]));
for (const k of NAT) for (const v of [undefined, '', 'v']) emitF(agentsCase([agent({[k]: v})]));
emitF(agentsCase(Array.from({length: 9}, (_, i) => agent({id: `a${i}`, state: ASTATES[i % 7], ...(i % 2 ? {task: `t${i}`} : {})}))));
for (const rowless of [false, true]) for (const command of [undefined, '', 'ls -la', 'x"\n한😀'])
  emitF(autoCase({id: 'i', kind: 'command', cwd: '/c', createdAt: '2026-12-10T00:00:00.000Z', summary: 's', command}, rowless));
emitF(autoCase({id: '', kind: '', cwd: '', createdAt: '', summary: ''}, false));
emitF(refsCase([ref({})]));
emitF(refsCase([ref({id: '', title: '', readAt: '', excerpt: '', chars: 0, trimmed: true, missing: 'self'})]));
for (const excerpt of [undefined, '', 'e']) for (const chars of [undefined, 0, 1, 9007199254740991]) for (const trimmed of [undefined, true]) for (const missing of [undefined, ...MISSING])
  emitF(refsCase([ref({excerpt, chars, trimmed, missing})]));
emitF(refsCase(Array.from({length: 7}, (_, i) => ref({id: `r${i}`, ...(i % 2 ? {excerpt: `x${i}`} : {})}))));
for (const foreign of [undefined, '', 'phone-7']) for (const originProjectPath of [undefined, '', '/p']) for (const owner of ['', 'o']) emitF(syncCase({owner, ownerName: owner ? 'n' : '', originProjectPath}, foreign));
for (const freshThread of [undefined, true]) for (const steer of [undefined, true]) for (const files of [0, 1, 9007199254740991]) emitF(canceledCase({id: 'i', at: 't', title: 'x', files, freshThread, steer}));
emitF(canceledCase({id: '', at: '', title: '', files: 0}));
// respondFields: 16 flag combinations x scope variants
for (const raiseToFull of [undefined, true]) for (const browser of [false, true]) for (const elicitation of [false, true]) for (const handoff of [undefined, 'agent']) for (const scope of [undefined, '', 's', 'x"\n'])
  emitF(respondCase({raiseToFull, scope, handoff}, {browser, elicitation}));
for (const browser of [false, true]) for (const waitId of [undefined, '', 'w1']) emitF(waitCase(waitId, {browser, elicitation: true}, 'req-1'));
emitF(waitCase('w1', {browser: true, elicitation: false}, ''));
// budgets: every counter 0, closed / halted / open, unlimited with limits, halt / autoContinue
const NOW = 1781049600000;
for (const state of BSTATES) for (const unlimited of [undefined, true]) for (const halt of [undefined, {reason: 'time', at: 't', stoppedDelegationIds: ['d']}]) for (const autoContinue of [undefined, {sessionId: 's', userTurnId: 't', count: 0}, {sessionId: 's', userTurnId: 't', count: 2, stopped: true}])
  emitF(budgetCase(budget({state, unlimited, halt, autoContinue}), NOW));
for (const reason of REASONS) emitF(budgetCase(budget({state: 'halted', halt: {reason, at: 'a', stoppedDelegationIds: []}}), NOW));
for (const state of ['open', 'halted']) for (const failures of [0, 1]) for (const retries of [0, 1]) for (const unlimited of [undefined, true])
  emitF(budgetCase(budget({state, unlimited, used: {activeMs: 125000, delegations: 1, commands: 2, reviews: 3, checks: 4, tools: 5, failures, retries}}), NOW));
for (const activeSince of [undefined, '', 'x', '2026-12-10T00:00:00.000Z', '2026-12-09T23:59:00.000Z', '2026-12-10T00:00:00+09:00', '2026-12-10', '2027-01-01T00:00:00.000Z'])
  for (const activeMs of [0, 59999, 60000, 281474976710656]) for (const now of [NOW, 0, 8640000000000000, -8640000000000000])
    emitF(budgetCase(budget({activeSince, used: {activeMs, delegations: 0, commands: 0, reviews: 0, checks: 0, tools: 0, failures: 0, retries: 0}}), now));
// KD-1 rows: texts V8 reads that the port's ISO rule does not
for (const activeSince of ['2026-06-09T00:00Z', '2026-06-09 00:00:00Z', '2026-06-09T00:00:00.5Z', '2026-06-09T00:00:00.12Z']) emitF(budgetCase(budget({activeSince, used: {activeMs: 0, delegations: 0, commands: 0, reviews: 0, checks: 0, tools: 0, failures: 0, retries: 0}}), NOW));
const fixedRows = rows.length;
// ---- random ----
for (let i = 0, total = Number(values.random); i < total; i++) {
  const r = i % 7;
  if (r === 0) emit(agentsCase(Array.from({length: int(5)}, randomAgent)));
  else if (r === 1) emit(autoCase({id: text(), kind: pick(['command', 'file', 'app-action', text()]), cwd: text(), createdAt: text(), summary: text(), command: optText(0.5)}, rnd() < 0.5));
  else if (r === 2) emit(refsCase(Array.from({length: int(5)}, randomRef)));
  else if (r === 3) emit(rnd() < 0.5 ? syncCase({owner: text(), ownerName: text(), originProjectPath: optText()}, rnd() < 0.5 ? undefined : text())
    : canceledCase({id: text(), at: text(), title: text(), files: count(), freshThread: pick([undefined, true]), steer: pick([undefined, true])}));
  else if (r === 4) { const now = pick(NOWS); emit(budgetCase(randomBudget(now), now)); }
  else if (r === 5) emit(respondCase({raiseToFull: pick([undefined, true]), scope: optText(0.4), handoff: pick([undefined, 'agent'])}, {browser: rnd() < 0.5, elicitation: rnd() < 0.5}));
  else emit(waitCase(optText(0.4), {browser: rnd() < 0.5, elicitation: rnd() < 0.5}, text()));
}
console.error(`judge fixed ${fixed} (rows ${fixedRows})`);
process.stdout.write(rows.join('\n') + '\n');
