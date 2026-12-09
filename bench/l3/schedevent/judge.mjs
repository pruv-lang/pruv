// LMAP-CK / LMAP-XO output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one output line per case.
// run.py's lair copy holds lair.ts: the whole of src/logic/schedule-details.ts (l1-26) at dc75b4738, asserted line by
// line. Its only import is `import type`, which Node's type stripping erases, so nothing is loaded.
// Case lines (fields split by spaces):
//   R <repeat> <github> <pending> <latest>  repeat: a repeat kind word; github: U undefined / N null / G object;
//     pending: `-` empty or a comma list of items (E an event object, U undefined, N null, Z 0, S '' , F false);
//     latest: E event object / U / N / Z / S / F. Output: JSON.stringify(scheduleRunEvent(...)).
//   F <local> <script> <state> <result> <failSeq> <seenFailSeq>  local / script: 0 / 1; state: U no localState / O
//     localState object; result: U undefined, `-` '', or the hex of the text; seqs: U undefined or an integer.
//     Output: `1` / `0`.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const ts = await import(pathToFileURL(join(lair, 'lair.ts')).href);
const { cases } = JSON.parse(readFileSync(casesPath, 'utf8'));

const unhex = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));
const item = (code, id) => ({ E: { id }, U: undefined, N: null, Z: 0, S: '', F: false })[code];

function one(c) {
  const w = c.split(' ');
  if (w[0] === 'R') {
    const github = w[2] === 'U' ? undefined : w[2] === 'N' ? null : {
      pending: w[3] === '-' ? [] : w[3].split(',').map((x, i) => item(x, 'p' + i)),
      latest: item(w[4], 'L'),
    };
    return JSON.stringify(ts.scheduleRunEvent({ repeat: { kind: w[1] }, github }));
  }
  if (w[0] === 'F') {
    const localState = w[3] === 'U' ? undefined : { lastResult: w[4] === 'U' ? undefined : unhex(w[4]) };
    const seq = x => (x === 'U' ? undefined : Number(x));
    const s = { local: w[1] === '1', script: w[2] === '1' ? { set: true } : undefined, localState, failSeq: seq(w[5]), seenFailSeq: seq(w[6]) };
    return ts.scheduleFailureUnseen(s) ? '1' : '0';
  }
  throw new Error('bad case ' + c);
}

process.stdout.write(cases.map(one).join('\n') + '\n');
