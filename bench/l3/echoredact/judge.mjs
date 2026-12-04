// LMAP-CM output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one result line per case.
// run.py's lair copy `lair.ts` holds (asserted against the Lair checkout at f5eacd9d, README "Pieces"):
//   src/backend/automation/local-command.ts line 27 (SHELL_DIAGNOSTIC), src/backend/schedule-precheck.ts line 8
//   (PRECHECK_TIMEOUT_MS) and lines 15-22 (redactCommandEcho) as written. The import of schedule-precheck.ts line 1 is
//   not copied: line 27 defines SHELL_DIAGNOSTIC in the copy itself, and the rest of the import is not used by l15-22.
// Case encodings (harness.rs reads the same): a text is `-` for '', else the hex of its UTF-8 bytes.
// Cases: `T` -> PRECHECK_TIMEOUT_MS; `R <text> <command>` -> redactCommandEcho(text, command) in the same encoding;
// `D <line>` -> SHELL_DIAGNOSTIC.test(line) as 1 / 0.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);

const field = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const enc = s => Buffer.from(s, 'utf8').toString('hex') || '-';

function one(line) {
  const w = line.split(' ');
  switch (w[0]) {
    case 'T': return String(m.PRECHECK_TIMEOUT_MS);
    case 'R': return enc(m.redactCommandEcho(field(w[1]), field(w[2])));
    case 'D': return m.SHELL_DIAGNOSTIC.test(field(w[1])) ? '1' : '0';
    default: throw new Error('bad case ' + line);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8')).cases;
process.stdout.write(cases.map(one).join('\n') + '\n');
