// LMAP-BZ output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one result line per case.
// run.py's lair copy `lair.ts` holds (asserted against the Lair checkout at 653ace14, README "Pieces"):
//   src/backend/skill-catalog.ts lines 31-40 (isOfficialSkillSource) as written, and lines 22-23 (the empty test and
//   the name pick of catalogTranslation) verbatim inside a glue fn whose `list` is the entry names as `{ name }` items;
//   node:crypto and the catalog JSON are not loaded. The TS has no known differences (README), so there is no spec copy.
// Case encodings (harness.rs reads the same): a text is the hex of its UTF-8 bytes ('-' when empty), a name list the
// hexes joined by ',' ('-' when empty). Results: C the codes joined by ',', S 0 / 1, N the entry index (-1 = undefined).
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);

const unhex = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const unlist = h => (h === '-' ? [] : h.split(',').map(unhex));

function one(line) {
  const w = line.split(' ');
  switch (w[0]) {
    // the host's codes: claude 0, codex 1, grok 2, agy 3, other 4; plugin 0, system 1, other 2
    case 'C': return '0,1,2,3,4,0,1,2';
    case 'S': return m.isOfficialSkillSource(unhex(w[1]), unhex(w[2]), w[3] === '1' ? unhex(w[4]) : undefined) ? '1' : '0';
    case 'N': { const r = m.pickGlue(unlist(w[1]), unlist(w[2])); return String(r === undefined ? -1 : r); }
    default: throw new Error('bad case ' + line);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8')).cases;
process.stdout.write(cases.map(one).join('\n') + '\n');
