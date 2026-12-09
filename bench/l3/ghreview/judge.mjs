import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Runs the exact Lair lines (src/backend/github.ts ghJson's JSON.parse try/catch 170-171, `text` 420, REVIEW_TEXT_CHARS
// 1318, the storedPr pick 1324-1325, checkLogPage 1333-1346, `cut` / `lineOf` 1401-1405, the readThreads walk 1415-1430
// and the readPrReviews review loop 1446-1451, with src/backend/requests/ai-result.ts AI_RESULT_BYTES / bytesOf /
// largestFit / isHigh/isLowSurrogate / alignOffset / fitSlice), assembled into wrapper functions and sha256-checked by
// run.py, and prints, per case, the harness wire line and the answer, separated by a tab. Host stubs: `store` /
// `found` for storedPr, reasonText / unreadableWire / wire / wireLocal for the failure texts (only which branch was
// taken is compared). Answers:
//   P: the index of the picked record in the store list, `~` for undefined;
//   C: JSON.stringify(checkLogPage(log, offset)) (hex);
//   T: `U` (JSON.parse threw), `N~` (no nodes, no message), `N<hex message>`, `T<hex JSON.stringify(threads)>`;
//   R: `~` (ghJson failed), else JSON.stringify(reviews) (hex).
// Domain checks (README KDs): ISO stamps whose localeCompare sign is their byte order (KD-1); every integral
// line / originalLine is a safe integer written as an integer token (KD-2; the generator writes no `5.0` / `1e3`);
// masked text is not empty (KD-3); no lone surrogate in any text (KD-4); no cut at 4000 units splits a surrogate pair
// (KD-5); a truthy errors[0].message is a string (KD-6).
const [source, data] = process.argv.slice(2);
const hexOf = text => 's' + Buffer.from(text, 'utf8').toString('hex');
const opt = value => (value === undefined ? '~' : hexOf(value));

const javascript = stripTypeScriptTypes(readFileSync(source, 'utf8'), { mode: 'strip' });
const api = await import('data:text/javascript;base64,' + Buffer.from(javascript).toString('base64'));

const lone = text => /[\ud800-\udbff](?![\udc00-\udfff])|(?<![\ud800-\udbff])[\udc00-\udfff]/.test(text);
const bytewise = (a, b) => (a < b ? -1 : a > b ? 1 : 0);
const order = (a, b) => {
  const x = Buffer.from(a, 'utf8');
  const y = Buffer.from(b, 'utf8');
  return Math.sign(Buffer.compare(x, y));
};

function strings(value, out = []) {
  if (typeof value === 'string') out.push(value);
  else if (value !== null && typeof value === 'object') for (const [k, v] of Object.entries(value)) { out.push(k); strings(v, out); }
  return out;
}

function cutSafe(i, value) {
  if (typeof value !== 'string') return;
  if (value.length > 4000 && /[\ud800-\udbff]/.test(value[3999])) throw new Error(`case ${i}: cut splits a pair (KD-5)`);
}

// KD-2: an integral line / originalLine number is written as an integer token (`5.0` / `5e0` read as 5 in JS).
function integerTokens(i, stdout) {
  JSON.parse(stdout, function (key, value, context) {
    if ((key === 'line' || key === 'originalLine') && typeof value === 'number' && Number.isInteger(value)
        && context?.source !== undefined && !/^-?(0|[1-9][0-9]*)$/.test(context.source)) {
      throw new Error(`case ${i}: line token ${context.source} is not an integer token (KD-2)`);
    }
    return value;
  });
}

function domainParsed(i, parsed) {
  if (strings(parsed).some(lone)) throw new Error(`case ${i}: lone surrogate (KD-4)`);
  const walk = (v) => {
    if (v === null || typeof v !== 'object') return;
    for (const [k, x] of Object.entries(v)) {
      if ((k === 'line' || k === 'originalLine') && typeof x === 'number' && Number.isInteger(x) && !Number.isSafeInteger(x)) {
        throw new Error(`case ${i}: unsafe integer line (KD-2)`);
      }
      if (k === 'body') cutSafe(i, x);
      walk(x);
    }
  };
  walk(parsed);
}

function answer(i, c) {
  if (c.op === 'P') {
    const stamps = c.prs.filter(p => p.number === c.number).map(p => (typeof p.lastCheckedAt === 'string' ? p.lastCheckedAt : ''));
    for (const a of stamps) for (const b of stamps) {
      if (Math.sign(a.localeCompare(b)) !== bytewise(a, b) || order(a, b) !== bytewise(a, b)) throw new Error(`case ${i}: localeCompare is not byte order for ${a} / ${b} (KD-1)`);
    }
    const wire = `P ${c.number} ${c.prs.length}` + c.prs.map(p => ` ${p.number} ${opt(p.lastCheckedAt)}`).join('');
    const store = { findGithubPrs: () => c.prs };
    const found = { ok: true, value: { host: 'github.com', headRepo: 'o/r', headBranch: 'b' } };
    const picked = api.storedPrPick(store, found, c.number);
    return `${wire}\t${picked === undefined ? '~' : String(c.prs.indexOf(picked))}`;
  }
  if (c.op === 'C') {
    if (c.masked.length === 0) throw new Error(`case ${i}: empty masked text (KD-3)`);
    if (strings(c.check).some(lone) || lone(c.masked)) throw new Error(`case ${i}: lone surrogate (KD-4)`);
    const k = c.check;
    const check = { kind: k.kind, name: k.name };
    for (const f of ['workflow', 'status', 'conclusion', 'state', 'url', 'startedAt', 'completedAt', 'runId', 'jobId', 'headOid']) {
      if (k[f] !== undefined) check[f] = k[f];
    }
    check.required = k.required;
    check.bucket = k.bucket;
    const wire = `C ${k.kind === 'check-run' ? 'r' : 's'} ${hexOf(k.name)}`
      + ['workflow', 'status', 'conclusion', 'state', 'url', 'startedAt', 'completedAt', 'runId', 'jobId', 'headOid'].map(f => ' ' + opt(k[f])).join('')
      + ` ${k.required === true ? 't' : k.required === false ? 'f' : 'u'} ${k.bucket} ${c.redactions} ${c.truncatedByLimit ? 1 : 0}`
      + ` ${c.offset === undefined ? 'n' : c.offset} ${hexOf(c.masked)}`;
    const log = { key: 'k', check, masked: c.masked, redactions: c.redactions, truncatedByLimit: c.truncatedByLimit };
    return `${wire}\t${hexOf(JSON.stringify(api.checkLogPage(log, c.offset)))}`;
  }
  if (c.op === 'T') {
    let parsed;
    try { parsed = JSON.parse(c.stdout); } catch { parsed = undefined; }
    if (parsed !== undefined) { domainParsed(i, parsed); integerTokens(i, c.stdout); }
    const message = parsed?.errors?.[0]?.message;
    if (message && typeof message !== 'string') throw new Error(`case ${i}: non-string error message (KD-6)`);
    const read = api.readThreadsWalk({ stdout: c.stdout });
    let out;
    if (read.ok) out = 'T' + hexOf(JSON.stringify(read.threads));
    else if (read.reasonI18n === 'UNREADABLE') out = 'U';
    else if (read.reasonI18n === undefined) out = 'N' + hexOf(read.reason.slice('GitHub: '.length));
    else out = 'N~';
    return `T ${hexOf(c.stdout)}\t${out}`;
  }
  if (c.op === 'R') {
    let parsed;
    try { parsed = JSON.parse(c.stdout); } catch { parsed = undefined; }
    if (parsed !== undefined) domainParsed(i, parsed);
    const view = api.ghJsonRead({ stdout: c.stdout });
    return `R ${hexOf(c.stdout)}\t${view.ok ? hexOf(JSON.stringify(api.reviewsLoop(view))) : '~'}`;
  }
  throw new Error('op ' + c.op);
}

const cases = JSON.parse(readFileSync(data, 'utf8'));
console.log(cases.map((c, i) => answer(i, c)).join('\n'));
