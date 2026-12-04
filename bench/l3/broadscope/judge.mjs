// LMAP-EQ output judge. Usage: node judge.mjs <lair copy dir> <cases.json> [--print-cuts]
// Runs the exact Lair lines of src/backend/broad-scope.ts and of the path-compare.ts pieces it reaches (windowsForm,
// comparableForm, insideKey, withinKey, withinPath) at 5ee126a9, types stripped (LMAP-O form: run.py checks every cut
// piece is a run of lines of the copy). The imports are replaced by judge stand-ins:
//  - process.platform: a module-level `process` the case sets (0 win32, 1 darwin, 2 linux, 3 other).
//  - join / parse: node:path win32 for win32, posix otherwise (what Node gives on that platform).
//  - canonicalPath / resolved: the identity (cases are canonical paths, the port's domain); homedir: the case home.
//  - systemFolders: the case folder list (the host's env/realpath step); sensitiveFolderCheck / sensitivePath: the
//    case flag (blockedPathIn: true on the k-th call, k = the case's secret piece).
//  - Date.now: the case clock; WireError carries the wire key.
// N, G and K cases load a fresh copy of the module (the neutral list and the caches are module state; computeBroad
// reads the home / system folder snapshot).
// Per case it prints `<as written>\t<normalize = identity>\t<+ ASCII toLowerCase>\t<harness line>`; column 3 is the
// spec judge of the known differences KD-1 (ASCII fold) and KD-2 (darwin input taken as NFC).
import { readFileSync } from 'node:fs';
import { join as pjoin } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [lair, casesPath] = process.argv.slice(2);
const src = readFileSync(pjoin(lair, 'src/backend/broad-scope.ts'), 'utf8');
const pc = readFileSync(pjoin(lair, 'src/backend/path-compare.ts'), 'utf8');

function cut(text, re, what) {
  const m = text.match(re);
  if (!m) throw new Error(`judge: cannot find ${what}`);
  return m[0];
}
const block = (text, start, what) => cut(text, new RegExp(`^${start}[^]*?^\\}$`, 'm'), what);
const recordBlock = (text, start, what) => cut(text, new RegExp(`^${start}[^]*?^\\};$`, 'm'), what);
const line = (text, start, what) => cut(text, new RegExp(`^${start}.*$`, 'm'), what);

const pieces = [
  line(pc, 'const DRIVE_RELATIVE = ', 'DRIVE_RELATIVE'),
  block(pc, 'export function windowsForm\\(', 'windowsForm'),
  block(pc, 'function comparableForm\\(', 'comparableForm'),
  block(pc, 'export function insideKey\\(', 'insideKey'),
  block(pc, 'export function withinKey\\(', 'withinKey'),
  block(pc, 'export function withinPath\\(', 'withinPath'),
  block(src, 'function within\\(', 'within'),
  line(src, 'export const folded = ', 'folded'),
  line(src, 'export const inside = ', 'inside'),
  block(src, 'function wideKind\\(', 'wideKind'),
  block(src, 'export function tooWideFolder\\(', 'tooWideFolder'),
  block(src, 'function isDriveRoot\\(', 'isDriveRoot'),
  block(src, 'export function systemFolderOf\\(', 'systemFolderOf'),
  recordBlock(src, 'const PSEUDO_FILESYSTEMS', 'PSEUDO_FILESYSTEMS'),
  block(src, 'export function pseudoFilesystemOf\\(', 'pseudoFilesystemOf'),
  block(src, 'export function broadKind\\(', 'broadKind'),
  block(src, 'export function holdsData\\(', 'holdsData'),
  block(src, 'export function checkBroad\\(', 'checkBroad'),
  line(src, 'const BROAD_TTL_MS = ', 'BROAD_TTL_MS'),
  line(src, 'const BROAD_CACHE_MAX = ', 'BROAD_CACHE_MAX'),
  line(src, 'const broadCache = ', 'broadCache'),
  line(src, 'let homeCache', 'homeCache'),
  block(src, 'function sharedFolders\\(', 'sharedFolders'),
  block(src, 'function computeBroad\\(', 'computeBroad'),
  line(src, 'const neutralFolders', 'neutralFolders'),
  block(src, 'export function registerNeutralFolder\\(', 'registerNeutralFolder'),
  block(src, 'export function isNeutralFolder\\(', 'isNeutralFolder'),
  block(src, 'export function isBroadRoot\\(', 'isBroadRoot'),
  block(src, 'export function childSkip\\(', 'childSkip'),
  block(src, 'export function blockedPathIn\\(', 'blockedPathIn'),
];
if (process.argv[4] === '--print-cuts') {
  process.stdout.write(JSON.stringify(pieces));
  process.exit(0);
}

const host = `
import { win32, posix } from 'node:path';
const process = { platform: 'darwin', env: {} };
const H = { home: '', folders: [], secret: false, piece: -1, calls: 0, joins: 0, now: 0 };
export const setHost = (platform, h) => { process.platform = platform; Object.assign(H, h); H.calls = 0; H.joins = 0; };
export const hostState = H;
const api = () => (process.platform === 'win32' ? win32 : posix);
const join = (...a) => { H.joins++; return api().join(...a); };
const parse = p => api().parse(p);
const canonicalPath = p => p;
const resolved = p => p;
const homedir = () => H.home;
const systemFolders = () => H.folders;
const sensitiveFolderCheck = () => () => H.secret;
const sensitivePath = () => (H.piece >= 0 ? H.calls++ === H.piece : H.secret);
const Date = { now: () => H.now };
export class WireError extends Error { constructor(key) { super(key); this.key = key; } }
const wire = k => k;
`;
const source = stripTypeScriptTypes(host + pieces.join('\n') +
  '\nexport { wideKind, isDriveRoot, computeBroad, neutralFolders };\n');
let fresh = 0;
const load = () => import('data:text/javascript,' + encodeURIComponent(source + `// ${fresh++}\n`));
const shared = await load();

const PLATFORM = ['win32', 'darwin', 'linux', 'freebsd'];
const x = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const B = v => (v ? '1' : '0');
const KIND = { drive: 1, home: 2, system: 3, secret: 4 };
const kind = k => (k === null ? 0 : KIND[k]);
const SKIP = { pseudo: 1, secret: 2, firmlink: 3, data: 4 };
const ERR = { 'wireWork.folder.project.pseudo': -1, 'wireWork.folder.project.dataFolder': -2, 'wireWork.folder.broadConsent': -3 };
const CONSENT = [undefined, 'human', 'inherited'];

// One case -> [expected, harness line]. The harness prints the same encoding for both of its lanes.
async function run(c) {
  const m = c.op === 'N' || c.op === 'G' || c.op === 'K' ? await load() : shared;
  const P = PLATFORM[c.plat];
  m.setHost(P, { home: c.home ?? '', folders: c.folders ?? [], secret: !!c.secret, piece: c.piece ?? -1, now: 0 });
  const H = `${c.op} ${c.plat}`;
  switch (c.op) {
    case 'F': return [x(m.folded(c.a)), `${H} ${x(c.a)}`];
    case 'I': return [B(m.inside(c.a, c.b)), `${H} ${x(c.a)} ${x(c.b)}`];
    case 'W': {
      const w = m.wideKind(c.a, c.home);
      return [`${w === null ? 0 : KIND[w]}${B(m.tooWideFolder(c.a, c.home))}`, `${H} ${x(c.a)} ${x(c.home)}`];
    }
    case 'D': return [B(m.isDriveRoot(c.a)), `${H} ${x(c.a)}`];
    case 'S': {
      const f = m.systemFolderOf(c.a);
      return [String(f === undefined ? -1 : c.folders.indexOf(f)), [H, x(c.a), ...c.folders.map(x)].join(' ')];
    }
    case 'Q': return [B(m.pseudoFilesystemOf(c.a)), `${H} ${x(c.a)}`];
    case 'K': {
      const k = kind(m.broadKind(c.a, '/unused', () => !!c.secret));
      return [`${k}${B(m.computeBroad(c.a))}`, [H, x(c.a), x(c.home), B(c.secret), ...c.folders.map(x)].join(' ')];
    }
    case 'H': return [B(m.holdsData(c.a, c.data)), `${H} ${x(c.a)} ${x(c.data)}`];
    case 'C': {
      let v;
      try {
        v = kind(m.checkBroad(c.a, { dataDirectory: c.data, consent: CONSENT[c.consent], secret: () => !!c.secret }));
      } catch (e) {
        if (!(e instanceof m.WireError)) throw e;
        v = ERR[e.key];
      }
      return [String(v), [H, x(c.a), x(c.data), x(c.home), B(c.secret), c.consent, ...c.folders.map(x)].join(' ')];
    }
    case 'V': return [null, `${H} ${c.age} ${c.size} ${B(c.hit)}`];
    case 'N': {
      const out = [];
      for (const [op, p] of c.steps) {
        if (op === 'r') {
          const before = m.neutralFolders.length;
          const same = m.neutralFolders.findIndex(root => m.inside(root, p) && m.inside(p, root));
          m.registerNeutralFolder(p);
          out.push(m.neutralFolders.length > before ? '+' : String(same));
        } else out.push(B(m.isNeutralFolder(p)));
      }
      return [out.join(','), [H, ...c.steps.map(([op, p]) => op + x(p))].join(' ')];
    }
    case 'G': {
      for (const p of c.neutral) m.registerNeutralFolder(p);
      const out = [];
      for (const [now, p, secret, home] of c.steps) {
        Object.assign(m.hostState, { now, secret, home });
        out.push(B(m.isBroadRoot(p)));
      }
      return [out.join(','), [H, c.folders.length, ...c.folders.map(x), c.neutral.length, ...c.neutral.map(x),
        ...c.steps.flatMap(([now, p, secret, home]) => [now, x(p), B(secret), x(home)])].join(' ')];
    }
    case 'X': {
      const s = m.childSkip(c.a, c.name, c.data);
      return [String(s === null ? 0 : SKIP[s]), `${H} ${x(c.a)} ${x(c.name)} ${x(c.data)} ${B(c.secret)}`];
    }
    case 'Y': {
      // The port returns the index of the blocked piece; per piece blockedPathIn runs join once in childSkip and once
      // after it, so the piece that fired is (joins - 1) / 2.
      const hit = m.blockedPathIn(c.a, c.rel, c.data);
      return [String(hit ? (m.hostState.joins - 1) / 2 : -1), `${H} ${x(c.a)} ${x(c.rel)} ${x(c.data)} ${c.piece ?? -1}`];
    }
    default: throw new Error(`bad case ${c.op}`);
  }
}

// cache_verdict / shared_refresh have no TS function of their own: column = the isBroadRoot / sharedFolders conditions
// read off the cut lines (cached && now - at < TTL; size >= MAX; !homeCache || now - at >= TTL).
function verdict(c) {
  const v = c.hit && c.age < 30000 ? 1 : c.size >= 256 ? 2 : 3;
  return `${v}${B(!c.hit || c.age >= 30000)}`;
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const cols = [];
const pass = async () => {
  const col = [];
  for (const c of cases) col.push(c.op === 'V' ? [verdict(c), (await run(c))[1]] : await run(c));
  cols.push(col);
};
await pass();
const normalize = String.prototype.normalize;
String.prototype.normalize = function () { return String(this); };
await pass();
String.prototype.toLowerCase = function () { return String(this).replace(/[A-Z]/g, ch => String.fromCharCode(ch.charCodeAt(0) + 32)); };
await pass();
String.prototype.normalize = normalize;
process.stdout.write(cases.map((_, i) => [cols[0][i][0], cols[1][i][0], cols[2][i][0], cols[2][i][1]].join('\t')).join('\n') + '\n');
