import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Runs the exact Lair lines (src/backend/github.ts, assembled and sha256-checked by run.py) with host stubs and prints one
// answer line per case. Stubs: ghJson (returns the case's PR list), realpath (the case's folder), requiredNames (the case's
// per-number name list, or undefined), PR_LIMIT / PR_FIELDS / wire / withI18n.
// Known differences (KD): the spec run is the same lines with checkBucket upper-casing ASCII only (JS `toUpperCase` maps
// `ſ` to `S` and `ı` to `I`), the head-repo compare lower-casing ASCII only, and `updatedAt` ordered by code point (byte)
// order instead of `localeCompare`. A case with `kd: true` is answered by the spec; for every other case JS and the spec
// must agree (an unexplained difference stops the run). `--count` reports the kd cases where JS and the spec differ.
const [source, data, mode] = process.argv.slice(2);
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const opt = value => value === undefined || value === null ? '~' : hex(value);

let current = null;
globalThis.PR_LIMIT = 30;
globalThis.PR_FIELDS = 'fields';
globalThis.wire = key => key;
globalThis.withI18n = i18n => (i18n ? { reasonI18n: i18n } : {});
globalThis.ghJson = async () => ({ ok: true, value: current.prs });
globalThis.realpath = async () => current.real;
globalThis.requiredNames = async (host, baseRepo, number) => {
  const names = current.names[String(number)];
  return names === undefined || names === null ? undefined : new Set(names);
};
globalThis.asciiUpper = value => value.replace(/[a-z]/g, c => c.toUpperCase());
globalThis.asciiLower = value => value.replace(/[A-Z]/g, c => c.toLowerCase());
globalThis.cpCmp = (a, b) => {
  const x = [...a].map(ch => ch.codePointAt(0));
  const y = [...b].map(ch => ch.codePointAt(0));
  for (let i = 0; i < Math.min(x.length, y.length); i++) if (x[i] !== y[i]) return x[i] - y[i];
  return x.length - y.length;
};

const javascript = stripTypeScriptTypes(readFileSync(source, 'utf8'), { mode: 'strip' });
let swaps = 0;
const specJavascript = javascript.split('\n').map(line => {
  if (/\b(status|conclusion|state)\.toUpperCase\(\)/.test(line)) { swaps++; return line.replace(/\b(status|conclusion|state)\.toUpperCase\(\)/, 'globalThis.asciiUpper($1)'); }
  if (line.includes('const mine = ') && line.includes('.toLowerCase() === headRepo.toLowerCase()')) {
    swaps++;
    return line.replace(/`(\$\{pr\.headRepositoryOwner.*?\})`\.toLowerCase\(\) === headRepo\.toLowerCase\(\)/,
      'globalThis.asciiLower(`$1`) === globalThis.asciiLower(headRepo)');
  }
  if (line.includes('text(b.updatedAt).localeCompare(text(a.updatedAt))')) {
    swaps++;
    return line.replace('text(b.updatedAt).localeCompare(text(a.updatedAt))', 'globalThis.cpCmp(text(b.updatedAt), text(a.updatedAt))');
  }
  return line;
}).join('\n');
if (swaps !== 5) throw new Error(`KD swaps matched ${swaps} lines, expected 5`);
if (!specJavascript.includes('globalThis.asciiLower(`${pr.headRepositoryOwner')) throw new Error('head-repo swap did not apply');
const load = async code => import('data:text/javascript;base64,' + Buffer.from(code).toString('base64'));
const api = await load(javascript);
const specApi = await load(specJavascript);

const CTX = { host: 'github.com', baseRepo: 'base/repo', headRepo: 'head/repo', headBranch: 'feature' };

function check(c, headOid) {
  if (c.headOid !== headOid) throw new Error('check headOid differs from the record');
  return [c.kind, hex(c.name), opt(c.url), opt(c.status), opt(c.conclusion), opt(c.state), opt(c.runId), opt(c.jobId),
    String(c.required), c.bucket].join(',');
}

// One record: the fields the port decides or carries, then isPending / jobIds of the record.
function record(r, a, ctx) {
  for (const key of ['host', 'baseRepo', 'headRepo', 'headBranch']) if (r[key] !== ctx[key]) throw new Error(`record ${key}`);
  if (r.lastCheckedAt !== new Date(0).toISOString()) throw new Error('record lastCheckedAt');
  const counts = ['pass', 'fail', 'pending', 'cancel', 'skip', 'unknown'].map(k => r.checksCounts[k]).join(',');
  return [r.number, r.state, hex(r.url), hex(r.title), r.isDraft, hex(r.baseBranch), hex(r.headOid), hex(r.reviewDecision),
    hex(r.mergeable), hex(r.mergeStateStatus), opt(r.mergedAt), opt(r.closedAt), hex(r.updatedAt), r.checksSummary, counts,
    opt(r.folder), r.checks.map(c => check(c, r.headOid)).join(';') || '-', a.isPending(r),
    [...a.jobIds(r)].map(hex).join(',') || '-'].join('|');
}

async function run(c, spec) {
  const a = spec ? specApi : api;
  current = c;
  if (c.op === 'P') {
    const names = c.names === null ? undefined : new Set(c.names);
    const ctx = { ...CTX, ...(c.real ? { folder: c.real } : {}), now: new Date(0) };
    const r = a.prRecord(c.pr, ctx, names);
    return r === undefined ? '~' : record(r, a, { ...CTX });
  }
  if (c.op === 'R') {
    const status = { kind: 'connected', host: CTX.host, login: 'me', baseRepo: CTX.baseRepo, headRepo: c.headRepo,
      headBranch: c.headBranch, defaultBranch: 'main', sameAsBase: false };
    const out = await a.readPrs(status, '/given', new Date(0));
    if (!out.ok) throw new Error('readPrs failed');
    const ctx = { ...CTX, headRepo: c.headRepo, headBranch: c.headBranch };
    return out.prs.map(r => record(r, a, ctx)).join(' ; ') || '-';
  }
  throw new Error('op ' + c.op);
}

const cases = JSON.parse(readFileSync(data, 'utf8'));
const lines = [];
let differ = 0;
for (const [i, c] of cases.entries()) {
  const js = await run(c, false);
  const answer = await run(c, true);
  if (js !== answer) {
    if (c.kd !== true) throw new Error(`case ${i}: JS and the KD spec differ on a case not marked kd`);
    differ += 1;
  }
  lines.push(c.kd === true ? answer : js);
}
console.log(lines.join('\n'));
if (mode === '--count') console.error(`kd-differ ${differ}`);
