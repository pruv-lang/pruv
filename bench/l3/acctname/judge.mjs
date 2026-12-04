// LMAP-CW output judge. Usage: node judge.mjs <lair copy dir> <cases.json> [--print-cuts]
// Runs the exact Lair lines of src/backend/accounts.ts at a5814a70 (LMAP-O form: run.py checks every cut piece is a run
// of lines of the copy) with the types stripped, twice:
//  - lair: the lines as they are (Unicode toLowerCase, node:path posix join);
//  - spec: the same lines with `toLowerCase()` -> an ASCII-only lower (KD-2) and `join` -> the port's concat (KD-3).
// Per case it prints `<spec answer>\t<lair answer>\t<harness line>`. The ports must equal spec; a case where lair differs
// from spec is a known difference (KD-2 / KD-3), every other port difference is unexplained.
// Answers: valid `T` / `F`; name `N` / `S<hex>`; check and home `E1` / `E2` / `O<hex>` (hex = UTF-8 of the text).
import { readFileSync } from 'node:fs';
import { join, posix } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [lair, casesPath] = process.argv.slice(2);
const acc = readFileSync(join(lair, 'src/backend/accounts.ts'), 'utf8');

function cut(text, re, what) {
  const m = text.match(re);
  if (!m) throw new Error(`judge: cannot find ${what}`);
  return m[0];
}
const block = (text, start, what) => cut(text, new RegExp(`^${start}[^]*?^\\}$`, 'm'), what);
const line = (text, start, what) => cut(text, new RegExp(`^${start}.*$`, 'm'), what);

const pieces = [
  line(acc, 'export const MAX_ACCOUNTS = ', 'MAX_ACCOUNTS'),
  line(acc, 'const ID = ', 'ID'),
  line(acc, 'export function validAccountId\\(', 'validAccountId'),
  block(acc, 'export function accountName\\(', 'accountName'),
  block(acc, 'export function checkAccountName\\(', 'checkAccountName'),
  block(acc, 'export function accountHome\\(', 'accountHome'),
];
if (process.argv[4] === '--print-cuts') {
  process.stdout.write(JSON.stringify(pieces));
  process.exit(0);
}

// Host stubs for the imports of the cut lines: wire(key) keeps the key, WireError carries it.
globalThis.__judge = {
  join: posix.join,
  specJoin: (d, ...parts) => (d === '' || d.endsWith('/') ? d : d + '/') + parts.join('/'),
  wire: key => key,
  WireError: class WireError extends Error { constructor(text, message) { super(message); this.text = text; } },
};
// eslint-disable-next-line no-extend-native
String.prototype.asciiLower = function () { return this.replace(/[A-Z]/g, ch => ch.toLowerCase()); };
const prelude = (joinName) => `const { ${joinName === 'join' ? 'join' : 'specJoin: join'}, wire, WireError } = globalThis.__judge;\n`;
const body = pieces.join('\n');
const load = src => import('data:text/javascript,' + encodeURIComponent(stripTypeScriptTypes(src)));
const L = await load(prelude('join') + body);
const specBody = body.replaceAll('toLowerCase()', 'asciiLower()');
if (specBody.split('asciiLower()').length !== 4) throw new Error('judge: expected three toLowerCase() calls');
const S = await load(prelude('spec') + specBody);
if (L.MAX_ACCOUNTS !== 8 || S.MAX_ACCOUNTS !== 8) throw new Error('judge: MAX_ACCOUNTS');

// The brief's engine codes (EngineId type order, core-types.ts:7,12).
const ENGINES = ['codex', 'claude', 'grok', 'agy', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor'];
const hex = s => Buffer.from(s, 'utf8').toString('hex');
const x = s => 'x' + hex(s);
const opt = s => (s === null ? '-' : x(s));
const text = s => 'O' + hex(s);

function check(m, c) {
  const accounts = c.accs.map(([e, id, name]) => ({ engine: ENGINES[e], id, name }));
  const logins = {};
  if (c.other !== null) logins[ENGINES[(c.e + 1) % 10]] = { name: c.other };
  if (c.login !== null) logins[ENGINES[c.e]] = { name: c.login };
  else if (c.emptyLogin) logins[ENGINES[c.e]] = {};
  const except = {};
  if (c.ex !== null) except.accountId = c.ex;
  if (c.exl) except.engineLogin = true;
  const r = m.checkAccountName(ENGINES[c.e], c.raw, accounts, c.noLogins ? undefined : logins, except);
  if ('name' in r) return text(r.name);
  if (r.errorI18n === 'wireEngine.account.nameShape') return 'E1';
  if (r.errorI18n === 'wireEngine.account.nameDuplicate') return 'E2';
  throw new Error('judge: unknown checkAccountName answer ' + JSON.stringify(r));
}

function home(m, c) {
  try {
    return text(m.accountHome(c.d, ENGINES[c.e], c.id));
  } catch (err) {
    if (err instanceof globalThis.__judge.WireError && err.text === 'wireEngine.account.invalidId') return 'E1';
    throw err;
  }
}

function answer(m, c) {
  if (c.k === 'v') return m.validAccountId(c.s) ? 'T' : 'F';
  if (c.k === 'n') { const r = m.accountName(c.s); return r === null ? 'N' : 'S' + hex(r); }
  if (c.k === 'c') return check(m, c);
  if (c.k === 'h') return home(m, c);
  throw new Error('judge: case kind ' + c.k);
}

function harnessLine(c) {
  if (c.k === 'v') return `V ${x(c.s)}`;
  if (c.k === 'n') return `N ${x(c.s)}`;
  if (c.k === 'h') return `H ${x(c.d)} ${c.e} ${x(c.id)}`;
  // The host picks the login name of this engine (none when engineLogins is undefined).
  const accs = c.accs.map(([e, id, name]) => `${e} ${x(id)} ${x(name)}`);
  return [`C ${c.e} ${x(c.raw)} ${opt(c.noLogins ? null : c.login)} ${opt(c.ex)} ${c.exl ? 1 : 0} ${c.accs.length}`, ...accs].join(' ');
}

const out = [];
for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  for (const s of [c.s, c.raw, c.login, c.ex, c.d, c.id, ...(c.accs || []).flat()]) {
    if (typeof s === 'string' && s !== Buffer.from(s, 'utf8').toString('utf8')) throw new Error('judge: text is not UTF-8 clean');
  }
  out.push(`${answer(S, c)}\t${answer(L, c)}\t${harnessLine(c)}`);
}
process.stdout.write(out.join('\n') + '\n');
