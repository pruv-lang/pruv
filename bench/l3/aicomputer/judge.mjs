// LMAP-EY output judge. Usage: node judge.mjs <lair copy dir> <cases.json> [--print-cuts]
// Runs the exact Lair lines of src/desktop/targets/ai-computer-route.ts at 5ee126a9 (LMAP-O form: run.py checks every
// cut piece is a run of lines of the copy) with the types stripped, three times:
//  - lair: the lines as they are;
//  - spec: `trim()` -> an ASCII-only trim (KD-2), `toLowerCase()` -> an ASCII-only lower (KD-3), and the clip slice drops
//    a lone high surrogate it leaves at the end (KD-1);
//  - trim: only the trim swap (used to tell KD-2 from KD-3).
// Per case it prints `<spec answer>\t<lair answer>\t<KD tag or ->\t<harness line>`. The ports must equal spec; a case
// where lair differs from spec is a known difference, every other port difference is unexplained.
// The harness line is the host prep: strings as `x<UTF-8 hex>`, the computer argument as kind 0 absent / 1 string /
// 2 other, the offset as kind 1 safe integer (value) / 0, no connection as phase `-`, the thrown code as `n` no throw /
// `s<hex>` a string / `o` anything else.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [lair, casesPath] = process.argv.slice(2);
const route = readFileSync(join(lair, 'src/desktop/targets/ai-computer-route.ts'), 'utf8');
const core = readFileSync(join(lair, 'src/shared/core-types.ts'), 'utf8');

function cut(text, re, what) {
  const m = text.match(re);
  if (!m) throw new Error(`judge: cannot find ${what}`);
  return m[0];
}
const block = (text, start, what) => cut(text, new RegExp(`^${start}[^]*?^\\}$`, 'm'), what);
const line = (text, start, what) => cut(text, new RegExp(`^${start}.*$`, 'm'), what);

const pieces = [
  line(core, 'export const AI_SENDER_FIELD = ', 'AI_SENDER_FIELD'),
  line(route, 'const NAMES_MAX = ', 'NAMES_MAX'),
  line(route, 'const clip = ', 'clip'),
  block(route, 'export function computerListForAi\\(', 'computerListForAi'),
  block(route, 'export function computerPageForAi\\(', 'computerPageForAi'),
  line(route, 'const UNKNOWN_CODES = ', 'UNKNOWN_CODES'),
  line(route, 'const NOT_SENT_CODES = ', 'NOT_SENT_CODES'),
  block(route, 'export function createAiComputerRoute\\(', 'createAiComputerRoute'),
];
if (process.argv[4] === '--print-cuts') {
  process.stdout.write(JSON.stringify(pieces));
  process.exit(0);
}

// Host stubs (not Lair lines): wire() keeps key and values, AiComputerError (its constructor parameter property is not
// strippable) carries the code and the wire text.
class AiComputerError extends Error {
  constructor(appActionCode, i18n) { super(i18n.key); this.appActionCode = appActionCode; this.i18n = i18n; }
}
globalThis.__judge = { wire: (key, values) => ({ key, values }), wireKo: x => x.key, AiComputerError };
/* eslint-disable no-extend-native */
String.prototype.asciiLower = function () { return this.replace(/[A-Z]/g, ch => ch.toLowerCase()); };
String.prototype.asciiTrim = function () { return this.replace(/^[\t\n\v\f\r ]+|[\t\n\v\f\r ]+$/g, ''); };
String.prototype.dropHalf = function () {
  const last = this.charCodeAt(this.length - 1);
  return last >= 0xd800 && last <= 0xdbff ? this.slice(0, -1) : String(this);
};
/* eslint-enable no-extend-native */
const prelude = 'const { wire, wireKo, AiComputerError } = globalThis.__judge;\n';
const body = pieces.join('\n') + '\nexport { clip, NAMES_MAX };\n';
const swap = (src, from, to, n) => {
  if (src.split(from).length !== n + 1) throw new Error(`judge: expected ${n} of ${from}`);
  return src.replaceAll(from, to);
};
const load = src => import('data:text/javascript,' + encodeURIComponent(stripTypeScriptTypes(prelude + src)));
const trimBody = swap(body, 'trim()', 'asciiTrim()', 1);
const specBody = swap(swap(trimBody, 'toLowerCase()', 'asciiLower()', 3),
  'text.slice(0, NAMES_MAX - 1)', 'text.slice(0, NAMES_MAX - 1).dropHalf()', 1);
const L = await load(body);
const T = await load(trimBody);
const S = await load(specBody);
if (L.NAMES_MAX !== 500 || S.NAMES_MAX !== 500) throw new Error('judge: NAMES_MAX');

const hex = s => Buffer.from(s, 'utf8').toString('hex');
const x = s => 'x' + hex(s);
const undef = v => (v === '__undefined' ? undefined : v);

// ---------------------------------------------------------------- clip
const clipAnswer = (m, c) => 'S' + hex(m.clip(c.s));

// ---------------------------------------------------------------- resolve
const entries = list => list.map(([id, name]) => ({ targetId: id, name, detail: '', state: 'connected', waiting: null }));
function resolveAnswer(m, c) {
  const list = entries(c.list);
  const route = m.createAiComputerRoute({ computers: () => list, connection: () => null });
  try {
    const r = route.resolve(undef(c.q));
    if (r.local) return '-1';
    const i = list.findIndex(item => item.targetId === r.hostId && item.name === r.name);
    if (i < 0) throw new Error('judge: resolved host is not in the list');
    return String(i);
  } catch (err) {
    if (!(err instanceof AiComputerError)) throw err;
    const k = { 'wireDoor.appAction.invalid': -2, 'wireDoor.appAction.computerAmbiguous': -3, 'wireDoor.appAction.computerNotFound': -4 }[err.i18n.key];
    if (k === undefined) throw new Error('judge: resolve error ' + err.i18n.key);
    return String(k);
  }
}
function resolveLine(c) {
  const q = undef(c.q);
  const kind = q === undefined || q === null ? 0 : typeof q === 'string' ? 1 : 2;
  return [`R ${kind} ${x(typeof q === 'string' ? q : '')} ${c.list.length}`, ...c.list.map(([id, name]) => `${x(id)} ${x(name)}`)].join(' ');
}

// ---------------------------------------------------------------- page
function pageAnswer(m, c) {
  const list = entries(c.ids.map(id => [id, 'n']));
  // support() is asked once per row that is not here, in list order; answer from that row's flag.
  const supporter = () => {
    let at = 0;
    return computer => {
      while (c.ids[at] === 'local') at++;
      if (c.ids[at] !== computer) throw new Error('judge: support order');
      return c.sup[at++] ? { transferKinds: ['files'], settingsCompare: true } : undefined;
    };
  };
  const r = m.computerPageForAi(list, supporter(), undef(c.off));
  if (r.total !== c.ids.length || r.offset !== r.total - r.computers.length) throw new Error('judge: page shape');
  // Per row of the whole list: here flag and extras flag (the kept slice is the tail from `offset`).
  const all = m.computerPageForAi(list, supporter(), 0);
  if (JSON.stringify(all.computers.slice(r.offset)) !== JSON.stringify(r.computers)) throw new Error('judge: page tail');
  return `${r.offset};${all.computers.map(row => `${row.here ? 1 : 0}${'transferKinds' in row ? 1 : 0}`).join(',')}`;
}
function pageLine(c) {
  const off = undef(c.off);
  const ok = typeof off === 'number' && Number.isSafeInteger(off);
  return [`P ${ok ? 1 : 0} ${ok ? String(off) : '0'} ${c.ids.length}`, ...c.ids.map((id, i) => `${x(id)} ${c.sup[i] ? 1 : 0}`)].join(' ');
}

// ---------------------------------------------------------------- call
async function callAnswer(m, c) {
  let sent = null;
  const thrown = c.thr === null ? null : c.thr === '__nullerr' ? null : Object.assign(new Error('boom'), { i18n: 'i' }, 'code' in c.thr ? { code: undef(c.thr.code) } : {});
  const conn = c.conn === null ? null : {
    state: { phase: c.conn.phase, participant: c.conn.participant, detail: 'd' },
    async call(channel, args) {
      sent = args;
      if (c.thr === '__nullerr') throw null; // eslint-disable-line no-throw-literal
      if (thrown) throw thrown;
      return 'ok';
    },
  };
  const route = m.createAiComputerRoute({ computers: () => [], connection: () => conn });
  const first = c.first;
  const args = [first, 'second'];
  let r;
  try {
    await route.call({ hostId: 'h', name: 'n' }, 'ch', args, c.mutate);
    r = 0;
  } catch (err) {
    if (err instanceof AiComputerError) {
      r = { 'computer-disconnected': 1, 'computer-version-mismatch': 2, 'remote-denied': 3, unconfirmed: 4 }[err.appActionCode];
      if (r === undefined) throw new Error('judge: call error ' + err.appActionCode);
    } else if (thrown && err === thrown) r = 6;
    else if (c.thr === '__nullerr' && err === null) r = 6;
    else if (err instanceof Error && !('code' in err) && thrown && err.message === thrown.message && err.i18n === thrown.i18n) r = 5;
    else throw new Error('judge: call threw something else');
  }
  if (sent === null) return `${r};-`;
  if (sent.length !== 2 || sent[1] !== 'second') throw new Error('judge: sent rest');
  if (!(first && typeof first === 'object')) {
    if (sent[0] !== first) throw new Error('judge: non-object first changed');
    return `${r};*`;
  }
  const keys = Object.keys(first);
  const kept = Object.keys(sent[0]);
  const idx = kept.map(k => keys.indexOf(k));
  if (idx.some((v, j) => v < 0 || (j > 0 && v <= idx[j - 1])) || kept.some(k => sent[0][k] !== first[k])) throw new Error('judge: sent keys');
  return `${r};${idx.join(',')}`;
}
function callLine(c) {
  const isObj = c.first && typeof c.first === 'object';
  const keys = isObj ? Object.keys(c.first) : [];
  const thr = c.thr === null ? 'n' : c.thr !== '__nullerr' && typeof undef(c.thr.code) === 'string' ? x(c.thr.code).replace(/^x/, 's') : 'o';
  return [`K ${c.conn === null ? '-' : x(c.conn.phase)} ${c.conn !== null && c.conn.participant ? 1 : 0} ${c.mutate ? 1 : 0} ${thr} ${isObj ? 1 : 0} ${keys.length}`,
    ...keys.map(x)].join(' ');
}

// ---------------------------------------------------------------- main
async function answer(m, c) {
  if (c.k === 'C') return clipAnswer(m, c);
  if (c.k === 'R') return resolveAnswer(m, c);
  if (c.k === 'P') return pageAnswer(m, c);
  if (c.k === 'K') return callAnswer(m, c);
  throw new Error('judge: case kind ' + c.k);
}
const harnessLine = c => (c.k === 'C' ? `C ${x(c.s)}` : c.k === 'R' ? resolveLine(c) : c.k === 'P' ? pageLine(c) : callLine(c));

const out = [];
for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  for (const s of [c.s, c.q, ...(c.list || []).flat(), ...(c.ids || [])]) {
    if (typeof s === 'string' && s !== Buffer.from(s, 'utf8').toString('utf8')) throw new Error('judge: text is not UTF-8 clean');
  }
  const [s, l, t] = [await answer(S, c), await answer(L, c), await answer(T, c)];
  let tag = '-';
  if (s !== l) {
    if (c.k === 'C') tag = 'KD-1';
    else if (c.k === 'R') tag = [t !== l ? 'KD-2' : '', s !== t ? 'KD-3' : ''].filter(Boolean).join('+') || 'UNKNOWN';
    else tag = 'UNKNOWN';
  }
  out.push(`${s}\t${l}\t${tag}\t${harnessLine(c)}`);
}
process.stdout.write(out.join('\n') + '\n');
