// LMAP-ES output judge. Usage: node judge.mjs <lair copy dir> <in.json> [--print-cuts | --spec].
// The judge runs the exact source lines cut out of the 5ee126a9 copy of src/desktop/update/owner.ts (LMAP-O form:
// run.py checks every cut line against the copy line by line), with the types stripped (node:module
// stripTypeScriptTypes), so the file's imports are not loaded. The glue lines are not Lair code: `process`,
// `execFile`, `spawnSync`, `readFileSync`, `existsSync`, `openSync` / `closeSync`, `procStatOf`,
// `systemPowerShellPath` and `linuxStartAsync` are fakes that answer from the current case (`J.cur`); `join` is
// node:path.
// Cases (`v` is JSON text, `nan` / `inf` / `-inf` for those numbers):
//   {p: 'L', stat, proc}           linuxStartOf with statOf -> stat, /proc/stat -> proc (null: the read throws)
//   {p: 'C', v, look}              linuxClaimOf(v, () => look)
//   {p: 'A', v, kill}              pidAlive(v) with process.kill throwing {code: kill} (null: no throw)
//   {p: 'S', plat, a, b}           sameStart(a, b) on plat
//   {p: 'M', err, out}             macStart with execFile answering (err, out)
//   {p: 'W', err, out}             windowsStart with execFile answering (err ? {code: 1} : null, out)
//   {p: 'R', plat, v}              startOf(v): which reader runs (`mac` / `win` / `linux`) or the kind it returns
//   {p: 'K', plat, read, exists, open, status, stat, proc}  claimState('w') (read: claim text or {code})
//   {p: 'H', claim, stage, v, kill} helperStateOf(claim, {stage, helperPid: v})
// Answers: `start:<ms>` / a kind / a ClaimState / a HelperState / `true` / `false`.
// --spec is the spec judge (README KD rows): KD-1 Unicode whitespace and U+2028 / U+2029 in texts read as `#`; KD-2
// Date.UTC keeps years 0..99 (400 years added and taken off again); KD-3 a Windows start over 2^53 - 1 is unknown;
// KD-4 sameStart truncates fractional ms.
import { readFileSync as readHost, writeSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [lair, inPath, flag] = process.argv.slice(2);
const owner = readHost(join(lair, 'src/desktop/update/owner.ts'), 'utf8');

function cut(text, re, what) {
  const m = text.match(re);
  if (!m) throw new Error(`judge: cannot find ${what}`);
  return m[0];
}
const block = (start, what) => cut(owner, new RegExp(`^${start}[^]*?^\\}$`, 'm'), what);
const line = (start, what) => cut(owner, new RegExp(`^${start}.*$`, 'm'), what);

const pieces = [
  block('export function linuxStartOf\\(', 'linuxStartOf'),
  block('function readUtf8\\(', 'readUtf8'),
  block('function linuxClaimOf\\(', 'linuxClaimOf'),
  block('function readErrorState\\(', 'readErrorState'),
  block('export function pidAlive\\(', 'pidAlive'),
  block('export function sameStart\\(', 'sameStart'),
  line('const MONTHS = ', 'MONTHS'),
  block('function macStart\\(', 'macStart'),
  block('function windowsStart\\(', 'windowsStart'),
  block('export function startOf\\(', 'startOf'),
  line('const MAC_CLAIM_TEST = ', 'MAC_CLAIM_TEST'),
  block('function windowsClaim\\(', 'windowsClaim'),
  block('export function claimState\\(', 'claimState'),
  block('export function helperStateOf\\(', 'helperStateOf'),
];
if (flag === '--print-cuts') {
  writeSync(1, JSON.stringify(pieces));
  process.exit(0);
}
const spec = flag === '--spec';

const fail = code => Object.assign(new Error(String(code)), { code });
const J = {
  cur: {},
  route: null,
  process: { get platform() { return J.cur.plat; }, env: {}, pid: 1,
    kill() { if (J.cur.kill != null) throw fail(J.cur.kill); return true; } },
  execFile(file, args, opts, cb) { J.route = file; cb(J.cur.err ?? null, J.cur.out ?? undefined); },
  spawnSync() { return { status: J.cur.status }; },
  readFileSync(path) {
    if (path === join('w', 'helper.claim')) {
      if (typeof J.cur.read !== 'string') throw fail(J.cur.read.code);
      return J.cur.read;
    }
    if (path === '/proc/stat') {
      if (J.cur.proc === null) throw fail('ENOENT');
      return J.cur.proc;
    }
    throw fail('ENOENT');
  },
  existsSync() { return J.cur.exists; },
  openSync() { if (J.cur.open != null) throw fail(J.cur.open); return 3; },
  closeSync() {},
  join,
  procStatOf() { return J.cur.stat; },
  systemPowerShellPath() { return 'PS'; },
  linuxStartAsync() { J.route = 'linux'; return Promise.resolve({ kind: 'unknown' }); },
};
globalThis.__judge = J;
const glue = [
  'const { process, execFile, spawnSync, readFileSync, existsSync, openSync, closeSync, join, procStatOf, '
    + 'systemPowerShellPath, linuxStartAsync } = globalThis.__judge;',
  'export { linuxClaimOf, macStart, windowsStart };',
];
const m = await import('data:text/javascript,' + encodeURIComponent(stripTypeScriptTypes(glue[0] + '\n' + pieces.join('\n') + '\n' + glue[1])));

// KD-1: the non-ASCII characters JS reads as whitespace or line ends.
const UWS = /[\u00a0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000\ufeff]/g;
const txt = s => (spec && typeof s === 'string' ? s.replace(UWS, '#') : s);
// KD-2: Date.UTC without the 0..99 year mapping (the Gregorian cycle is 146097 days).
if (spec) {
  const utc = Date.UTC;
  Date.UTC = (y, ...rest) => utc(y + 400, ...rest) - 146097 * 86400000;
}
const special = { nan: NaN, inf: Infinity, '-inf': -Infinity };
const num = v => (v in special ? special[v] : JSON.parse(v));
const kind = r => (r.kind === 'start' ? `start:${r.ms}` : r.kind);

const out = [];
for (const c of JSON.parse(readHost(inPath, 'utf8'))) {
  J.cur = { ...c, proc: txt(c.proc), out: txt(c.out), stat: c.stat };
  J.route = null;
  switch (c.p) {
    case 'L': out.push(kind(m.linuxStartOf(path => J.readFileSync(path), 7, () => c.stat))); break;
    case 'C': out.push(m.linuxClaimOf(c.v, () => c.look)); break;
    case 'A': out.push(String(m.pidAlive(num(c.v)))); break;
    case 'S': {
      const [a, b] = spec ? [Math.trunc(c.a), Math.trunc(c.b)] : [c.a, c.b];
      out.push(String(m.sameStart(a, b)));
      break;
    }
    case 'M': out.push(kind(await m.macStart(42))); break;
    case 'W': {
      J.cur.err = c.err ? fail(1) : null;
      const r = await m.windowsStart(42);
      out.push(spec && r.kind === 'start' && !Number.isSafeInteger(r.ms) ? 'unknown' : kind(r));
      break;
    }
    case 'R': {
      J.cur.err = fail(1);
      const r = await m.startOf(num(c.v));
      out.push(J.route === '/bin/ps' ? 'mac' : J.route === 'PS' ? 'win' : J.route === 'linux' ? 'linux' : kind(r));
      break;
    }
    case 'K': out.push(m.claimState('w')); break;
    case 'H': out.push(m.helperStateOf(c.claim, { stage: c.stage, helperPid: num(c.v) })); break;
    default: throw new Error(`bad case ${c.p}`);
  }
}
process.stdout.write(out.join('\n') + '\n');
