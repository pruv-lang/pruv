import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Runs the exact Lair lines (src/backend/github.ts ghJson's JSON.parse try/catch 170-171, `text` 420, ISSUE_LIMIT /
// ISSUE_SEARCH_CHARS / ISSUE_BODY_CHARS / `positive` 1228-1232, readIssues' query 1242-1243, the readIssues body after
// githubStatus 1241-1253 and the readIssue body after githubStatus 1261-1269), assembled into wrapper functions and
// sha256-checked by run.py, and prints, per case, the harness wire line and the answer, separated by a tab. Host stubs:
// `ghJson` returns the `ghJson` JSON.parse result of the case's stdout, `status` is a connected status, and reasonText /
// unreadableWire / wire / wireLocal give the failure texts (only which branch was taken is compared). Answers:
//   Q: `~` (no `--search` argument), else the query (hex);
//   L: `U` (JSON.parse threw), `N` (not an array), `I<hex JSON.stringify(issues)>`;
//   V: `B` (the number is not positive), `U`, `X` (the output is not that issue), `F<hex JSON.stringify(issue)>`.
// Domain checks (README KDs): every integral `number` is written as an integer token (KD-2); a list item that has a
// positive number holds null / an array in `labels` / `assignees` (KD-3, `.map` throws otherwise); no lone surrogate in
// any text (KD-4); no cut (query at 200 units, body at 10000) splits a surrogate pair (KD-5).
const [source, data] = process.argv.slice(2);
const hexOf = text => 's' + Buffer.from(text, 'utf8').toString('hex');

const javascript = stripTypeScriptTypes(readFileSync(source, 'utf8'), { mode: 'strip' });
const api = await import('data:text/javascript;base64,' + Buffer.from(javascript).toString('base64'));

const lone = text => /[\ud800-\udbff](?![\udc00-\udfff])|(?<![\ud800-\udbff])[\udc00-\udfff]/.test(text);

function strings(value, out = []) {
  if (typeof value === 'string') out.push(value);
  else if (value !== null && typeof value === 'object') for (const [k, v] of Object.entries(value)) { out.push(k); strings(v, out); }
  return out;
}

// KD-2: an integral `number` is an integer token (`5.0` / `5e0` read as 5 in JS).
function integerTokens(i, stdout) {
  JSON.parse(stdout, function (key, value, context) {
    if (key === 'number' && typeof value === 'number' && Number.isInteger(value)
        && context?.source !== undefined && !/^-?(0|[1-9][0-9]*)$/.test(context.source)) {
      throw new Error(`case ${i}: number token ${context.source} is not an integer token (KD-2)`);
    }
    return value;
  });
}

function cutSafe(i, what, value, cap) {
  if (typeof value === 'string' && value.length > cap && /[\ud800-\udbff]/.test(value[cap - 1])) {
    throw new Error(`case ${i}: ${what} cut splits a pair (KD-5)`);
  }
}

function domainParsed(i, parsed, stdout) {
  if (strings(parsed).some(lone)) throw new Error(`case ${i}: lone surrogate (KD-4)`);
  integerTokens(i, stdout);
  const walk = (v) => {
    if (v === null || typeof v !== 'object') return;
    for (const [k, x] of Object.entries(v)) {
      if (k === 'body') cutSafe(i, 'body', x, 10000);
      walk(x);
    }
  };
  walk(parsed);
}

async function answer(i, c) {
  if (c.op === 'Q') {
    if (c.search === null) delete c.search;  // None: no search text
    if (c.search !== undefined && lone(c.search)) throw new Error(`case ${i}: lone surrogate (KD-4)`);
    if (typeof c.search === 'string') {
      const trimmed = c.search.trim();
      if (trimmed.length > 200 && /[\ud800-\udbff]/.test(trimmed[199])) throw new Error(`case ${i}: query cut splits a pair (KD-5)`);
    }
    const args = api.issueQuery(c.search);
    if (args.length !== 0 && (args.length !== 2 || args[0] !== '--search')) throw new Error(`case ${i}: unexpected args`);
    return `Q ${c.search === undefined ? '~' : hexOf(c.search)}\t${args.length === 0 ? '~' : hexOf(args[1])}`;
  }
  let parsed;
  try { parsed = JSON.parse(c.stdout); } catch { parsed = undefined; }
  if (parsed !== undefined) domainParsed(i, parsed, c.stdout);
  if (c.op === 'L') {
    let read;
    try { read = await api.readIssuesWalk({ stdout: c.stdout }); }
    catch (error) { throw new Error(`case ${i}: the walk threw ${error} (KD-3)`); }
    let out;
    if (read.readError === undefined) out = 'I' + hexOf(JSON.stringify(read.issues));
    else if (read.readErrorI18n === 'UNREADABLE') out = 'U';
    else if (read.readErrorI18n?.key === 'wireGithub.issue.listNotIssues') out = 'N';
    else throw new Error(`case ${i}: unexpected read error ${JSON.stringify(read)}`);
    return `L ${hexOf(c.stdout)}\t${out}`;
  }
  if (c.op === 'V') {
    const read = await api.readIssueWalk(c.number, { stdout: c.stdout });
    let out;
    if (read.readError === undefined) out = 'F' + hexOf(JSON.stringify(read.issue));
    else if (read.readErrorI18n === 'UNREADABLE') out = 'U';
    else if (read.readErrorI18n?.key === 'wireGithub.issue.numberInvalid') out = 'B';
    else if (read.readErrorI18n?.key === 'wireGithub.issue.notIssue') out = 'X';
    else throw new Error(`case ${i}: unexpected read error ${JSON.stringify(read)}`);
    return `V ${c.number} ${hexOf(c.stdout)}\t${out}`;
  }
  throw new Error('op ' + c.op);
}

const cases = JSON.parse(readFileSync(data, 'utf8'));
const rows = [];
for (let i = 0; i < cases.length; i++) rows.push(await answer(i, cases[i]));
console.log(rows.join('\n'));
