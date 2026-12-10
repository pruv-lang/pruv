// LMAP-T output judge. Usage: node judge.mjs <lair copy dir> <cases.txt> -> one `<ts>|<spec>` line per case on stdout.
// run.py's lair copy holds chunks.ts: the judged line ranges of `splitText` (documents/chunker.ts) and `joinRangeParts`
// (documents/context.ts) at Lair dc75b4738 (asserted by number and sha256), and spec.ts: the same text with `trim()`
// stripping only the ASCII white space set 9..13 and 32 (KD-1 in README.md: the TS also strips Unicode spaces).
// Node strips the types and runs both as written.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const { splitText, joinRangeParts } = await import(pathToFileURL(join(lair, 'chunks.ts')).href);
const { splitText: splitSpec } = await import(pathToFileURL(join(lair, 'spec.ts')).href);

const unhex = w => Buffer.from(w.slice(1), 'hex').toString('utf8');
const hex = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const words = list => `${list.length}:${list.map(hex).join(',')}`;

const lines = [];
for (const line of readFileSync(casesPath, 'utf8').split('\n')) {
  if (line === '') continue;
  const w = line.split(' ');
  let t, s;
  if (w[0] === 'T') {
    const max = Number(w[1]);
    const text = unhex(w[2]);
    t = words(splitText(text, max));
    s = words(splitSpec(text, max));
  } else if (w[0] === 'J') t = hex(joinRangeParts(w.slice(1).map(unhex)));
  else throw new Error(`bad case ${line}`);
  lines.push(`${t}|${s ?? t}`);
}
process.stdout.write(lines.join('\n') + '\n');
