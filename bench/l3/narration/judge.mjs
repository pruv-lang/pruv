// LMAP-ACX output judge, Lair dc75b4738. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line
// per case on stdout. run.py's lair copy holds narration.ts (src/logic/narration.ts lines 6-126, checked by sha256) and
// spec.ts, which is narration.ts with ASCII `trim()` / `\s` (KD-1, README). Node strips the types and runs the lines.
// Texts are hex UTF-8; stripMarkers gives `S<hex>`, splitProgress gives `S<body>;W<progress>,..;B<endsWithProgress>`.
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
    case 'P': {
      const r = m.splitProgress(text, streaming);
      return `S${hx(r.body)};W${r.progress.map(hx).join(',')};B${r.endsWithProgress ? 1 : 0}`;
    }
  }
  throw new Error('bad case ' + c.p);
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const lines = cases.map(c => `${one(ts, c)}\t${one(spec, c)}`);
process.stdout.write(lines.join('\n') + '\n');
