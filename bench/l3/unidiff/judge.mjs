// LMAP-ACI output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case.
// run.py's lair copy holds lair.ts (src/backend/unified-diff.ts at dc75b4738, all lines as written, asserted by
// number and sha256, plus one added `export { stripPrefix };` line so the private helper can be called) and spec.ts,
// which is lair.ts with the port's rule (README KD-1: trimming and the non-space class by ASCII whitespace 9..13 and
// 32). Node strips the types (the `import type` line goes with them) and runs the lines as written.
// Encodings (harness.rs prints the same): text is hex; a change is `<path hex>:<kind>:<added>:<removed>`;
// summarizeDiff -> `C<changes ,>|D<dropped>`; stripPrefix -> `S<hex>`; withPatchPaths -> `W<changes ,>` (the fields
// other than the path are also checked to be copied through).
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
const row = x => {
  if (Object.keys(x).join() !== 'path,kind,added,removed') throw new Error('fields ' + Object.keys(x));
  if (!KINDS.includes(x.kind)) throw new Error('kind ' + x.kind);
  // counts past 2^53 would not be exact in JS (README: never reached)
  if (!Number.isSafeInteger(x.added) || !Number.isSafeInteger(x.removed)) throw new Error('count');
  return `${hx(x.path)}:${x.kind}:${x.added}:${x.removed}`;
};

function one(m, c) {
  switch (c.p) {
    case 'S': {
      const r = m.summarizeDiff(unhex(c.d), c.limit);
      return `C${r.changes.map(row).join(',')}|D${r.dropped}`;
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
      return 'W' + r.map(row).join(',');
    }
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const lines = cases.map(c => `${one(ts, c)}\t${one(spec, c)}`);
process.stdout.write(lines.join('\n') + '\n');
