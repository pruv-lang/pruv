import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Runs the exact Lair lines (src/backend/github.ts at 9c8d6e0f8, assembled and sha256-checked by run.py; the watchRound,
// startGithubWatch and readCheckLog pieces are wrapped in small functions there) with host stubs and prints one line per
// case: `host<TAB>answer`. `host` is what the Lair host computes outside the ported lines and the harness gets as input
// (Date.parse(lastCheckedAt) || 0 per PR, the refreshingReal test for the busy skip, Date.parse of the rate-limit stamp);
// it is `.` elsewhere.
// Stubs: watch (store.listOpenGithubPrs over the case PRs, entries, timer), githubPrId, viewedAt, refreshingReal, Date.now,
// setTimeout (records the delay), clearTimeout, wire.
// A case with `kd: true` is answered by the known-difference (KD-1) spec: the same lines with the log tail dropping a lone
// low surrogate at its start (JS slices UTF-16 units and keeps half of an astral pair; the port drops that whole character).
// `--count` reports cases where JS and the spec differ.
const [source, data, mode] = process.argv.slice(2);
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const num = value => value === undefined ? '~' : String(value);

let clock = 0;
Date.now = () => clock;
let delay;
globalThis.setTimeout = (fn, ms) => { delay = ms; return { unref() {} }; };
globalThis.clearTimeout = () => {};
globalThis.githubPrId = (host, repo, number) => `${host}/${repo}#${number}`;
globalThis.viewedAt = new Map();
globalThis.refreshingReal = new Set();
globalThis.wire = key => key;
globalThis.watch = undefined;
globalThis.tailSlice = (masked, dropped) => {
  const shown = masked.slice(dropped);
  const first = shown.charCodeAt(0);
  return first >= 0xDC00 && first <= 0xDFFF ? shown.slice(1) : shown;
};

const javascript = stripTypeScriptTypes(readFileSync(source, 'utf8'), { mode: 'strip' });
let swaps = 0;
const specJavascript = javascript.split('\n').map(line => {
  if (line.includes('const shown = masked.slice(droppedChars);')) { swaps++; return line.replace('masked.slice(droppedChars)', 'globalThis.tailSlice(masked, droppedChars)'); }
  return line;
}).join('\n');
if (swaps !== 1) throw new Error(`KD swaps matched ${swaps} lines, expected 1`);
const load = async code => import('data:text/javascript;base64,' + Buffer.from(code).toString('base64'));
const api = await load(javascript);
const specApi = await load(specJavascript);

const STATES = ['OPEN', 'CLOSED', 'MERGED'];
const BUCKETS = ['pass', 'fail', 'pending', 'cancel', 'skip', 'unknown'];
const checksOf = list => list.map(([name, runId, jobId, bucket]) => {
  const check = { name, bucket: BUCKETS[bucket] };
  if (runId !== null) check.runId = runId;
  if (jobId !== null) check.jobId = jobId;
  return check;
});
const entryOf = e => {
  const entry = { failures: e.failures };
  if (e.retryAt !== null) entry.retryAt = e.retryAt;
  if (e.watchUntil !== null) entry.watchUntil = e.watchUntil;
  if (e.once !== null) entry.once = e.once;
  return entry;
};
const show = e => `${num(e.retryAt)},${num(e.watchUntil)},${num(e.once)},${e.failures}`;
const recordOf = (p, i) => {
  const pr = { host: 'h', baseRepo: 'o/r', number: i + 1, state: STATES[p.state], checks: checksOf(p.checks), lastCheckedAt: p.lastChecked };
  if (p.folder !== null) pr.folder = p.folder;
  return pr;
};
const fresh = records => {
  globalThis.watch = { store: { listOpenGithubPrs: () => records }, entries: new Map(), running: false, stopped: false };
  return globalThis.watch;
};

function run(c, spec) {
  const a = spec ? specApi : api;
  switch (c.op) {
    case 'D': {
      const records = c.prs.map(recordOf);
      const current = fresh(records);
      c.prs.forEach((p, i) => { if (p.entry !== null) current.entries.set(githubPrId('h', 'o/r', i + 1), entryOf(p.entry)); });
      viewedAt.clear();
      for (const [folder, at] of c.viewed) viewedAt.set(folder, at);
      a.setPaused(c.paused);
      clock = c.now;
      const due = a.dueOf(current).map(pr => records.indexOf(pr));
      delay = undefined;
      a.watchArm();
      const host = records.map(pr => String(Date.parse(pr.lastCheckedAt) || 0)).join(',') || '-';
      return [host, `${due.join(',') || '-'}|${num(delay)}`];
    }
    case 'K': {
      const records = c.prs.map((folder, i) => recordOf({ state: 0, checks: [], lastChecked: '', folder }, i));
      const current = fresh(records);
      clock = c.now;
      a.watchKick(c.folder);
      const kicked = [];
      let at;
      records.forEach((pr, i) => {
        const once = current.entries.get(githubPrId('h', 'o/r', i + 1))?.once;
        if (once !== undefined) { kicked.push(i); at = once; }
      });
      return ['.', `${kicked.join(',') || '-'}|${num(at)}`];
    }
    case 'B': {
      const records = [recordOf({ state: 0, checks: [], lastChecked: '', folder: null }, 0)];
      const current = fresh(records);
      clock = c.now;
      const options = c.boot === 'absent' ? {} : { bootMs: c.boot };
      const due = a.bootOf(current.store, options);
      if (current.entries.get(githubPrId('h', 'o/r', 1)).once !== due) throw new Error('boot did not set once');
      return ['.', String(due)];
    }
    case 'Y': {
      refreshingReal.clear();
      for (const folder of c.refreshing) refreshingReal.add(folder);
      const pr = c.folder === null ? {} : { folder: c.folder };
      const entry = entryOf(c.entry);
      clock = c.now;
      const busy = a.busyOf(pr, entry);
      return [busy ? '1' : '0', busy ? `busy ${show(entry)}` : 'free'];
    }
    case 'A': {
      a.setPaused(c.paused);
      clock = c.now;
      const entries = new Map();
      if (c.entry !== null) entries.set('k', entryOf(c.entry));
      const result = c.outcome === 'ok' ? { ok: true, changed: false }
        : { ok: false, kind: c.outcome === 'rate' ? 'rate-limit' : 'other', reason: c.reason };
      a.onResult({ entries }, 'k', result);
      let host = '.';
      if (c.outcome === 'rate') {
        const given = /\d{4}-\d\d-\d\dT[\d:.]+(?:Z|[+-]\d\d:?\d\d)?/.exec(c.reason)?.[0];
        const at = given ? Date.parse(given) : NaN;
        host = Number.isFinite(at) ? String(at) : '~';
      }
      return [host, `${c.entry === null ? 'gone' : show(entries.get('k'))}|${a.getPaused()}`];
    }
    case 'T': {
      const whole = a.logText({ stdout: c.stdout, stderr: '', code: 0, overflow: false, timedOut: false }, {});
      if (typeof whole === 'string') return ['.', hex(whole)];
      if (whole.reasonI18n !== 'wireGithub.check.logEmpty') throw new Error('unexpected log result');
      return ['.', '~'];
    }
    case 'L': {
      const tail = a.logTail(c.masked, {}, 0, { overflow: false });
      return ['.', `${hex(tail.text)}|${tail.droppedChars}`];
    }
    default: throw new Error('op ' + c.op);
  }
}

const cases = JSON.parse(readFileSync(data, 'utf8'));
const lines = [];
let differ = 0;
for (const c of cases) {
  const [host, answer] = run(c, c.kd === true);
  if (c.kd === true && run(c, false)[1] !== answer) differ += 1;
  lines.push(`${host}\t${answer}`);
}
console.log(lines.join('\n'));
if (mode === '--count') console.error(`kd-differ ${differ}`);
