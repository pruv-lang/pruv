// LMAP-BH output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<kd3>\t<kd1>\t<spec>` line
// per case. run.py's lair copy holds lair.ts (the exact source lines of src/backend/engine-source.ts at 7afd7290, asserted
// line by line: NPM_PACKAGES 65-76, norm 84-88, inside 90-92, contains 94-96, same 98-100, unsetOr 102-106, npmRoot
// 117-134, brewCask 136-145, quoteForCommand 147-151, parseGrokCli 180-208, plus one appended line exporting the
// private fns), kd3.ts (lair.ts with README KD-3: `toLowerCase()` keeps `İ` (U+0130) one unit, so the npmRoot /
// brewCask offsets do not shift), kd1.ts (kd3.ts with KD-1: `trim()` / `\s` of ASCII white space only) and spec.ts
// (kd1.ts with KD-2: `toLowerCase()` of A-Z only). Node strips the types and runs the lines as written.
// Encodings (harness.rs prints the same): text is hex (`-` for empty); bools 0 / 1; `N` -> norm hex; `I` / `C` / `S` /
// `U` -> bool; `R` -> `S<root>,<modules>` or `N-,-`; `B` -> `S<prefix>,<cask>` or `N-,-`; `Q` -> hex;
// `G` -> `<installer or _>|<channel or _>|<ambiguous>`.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const mods = [await load('lair.ts'), await load('kd3.ts'), await load('kd1.ts'), await load('spec.ts')];

const unhex = h => h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8');
const hex = s => Buffer.from(s, 'utf8').toString('hex') || '-';
// chunks `<hex>*<count>` joined by `,` (harness.rs text_of)
const textOf = t => t === '-' ? '' : t.split(',').map(c => { const [h, k] = c.split('*'); return unhex(h).repeat(Number(k)); }).join('');
const ENGINES = ['claude', 'codex', 'grok', 'opencode', 'agy', 'qwen', 'kiro', 'gemini', 'copilot', 'cursor'];
const b = x => x ? '1' : '0';
const fail = (why, c) => { throw new Error(why + ': ' + JSON.stringify(c).slice(0, 300)); };

function one(m, c) {
  const w = !!c.win;
  switch (c.p) {
    case 'N': return hex(m.norm(textOf(c.a), w));
    case 'I': return b(m.inside(textOf(c.a), textOf(c.b), w));
    case 'C': return b(m.contains(textOf(c.a), textOf(c.b), w));
    case 'S': return b(m.same(textOf(c.a), textOf(c.b), w));
    case 'U': return b(m.unsetOr(c.a === 'u' ? undefined : textOf(c.a), textOf(c.b), w));
    case 'R': {
      const r = m.npmRoot(textOf(c.a), ENGINES[c.e], w);
      return r === undefined ? 'N-,-' : `S${hex(r.root)},${hex(r.modules)}`;
    }
    case 'B': {
      const r = m.brewCask(textOf(c.a), ENGINES[c.e], w);
      return r === undefined ? 'N-,-' : `S${hex(r.prefix)},${hex(r.cask)}`;
    }
    case 'Q': return hex(m.quoteForCommand(textOf(c.a), w));
    case 'G': {
      const r = m.parseGrokCli(textOf(c.a));
      for (const k of Object.keys(r)) if (!['installer', 'channel', 'ambiguous'].includes(k)) fail('stray field ' + k, c);
      if ('ambiguous' in r && r.ambiguous !== true) fail('ambiguous present but not true', c);
      const s = x => x === undefined ? '_' : hex(x);
      return `${s(r.installer)}|${s(r.channel)}|${b(r.ambiguous)}`;
    }
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
for (const c of cases) process.stdout.write(mods.map(m => one(m, c)).join('\t') + '\n');
