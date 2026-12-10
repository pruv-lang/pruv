// LMAP-CI / LMAP-YZ output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one result line (0 / 1) per case.
// run.py's lair copy holds lair.ts: the exact lines of src/logic/request-raise.ts (l1-14) and
// src/logic/approval-raise-offer.ts (l1-13, its two `import type` lines are erased by Node's type stripping) at dc75b4738,
// asserted by line number and sha256. Nothing else is loaded. No known differences: there is no spec judge.
// A case is [fn, args] with JS values described in JSON: null, true / false and strings as themselves, {"u":1}
// undefined, {"num":"<text>"} Number(text), {"big":"<text>"} BigInt(text), {"strobj":"<text>"} new String(text),
// {"obj":{field: value}} a plain object, {"arr":[values]} an array.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);

function val(d) {
  if (d === null || typeof d !== 'object') return d;
  if ('u' in d) return undefined;
  if ('num' in d) return Number(d.num);
  if ('big' in d) return BigInt(d.big);
  if ('strobj' in d) return new String(d.strobj);
  if ('arr' in d) return d.arr.map(val);
  const o = {};
  for (const [k, v] of Object.entries(d.obj)) o[k] = val(v);
  return o;
}

const { cases } = JSON.parse(readFileSync(casesPath, 'utf8'));
const lines = cases.map(([fn, a]) => {
  switch (fn) {
    case 'R': return m.requestRaisedToChange(val(a[0]));
    case 'G': return m.changesRaisedToChange(val(a[0]));
    case 'F': return m.raiseToFullAllowed(a[0], val(a[1]), a[2]);
    default: throw new Error('bad case ' + fn);
  }
}).map(r => {
  if (typeof r !== 'boolean') throw new Error('not a boolean: ' + String(r));
  return r ? '1' : '0';
});
process.stdout.write(lines.join('\n') + '\n');
