// LMAP-DL output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> `<spec output>\t<KD tags>` per case.
// run.py's lair copy holds lair.ts: the exact source lines of src/logic/board-changes.ts at 2b94c19e (the whole file but
// the type import), asserted against the file, so nothing else of Lair is loaded. Node strips the types and runs the
// lines as written.
// Spec judge (README KD rows): the TS output with every revision that is not an integer number replaced by 0 (KD-1) and
// every card id that is not a string replaced by '' (KD-2). The tag column names the rows that changed the output.
// Values in cases: ['s', hex] a string, ['i', n] / ['f', x] a number, ['nan'] / ['inf'] / ['ninf'], ['u'] undefined,
// ['n'] null, ['t'] true, ['z'] false, ['a', [values]] an array, ['obj', {field: value}] an object.
// Encodings (harness.rs prints the same): K -> `<kind position or -1>,<isId 0|1>`; B -> changes joined by `;` (`[]` for
// none), each `<boardId hex | null>,<revision>,<cardIds hex ,-joined | ~ when there is no cardIds key>`.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);

const KINDS = ['board-create', 'board-rename', 'board-duplicate', 'board-delete', 'board-add-text', 'board-add-image',
  'board-save-text', 'board-set-thumb', 'board-move', 'board-delete-cards', 'board-restore-cards', 'board-transfer'];
const unhex = h => h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8');
const hex = s => Buffer.from(s, 'utf8').toString('hex');
function valueOf(v) {
  switch (v[0]) {
    case 's': return unhex(v[1]);
    case 'i': case 'f': return v[1];
    case 'nan': return NaN;
    case 'inf': return Infinity;
    case 'ninf': return -Infinity;
    case 'u': return undefined;
    case 'n': return null;
    case 't': return true;
    case 'z': return false;
    case 'a': return v[1].map(valueOf);
    case 'obj': return Object.fromEntries(Object.entries(v[1]).map(([k, x]) => [k, valueOf(x)]));
    default: throw new Error('bad value ' + v[0]);
  }
}

// the spec output: KD-1 and KD-2 applied
function encode(changes) {
  if (!changes.length) return '[]';
  return changes.map(c => {
    const board = c.boardId === null ? 'null' : hex(c.boardId);
    const rev = Number.isInteger(c.revision) ? c.revision : 0;
    const ids = !('cardIds' in c) ? '~' : c.cardIds.map(id => hex(typeof id === 'string' ? id : '')).join(',');
    return `${board},${rev},${ids}`;
  }).join(';');
}

function one(c) {
  if (c.p === 'K') {
    const v = valueOf(c.value);
    return [`${typeof v === 'string' ? KINDS.indexOf(v) : -1},${m.isId(v) ? 1 : 0}`, ''];
  }
  const request = valueOf(c.request);
  const changes = m.boardChanges(request, valueOf(c.result));
  const tags = [];
  const revs = changes.map(x => x.revision);
  if (revs.some(r => !Number.isInteger(r))) tags.push('KD-1');
  if (changes.some(x => (x.cardIds ?? []).some(id => typeof id !== 'string'))) tags.push('KD-2');
  return [encode(changes), tags.join('+')];
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
for (const c of cases) process.stdout.write(one(c).join('\t') + '\n');
