// LMAP-NV output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds lair.ts and spec.ts (identical: no known difference row changes this module): a host prelude
// (fake lstat / access / realpath / within / sensitivePath / pathState / withinPath / mapLimit / wire, per-case hooks),
// then the exact source lines of src/backend/session-file-checks.ts (the concurrency const, checkSessionFileItems,
// placeFileItems), each range asserted by hash at the pinned Lair commit. Node strips the types and runs the lines as
// written. Case forms (harness.rs `case!`):
//   V <flags> <err> <rerr>  one item through checkSessionFileItems. flags: the packed input of the README with bits 9-11
//                           clear; err: raw lstat error index (when lstat fails), rerr: raw access error index.
//                           Output: the packed verdict (available, problem, note, modifiedAt set, size set).
//   L <root hex|-> <folder hex> <sep>  one item through placeFileItems (sep 1 posix, 0 windows separators)
//                           Output: t<temporary>i<inside>f<folder digest>
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');

// `sep` is one global getter (the prelude of the module loaded last wins), so both modules' hooks follow one value.
const setSep = v => { ts.hooks.sep = v; spec.hooks.sep = v; };
const ERR = [undefined, 'EACCES', 'EPERM', 'ENOENT', 'ENOTDIR', 'EIO', 'ELOOP'];
const RERR = [undefined, 'EACCES', 'EPERM', 'EIO'];
const unhex = h => h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8');
function dig(s) {
  const b = Buffer.from(s, 'utf8');
  if (b.length <= 64) return b.toString('hex');
  let h = 0x811c9dc5;
  for (const c of b) { h ^= c; h = Math.imul(h, 0x01000193) >>> 0; }
  return `#${b.length}:${h.toString(16).padStart(8, '0')}`;
}

async function verdict(m, c) {
  const f = Number(c.flags);
  const bit = k => (f >> k) & 1;
  const hooks = m.hooks;
  setSep('/');
  hooks.inRoot = bit(4) === 1;
  hooks.outsideProject = bit(5) === 1;
  hooks.info = bit(6) === 1 ? { file: bit(7) === 1, link: bit(8) === 1 } : null;
  hooks.errno = ERR[c.err];
  hooks.readCode = RERR[c.rerr];
  hooks.sensitive = bit(13) === 1;
  hooks.stateOk = bit(14) === 1;
  const item = { kind: bit(1) ? 'attachment' : bit(15) ? 'result' : 'other', mode: bit(2) ? 'copy' : 'link',
    ...(bit(12) ? { via: 'generated' } : {}), path: '/d/f', sessionId: 's' };
  await m.checkSessionFileItems([item], { root: bit(3) ? '/r' : null, forRestart: bit(0) === 1, dataDir: '/data', outsideProject: () => hooks.outsideProject });
  const problem = item.problem === 'denied' ? 1 : item.problem === 'missing' ? 2 : 0;
  const note = item.note === '민감한 위치' ? 1 : item.note === '작업 폴더 밖' ? 2 : 0;
  return String((item.available ? 1 : 0) + problem * 2 + note * 8 + (item.modifiedAt !== undefined ? 32 : 0) + (item.size !== undefined ? 64 : 0));
}

async function place(m, c) {
  const root = unhex(c.root);
  const folder = unhex(c.folder);
  setSep(c.sep === '1' ? '/' : '\\');
  const item = { path: folder.endsWith(m.hooks.sep) ? folder + 'f' : folder + m.hooks.sep + 'f', sessionId: 's' };
  await m.placeFileItems([item], root ? [{ id: 's', projectPath: root }] : []);
  const p = item.place;
  return `t${p.temporary ? 1 : 0}i${p.inside ? 1 : 0}f${dig(p.folder)}`;
}

const one = (m, c) => c.p === 'V' ? verdict(m, c) : place(m, c);
const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const out = [];
for (const c of cases) out.push(`${await one(ts, c)}\t${await one(spec, c)}\n`);
process.stdout.write(out.join(''));
