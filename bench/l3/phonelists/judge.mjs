// LMAP-XE judge: Lair dc75b4738 src/remote/phone-chat-more.ts (put, listCommandAllows, multiSendTargets, listSessionMcp: the whole
// async functions, run with a fake host), src/logic/session-mcp-servers.ts, src/logic/engines.ts isRetiredEngine and the
// src/shared/contracts.ts engine tables; `host.scrub` is src/remote/phone-shapes.ts scrub (with PATH_START). Exact line cuts run as Lair (types stripped with stripTypeScriptTypes).
// Output rows: answer<TAB>packet. The answer is JSON.stringify of the Lair value, JSON-encoded in the row.
// Texts are valid UTF-16 (a lone surrogate cannot cross the UTF-8 packet).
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
const PM = 'src/remote/phone-chat-more.ts', SM = 'src/logic/session-mcp-servers.ts', EN = 'src/logic/engines.ts', CT = 'src/shared/contracts.ts', PS = 'src/remote/phone-shapes.ts', PIN = 'dc75b4738';
const SHA = {
  [PS]: '4df598f679db5901cfeb8adbb99be446febc92a0f2f29288a903771149c64c59',
  [PM]: '04d7ccd4c95bc62d8306281b1144a955f74863e76052245e392ac5b0553887ba',
  [SM]: '4b289276af0589aada1d9c3b181c6ac41cc9de099c32f3d7a5c73b592c2bdc50',
  [EN]: 'eec7df27aab12ab5474e7b9bb59a9c90edd4c17202990ac1fac29273139af0d0',
  [CT]: '4c9c9c3cd892c12c7b77620f2b66a10db9092d950a67a04c46fc05b06f1f7a24',
};
const read = path => source
  ? readFileSync(pathJoin(source, path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || pathJoin(homedir(), 'Projects/lair'), 'show', `${PIN}:${path}`],
    {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 1 << 26});
const texts = Object.fromEntries([PM, SM, EN, CT, PS].map(f => [f, read(f)]));
for (const [f, text] of Object.entries(texts)) {
  const sha = createHash('sha256').update(text).digest('hex');
  if (sha !== SHA[f]) throw new Error(`${f} sha256 ${sha} is not the pinned ${SHA[f]}`);
}
const files = Object.fromEntries(Object.entries(texts).map(([f, t]) => [f, t.split('\n')]));
// a block: from the line starting with `head` to its closing `}` line (or the one line when `one`)
function block(f, head, one = false) {
  const lines = files[f], a = lines.findIndex(l => l.startsWith(head));
  if (a < 0) throw new Error(`${f}: no ${head}`);
  const b = one ? a : lines.indexOf('}', a);
  return [f, lines.slice(a, b + 1).join('\n')];
}
const CUTS = [
  block(CT, 'export const ENGINE_IDS', true), block(CT, 'export const RETIRED_ENGINE_IDS', true),
  block(EN, 'export function isRetiredEngine('),
  block(SM, 'export function engineIdOf('), block(SM, 'export function usableMcpServers('),
  block(SM, 'export function sessionMcpServersOf('), block(SM, 'export function sessionMcpLocked('),
  block(PS, 'const PATH_START = ', true), block(PS, 'export function scrub(text: string): string {'),
  block(PM, 'function put('), block(PM, 'export async function listCommandAllows('),
  block(PM, 'export async function multiSendTargets('), block(PM, 'export async function listSessionMcp('),
];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS));
  process.exit(0);
}
const code = CUTS.map(c => c[1]).join('\n').replace(/^export /gm, '');
const LAIR = new Function(`${stripTypeScriptTypes(code)}\nreturn {listCommandAllows, multiSendTargets, listSessionMcp, scrub};`)();
const scrub = LAIR.scrub;

// ---- packet tokens ----
const T = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const B = v => (v ? '1' : '0');
const OT = v => (v === undefined || v === null ? '-' : T(v));
const L = (list, tok) => [list.length, ...list.map(tok)].join(' ');
const ENGINES = ['codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor'];
const TOOLS = ['bash', 'powershell', 'exec'];
const FROMS = ['local', 'device'];

const allowTok = a => [T(a.id), a.engine, a.tool, T(a.command), T(a.cwd), T(a.at), a.from ?? '-'].join(' ');
const argTok = ([k, v]) => `${T(k)} ${typeof v === 'string' ? `s ${T(v)}` : `n ${T(String(v))}`}`;
const i18nTok = w => (w ? `W ${T(w.key)} ${B(w.args)} ${L(Object.entries(w.args ?? {}), argTok)}` : '-');
const resTok = r => (r.ok ? [T(r.sessionId), 1, '-', T(''), '-'] : [T(r.sessionId), 0, OT(r.code), T(r.message), i18nTok(r.i18n)]).join(' ');
const authTok = a => (!a ? '-' : a.state === 'signed-in' || a.state === 'signing-in' ? a.state : 'other');
const rows = [];
let fixed = 0;
async function allows(items, total, nextOffset) {
  const list = {items, total, ...(nextOffset === undefined ? {} : {nextOffset})};
  const v = await LAIR.listCommandAllows({sessionId: 's'}, {view: async () => list});
  rows.push([JSON.stringify(JSON.stringify(v)), `a ${L(items, allowTok)} ${total} ${nextOffset ?? '-'}`].join('\t'));
}
async function sends(results) {
  const v = await LAIR.multiSendTargets({text: 't', targets: []}, {change: async () => ({results}), scrub});
  rows.push([JSON.stringify(JSON.stringify(v)), `m ${L(results, resTok)}`].join('\t'));
}
// m: {servers, session}; session null is the mcpusable branch the Lair host never reaches (listSessionMcp throws first).
async function mcp(servers, session) {
  const v = await LAIR.listSessionMcp({sessionId: 's'}, {session: async () => session, view: async () => ({mcp: {servers}})});
  const engine = typeof session.engine === 'string' ? session.engine : '';
  const known = ENGINES.includes(engine) ? engine : 'codex';
  const server = s => [T(s.id), T(s.label), B(s.enabled), B(s.engines[known]), B(s.scope.kind === 'all'), T(s.scope.kind === 'all' ? '' : s.scope.projectId), authTok(s.auth)].join(' ');
  const last = session.turns?.at(-1)?.status;
  rows.push([JSON.stringify(JSON.stringify(v)), ['s', L(servers, server), L(session.mcpOff ?? [], T), 1, B(session.temporary === true),
    B(typeof session.engine === 'string'), T(engine), B(session.projectId !== undefined), T(session.projectId ?? ''),
    B(last !== undefined), T(last ?? ''), B(session.mode !== undefined), T(session.mode ?? '')].join(' ')].join('\t'));
}

// ---- random inputs (xorshift, seeded) ----
let st = BigInt(Number(values.seed) * 2654435761 + 1) & 0xffffffffffffffffn;
const rnd = () => { st ^= (st << 13n) & 0xffffffffffffffffn; st ^= st >> 7n; st ^= (st << 17n) & 0xffffffffffffffffn; return Number(st % 1000003n) / 1000003; };
const int = n => Math.floor(rnd() * n);
const pick = list => list[int(list.length)];
const CH = ['a', 'Z', '1', ' ', '\n', '\t', '"', "'", '(', ')', '[', ':', '=', ',', '/', '\\', '~', '.', '-', '#', '*', '가', '😀', 'é', '\u0000', '\u001f', '\u007f', '\u2028', '\u00a0', '\u3000', '\b', '\f', '\r'];
const word = n => { let s = ''; for (let i = 0; i < n; i++) s += pick(CH); return s; };
const PATHS = ['/x', '/Users/a/b.txt', 'C:\\x', 'c:/y z', '~/x', 'https://x', 'file:///a', '\\\\srv\\a', '(/a/(b)) 뒤', '"/a b" 뒤', "'~/q' tail", '실패: /tmp/a 를 못 열어', 'x:/', '/ 공백', 'a/b'];
const text = () => pick(['', 'plain', 'x"y\\z', '한글 제목', '😀', 'a\nb', word(int(8)), word(int(40)), word(int(120)), pick(PATHS), `${word(int(10))} ${pick(PATHS)} ${word(int(10))}`]);
const count = () => pick([0, 0, 1, 2, 7, 42, 1500, 1234567890123, 9007199254740991]);
const many = (n, f) => Array.from({length: n}, f);

const allow = o => { const a = {id: 'i', engine: 'codex', tool: 'bash', command: 'ls', cwd: '/c', at: 't', ...o}; if (a.from === undefined) delete a.from; return a; };
const randomAllow = () => allow({id: text(), engine: pick(ENGINES), tool: pick(TOOLS), command: text(), cwd: text(), at: pick(['2026-12-10T00:00:00.000Z', text()]), from: pick([undefined, ...FROMS])});
const fail = o => { const r = {sessionId: 's1', ok: false, message: 'm', ...o}; for (const k of ['code', 'i18n']) if (r[k] === undefined) delete r[k]; return r; };
const NUMS = [0, -0, 1, -1, 1.5, 1e21, 1e-7, 9007199254740991, NaN, Infinity, -Infinity];
const KEYS = ['n', 'name', 'path', '', '0', '12', '__proto__', 'a"b', '이름', 'z'];
const randomWire = () => {
  const w = {key: pick(['err.send', '', 'k'.repeat(201), text()])};
  if (rnd() < 0.7) w.args = Object.fromEntries(many(int(4), () => [pick(KEYS), rnd() < 0.6 ? text() : pick(NUMS)]));
  return w;
};
const randomRes = () => (rnd() < 0.3 ? {sessionId: text(), ok: true, ...(rnd() < 0.5 ? {paths: [text()]} : {})}
  : fail({sessionId: text(), message: text(), code: pick([undefined, '', 'not-found', text()]), i18n: rnd() < 0.6 ? randomWire() : undefined}));
const IDS = ['a', 'b', 'c', 'srv-1', '', '서버', 'x"\n'];
const allOn = on => Object.fromEntries(ENGINES.map(e => [e, on]));
const server = o => { const s = {id: 'a', label: 'A', enabled: true, engines: allOn(true), scope: {kind: 'all'}, ...o}; if (s.auth === undefined) delete s.auth; return s; };
const AUTHS = [undefined, 'signed-in', 'signing-in', 'signed-out', 'expired', ''];
const authOf = state => (state === undefined ? undefined : {state});
const randomServer = () => server({id: pick([...IDS, text()]), label: text(), enabled: rnd() < 0.85, engines: Object.fromEntries(ENGINES.map(e => [e, rnd() < 0.8])),
  scope: rnd() < 0.6 ? {kind: 'all'} : {kind: 'project', projectId: pick(['p1', 'p2', ''])}, auth: authOf(pick(AUTHS))});
const sess = o => { const s = {engine: 'codex', mode: 'normal', turns: [], ...o}; for (const k of Object.keys(s)) if (s[k] === undefined) delete s[k]; return s; };
const MODES = [undefined, '', 'normal', 'research', 'plan', 'planx', 'Plan'];
const STATUSES = [undefined, '', 'running', 'waiting-approval', 'stopping', 'completed', 'failed', 'runnin8', 'stoppinG'];
const turnsOf = s => (s === undefined ? [] : [{status: 'completed'}, {status: s}]);
const randomSession = () => sess({engine: pick([undefined, 7, 'none', 'x', ...ENGINES, 'codex', 'claude']), mode: pick(MODES), turns: pick([undefined, turnsOf(pick(STATUSES))]),
  temporary: pick([undefined, undefined, undefined, false, true]), projectId: pick([undefined, '', 'p1', 'p1', 'p2']), mcpOff: pick([undefined, many(int(5), () => pick(IDS))])});

// ---- fixed: control characters in every text field, empty lists, flag-only records (GAPS LMAPWXWY-T1)
const BAD = [...Array.from({length: 32}, (_, i) => String.fromCharCode(i)), '"', '\\', '\u2028', '\u2029', '\u007f', '"\\\n'];
for (const c of BAD) {
  const w = `a${c}b`;
  for (const k of ['id', 'command', 'cwd', 'at']) await allows([allow({[k]: w})], 1);
  for (const k of ['sessionId', 'message', 'code']) await sends([fail({[k]: w})]);
  await sends([{sessionId: w, ok: true}]);
  await sends([fail({i18n: {key: w, args: {[w]: w}}})]);
  await sends([fail({message: `${w} /a/b${c}c`, i18n: {key: 'k', args: {p: `/q${c}r tail`}}})]);
  for (const k of ['id', 'label']) await mcp([server({[k]: w})], sess({mcpOff: [w]}));
  await mcp([server({scope: {kind: 'project', projectId: w}})], sess({projectId: w, mode: w, turns: turnsOf(w), engine: w}));
}
await allows([], 0); await allows([], 0, 0); await allows([], 9007199254740991, 9007199254740991);
await allows([allow({id: '', command: '', cwd: '', at: ''})], 0);
for (const engine of ENGINES) for (const tool of TOOLS) for (const from of [undefined, ...FROMS]) await allows([allow({engine, tool, from})], 3, from ? 20 : undefined);
await allows(many(25, (_, i) => allow({id: `i${i}`, engine: ENGINES[i % 10], tool: TOOLS[i % 3], from: FROMS[i % 3]})), 200, 25);
await sends([]);
await sends([{sessionId: '', ok: true}]);
await sends([{sessionId: 's', ok: true, paths: []}]);
await sends([{sessionId: 's', ok: true, paths: ['/a']}]);
await sends([fail({sessionId: '', message: ''})]);
for (const code of [undefined, '', 'c']) for (const i18n of [undefined, {key: ''}, {key: 'k'}, {key: 'k', args: {}}, {key: '', args: {a: ''}}, {key: 'k'.repeat(201), args: {n: 0}}]) await sends([fail({code, i18n})]);
for (const n of NUMS) await sends([fail({i18n: {key: 'k', args: {n}}})]);
for (const message of [...PATHS, '/x /y', Array(25).fill('(/a)').join(' '), 'a '.repeat(40) + '/tail']) await sends([fail({message, i18n: {key: 'k', args: {message, n: 3}}})]);
await sends([fail({i18n: {key: 'k', args: {z: 'z', 12: 'n', a: 1, 0: 'o'}}})]);
await sends(many(12, (_, i) => (i % 3 ? fail({sessionId: `s${i}`, message: `m ${i} /p`}) : {sessionId: `s${i}`, ok: true})));
await mcp([], sess({})); await mcp([], sess({mcpOff: []})); await mcp([], {});
await mcp([server({id: '', label: '', enabled: false, engines: allOn(false)})], {});
for (const state of AUTHS) for (const off of [undefined, [], ['a'], ['a', 'a'], ['zz'], ['zz', 'a']]) await mcp([server({auth: authOf(state)})], sess({mcpOff: off}));
for (const engine of [undefined, 7, '', 'none', 'x', ...ENGINES]) await mcp([server({}), server({id: 'b', engines: {...allOn(false), codex: true}})], sess({engine}));
for (const enabled of [false, true]) for (const on of [false, true]) for (const scope of [{kind: 'all'}, {kind: 'project', projectId: 'p1'}, {kind: 'project', projectId: ''}])
  for (const projectId of [undefined, '', 'p1', 'p2']) await mcp([server({enabled, engines: allOn(on), scope})], sess({projectId}));
for (const mode of MODES) for (const status of STATUSES) await mcp([server({})], sess({mode, turns: turnsOf(status)}));
for (const temporary of [undefined, false, true]) await mcp([server({})], sess({temporary, mode: 'plan'}));
await mcp(many(30, (_, i) => server({id: `s${i}`, label: `L${i}`, enabled: i % 5 !== 0, auth: authOf(AUTHS[i % 6])})), sess({mcpOff: many(10, (_, i) => `s${i * 3}`)}));
fixed = rows.length;
// ---- random ----
for (let i = 0, total = Number(values.random); i < total; i++) {
  const r = i % 3;
  if (r === 0) await allows(many(int(6), randomAllow), count(), pick([undefined, 0, 20, count()]));
  else if (r === 1) await sends(many(int(5), randomRes));
  else {
    const servers = many(int(7), randomServer);
    await mcp(servers, randomSession());
  }
}
console.error(`judge fixed ${fixed}`);
process.stdout.write(rows.join('\n') + '\n');
