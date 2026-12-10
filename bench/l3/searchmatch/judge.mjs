// LMAP-X output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds match.ts (src/logic/search-match.ts at dc75b4738, whole file, asserted by range number and
// sha256) and spec.ts, which is match.ts with the Unicode rules in their port forms made by JS-syntax regex edits
// (KD-1 no NFC step, KD-2 ASCII lower-casing, KD-3 ASCII `\s`); README.md has the rows. Node strips the types.
// Words are hex UTF-8; a pathMatchScore result is the 16 hex digits of its IEEE-754 bits, so the compare is exact.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('match.ts');
const spec = await load('spec.ts');

const unhex = h => Buffer.from(h, 'hex').toString('utf8');
const hx = s => Buffer.from(s, 'utf8').toString('hex');
const bits = x => { const b = Buffer.alloc(8); b.writeDoubleBE(x); return b.toString('hex'); };

function one(m, c) {
  switch (c.p) {
    case 'T': return 'W' + m.searchTokens(unhex(c.t)).map(hx).join(',');
    case 'M': return String(m.matchScore(c.k.map(unhex), unhex(c.t)));
    case 'P': return bits(m.pathMatchScore(c.k.map(unhex), unhex(c.t)));
  }
  throw new Error('bad case ' + c.p);
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const lines = cases.map(c => `${one(ts, c)}\t${one(spec, c)}`);
process.stdout.write(lines.join('\n') + '\n');
