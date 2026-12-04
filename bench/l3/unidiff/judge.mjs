// LMAP-AO output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds lair.ts (src/backend/unified-diff.ts at 6b68cbdf, all 93 lines as written, asserted line by
// line, plus one added `export { stripPrefix };` line so the private helper can be called) and spec.ts, which is
// lair.ts with the port's rule (README KD-1: `trim()` and `\S` by ASCII whitespace 9..13 and 32). Node strips the
// types (the `import type` line goes with them) and runs the lines as written.
// Encodings (harness.rs prints the same): text is hex; summarizeDiff -> `P<paths hex ,>|K<kind codes ,>|A<added ,>|
// R<removed ,>|D<dropped>`, kind 0 modified / 1 added / 2 deleted / 3 renamed; stripPrefix -> `S<hex>`;
// withPatchPaths -> `W<paths hex ,>` (the paths of the result; the other fields are checked to be copied through).
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const unhex = h => Buffer.from(h, 'hex').toString('utf8');
const hx = s => Buffer.from(s, 'utf8').toString('hex');
const KINDS = ['modified', 'added', 'deleted', 'renamed'];
const code = k => { const i = KINDS.indexOf(k); if (i < 0) throw new Error('kind ' + k); return i; };

function one(m, c) {
  switch (c.p) {
    case 'S': {
      const r = m.summarizeDiff(unhex(c.d), c.limit);
      for (const x of r.changes) {
        if (Object.keys(x).join() !== 'path,kind,added,removed') throw new Error('fields ' + Object.keys(x));
        // counts past 2^53 would not be exact in JS; the port's i64 would differ (README: never reached)
        if (!Number.isSafeInteger(x.added) || !Number.isSafeInteger(x.removed)) throw new Error('count ' + JSON.stringify(c));
      }
      const ch = r.changes;
      return `P${ch.map(x => hx(x.path)).join(',')}|K${ch.map(x => code(x.kind)).join(',')}|A${ch.map(x => x.added).join(',')}`
        + `|R${ch.map(x => x.removed).join(',')}|D${r.dropped}`;
    }
    case 'X': return 'S' + hx(m.stripPrefix(unhex(c.t)));
    case 'W': {
      const changes = c.paths.map((p, i) => ({ path: unhex(p), kind: KINDS[i % 4], added: i, removed: 2 * i }));
      const before = JSON.stringify(changes);
      const roots = new Set(c.roots.map(unhex));
      const r = m.withPatchPaths(changes, c.patched.map(unhex), path => roots.has(path));
      if (JSON.stringify(changes) !== before) throw new Error('argument changed');
      if (r.length !== changes.length) throw new Error('length');
      r.forEach((x, i) => {
        if (x.kind !== changes[i].kind || x.added !== i || x.removed !== 2 * i) throw new Error('fields not copied');
      });
      return 'W' + r.map(x => hx(x.path)).join(',');
    }
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const lines = cases.map(c => `${one(ts, c)}\t${one(spec, c)}`);
process.stdout.write(lines.join('\n') + '\n');
