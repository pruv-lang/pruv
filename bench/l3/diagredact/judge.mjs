// LMAP-AZ / LMAP-AAB output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one line per case on stdout.
// run.py's lair copy holds lair.ts: the source lines of src/backend/diagnostics.ts at dc75b4738 (the three marks
// at 11-14, `Redactions` at 47 and `redact` at 249-280), asserted by number and sha256, plus one appended line exporting the
// marks. node:os is never imported: every case passes `home`, so the `homedir()` default is never evaluated. Node
// strips the types and runs the lines as written.
// Encodings (harness.rs prints the same): `C` -> the three marks as hex, `,`-joined; `R` -> the redacted text as hex
// (`-` when empty) `|` secrets,emails,paths. Case text is chunks `<hex>*<count>` joined by `,` (harness.rs text_of).
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);

const unhex = h => h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8');
const hex = s => s === '' ? '-' : Buffer.from(s, 'utf8').toString('hex');
const textOf = t => t === '-' ? '' : t.split(',').map(c => { const [h, k] = c.split('*'); return unhex(h).repeat(Number(k)); }).join('');

function one(c) {
  switch (c.p) {
    case 'C': return [m.REDACTED, m.EMAIL, m.HOME].map(hex).join(',');
    case 'R': {
      const r = m.redact(textOf(c.text), unhex(c.home));
      const { secrets, emails, paths } = r.redactions;
      return `${hex(r.text)}|${secrets},${emails},${paths}`;
    }
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
for (const c of cases) process.stdout.write(`${one(c)}\n`);
