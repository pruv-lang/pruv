// LMAP-AI output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds lair.ts (the exact source lines of the six Lair pieces at 657ef63e, asserted line by line,
// csv.ts first with its `import type` of protocol.ts, which holds the ImportLogin line) and spec.ts, which is lair.ts with
// the port's rules (README KD rows: KD-1 ASCII `\s` / trim, KD-2 ASCII lower-casing, KD-3 no lone high surrogate at the
// 200-unit cut). Node strips the types and runs the lines as written.
// Encodings (harness.rs prints the same): text and bytes are hex; parseCsv -> `R` + rows `;`-joined, a row its cells as
// `.hex`; mapPasswordRows -> `null` or `I` + items `;`-joined, an item `.url.username.password` + `.otpauth` or `!`;
// zipUncompressedTotal -> the number, `null`, or `inf` for Infinity.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const bytes = h => Buffer.from(h, 'hex');
const unhex = h => bytes(h).toString('utf8');
const hx = s => Buffer.from(s, 'utf8').toString('hex');

function one(m, c) {
  switch (c.p) {
    case 'C': return 'R' + m.parseCsv(unhex(c.t)).map(r => r.map(x => '.' + hx(x)).join('')).join(';');
    case 'P': {
      const res = m.mapPasswordRows(c.rows.map(r => r.map(unhex)));
      if (res === null) return 'null';
      return 'I' + res.items.map(it => `.${hx(it.url)}.${hx(it.username)}.${hx(it.password)}`
        + (it.otpauth === undefined ? '!' : '.' + hx(it.otpauth))).join(';');
    }
    case 'Z': {
      const v = m.zipUncompressedTotal(bytes(c.t));
      return v === null ? 'null' : v === Infinity ? 'inf' : String(v);
    }
    case 'B': return String(m.looksBinary(new Uint8Array(bytes(c.t))));
    case 'S': return hx(m.safeDownloadName(unhex(c.t)));
    case 'K': return String(m.completionBlockedName(unhex(c.t)));
  }
  throw new Error('bad case ' + c.p);
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const lines = cases.map(c => `${one(ts, c)}\t${one(spec, c)}`);
process.stdout.write(lines.join('\n') + '\n');
