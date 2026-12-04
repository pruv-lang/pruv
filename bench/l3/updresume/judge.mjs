// LMAP-CT output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one result line per case.
// run.py's lair copy `lair.ts` holds (asserted against the Lair checkout at 17101ad5, README "Pieces"):
//   src/desktop/update/workdir.ts line 149 (ACTIVE_STAGES) and src/desktop/update/resume.ts lines 5-42
//   (ResumeDecision, ResumeFacts, decideResume) as written; resume.ts's import lines 2-3 are dropped (the type import
//   is erased anyway, ACTIVE_STAGES sits in the same module). No known differences (README), so no spec copy.
// Case `D <stage> <from> <to> <app> <bits>`: stage is a JobStage code 0..9 (types.ts:68 order) or `x` (a string that is
// not a JobStage: the TS gets 'bogus', the port gets 0); a build is the hex of its UTF-8 bytes ('-' when empty); bits
// are six 0/1 for resultForJob, moveSteps has 'back:begin', 'swap:new-moving', 'swap:new-moved', failMark,
// swapMarkMatches. moveSteps also always holds two names the fn never reads. Result: the decision code 0 none,
// 1 hold, 2 watch, 3 finish, 4 handoff.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);

const STAGES = ['downloaded', 'verified', 'helper-started', 'waiting-exit', 'swapped', 'launched', 'healthy',
  'rolled-back', 'held', 'failed'];
const CODES = ['none', 'hold', 'watch', 'finish', 'handoff'];
const unhex = h => (h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8'));

function one(line) {
  const w = line.split(' ');
  if (w[0] !== 'D') throw new Error('bad case ' + line);
  const b = w[5].split('').map(x => x === '1');
  const steps = new Set(['swap:old-moving', 'back:done']);
  if (b[1]) steps.add('back:begin');
  if (b[2]) steps.add('swap:new-moving');
  if (b[3]) steps.add('swap:new-moved');
  const job = { jobId: 'j1', stage: w[1] === 'x' ? 'bogus' : STAGES[Number(w[1])], fromBuild: unhex(w[2]),
    toBuild: unhex(w[3]) };
  const r = m.decideResume({ job, resultForJob: b[0], moveSteps: steps, failMark: b[4], swapMarkMatches: b[5],
    appBuild: unhex(w[4]) });
  const k = CODES.indexOf(r);
  if (k < 0) throw new Error('bad result ' + r);
  return String(k);
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8')).cases;
process.stdout.write(cases.map(one).join('\n') + '\n');
