// LMAP-R output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>|<spec>|<mixed>` line per case.
// run.py's lair copy holds three modules built from the exact source lines at 657ef63e (asserted line by line there):
//   memtext.ts        the lines as written (LINE_BREAK + sectionOf, normalizeMemoryText, lastPlanBlock, execToken);
//   memtext_spec.ts   the same lines with the port's ASCII rules: `.trim()` -> `.trimAscii()`, `.toLowerCase()` ->
//                     `.lowerAscii()`, `\s` -> its ASCII part (normalize keeps U+2028 / U+2029, its line breaks);
//   memtext_mixed.ts  only the trim / `\s` rule replaced (Unicode `toLowerCase` kept), to tell KD-1 from KD-2.
// Each column is `N` (undefined / null) or `S` + the UTF-8 hex of the string.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const WS = /^[\t\n\v\f\r ]+|[\t\n\v\f\r ]+$/g;
Object.defineProperty(String.prototype, 'trimAscii', { value() { return this.replace(WS, ''); } });
Object.defineProperty(String.prototype, 'lowerAscii', { value() { return this.replace(/[A-Z]/g, ch => ch.toLowerCase()); } });

const load = async name => import(pathToFileURL(join(lair, name)).href);
const ts = await load('memtext.ts');
const spec = await load('memtext_spec.ts');
const mixed = await load('memtext_mixed.ts');

const show = v => (v === undefined || v === null ? 'N' : 'S' + Buffer.from(v, 'utf8').toString('hex'));
const call = (m, c) => {
  switch (c.p) {
    case 'S': return m.sectionOf(c.text, c.title);
    case 'M': return m.normalizeMemoryText(c.text);
    case 'P': return m.lastPlanBlock(c.text);
    case 'E': return m.execToken(c.text);
    default: throw new Error(`bad case ${c.p}`);
  }
};

const lines = [];
for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  lines.push(`${show(call(ts, c))}|${show(call(spec, c))}|${show(call(mixed, c))}`);
}
process.stdout.write(lines.join('\n') + '\n');
