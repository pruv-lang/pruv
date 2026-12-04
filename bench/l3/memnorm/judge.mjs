// LMAP-EJ output judge. Usage: node judge.mjs <lair copy dir> <cases.json> [--print-cuts]
// Runs the exact Lair lines (LMAP-O form: run.py checks every cut piece is a run of lines of the 654d6c67 copy) with
// the types stripped. Per case it prints `<expected>\t<harness line>`. The harness line is the host prep: the judge walks
// the `unknown` record the way the host does (a field that is not a string -> "", a number field -> value + ok flag,
// expiresAt -> parseExpiry code 0 absent / 1 parsed / 2 unreadable) and writes strings as UTF-8 hex.
// Store methods run on a stand-in `this` (a class holding the cut method lines and fake DB/clock members).
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [lair, casesPath] = process.argv.slice(2);
const store = readFileSync(join(lair, 'src/backend/common-memory-store.ts'), 'utf8');
const mem = readFileSync(join(lair, 'src/shared/common-memory.ts'), 'utf8');
const exp = readFileSync(join(lair, 'src/backend/expiry.ts'), 'utf8');

function cut(text, re, what) {
  const m = text.match(re);
  if (!m) throw new Error(`judge: cannot find ${what}`);
  return m[0];
}
const block = (text, start, what) => cut(text, new RegExp(`^${start}[^]*?^\\}$`, 'm'), what);
const method = (text, start, what) => cut(text, new RegExp(`^  ${start}[^]*?^  \\}$`, 'm'), what);
const line = (text, start, what) => cut(text, new RegExp(`^${start}.*$`, 'm'), what);
const lines2 = (text, start, what) => cut(text, new RegExp(`^${start}.*\\n.*$`, 'm'), what);

const top = [
  line(mem, 'export const COMMON_MEMORY_LIMITS = ', 'COMMON_MEMORY_LIMITS'),
  line(mem, 'export const memoryChars = ', 'memoryChars'),
  block(mem, 'export function normalizeMemoryText\\(', 'normalizeMemoryText'),
  line(exp, 'const WITH_OFFSET = ', 'WITH_OFFSET'),
  line(exp, 'const LOCAL = ', 'LOCAL'),
  block(exp, 'function validParts\\(', 'validParts'),
  block(exp, 'export function parseExpiry\\(', 'parseExpiry'),
  line(exp, 'const MIN_EXPIRY_MS = ', 'MIN_EXPIRY_MS'),
  line(exp, 'const MAX_EXPIRY_MS = ', 'MAX_EXPIRY_MS'),
  block(exp, 'function readable\\(', 'readable'),
  line(store, 'const ID_TEXT = ', 'ID_TEXT'),
  line(store, 'const VERSION = ', 'VERSION'),
  line(store, 'const SCOPES: ', 'SCOPES'),
  block(store, 'function toDecision\\(', 'toDecision'),
  line(store, 'const limitError = ', 'limitError'),
  lines2(store, 'const limitWire = ', 'limitWire'),
  block(store, 'export function normalizeTurnMemory\\(', 'normalizeTurnMemory'),
  block(store, 'export function normalizeMemoryCandidates\\(', 'normalizeMemoryCandidates'),
  block(store, 'export function normalizeTurnMemoryFields\\(', 'normalizeTurnMemoryFields'),
];
const members = [
  method(store, 'noteCandidateExpiry\\(', 'noteCandidateExpiry'),
  line(store, '  private readonly candidateEnds: ', 'candidateEnds'),
  method(store, 'private overLimit\\(', 'overLimit'),
  method(store, 'undoCandidate\\(', 'undoCandidate'),
];
if (process.argv[4] === '--print-cuts') {
  process.stdout.write(JSON.stringify([...top, ...members]));
  process.exit(0);
}
// Stand-ins (not Lair lines): wire() for the message objects, and the DB / clock members the methods call.
const source = 'const wire = (key, values) => ({ key, values });\n' + top.join('\n')
  + '\nexport class Store {\n' + members.join('\n') + `
  constructor(fake) { this.fake = fake; }
  now() { return '2000-01-01T00:00:00.000Z'; }
  usage() { return this.fake.used; }
  transaction(fn) { return fn(); }
  decision() { return this.fake.decided; }
  get() { return this.fake.current; }
  removeInside() { return { ok: true }; }
  get db() { return { prepare: () => ({ run() {} }) }; }
}
export { toDecision };
`;
const m = await import('data:text/javascript,' + encodeURIComponent(stripTypeScriptTypes(source)));

const hex = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const str = v => hex(typeof v === 'string' ? v : '');
const num = v => (typeof v === 'number' && Number.isSafeInteger(v) ? `${v === 0 ? 0 : v} 1` : '0 0');
const isRec = v => v !== null && typeof v === 'object';
const SC = { global: 1, project: 2, session: 3 };

// ---------------------------------------------------------------- normalizeTurnMemory
function tmLine(v) {
  const r = isRec(v) && !Array.isArray(v) ? v : {};
  const items = Array.isArray(r.items) ? r.items : null;
  const parts = ['T', str(r.state), str(r.reason), str(r.version), num(r.chars), items ? 1 : 0, items ? items.length : 0];
  const ok = isRec(v) && !Array.isArray(v);
  for (const it of items ?? []) {
    const e = isRec(it) ? it : {};
    parts.push(str(e.id), str(e.scope), num(e.rev));
  }
  // A record that is not an object is dropped; the host does not call the port (state "" gives 0 too).
  return ok ? parts.join(' ') : ['T', hex(''), hex(''), hex(''), '0 0', 0, 0].join(' ');
}
function tmExpect(v) {
  const out = m.normalizeTurnMemory(v);
  if (!out) return '0';
  const code = { sent: 1, withdrawn: 2, off: 3 }[out.state] + 4 * ({ temporary: 1, 'session-off': 2, empty: 3 }[out.reason] ?? 0)
    + (out.version !== undefined ? 16 : 0) + (out.chars !== undefined ? 32 : 0);
  if (!out.items) return `${code};-`;
  // Kept items keep input order and an item with the same id / rev / scope as a kept one is kept too: match greedily.
  const idx = [];
  let p = 0;
  v.items.forEach((it, i) => {
    const k = out.items[p];
    if (k && isRec(it) && it.id === k.id && it.rev === k.rev && it.scope === k.scope) { idx.push(i); p++; }
  });
  if (p !== out.items.length) throw new Error('judge: item match');
  return `${code};${idx.join(',')}`;
}

// ---------------------------------------------------------------- normalizeMemoryCandidates
const expiryCode = e => (!isRec(e) || e.expiresAt === undefined ? 0 : typeof e.expiresAt === 'string' && m.parseExpiry(e.expiresAt) ? 1 : 2);
function mcLine(v) {
  const list = Array.isArray(v) ? v : [];
  const parts = ['M', Array.isArray(v) ? 1 : 0, list.length];
  for (const it of list) {
    const e = isRec(it) ? it : {};
    parts.push(str(e.key), str(e.text), str(e.scope), expiryCode(it), e.rule === true ? 1 : 0, str(e.projectId), str(e.sensitive));
  }
  return parts.join(' ');
}
function mcExpect(v) {
  const out = m.normalizeMemoryCandidates(v);
  if (!out) return '-';
  // The kept input indices: entry i is kept iff the result on the prefix 0..i grows (the loop is a left fold).
  const idx = [];
  for (let i = 0, had = 0; i < v.length && idx.length < out.length; i++) {
    const n = (m.normalizeMemoryCandidates(v.slice(0, i + 1)) ?? []).length;
    if (n > had) idx.push(i);
    had = n;
  }
  return out.map((c, j) => [idx[j], SC[c.scope] + (c.rule ? 4 : 0), c.projectId !== undefined ? 1 : 0,
    c.sensitive !== undefined ? 1 : 0, c.expiresAt !== undefined ? 1 : 0, hex(c.text)].join(':')).join(',');
}

// ---------------------------------------------------------------- normalizeTurnMemoryFields
function fLine(t) {
  return ['F', t.memory !== undefined ? 1 : 0, t.memoryAuto !== undefined ? 1 : 0, t.memoryAuto === true ? 1 : 0,
    t.memoryCandidates !== undefined ? 1 : 0, tmLine(t.memory), mcLine(t.memoryCandidates)].join(' ');
}
function fExpect(t) {
  const after = structuredClone(t);
  m.normalizeTurnMemoryFields(after);
  const f = k => (t[k] === undefined ? 0 : k in after ? (k === 'memoryAuto' ? 0 : 1) : 2);
  return String(f('memory') + 3 * f('memoryAuto') + 9 * f('memoryCandidates'));
}

// ---------------------------------------------------------------- store class verdicts
function olExpect(c) {
  const r = new m.Store({ used: c.used }).overLimit('가'.repeat(c.chars), 'global', undefined, undefined, c.counted);
  return !r ? '0' : r.errorI18n.key === 'wireWork.memory.itemLimit' ? '1' : '2';
}
function dcExpect(row) {
  const d = m.toDecision({ turn_id: 't', key: 'm1', memory_id: null, rev: null, at: 'a', text: null, ...row });
  return String((d.state === 'saved' ? 1 : 0) + 2 * { candidate: 0, auto: 1, rules: 2 }[d.how]);
}
function ucExpect(c) {
  const r = new m.Store({ decided: c.decided, current: c.current }).undoCandidate('t', 'm1');
  return String(r.ok ? 0 : { 'no-decision': 1, 'not-undoable': 2, stale: 3 }[r.code]);
}
function ucLine(c) {
  const d = c.decided;
  return ['U', d ? 1 : 0, d && d.state === 'saved' ? 1 : 0, d && d.how === 'auto' ? 1 : 0, d && d.memoryId ? 1 : 0,
    c.current ? 1 : 0, d && c.current && c.current.rev === d.rev ? 1 : 0].join(' ');
}
function exExpect(c) {
  const s = new m.Store({});
  s.candidateEnds.push(...c.ends);
  const first = s.noteCandidateExpiry(c.iso);
  const key = new Date(Date.parse(c.iso)).toISOString();
  const slot = s.candidateEnds.length === c.ends.length ? -1 : s.candidateEnds.indexOf(key);
  if (first !== (slot === 0)) throw new Error('judge: noteCandidateExpiry result');
  return String(slot);
}
const exLine = c => ['E', hex(new Date(Date.parse(c.iso)).toISOString()), c.ends.length, ...c.ends.map(hex)].join(' ');

const out = [];
for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  const v = c.v === '__undefined' ? undefined : c.v;
  if (c.k === 'T') out.push(`${tmExpect(v)}\t${tmLine(v)}`);
  else if (c.k === 'M') out.push(`${mcExpect(v)}\t${mcLine(v)}`);
  else if (c.k === 'F') out.push(`${fExpect(v)}\t${fLine(v)}`);
  else if (c.k === 'O') out.push(`${olExpect(v)}\tO ${v.chars} ${v.used} ${v.counted ? 1 : 0}`);
  else if (c.k === 'D') out.push(`${dcExpect(v)}\tD ${str(v.state)} ${str(v.how)}`);
  else if (c.k === 'U') out.push(`${ucExpect(v)}\t${ucLine(v)}`);
  else if (c.k === 'E') out.push(`${exExpect(v)}\t${exLine(v)}`);
  else throw new Error(`judge: kind ${c.k}`);
}
process.stdout.write(out.join('\n') + '\n');
