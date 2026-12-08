// LMAP-UL output judge. Usage: node judge.mjs <lair copy dir> <cases.json> [--print-cuts]
// Runs the exact Lair lines of src/backend/codex-home.ts at e462eb0f9 (run.py checks every cut is a run of lines of the
// copy) with the types stripped, twice:
//  - lair: the lines as they are (Unicode toLowerCase, node:path posix join, slice(0, 500) may keep a lone surrogate);
//  - spec: `toLowerCase()` -> an ASCII-only lower (KD-1), `join` -> the port's concat (KD-3), `.slice(0, 500)` -> the
//    same cut with a split surrogate pair dropped (KD-2).
// Per case it prints `<spec answer>\t<lair answer>\t<harness line>`. The ports must equal spec; a case where lair differs
// from spec is a known difference. Host work is stubbed: fs (lstat / readFile fakes), wire / wireKo / wireReason (the
// dictionary renders `<lang>:<key>[#pid]`), accountHome (validAccountId + join), isHostCodexHome (false),
// withEngineFolders (identity). The host's JSON.parse shape facts for auth.json are computed here (`shapeOf`).
import { readFileSync } from 'node:fs';
import { join, posix } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [lairDir, casesPath] = process.argv.slice(2);
const src = readFileSync(join(lairDir, 'src/backend/codex-home.ts'), 'utf8');

function cut(text, re, what) {
  const m = text.match(re);
  if (!m) throw new Error(`judge: cannot find ${what}`);
  return m[0];
}
const block = (start, what) => cut(src, new RegExp(`^${start}[^]*?^\\}$`, 'm'), what);
const line = (start, what) => cut(src, new RegExp(`^${start}.*$`, 'm'), what);

const pieces = [
  cut(src, /^export const CODEX_ACCOUNT_STRIPPED_ENV[^]*?\];$/m, 'CODEX_ACCOUNT_STRIPPED_ENV'),
  line('const STRIPPED_KEYS = ', 'STRIPPED_KEYS'),
  line('const AUTH_NAME = ', 'AUTH_NAME'),
  line('const AUTH_MIN = ', 'AUTH_MIN'),
  line('const AUTH_MAX = ', 'AUTH_MAX'),
  line('export const CODEX_CLEANUP_UNKNOWN_MESSAGE = ', 'CODEX_CLEANUP_UNKNOWN_MESSAGE'),
  line('export function codexAuthPath\\(', 'codexAuthPath'),
  block('export function codexAccountFolder\\(', 'codexAccountFolder'),
  block('export function codexAccountEnvironment\\(', 'codexAccountEnvironment'),
  block('export async function codexAuthFileReady\\(', 'codexAuthFileReady'),
  block('function isJwtThreeParts\\(', 'isJwtThreeParts'),
  block('function authJsonRoot\\(', 'authJsonRoot'),
  block('export async function codexAuthFileDamaged\\(', 'codexAuthFileDamaged'),
  block('export async function codexAuthFileFresh\\(', 'codexAuthFileFresh'),
  block('export function codexOwnedCloseSuccess\\(', 'codexOwnedCloseSuccess'),
  block('export function codexCleanupResultWire\\(', 'codexCleanupResultWire'),
  line('const tokenCleanupFailures = ', 'tokenCleanupFailures'),
  block('export function codexAccountCleanupBlocked\\(', 'codexAccountCleanupBlocked'),
  block('function cleanupHints\\(', 'cleanupHints'),
  block('export function codexAccountCleanupFailed\\(', 'codexAccountCleanupFailed'),
  block('export function codexAccountCleanupBlockedWire\\(', 'codexAccountCleanupBlockedWire'),
  block('function cleanupFailedWire\\(', 'cleanupFailedWire'),
  block('function noteCleanupFailure\\(', 'noteCleanupFailure'),
  block('function settleWork\\(', 'settleWork'),
];
if (process.argv[4] === '--print-cuts') {
  process.stdout.write(JSON.stringify(pieces));
  process.exit(0);
}

// ---- stubs
class WireError extends Error { constructor(text, message) { super(message); this.text = text; } }
const hex = s => Buffer.from(s, 'utf8').toString('hex');
const x = s => 'x' + hex(s);
const render = (w, lang) => `${lang}:${w.key}${w.args && w.args.pid !== undefined ? '#' + w.args.pid : ''}`;
const wire = (key, args) => (args && Object.keys(args).length ? { key, args: { ...args } } : { key });
const validAccountId = v => /^acc_[a-f\d]{16}$/.test(v);
const specJoin = (d, ...parts) => (d === '' || d.endsWith('/') ? d : d + '/') + parts.join('/');
// fake fs: the case sets the current file info / text
const fake = { info: null, text: null };
const fakeFs = {
  lstat: async () => fake.info,
  readFile: async () => fake.text,
};
function stubs(joinFn) {
  return {
    join: joinFn, wire, WireError, wireKo: w => render(w, 'ko'),
    wireReason: e => (e.i18n ? { reason: render(e.i18n, 'ko'), reasonEn: render(e.i18n, 'en') } : { reason: String(e), reasonEn: String(e) }),
    withEngineFolders: env => env, isHostCodexHome: () => false,
    accountHome: (dataDir, engine, id) => {
      if (!validAccountId(id)) throw new WireError(wire('wireEngine.account.invalidId'), 'bad id');
      return joinFn(dataDir, 'engine-homes', engine, id);
    },
    ...fakeFs,
  };
}
globalThis.__lair = stubs(posix.join);
globalThis.__spec = stubs(specJoin);
// eslint-disable-next-line no-extend-native
String.prototype.asciiLower = function () { return this.replace(/[A-Z]/g, ch => ch.toLowerCase()); };
// eslint-disable-next-line no-extend-native
String.prototype.sliceHead = function (n) { let s = this.slice(0, n); const c = s.charCodeAt(s.length - 1); if (c >= 0xd800 && c <= 0xdbff) s = s.slice(0, -1); return s; };
const prelude = which => `const { join, wire, WireError, wireKo, wireReason, withEngineFolders, isHostCodexHome, accountHome, lstat, readFile } = globalThis.${which};
const process = { platform: 'linux', env: {} };\n`;
const tail = '\nexport const __failures = tokenCleanupFailures;\nexport { settleWork };\n';
const body = pieces.join('\n');
const load = s => import('data:text/javascript,' + encodeURIComponent(stripTypeScriptTypes(s)));
const L = await load(prelude('__lair') + body + tail);
let specBody = body.replaceAll('toLowerCase()', 'asciiLower()');
if (specBody.split('asciiLower()').length !== 3) throw new Error('judge: expected two toLowerCase() calls');
if (specBody.split('.slice(0, 500)').length !== 4) throw new Error('judge: expected three .slice(0, 500) calls');
specBody = specBody.replaceAll('.slice(0, 500)', '.sliceHead(500)');
const S = await load(prelude('__spec') + specBody + tail);

// ---- host facts
const MODE_OK = 0o100600;
function fileInfo(c) {
  return {
    isSymbolicLink: () => c.symlink === true, isFile: () => c.notFile !== true,
    size: c.size ?? 100, mode: c.mode ?? MODE_OK, mtimeMs: c.mtime ?? 0,
  };
}
// the host's JSON.parse shape of auth.json
function shapeOf(raw) {
  let parsed;
  try { parsed = JSON.parse(raw); } catch { return { parsed: 0, root: 0, tokens: 0, refresh: 0, idToken: null }; }
  const obj = v => v !== null && typeof v === 'object' && !Array.isArray(v);
  const root = obj(parsed);
  const tokens = root && obj(parsed.tokens);
  return { parsed: 1, root: root ? 1 : 0, tokens: tokens ? 1 : 0, refresh: tokens && typeof parsed.tokens.refresh_token === 'string' ? 1 : 0,
    idToken: tokens && typeof parsed.tokens.id_token === 'string' ? parsed.tokens.id_token : null };
}
const flag = b => (b ? 1 : 0);
const closeOf = c => ({ childDone: c.child, treeGone: c.tree, ...(c.notStarted ? { notStarted: true } : {}),
  ...(c.err !== null ? { cleanupError: c.err } : {}), ...(c.i18n !== null ? { cleanupI18n: { key: c.i18n } } : {}) });
const wireAnswer = w => {
  if (w.key === 'wireEngine.account.startFailed') return `S${hex(w.args.reason)}/${hex(w.args.reasonEn)}`;
  if (w.key === 'wireEngine.account.cleanupFailed') return `F${hex(w.args.reason)}/${hex(w.args.reasonEn)}`;
  if (w.key === 'wireEngine.account.cleanupFailedNamed') return `F${hex(w.args.reason)}/${hex(w.args.reasonEn)}N${hex(w.args.name)}`;
  if (w.key === 'wireEngine.account.cleanupUnknown') return 'U';
  if (w.key === 'wireEngine.account.cleanupUnknownNamed') return `UN${hex(w.args.name)}`;
  return 'G';
};

async function answer(m, c) {
  if (c.k === 'a') {
    fake.info = fileInfo({}); fake.text = c.raw;
    return (await m.codexAuthFileDamaged('/h')) ? 'T' : 'F';
  }
  if (c.k === 'f') {
    fake.info = fileInfo(c);
    return (await m.codexAuthFileFresh('/h', c.started)) ? 'T' : 'F';
  }
  if (c.k === 'cs') return m.codexOwnedCloseSuccess(closeOf(c)) ? 'T' : 'F';
  if (c.k === 'cw') return wireAnswer(m.codexCleanupResultWire(closeOf(c)));
  if (c.k === 'e') {
    const base = {};
    for (const [n, v] of c.env) base[n] = v;
    return Object.entries(m.codexAccountEnvironment(c.home, base)).map(([n, v]) => `${hex(n)}=${hex(v)}`).join(',') || '_';
  }
  if (c.k === 'p') return hex(m.codexAuthPath(c.home));
  if (c.k === 'd') {
    try { return 'O' + hex(m.codexAccountFolder(c.dataDir, { id: c.id, home: c.home })); }
    catch (e) { return e instanceof WireError && e.text.key === 'wireEngine.account.invalidId' ? 'E1' : 'E2'; }
  }
  if (c.k === 'n') {
    m.__failures.clear();
    const entry = { token: 1, accountId: 'a', run: { leftover: () => Promise.resolve({ gone: true }) } };
    m.settleWork(entry, c.child, c.tree, c.err ?? undefined, c.i18n === null ? undefined : { key: c.i18n });
    const row = m.__failures.get(1);
    if (!row) return 'S';
    return row.reason === undefined ? (row.message === m.CODEX_CLEANUP_UNKNOWN_MESSAGE ? 'D' : 'D!') : 'G' + hex(row.message);
  }
  if (c.k === 'b') {
    m.__failures.clear();
    c.rows.forEach((r, i) => m.__failures.set(i + 1, {
      accountId: r.account, message: r.message,
      ...(r.reason !== null ? { reason: r.reason } : {}),
      ...(r.reason !== null && r.i18n !== null ? { i18n: { key: r.i18n } } : {}),
      ...(r.hint === 1 ? { hint: 'unverifiable' } : r.hint === 2 ? { hint: { pid: r.pid } } : {}),
    }));
    const failed = m.codexAccountCleanupFailed(c.account) ? 'T' : 'F';
    const text = m.codexAccountCleanupBlocked(c.account);
    const w = m.codexAccountCleanupBlockedWire(c.account);
    const wn = m.codexAccountCleanupBlockedWire(c.account, c.name ?? undefined);
    return [failed, text === undefined ? 'N' : 'T' + hex(text), w === undefined ? 'N' : wireAnswer(w), wn === undefined ? 'N' : wireAnswer(wn)].join(',');
  }
  throw new Error('judge: case kind ' + c.k);
}

function harnessLine(c) {
  const o = v => (v === null ? '-' : x(v));
  if (c.k === 'a') {
    const s = shapeOf(c.raw);
    return `A ${s.parsed} ${s.root} ${s.tokens} ${s.refresh} ${o(s.idToken)}`;
  }
  if (c.k === 'f') {
    fake.info = fileInfo(c);
    const ready = c.symlink || c.notFile || (c.size ?? 100) < 1 || (c.size ?? 100) > 1048576 || ((c.mode ?? MODE_OK) & 0o777) !== 0o600 ? 0 : 1;
    return `F ${ready} ${Math.floor(c.mtime ?? 0)} ${c.started}`;
  }
  if (c.k === 'cs' || c.k === 'cw') {
    return `${c.k === 'cs' ? 'C' : 'W'} ${flag(c.child)} ${flag(c.tree === true)} ${flag(c.notStarted)} ${flag(c.i18n !== null)} ${o(c.err)} ${x(c.i18n === null ? '' : render({ key: c.i18n }, 'ko'))} ${x(c.i18n === null ? '' : render({ key: c.i18n }, 'en'))}`;
  }
  if (c.k === 'e') return `E ${x(c.home)} ${c.env.length} ${c.env.map(([n, v]) => `${x(n)} ${x(v)}`).join(' ')}`.trimEnd();
  if (c.k === 'p') return `P ${x(c.home)}`;
  if (c.k === 'd') return `D ${x(c.dataDir)} ${x(c.id)} ${x(c.home)}`;
  if (c.k === 'n') return `N ${flag(c.child)} ${flag(c.tree === true)} ${o(c.err)}`;
  if (c.k === 'b') {
    const rows = c.rows.map(r => {
      const rk = r.reason === null ? '-' : x(r.i18n !== null ? render({ key: r.i18n }, 'ko') : r.reason);
      const re = r.reason === null ? '-' : x(r.i18n !== null ? render({ key: r.i18n }, 'en') : r.reason);
      return `${x(r.account)} ${x(r.message)} ${flag(r.reason !== null)} ${r.hint} ${r.pid} ${rk} ${re}`;
    });
    return `B ${x(c.account)} ${o(c.name)} ${c.rows.length} ${rows.join(' ')}`.trimEnd();
  }
  throw new Error('judge: case kind ' + c.k);
}

const out = [];
for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  for (const s of [c.s, c.raw, c.home, c.dataDir, c.id, c.err, c.i18n, c.account, c.name, ...(c.env || []).flat(), ...(c.rows || []).flatMap(r => [r.account, r.message, r.reason, r.i18n])]) {
    if (typeof s === 'string' && s !== Buffer.from(s, 'utf8').toString('utf8')) throw new Error('judge: text is not UTF-8 clean');
  }
  out.push(`${await answer(S, c)}\t${await answer(L, c)}\t${harnessLine(c)}`);
}
process.stdout.write(out.join('\n') + '\n');
