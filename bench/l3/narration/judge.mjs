// LMAP-AA output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds narration.ts (the exact source lines of src/logic/narration.ts at 657ef63e from `const MARK`
// to the end of stripMarkers, asserted line by line; the type import and reply-blocks import are not among them) and
// spec.ts, which is narration.ts with ASCII `trim()` / `\s` (KD-1, README). Node strips the types and runs the lines.
// Texts are hex UTF-8; a result is `S<hex>` (body / stripMarkers), `B0` / `B1` (endsWithProgress) or `W<hex>,<hex>..`.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('narration.ts');
const spec = await load('spec.ts');

const unhex = h => Buffer.from(h, 'hex').toString('utf8');
const hx = s => Buffer.from(s, 'utf8').toString('hex');

function one(m, c) {
  const text = unhex(c.t), streaming = c.s === 1;
  switch (c.p) {
    case 'S': return 'S' + hx(m.stripMarkers(text));
    case 'B': return 'S' + hx(m.splitProgress(text, streaming).body);
    case 'E': return m.splitProgress(text, streaming).endsWithProgress ? 'B1' : 'B0';
    case 'P': return 'W' + m.splitProgress(text, streaming).progress.map(hx).join(',');
  }
  throw new Error('bad case ' + c.p);
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const lines = cases.map(c => `${one(ts, c)}\t${one(spec, c)}`);
process.stdout.write(lines.join('\n') + '\n');
