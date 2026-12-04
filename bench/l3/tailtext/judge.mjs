// LMAP-CX output judge. Usage: node judge.mjs <lair copy dir> <cases.txt> -> one `<ts>|<spec>` line per case.
// run.py's lair copy `lair.ts` holds the exact Lair lines (asserted line by line against a5814a70, README "Pieces"):
// src/backend/engine-import/tail.ts l110-112 (str), l131-134 (oneLine), l136-139 (validThread), l141-145 (clipBytes).
// The file's imports are not copied (they serve the fs / async half); Node strips the types and runs the lines as
// written. Cases (harness.rs reads the same): `O <max> <text>` oneLine, `V <text>` validThread, `C <max> <text>`
// clipBytes; a text is `-` for '' else the hex of its UTF-8 bytes. Results: the hex of the UTF-8 bytes of the text
// result (`-` for ''), or `T` / `F`. The spec column is the TS column except KD-1 (README): when `slice(0, max)` cuts
// inside a surrogate pair, the TS keeps a lone high surrogate (UTF-8 `EF BF BD` once encoded); the spec drops it.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);

const text = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const hex = s => Buffer.from(s, 'utf8').toString('hex') || '-';

function one(line) {
  const w = line.split(' ');
  if (w[0] === 'O') {
    const t = m.oneLine(text(w[2]), Number(w[1]));
    const last = t.length ? t.charCodeAt(t.length - 1) : 0;
    const spec = last >= 0xd800 && last <= 0xdbff ? t.slice(0, -1) : t;
    return `${hex(t)}|${hex(spec)}`;
  }
  if (w[0] === 'V') {
    if (m.str(text(w[1])) === undefined) throw new Error('str');
    const v = m.validThread(text(w[1])) ? 'T' : 'F';
    return `${v}|${v}`;
  }
  if (w[0] === 'C') {
    const t = hex(m.clipBytes(text(w[2]), Number(w[1])));
    return `${t}|${t}`;
  }
  throw new Error('bad case ' + line);
}

const cases = readFileSync(casesPath, 'utf8').split('\n').filter(Boolean);
process.stdout.write(cases.map(one).join('\n') + '\n');
