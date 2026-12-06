
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [copy, seed = '1', random = '400'] = process.argv.slice(2);
const sourcePath = 'src/desktop/browser/import/job.ts';
const source = readFileSync(join(copy, sourcePath), 'utf8').split(/\r?\n/);

// Lair 5f14b25b. Check every line before extracting any executable fragment.
const pinned = [
  [40, ["const SOURCES_TIMEOUT_MS = 15_000;",
    "const PROGRESS_MS = 200;",
    "const COOKIE_PARALLEL = 16;"]],
  [66, ["function addSkip(skipped: BrowserImportSkips, reason: BrowserImportSkip, count: number): void {",
    "  if (count > 0) skipped[reason] = (skipped[reason] ?? 0) + count;",
    "}",
    "",
    "function blankResult(input: BrowserImportInput): BrowserImportResult {",
    "  return {",
    "    status: 'done',",
    "    passwords: { requested: input.passwords, read: 0, added: 0, updated: 0, kept: 0, skipped: {} },",
    "    cookies: { requested: input.source.kind === 'browser' && input.cookies, read: 0, added: 0, skipped: {} },",
    "  };",
    "}",
    "",
    "function failedResult(input: BrowserImportInput, error: BrowserImportError): BrowserImportResult {",
    "  return { ...blankResult(input), status: 'failed', error };",
    "}",
    "",
    "/** 원본 항목을 금고 입력으로 고친다. 못 쓰는 것은 까닭별로 세어 skipped 에 더한다. */",
    "function toEntries(logins: ImportLogin[], skipped: BrowserImportSkips): VaultImportEntry[] {",
    "  const entries: VaultImportEntry[] = [];",
    "  for (const login of logins) {",
    "    if (!login.password) { addSkip(skipped, 'no-password', 1); continue; }",
    "    let origin = 'null';",
    "    try { origin = new URL(login.url).origin; } catch { origin = 'null'; }",
    "    if (!isStorableOrigin(origin)) {",
    "      addSkip(skipped, 'unsupported-origin', 1);",
    "      continue;",
    "    }",
    "    const entry: VaultImportEntry = { origin, username: login.username, password: login.password };",
    "    if (login.otpauth) {",
    "      const parsed = parseTotp(login.otpauth);",
    "      if (parsed.ok) entry.otp = parsed.config; else addSkip(skipped, 'bad-otp', 1);",
    "    }",
    "    entries.push(entry);",
    "  }",
    "  return entries;",
    "}"]],
  [150, ["    await Promise.all(Array.from({ length: Math.min(COOKIE_PARALLEL, items.length) }, lane));"]],
  [177, ["      state.timer = setTimeout(() => { state.timer = null; emit(); }, Math.max(0, PROGRESS_MS - (Date.now() - lastSent)));"]],
  [261, ["      const stopped = (): boolean => job.cancelled || state.fatal !== null;",
    "      if (!stopped()) {",
    "        if (input.passwords && !partDone.has('passwords')) result.passwords.error ??= 'failed';",
    "        if (result.cookies.requested && !partDone.has('cookies')) result.cookies.error ??= 'failed';",
    "      }",
    "",
    "      // 한쪽 파일만 못 읽어도(예: 계정 저장소) 읽은 것은 넣고 오류를 함께 보인다",
    "      if (!stopped() && input.passwords && logins.length > 0) {"]],
  [282, ["        } else if (saved.reason !== 'cancelled') {",
    "          committed = true;",
    "          result.passwords.error = saved.reason === 'no-keyring' ? 'no-keyring' : saved.reason === 'broken' ? 'vault-broken' : 'save-failed';",
    "        }"]],
  [288, ["      if (state.fatal !== null) { result.status = 'failed'; result.error = state.fatal; }",
    "      else if (job.cancelled && !committed) result.status = 'cancelled';"]],
  [323, ["        const timer = setTimeout(() => end([]), SOURCES_TIMEOUT_MS);"]],
  [358, ["      if (running) return failedResult(input, 'busy');",
    "      if (deps.isSwitching()) return failedResult(input, 'switching');"]],
];
for (const [start, lines] of pinned) {
  for (const [offset, expected] of lines.entries()) {
    const line = start + offset;
    assert.equal(source[line - 1], expected, `${sourcePath}:${line}`);
  }
}
const fragment = (first, last = first) => source.slice(first - 1, last).join('\n');

const ts = `(function(isStorableOrigin, parseTotp) {
${fragment(40, 42)}
${fragment(66, 101)}
function lanes(total) {
  const items = { length: total };
  let length;
  const Array = { from: options => { length = options.length; } };
  const Promise = { all: value => value };
  const lane = () => {};
  ${fragment(150).replace('await ', '')}
  return length;
}
function delay(now, lastSent) {
  const state = {};
  const Date = { now: () => now };
  const setTimeout = (_callback, ms) => ms;
  ${fragment(177)}
  return state.timer;
}
function timeout() {
  const end = () => {};
  const setTimeout = (callback, ms) => { callback(); return ms; };
  ${fragment(323)}
  return timer;
}
function canSave(cancelled, fatal, requested, hasLogins) {
  const job = { cancelled };
  const state = { fatal: fatal ? 'failed' : null };
  const input = { passwords: requested };
  const logins = { length: Number(hasLogins) };
  ${fragment(261)}
  ${fragment(268)}
    return true;
  }
  return false;
}
function partFailed(cancelled, fatal, requested, done, hasError, part) {
  const job = { cancelled };
  const state = { fatal: fatal ? 'failed' : null };
  const input = { passwords: requested && part === 'passwords' };
  const result = {
    passwords: { error: hasError ? 'existing' : undefined },
    cookies: { requested: requested && part === 'cookies', error: hasError ? 'existing' : undefined }
  };
  const partDone = new Set(done ? [part] : []);
  ${fragment(261, 265)}
  return result[part].error === 'failed';
}
function finalStatus(cancelled, committed, fatal) {
  const job = { cancelled };
  const state = { fatal: fatal ? 'failed' : null };
  const result = { status: 'done' };
  ${fragment(288, 289)}
  return result.status;
}
function startCode(running, switching, input) {
  const deps = { isSwitching: () => switching };
  ${fragment(358, 359)}
  return { status: 'done' };
}
function saveError(reason) {
  const saved = { ok: false, reason };
  let committed = false;
  const result = { passwords: {} };
  if (saved.ok) {
  ${fragment(282, 285)}
  return result.passwords.error;
}
return { addSkip, blankResult, failedResult, toEntries, lanes, delay, timeout,
         canSave, partFailed, finalStatus, startCode, saveError };
})`;

// Fixture attestations are the host boundary. The real toEntries still uses
// Node's WHATWG URL parser and passes its computed origin to this callback.
const origins = new Map([
  ['https://example.test', true],
  ['http://example.test:8080', true],
  ['ftp://example.test', false],
  ['null', false],
]);
const config = { fixture: 'parsed OTP settings' };
const oracle = new Function('return ' + stripTypeScriptTypes(ts, { mode: 'strip' }))()(
  origin => {
    assert(origins.has(origin), `unexpected origin ${origin}`);
    return origins.get(origin);
  },
  otp => {
    assert(['fixture-valid', 'fixture-invalid'].includes(otp));
    return otp === 'fixture-valid' ? { ok: true, config } : { ok: false };
  },
);

const cases = [];
const wire = value => typeof value === 'boolean' ? Number(value) : value;
function add(label, op, args, result) {
  cases.push({
    label,
    input: [op, ...args.map(wire)].join(' '),
    expected: [].concat(result).map(wire).join(' '),
  });
}
function flags(n) {
  return Array.from({ length: 2 ** n }, (_, i) =>
    Array.from({ length: n }, (_, j) => Boolean(i & (1 << j))));
}
const urls = [
  ['HTTPS://EXAMPLE.TEST:443/a?key=x#f', 'https://example.test'],
  ['http://example.test:8080/path', 'http://example.test:8080'],
  ['ftp://example.test/item', 'ftp://example.test'],
  ['data:text/plain,opaque', 'null'],
  ['file:///example.csv', 'null'],
  ['https://[invalid', 'null'],
  ['', 'null'],
];
function login(hp, urlIndex, ho, ok, id) {
  const [url, origin] = urls[urlIndex];
  return {
    flags: [hp, origins.get(origin), ho, ok], origin,
    row: { url, username: `계정-${id}`, password: hp ? '비밀번호🔑' : '',
           otpauth: ho ? (ok ? 'fixture-valid' : 'fixture-invalid') : '' },
  };
}

const reasons = ['no-password', 'unsupported-origin', 'bad-otp', 'rejected', 'full', 'too-long'];
function checkLogins(label, logins, single = false) {
  const skipped = {};
  const entries = oracle.toEntries(logins.map(x => x.row), skipped);
  const kept = new Map(entries.map(entry => [entry.username, entry]));
  const codes = logins.map(({ row, origin }) => {
    const entry = kept.get(row.username);
    if (!entry) return row.password ? 2 : 1;
    assert.equal(entry.origin, origin);
    assert.equal(entry.password, row.password);
    if (row.otpauth === 'fixture-valid') assert.equal(entry.otp, config);
    return row.otpauth && !entry.otp ? 3 : 0;
  });
  const counts = reasons.slice(0, 3).map(reason => skipped[reason] ?? 0);
  assert.deepEqual(counts, [1, 2, 3].map(code => codes.filter(x => x === code).length));
  if (single) add(label, 'login_code', logins[0].flags, codes[0]);
  else add(label, 'login_batch', [logins.length, ...logins.flatMap(x => x.flags)], [...counts, ...codes]);
}

const errorNames = ['not-found', 'busy', 'switching', 'failed'];
function resultFields(result) {
  const { passwords: p, cookies: c } = result;
  assert.deepEqual(p.skipped, {});
  assert.deepEqual(c.skipped, {});
  return [Number(result.status === 'failed'), errorNames.indexOf(result.error) + 1,
          p.requested, c.requested, p.read, p.added, p.updated, p.kept, c.read, c.added];
}
for (const [browser, passwords, cookies] of flags(3)) {
  const input = { source: { kind: browser ? 'browser' : 'file' }, passwords, cookies };
  const blank = oracle.blankResult(input);
  add('blank', 'blank_result', [browser, passwords, cookies], resultFields(blank));
  add('request-cookies', 'requested_cookies', [browser, cookies], blank.cookies.requested);
  errorNames.forEach((error, i) => add(error, 'failed_result',
    [browser, passwords, cookies, i + 1], resultFields(oracle.failedResult(input, error))));
}
const singles = urls.flatMap((_, index) => flags(3).map(([hp, ho, ok], id) =>
  login(hp, index, ho, ok, index * 8 + id)));
singles.forEach((x, i) => checkLogins(`login-${i}`, [x], true));
checkLogins('empty', []);
checkLogins('mixed', singles);
checkLogins('all-skipped', singles.filter(x => !x.flags[0] || !x.flags[1]));
checkLogins('all-kept', singles.filter(x => x.flags[0] && x.flags[1]));
checkLogins('max-rows', Array.from({ length: 100_000 }, (_, i) =>
  login(i % 3 !== 0, i % urls.length, i % 2 === 0, i % 5 !== 0, i)));

function checkSkip(reason, count, delta) {
  const index = reasons.indexOf(reason);
  const initial = reasons.map((_, i) => i === index ? count : i + 1);
  const skipped = Object.fromEntries(reasons.flatMap((key, i) => initial[i] ? [[key, initial[i]]] : []));
  oracle.addSkip(skipped, reason, delta);
  add(reason, 'skip_add', [count, delta], skipped[reason] ?? 0);
  add(reason, 'add_skip', [index, delta, ...initial], reasons.map(key => skipped[key] ?? 0));
}
for (const reason of reasons) {
  for (const count of [0, 1, 4000000000000000]) {
    for (const delta of [-4000000000000000, -1, 0, 1, 4000000000000000]) {
      checkSkip(reason, count, delta);
    }
  }
}
function checkProgress(now, last) {
  const delay = oracle.delay(now, last);
  add('throttle-delay', 'progress_delay', [now, last], delay);
  add('throttle-due', 'progress_due', [now, last], delay === 0);
}
for (const [now, last] of [
  [0, 0], [100, 101], [199, 0], [200, 0], [201, 0],
  [0, 8000000000000000], [8000000000000000, 0],
]) checkProgress(now, last);
for (const n of [0, 1, 15, 16, 17, 4294967295]) add('cookie-lanes', 'cookie_batch', [n], oracle.lanes(n));
add('sources-timeout', 'sources_timeout_ms', [], oracle.timeout());
for (const args of flags(5)) {
  for (const part of ['passwords', 'cookies']) add(part, 'part_failed', args, oracle.partFailed(...args, part));
}
for (const args of flags(4)) add('save-gate', 'save_passwords', args, oracle.canSave(...args));
for (const args of flags(3)) add('final-status', 'final_status', args,
  ['done', 'failed', 'cancelled'].indexOf(oracle.finalStatus(...args)));
for (const args of flags(2)) {
  const result = oracle.startCode(...args, { source: { kind: 'file' } });
  add('start-gate', 'start_code', args, [undefined, 'busy', 'switching'].indexOf(result.error));
}
for (const [i, reason] of ['cancelled', 'no-keyring', 'broken', 'other'].entries()) {
  add('save-error', 'save_error_code', [i === 0, i === 1, i === 2],
      [undefined, 'no-keyring', 'vault-broken', 'save-failed'].indexOf(oracle.saveError(reason)));
}
const boundaryCount = cases.length;

assert(Number.isSafeInteger(Number(random)) && Number(random) >= 0);
let state = Number(seed) >>> 0;
function next(limit) {
  state = (Math.imul(1664525, state) + 1013904223) >>> 0;
  return (state >>> 8) % limit;
}
for (let i = 0; i < Number(random); i++) {
  const rows = Array.from({ length: 1 + next(64) }, (_, id) =>
    login(next(4) !== 0, next(urls.length), next(3) !== 0, next(2) === 1, id));
  checkLogins(`random-batch-${i}`, rows);
  checkProgress(1000 + next(500), 1000 + next(500));
  checkSkip(reasons[next(reasons.length)], next(100000), next(201) - 100);
  const total = next(65);
  add('random-cookie-lanes', 'cookie_batch', [total], oracle.lanes(total));
}
console.error(`경계·조합 ${boundaryCount}건, 무작위 ${cases.length - boundaryCount}건`);
console.log(JSON.stringify(cases));
