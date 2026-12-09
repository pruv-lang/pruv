import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Runs the exact Lair lines (src/remote/phone-events.ts settingsText1 148-153 and src/remote/phone-shapes.ts
// withoutNullAccounts 1713-1715, assembled and sha256-checked by run.py) and prints, per case, the harness wire line,
// the answer and its known-difference tag, separated by tabs. The host side lives here: JSON.stringify(body) is the
// text the port reads.
// Lanes: the Lair lane is settingsText1(body) as Lair runs it; the spec lane is the same answer under the port's
// judged range. Known difference KD-WA2: pkgs/json (and the hand reader) stop at 128 levels of nesting, so a body
// nested deeper reads as no JSON and the port answers undefined; the spec lane answers undefined there. Every other
// case must get the same answer on both lanes (an unexplained difference stops the run).
const [source, data] = process.argv.slice(2);
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';

const javascript = stripTypeScriptTypes(readFileSync(source, 'utf8'), { mode: 'strip' });
const api = await import('data:text/javascript;base64,' + Buffer.from(javascript).toString('base64'));

const nesting = value => value !== null && typeof value === 'object'
  ? 1 + Math.max(0, ...Object.values(value).map(nesting)) : 0;

const cases = JSON.parse(readFileSync(data, 'utf8'));
const lines = [];
for (const [i, c] of cases.entries()) {
  if (c.body === null) throw new Error(`case ${i}: a null body is outside the judged range (KD-WA1)`);
  const text = JSON.stringify(c.body);
  const out = api.settingsText1(JSON.parse(text));
  const lair = out === undefined ? '~' : hex(out);
  const deep = nesting(c.body) > 128;
  const spec = deep ? '~' : lair;
  const tag = spec !== lair ? 'KD-WA2' : '-';
  if (deep !== c.deep) throw new Error(`case ${i}: nesting flag disagrees with the generator`);
  lines.push(`S ${hex(text)}\t${spec}\t${tag}\t${lair}`);
}
console.log(lines.join('\n'));
