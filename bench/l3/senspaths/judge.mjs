// LMAP-DC output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one JSON object on stdout:
//   { keysets: { "<cfg>:<plat>": [hex key, ...] }, rows: [ { real, spec, skey?, rel_a?, rel_b? } ] }
// `real` is the TS as written, `spec` the TS with an ASCII String.prototype.toLowerCase (KD-1, README.md).
// sensitive-paths.ts at 0db0d8f2 is imported from a copy with these line edits, each asserted to hit exactly once:
//   - realpathSync is a stub that answers from a queue the judge fills per call (realOr(home), then realOr(dataDir)) and
//     throws once the queue is empty, so realOr is the identity on every other path (the realOr pass over the targets);
//   - './path-compare' gets its '.ts' extension (Node type stripping needs the file name);
//   - folded and sensitiveTargets are exported;
//   - a second copy takes join / relative / sep from node:path's win32 (the TS uses the host's path module);
//   - two more copies (posix, win32 sep) answer relative() from a queue: case kind Q hands isToolResultFile a crafted
//     relative path, the parts that Node's relative() never yields ('..' inside, 'tool-results' as the last part).
// Nothing else in either file is cut or changed; path-compare.ts is imported as written.
import { readFileSync, writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join, posix, win32 } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const dir = join(lair, 'src/backend');
const original = readFileSync(join(dir, 'sensitive-paths.ts'), 'utf8');

function edit(src, old, neu) {
  const n = src.split(old).length - 1;
  if (n !== 1) throw new Error(`edit hits ${n} times: ${old}`);
  return src.replace(old, neu);
}

const STOP = new Error('no real path');
globalThis.__lmapdcQueue = [];
let base = original;
base = edit(base, "import { realpathSync } from 'node:fs';",
  'const realpathSync = (p: string): string => { const q = (globalThis as any).__lmapdcQueue; if (q.length) return q.shift(); throw (globalThis as any).__lmapdcStop; };');
base = edit(base, "from './path-compare';", "from './path-compare.ts';");
base = edit(base, 'function folded(', 'export function folded(');
base = edit(base, 'function sensitiveTargets(', 'export function sensitiveTargets(');
globalThis.__lmapdcStop = STOP;
const PATH_LINE = "import { join, relative, sep } from 'node:path';";
const posixSrc = edit(base, PATH_LINE, "import { posix as __path } from 'node:path';\nconst { join, relative, sep } = __path;");
const win32Src = edit(base, PATH_LINE, "import { win32 as __path } from 'node:path';\nconst { join, relative, sep } = __path;");
const REL = "\nconst relative = (_a: string, _b: string): string => (globalThis as any).__lmapdcRel.shift();";
const relPosix = edit(base, PATH_LINE, "import { posix as __path } from 'node:path';\nconst { join, sep } = __path;" + REL);
const relWin32 = edit(base, PATH_LINE, "import { win32 as __path } from 'node:path';\nconst { join, sep } = __path;" + REL);
writeFileSync(join(dir, 'judged-posix.ts'), posixSrc);
writeFileSync(join(dir, 'judged-win32.ts'), win32Src);
writeFileSync(join(dir, 'judged-rel-posix.ts'), relPosix);
writeFileSync(join(dir, 'judged-rel-win32.ts'), relWin32);
const P = await import(pathToFileURL(join(dir, 'judged-posix.ts')).href);
const W = await import(pathToFileURL(join(dir, 'judged-win32.ts')).href);
const QP = await import(pathToFileURL(join(dir, 'judged-rel-posix.ts')).href);
const QW = await import(pathToFileURL(join(dir, 'judged-rel-win32.ts')).href);
const { insideKey } = await import(pathToFileURL(join(dir, 'path-compare.ts')).href);

const PLATFORM = ['darwin', 'win32', 'linux', 'freebsd'];
const hex = s => (s === '' ? '~' : Buffer.from(s, 'utf8').toString('hex'));
const { configs, cases } = JSON.parse(readFileSync(casesPath, 'utf8'));

function opts(cfg, platform) {
  const q = [cfg.home_real];
  if (cfg.data) q.push(cfg.data_real);
  globalThis.__lmapdcQueue = q;
  return { home: cfg.home, ...(cfg.data === null ? {} : { dataDir: cfg.data }), platform };
}

function done(v) {
  if (globalThis.__lmapdcQueue.length) throw new Error('realOr queue not used up');
  return v;
}

function column(keysets) {
  return cases.map(c => {
    const m = c.plat === 1 ? W : P;
    const platform = PLATFORM[c.plat];
    switch (c.p) {
      case 'T': {
        const cfg = configs[c.cfg];
        return { out: '[' + done(P.sensitiveTargets(opts(cfg, 'linux'), 'linux')).folded.map(hex).join(',') + ']' };
      }
      case 'F': return { out: 'S' + hex(P.folded(c.a, platform)) };
      case 'P':
      case 'D': {
        const cfg = configs[c.cfg];
        const id = `${c.cfg}:${c.plat}`;
        if (keysets && !(id in keysets)) keysets[id] = done(m.sensitiveTargets(opts(cfg, platform), platform)).keys.map(hex);
        const skey = insideKey(m.folded(c.a, platform), platform);
        const res = c.p === 'P' ? m.sensitivePath(c.a, opts(cfg, platform))
          : m.sensitiveFolderCheck(opts(cfg, platform))(c.a);
        // sensitivePath returns before building the targets when the subject key is null
        if (skey === null) globalThis.__lmapdcQueue = [];
        return { out: String(done(res)), skey: skey === null ? null : hex(skey) };
      }
      case 'R': {
        const path = c.plat === 1 ? win32 : posix;
        // the host computes the relative paths whenever a dataDir is given ('' included: relative to the cwd)
        const rel_a = c.data !== null ? path.relative(c.data, c.a) : '';
        const rel_b = c.data && c.data_real !== c.data ? path.relative(c.data_real, c.a) : null;
        globalThis.__lmapdcQueue = [c.data_real];
        const res = m.isToolResultFile(c.a, c.data === null ? undefined : c.data);
        globalThis.__lmapdcQueue = [];
        return { out: String(res), rel_a: hex(rel_a), rel_b: rel_b === null ? null : hex(rel_b) };
      }
      case 'Q': {
        const q = c.plat === 1 ? QW : QP;
        globalThis.__lmapdcQueue = [c.data_real];
        globalThis.__lmapdcRel = c.rel_b === null ? [c.rel_a] : [c.rel_a, c.rel_b];
        const res = q.isToolResultFile(c.a, c.data);
        globalThis.__lmapdcQueue = [];
        globalThis.__lmapdcRel = [];
        return { out: String(res) };
      }
      default: throw new Error(`bad case ${c.p}`);
    }
  });
}

const real = column(null);
const lower = String.prototype.toLowerCase;
String.prototype.toLowerCase = function () { return String(this).replace(/[A-Z]/g, ch => String.fromCharCode(ch.charCodeAt(0) + 32)); };
const keysets = {};
const spec = column(keysets);
String.prototype.toLowerCase = lower;
const rows = real.map((r, i) => ({ ...spec[i], real: r.out, spec: spec[i].out, out: undefined }));
process.stdout.write(JSON.stringify({ keysets, rows }) + '\n');
