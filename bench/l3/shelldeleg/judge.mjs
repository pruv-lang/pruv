// LMAP-AJ output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds shelldeleg.ts (src/backend/shell-delegation-check.ts at dc75b4738, lines 30..427: the code
// after the header comment, asserted by number and sha256) and spec.ts, which is the same lines with ASCII `\s` /
// `trim()` (KD-1) and ASCII `toLowerCase()` (KD-2), README. Node strips the types and runs the lines.
// Texts are hex UTF-8; a key list is `k<hex>` items. Results: `N0` / `H<kind><hex>` (target, kind 1 script 2 engine),
// `N` / `S<hex>` (mark, key), `W<hex>,..` (shellScripts, configured keys).
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('shelldeleg.ts');
const spec = await load('spec.ts');

const unhex = h => Buffer.from(h, 'hex').toString('utf8');
const hx = s => Buffer.from(s, 'utf8').toString('hex');

function one(m, c) {
  const text = unhex(c.t), platform = c.w === 1 ? 'win32' : 'linux';
  m.configureShellScripts(c.k.map(k => unhex(k.slice(1))));
  switch (c.p) {
    case 'T': {
      const hit = m.shellDelegationTarget(text, platform);
      return hit === undefined ? 'N0' : `H${hit.kind === 'script' ? 1 : 2}${hx(hit.name)}`;
    }
    case 'M': {
      const name = m.shellDelegationMark(text, platform);
      return name === undefined ? 'N' : 'S' + hx(name);
    }
    case 'K': return 'S' + hx(m.shellScriptKey(text));
    case 'C': return 'W' + m.shellScripts().map(hx).join(',');
    case 'D': return 'W' + m.shellScripts().map(n => hx(m.shellScriptKey(n))).join(',');
  }
  throw new Error('bad case ' + c.p);
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const lines = cases.map(c => `${one(ts, c)}\t${one(spec, c)}`);
process.stdout.write(lines.join('\n') + '\n');
