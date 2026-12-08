import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Runs the exact Lair lines (src/backend/github.ts, assembled and sha256-checked by run.py) with host stubs and prints one
// line per case: `host<TAB>answer`. `host` is what the Lair host computes outside the ported lines and the harness gets as
// input (Date.parse of lastCheckedAt for nextCheck, Date.parse of the found stamp for rateLimitPause); it is `.` elsewhere.
// Stubs: githubPrId, createHash (captures the hashed text so the sorted parts can be read back), ghPausedUntil, viewedAt,
// watch / entryOf / prKey / watchArm (the entry is a Proxy that records what watchNote did), Date.now, wire / WireError,
// redactProviderKeys (every "KEY" becomes "[k]") and redact (a secret per "SECRET", an email per "@").
// A case with `kd: true` is answered by the known-difference (KD) spec: the same lines with checkEventKey and latest sorting
// by code point (JS sorts UTF-16 units; the port compares bytes, which is code point order) and cut taking whole characters
// (JS keeps a lone surrogate when the 4000-unit cut splits an astral pair). `--count` reports cases where JS and the spec differ.
const [source, data, mode] = process.argv.slice(2);
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const opt = value => value === undefined || value === null ? '~' : hex(value);

let hashed = '';
globalThis.githubPrId = () => 'I';
globalThis.createHash = () => ({ update(text) { hashed = text; return this; }, digest() { return 'd'; } });
globalThis.ghPausedUntil = 0;
globalThis.viewedAt = new Map();
let log = [];
globalThis.watch = { stopped: false, entries: new Map() };
globalThis.prKey = () => 'k';
globalThis.entryOf = id => watch.entries.get(id);
globalThis.watchArm = () => {};
let clock = 0;
Date.now = () => clock;
globalThis.wire = key => key;
globalThis.WireError = class WireError extends Error { constructor(key) { super(key); this.key = key; } };
globalThis.redactProviderKeys = text => text.split('KEY').join('[k]');
globalThis.redact = text => ({ text, redactions: { secrets: text.split('SECRET').length - 1, emails: text.split('@').length - 1, paths: 0 } });
globalThis.cpCmp = (a, b) => {
  const x = [...a].map(ch => ch.codePointAt(0));
  const y = [...b].map(ch => ch.codePointAt(0));
  for (let i = 0; i < Math.min(x.length, y.length); i++) if (x[i] !== y[i]) return x[i] - y[i];
  return x.length - y.length;
};
globalThis.charSlice = (value, max) => {
  let out = '';
  for (const ch of value) { if (out.length + ch.length > max) break; out += ch; }
  return out;
};

const javascript = stripTypeScriptTypes(readFileSync(source, 'utf8'), { mode: 'strip' });
let swaps = 0;
const specJavascript = javascript.split('\n').map(line => {
  if (line.includes('const parts = pr.checks.map(') && line.includes('.sort().join(')) { swaps++; return line.replace('.sort().join(', '.sort(globalThis.cpCmp).join('); }
  if (line.startsWith('const latest = ') && line.includes('.sort().pop()')) { swaps++; return line.replace('.sort().pop()', '.sort(globalThis.cpCmp).pop()'); }
  if (line.includes('body: body.slice(0, REVIEW_TEXT_CHARS)')) { swaps++; return line.replace('body.slice(0, REVIEW_TEXT_CHARS)', 'globalThis.charSlice(body, REVIEW_TEXT_CHARS)'); }
  return line;
}).join('\n');
if (swaps !== 3) throw new Error(`KD swaps matched ${swaps} lines, expected 3`);
const load = async code => import('data:text/javascript;base64,' + Buffer.from(code).toString('base64'));
const api = await load(javascript);
const specApi = await load(specJavascript);

const STATES = ['OPEN', 'CLOSED', 'MERGED'];
const SUMMARIES = ['unknown', 'none', 'fail', 'pending', 'cancel', 'pass', 'skip-only'];
const BUCKETS = ['pass', 'fail', 'pending', 'cancel', 'skip', 'unknown'];
const checksOf = list => list.map(([name, runId, jobId, bucket]) => {
  const check = { name, bucket: BUCKETS[bucket] };
  if (runId !== null) check.runId = runId;
  if (jobId !== null) check.jobId = jobId;
  return check;
});
const snapOf = s => ({ state: STATES[s.state], checksSummary: SUMMARIES[s.summary], headOid: s.head, isDraft: s.draft, reviewDecision: s.review });
const omit = value => value === null ? undefined : value;

function run(c, spec) {
  const a = spec ? specApi : api;
  switch (c.op) {
    case 'P': return ['.', String(a.prDiffers(c.before === null ? undefined : snapOf(c.before), snapOf(c.after)))];
    case 'N': {
      viewedAt.clear();
      if (c.viewed !== null) viewedAt.set('/f', c.viewed);
      ghPausedUntil = c.paused;
      const pr = { state: STATES[c.state], checks: checksOf(c.checks), lastCheckedAt: c.lastChecked, folder: c.folder ? '/f' : (c.folderEmpty ? '' : undefined) };
      const entry = { failures: 0, retryAt: omit(c.retryAt), watchUntil: omit(c.watchUntil), once: omit(c.once) };
      for (const key of ['retryAt', 'watchUntil', 'once']) if (entry[key] === undefined) delete entry[key];
      const at = a.nextCheck(pr, entry, c.now);
      return [String(Date.parse(c.lastChecked) || 0), at === undefined ? '~' : String(at)];
    }
    case 'W': {
      log = [];
      const target = { failures: 0 };
      if (c.watchUntil !== null) target.watchUntil = c.watchUntil;
      const entry = new Proxy(target, {
        set(t, key, value) { if (key === 'watchUntil') log.push(['set', value]); t[key] = value; return true; },
        deleteProperty(t, key) { if (key === 'watchUntil') log.push(['del']); delete t[key]; return true; },
      });
      watch.entries = new Map([['k', entry]]);
      clock = c.now;
      const record = { state: STATES[c.state], headOid: c.head, checks: checksOf(c.checks) };
      const before = c.before === null ? undefined : { state: 'OPEN', headOid: c.before.head, checks: checksOf(c.before.checks) };
      a.watchNote(record, before);
      if (!watch.entries.has('k')) return ['.', 'drop'];
      const set = log.find(step => step[0] === 'set');
      if (set) return ['.', `arm ${set[1]}`];
      if (log.some(step => step[0] === 'del')) return ['.', 'clear'];
      return ['.', 'keep'];
    }
    case 'R': {
      const given = /\d{4}-\d\d-\d\dT[\d:.]+(?:Z|[+-]\d\d:?\d\d)?/.exec(c.reason)?.[0];
      const parsed = given ? Date.parse(given) : NaN;
      return [Number.isFinite(parsed) ? String(parsed) : '~', `${opt(given)}|${a.rateLimitPause(c.reason, c.now)}`];
    }
    case 'E': {
      hashed = '';
      a.checkEventKey({ host: 'h', baseRepo: 'b', number: 1, headOid: 'H', checks: checksOf(c.checks) });
      if (!hashed.startsWith('I\nH\n')) throw new Error('unexpected hashed text');
      return ['.', hex(hashed.slice(4))];
    }
    case 'L': {
      const found = a.latest(c.stamps.map(value => ({ lastCheckedAt: value })));
      return ['.', opt(found)];
    }
    case 'B': return ['.', hex(a.branchTitle(c.branch))];
    case 'X': return ['.', hex(a.escapeRe(c.value))];
    case 'C': {
      const input = { title: c.title, body: c.body, draft: c.draft };
      if (c.session !== null) input.sessionId = c.session;
      const deps = c.exists === null ? {} : { sessionExists: () => c.exists };
      try {
        return ['.', 'ok ' + hex(a.checkCreateInput(input, deps))];
      } catch (error) {
        if (!(error instanceof WireError)) throw error;
        return ['.', 'err ' + error.key];
      }
    }
    case 'M': {
      const masked = a.maskRegistered(c.text);
      return ['.', `${hex(masked.text)}|${masked.count}`];
    }
    case 'U': {
      const { body, truncated } = a.cut(c.value);
      return ['.', `${hex(body)}|${truncated}`];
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
