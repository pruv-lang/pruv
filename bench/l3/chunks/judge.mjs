// LMAP-T output judge. Usage: node judge.mjs <lair copy dir> <cases.txt> -> one `<ts>|<spec>` line per case on stdout.
// run.py's lair copy holds chunks.ts: the exact source lines of `splitText` (documents/chunker.ts) and `joinRangeParts`
// (documents/context.ts) at 657ef63e (asserted line by line), plus one export line. Node strips the types and runs them
// as written. The spec column is the TS column except for `splitText`, where `trim()` strips only the ASCII white space
// set 9..13 and 32 (KD-1 in README.md: the TS `trim()` also strips Unicode spaces).
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const { splitText, joinRangeParts } = await import(pathToFileURL(join(lair, 'chunks.ts')).href);

const unhex = w => Buffer.from(w.slice(1), 'hex').toString('utf8');
const hex = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const words = list => `${list.length}:${list.map(hex).join(',')}`;

// KD-1 spec: the same algorithm with an ASCII-only trim.
const asciiTrim = s => s.replace(/^[\t\n\v\f\r ]+|[\t\n\v\f\r ]+$/g, '');
function specSplit(text, max) {
  const out = [];
  let rest = asciiTrim(text);
  while (rest.length > max) {
    let cut = rest.lastIndexOf('\n', max);
    if (cut < max * 0.5) cut = rest.lastIndexOf(' ', max);
    if (cut < max * 0.5) cut = max;
    const code = rest.charCodeAt(cut - 1);
    if (code >= 0xd800 && code <= 0xdbff) cut -= 1;
    out.push(asciiTrim(rest.slice(0, cut)));
    rest = asciiTrim(rest.slice(cut));
  }
  if (rest) out.push(rest);
  return out.filter(Boolean);
}

const lines = [];
for (const line of readFileSync(casesPath, 'utf8').split('\n')) {
  if (line === '') continue;
  const w = line.split(' ');
  let t, s;
  if (w[0] === 'T') {
    const max = Number(w[1]);
    const text = unhex(w[2]);
    t = words(splitText(text, max));
    s = words(specSplit(text, max));
  } else if (w[0] === 'J') t = hex(joinRangeParts(w.slice(1).map(unhex)));
  else throw new Error(`bad case ${line}`);
  lines.push(`${t}|${s ?? t}`);
}
process.stdout.write(lines.join('\n') + '\n');
