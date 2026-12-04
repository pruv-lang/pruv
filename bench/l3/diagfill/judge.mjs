// LMAP-CJ output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one result line per case.
// run.py's lair copy `lair.ts` holds src/remote/diagnosis.ts lines 6-43 as written (asserted against the Lair checkout at
// cabeafa5 by line number, first line and hash, README "Pieces"); line 1 (`import type { WireText }`) is left out, the
// interface's reference to it is a type only and is stripped. The TS has no known differences, so there is no spec copy.
// Case encodings (harness.rs reads the same): C (the stage count), A i / L i / R i (stage name / stage label / result
// label at code i, the text as the hex of its UTF-8 bytes, '-' when empty), F steps (each known step as
// `<hex stage>:<hex step JSON>`, joined by ',', '-' when empty) -> the hex of JSON.stringify(fillDiagnosis(steps)).
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);

const hx = s => Buffer.from(s, 'utf8').toString('hex') || '-';
const unhex = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
// result codes are the table order of DIAGNOSIS_RESULT_LABEL's keys
const results = Object.keys(m.DIAGNOSIS_RESULT_LABEL);

function one(line) {
  const w = line.split(' ');
  switch (w[0]) {
    case 'C': return String(m.DIAGNOSIS_STAGES.length);
    case 'A': return hx(m.DIAGNOSIS_STAGES[Number(w[1])] ?? '');
    case 'L': return hx(m.DIAGNOSIS_LABEL[m.DIAGNOSIS_STAGES[Number(w[1])]] ?? '');
    case 'R': return hx(m.DIAGNOSIS_RESULT_LABEL[results[Number(w[1])]] ?? '');
    case 'F': {
      const steps = w[1] === '-' ? [] : w[1].split(',').map(p => JSON.parse(unhex(p.split(':')[1])));
      return hx(JSON.stringify(m.fillDiagnosis(steps)));
    }
    default: throw new Error('bad case ' + line);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8')).cases;
process.stdout.write(cases.map(one).join('\n') + '\n');
