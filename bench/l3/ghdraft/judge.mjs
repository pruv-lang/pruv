import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Runs the exact Lair lines (src/backend/github.ts text / baseCandidates / positive / draftIssue / draftExtIssue,
// assembled and sha256-checked by run.py) with a branchOnRemote stub that records whether git was asked, and prints,
// per case, the harness wire line and the answer, separated by a tab. The host side lives here: each session's link
// record becomes Option fields (`typeof value === 'string'` text; a number only when it is a safe integer), and an
// absent `worktreeBaseRef` is "".
// Known difference (KD-1): the port compares host / repo with an ASCII fold; JS `toLowerCase` folds all of Unicode. The
// spec run is the same lines with every `.toLowerCase()` of the sameRepo line folding A-Z only; a case with `kd: true`
// is answered by the spec, every other case must get the same answer from both (an unexplained difference stops the
// run). `--count` reports the kd cases where JS and the spec differ.
const [source, data, mode] = process.argv.slice(2);
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const str = v => typeof v === 'string' ? hex(v) : '~';
const num = v => typeof v === 'number' && Number.isSafeInteger(v) ? String(v) : '~';

const STUB = `let REMOTE = false;
export const probe = { asked: [], set(v) { REMOTE = v; this.asked = []; } };
async function branchOnRemote(status, wanted, folder) { probe.asked.push(wanted); return REMOTE; }
`;
const javascript = STUB + stripTypeScriptTypes(readFileSync(source, 'utf8'), { mode: 'strip' });
let swaps = 0;
const specJavascript = javascript.split('\n').map(line => {
  if (!line.includes('sameRepo:')) return line;
  swaps += line.split('.toLowerCase()').length - 1;
  return line.replaceAll('.toLowerCase()', '.replace(/[A-Z]+/g, s => s.toLowerCase())');
}).join('\n');
if (swaps !== 4) throw new Error(`KD swaps matched ${swaps} calls, expected 4`);
const load = async code => import('data:text/javascript;base64,' + Buffer.from(code).toString('base64'));
const api = await load(javascript);
const specApi = await load(specJavascript);

const store = c => ({ readGithubIssueLink: id => c.sessions[id], readIssueLink: id => c.sessions[id] });
const deps = c => ({
  worktreeBaseRef: c.wanted ?? undefined,
  issueSessions: c.sessions === null || c.sessions === undefined ? undefined : () => c.sessions.map((_, i) => i),
});
const record = v => (v !== null && typeof v === 'object' ? v : {});

async function answer(c, a) {
  if (c.op === 'B') {
    a.probe.set(c.onRemote);
    const status = { host: 'github.com', baseRepo: 'o/r', defaultBranch: c.def };
    const got = await a.baseCandidates(status, '/work', deps(c));
    const asked = a.probe.asked.length;
    if (asked > 1) throw new Error('branchOnRemote asked twice');
    return [`B ${hex(c.def)} ${hex(c.wanted ?? '')} ${c.onRemote ? 1 : 0}`,
      `${asked} ${got.baseBranches.length}${got.baseBranches.map(b => ' ' + hex(b)).join('')} ${hex(got.defaultBase)}`];
  }
  const list = c.sessions ?? [];
  if (c.op === 'D') {
    const wire = list.map(v => { const l = record(v); return `${str(l.host)} ${str(l.repo)} ${num(l.number)} ${str(l.title)} ${str(l.url)}`; });
    const got = a.draftIssue(store(c), { host: c.host, baseRepo: c.baseRepo }, deps(c));
    return [`D ${hex(c.host)} ${hex(c.baseRepo)} ${list.length}${wire.map(w => ' ' + w).join('')}`,
      got === undefined ? '~' : `${hex(got.host)} ${hex(got.repo)} ${got.number} ${hex(got.title)} ${hex(got.url)} ${got.sameRepo ? 1 : 0}`];
  }
  if (c.op === 'E') {
    const wire = list.map(v => { const l = record(v); return [l.source, l.key, l.title, l.url, l.origin, l.at].map(str).join(' '); });
    const got = a.draftExtIssue(store(c), deps(c));
    return [`E ${list.length}${wire.map(w => ' ' + w).join('')}`,
      got === undefined ? '~' : `${got.source} ${[got.key, got.title, got.url, got.origin, got.at].map(hex).join(' ')}`];
  }
  throw new Error('op ' + c.op);
}

const cases = JSON.parse(readFileSync(data, 'utf8'));
const lines = [];
let differ = 0;
for (const [i, c] of cases.entries()) {
  const [wire, js] = await answer(c, api);
  const [, spec] = await answer(c, specApi);
  if (js !== spec) {
    if (c.kd !== true) throw new Error(`case ${i}: JS and the KD spec differ on a case not marked kd`);
    differ += 1;
  }
  lines.push(`${wire}\t${c.kd === true ? spec : js}`);
}
console.log(lines.join('\n'));
if (mode === '--count') console.error(`kd-differ ${differ}`);
