// LMAP-CS output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>\t<kd>` line per case.
// run.py's lair copy holds (asserted against the Lair checkout at 17101ad5, README "Pieces"):
//   posix.ts / win.ts       src/backend/delegation-paths.ts lines 4-15 as written, after a header binding `isAbsolute`
//                           to `path.posix.isAbsolute` / `path.win32.isAbsolute` (line 2 imports the host OS one)
//   spec.posix.ts / ...     KD-1: clipText cuts before a surrogate pair instead of inside it
// The kd column: KD1 when lair and spec differ, '-' otherwise. The port is judged against spec.
// Encodings (harness.rs prints the same): O `<ok 0|1>|<list>` where a list is `k` + the hex of each part's UTF-8
// bytes joined by ',' ('-' when undefined); I `0|1`; C the hex of the UTF-8 bytes ('-' when empty; a lone surrogate
// is written as EF BF BD, as Buffer does).
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const mods = [];
for (const p of ['', 'spec.']) mods.push({ posix: await load(p + 'posix.ts'), win: await load(p + 'win.ts') });

const unhex = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const hx = s => (s === '' ? '-' : Buffer.from(s, 'utf8').toString('hex'));
const lst = v => (v.length ? v.map(s => 'k' + (s === '' ? '' : Buffer.from(s, 'utf8').toString('hex'))).join(',') : '-');

function one(m, c) {
  const mod = c.win ? m.win : m.posix;
  switch (c.p) {
    case 'O': {
      const r = mod.safeParts(unhex(c.path));
      return r === undefined ? '0|-' : '1|' + lst(r);
    }
    case 'I': return mod.inScope(unhex(c.path), unhex(c.scope)) ? '1' : '0';
    case 'C': return hx(mod.clipText(unhex(c.path), c.max));
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const lines = cases.map(c => {
  const raw = mods.map(m => one(m, c));
  return `${raw[0]}\t${raw[1]}\t${raw[0] !== raw[1] ? 'KD1' : '-'}`;
});
process.stdout.write(lines.join('\n') + '\n');
