// LMAP-CQ output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one result line per case.
// run.py's lair copy `lair.ts` holds (asserted line by line against the Lair checkout at f5eacd9d, README "Pieces"):
//   src/shared/engine-text.ts l44 (EngineTextEntry, a type) and l54-58 (engineText), src/shared/request-budget.ts l93
//   (AUTO_CONTINUE_MAX), src/backend/auto-continue.ts l129-151 (AUTO_CONTINUE_TEXT and autoContinueText) as written.
//   Their imports are not copied (WorkCard is a type; engine-text.ts's other imports serve other entries).
// Case encodings (harness.rs reads the same): `T <lang> <round> <deliverable> <done> <verify>`; lang is ko / en; a text
// is `-` for '' else the hex of its UTF-8 bytes; a list is `.` when empty, else its texts joined by ','; verify is `~`
// when card.verify is absent, `.` when empty, else `<status letter><text>` items joined by ',' (p planned, d done,
// s skipped). Result: the hex of the UTF-8 bytes of autoContinueText(card, round, lang).
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);

const text = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const list = w => (w === '.' ? [] : w.split(',').map(text));
const STATUS = { p: 'planned', d: 'done', s: 'skipped' };

function one(line) {
  const w = line.split(' ');
  if (w[0] !== 'T') throw new Error('bad case ' + line);
  const card = { deliverable: text(w[3]), done: list(w[4]), updatedAt: '2026-12-04T00:00:00.000Z' };
  if (w[5] !== '~') card.verify = w[5] === '.' ? [] : w[5].split(',').map(x => ({ status: STATUS[x[0]], label: text(x.slice(1)) }));
  return Buffer.from(m.autoContinueText(card, Number(w[2]), w[1]), 'utf8').toString('hex');
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8')).cases;
process.stdout.write(cases.map(one).join('\n') + '\n');
