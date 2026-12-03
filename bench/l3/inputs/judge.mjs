// LMAP-B output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one expected line per case on stdout.
// The three checks sit in files that import valibot and other app modules, so the judge cuts the exact source text of
// each check out of the 657ef63e copy, strips the types (node:module stripTypeScriptTypes) and runs that text as is.
// Cut points: common.ts `export const validEffort = ...;` (one line), memory-split.ts `function clip(...) {...}`,
// schema.ts `const UNSAFE_CHARS`, `const RESERVED` and `export function plainFileName(...) {...}`.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [lair, casesPath] = process.argv.slice(2);
const read = f => readFileSync(join(lair, f), 'utf8');

function cut(text, re, what) {
  const m = text.match(re);
  if (!m) throw new Error(`judge: cannot find ${what}`);
  return m[0];
}
// From a start line to the first line that is exactly `}` (a top-level function block).
const block = (text, start, what) => cut(text, new RegExp(`^${start}[^]*?^\\}$`, 'm'), what);

const common = read('src/backend/inputs/common.ts');
const split = read('src/backend/migrate/memory-split.ts');
const schema = read('src/backend/transfer/schema.ts');
const source = [
  "import { basename } from 'node:path';",
  cut(common, /^export const validEffort = .*$/m, 'validEffort'),
  block(split, 'function clip\\(', 'clip'),
  'export { clip };',
  cut(schema, /^const UNSAFE_CHARS = .*$/m, 'UNSAFE_CHARS'),
  cut(schema, /^const RESERVED = .*$/m, 'RESERVED'),
  block(schema, 'export function plainFileName\\(', 'plainFileName'),
].join('\n');
const js = stripTypeScriptTypes(source);
const { validEffort, clip, plainFileName } = await import('data:text/javascript,' + encodeURIComponent(js));

const str = units => String.fromCharCode(...units);
function jsValue(v) {
  switch (v.t) {
    case 'str': return str(v.u);
    case 'num': return v.v;
    case 'null': return null;
    case 'undef': return undefined;
    case 'bool': return v.v;
    case 'arr': return [str(v.u)];
    case 'obj': return { length: v.v };
    default: throw new Error(`bad value ${JSON.stringify(v)}`);
  }
}

const out = [];
for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  if (c.p === 'E') out.push(String(validEffort(jsValue(c.v))));
  else if (c.p === 'C') out.push(String(clip(str(c.u), c.max).length));
  else if (c.p === 'F') out.push(String(plainFileName(str(c.u))));
  else throw new Error(`bad case ${c.p}`);
}
process.stdout.write(out.join('\n') + '\n');
