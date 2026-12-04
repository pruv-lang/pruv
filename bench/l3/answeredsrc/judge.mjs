// LMAP-CG output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one result line per case.
// run.py's lair copy `lair.ts` holds (asserted against the Lair checkout at cabeafa5, README "Pieces"):
//   src/logic/answered-source.ts line 4 (LEGACY_LOCAL_ANSWER) and lines 13-18 (answeredSource) as written. The type
//   import of line 1 is not copied: `Pick<Approval, ...>` and `AnsweredSource` are types only, stripped by Node.
// Case encodings (harness.rs reads the same): a field is `~` when absent (the key is not set), `-` for '', else the hex
// of its UTF-8 bytes. Results: C the codes and the hex of LEGACY_LOCAL_ANSWER joined by ','; A the result as
// JSON.stringify writes it (key order included).
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);

const field = h => (h === '~' ? undefined : h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));

function one(line) {
  const w = line.split(' ');
  switch (w[0]) {
    // the host's codes: from absent 0, local 1, device 2, other 3; kinds null 0, local 1, device 2, legacy 3
    case 'C': return '0,1,2,3,0,1,2,3,' + Buffer.from(m.LEGACY_LOCAL_ANSWER, 'utf8').toString('hex');
    case 'A': {
      const a = {};
      const names = ['answeredFrom', 'answeredBy', 'answeredDevice'];
      for (let i = 0; i < 3; i++) { const v = field(w[i + 1]); if (v !== undefined) a[names[i]] = v; }
      return JSON.stringify(m.answeredSource(a));
    }
    default: throw new Error('bad case ' + line);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8')).cases;
process.stdout.write(cases.map(one).join('\n') + '\n');
