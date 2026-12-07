
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [lair, seed, count] = process.argv.slice(2);
const source = name => readFileSync(join(lair, 'src/backend', name), 'utf8').split(/\r?\n/);
const winJob = source('win-job.ts');
const supervisor = source('command-supervisor.ts');
function excerpt(lines, first, last, sha) {
  const text = lines.slice(first - 1, last).join('\n');
  assert.equal(createHash('sha256').update(text).digest('hex'), sha, 'Pinned source excerpt changed');
  return text;
}
const reap = new Function(stripTypeScriptTypes(excerpt(winJob, 149, 155, '8acf3f3becee19ba3ccd692ff2acb7b227ba69bb91f1f475bf41c7071cb20a85').replace('export ', '')) + '\nreturn judgeReapLine;')();
const declarations = [
  [12, 16, '05156fc623c3a470038acacd884622ef24b8ed968845e95300ee2190e2550aa5'],
  [152, 177, '5e5dad309557b31d4ecfdc903f78ad6fba9c5576fc36194c8ff4e9b2541cb3aa'],
  [180, 183, 'c3529f17bfca121ca9b0faee058463bad9c76803fd77d8513fcc99fb47f6efab'],
  [190, 206, '3aff4b633439e29ee5edfbcfffeb9a099386c6c0f1b0ef0d19e10413df771812'],
  [212, 227, '36da404e096bce703f8630bf094224f3fae42198a2010a44449207752a18ae05'],
  [236, 330, 'cbf8571054eea4b969948e50eeb2499c839a8d21437ddcbf0f47dba33e9d2c6e'],
].map(([first, last, sha]) => excerpt(supervisor, first, last, sha)).join('\n');
const factory = new Function('process', 'Date', 'f', stripTypeScriptTypes(declarations) + String.raw`
  const {readFileSync, execFile, writeFileSync, renameSync, rmSync, spawn, spawnSync,
    delay, groupAlive, systemTaskkillPath, join, tmpdir, report, send, openSync, closeSync,
    StringDecoder, metaDetail} = f;
  const HOLD_CSHARP = '', HOLD_SCRIPT = '';
  let ladder, child, holdStatusFile, stopReason;
  return {
    reapLadder: (shell, path) => { child = shell; holdStatusFile = path; return killLadder(1); },
    start: readStartId,
    body: (reason, message, result) => { stopReason = reason; return writeResultFile(message, result); },
    run,
  };
`);
let rng = Number(seed) >>> 0;
function pick(n) {
  rng = (Math.imul(rng, 1664525) + 1013904223) >>> 0;
  return (rng >>> 8) % n;
}
const cases = [];
const hex = value => Buffer.from(value, 'utf8').toString('hex') || '-';
const add = (label, args, expected) => cases.push({
  label, input: [label, ...args.map(v => typeof v === 'string' ? hex(v) : Number(v))].join(' '),
  expected: expected.map(v => typeof v === 'string' ? hex(v) : String(Number(v))),
});
const span = value => value === null ? ['N'] : ['S', value];
function reapCase(line) { add('reap', [line ?? ''], [reap(line) === null]); }
async function statCase(stat) {
  const api = factory({platform: 'linux'}, Date, {readFileSync: () => stat});
  add('stat', [stat], span(await api.start(1, '')));
}
async function startCase(text, windows, failed) {
  const api = factory({platform: windows ? 'win32' : 'darwin'}, Date, {
    execFile: (_cmd, _args, _opts, done) => done(failed ? Error('query failed') : null, text),
  });
  add('start', [text, windows, failed], span(await api.start(1, '')));
}
async function holdCase(json) {
  const listeners = new Map();
  const shell = {pid: 1, once: (event, callback) => listeners.set(event, callback)};
  let report;
  const reported = new Promise(resolve => { report = resolve; });
  const api = factory({platform: 'win32', pid: 2}, Date, {
    readFileSync: () => { if (json === undefined) throw Error('missing'); return json; },
    execFile: (_cmd, _args, _opts, done) => done(null, '1'),
    spawn: () => shell, openSync: () => 1, closeSync() {}, rmSync() {},
    join, tmpdir: () => '/fake', report, send: async () => {}, metaDetail: String,
    StringDecoder: class { end() { return ''; } },
  });
  api.run({shell: 'fake', args: [], outputFile: 'fake', tailChars: 10});
  listeners.get('close')();
  listeners.get('exit')(99, 'SIGTERM');
  const out = await reported;
  let parsed;
  try { parsed = JSON.parse(json.replace(/^\uFEFF/, '')); } catch { /* host read failure */ }
  if (out.unconfirmed) {
    assert.match(out.spawnError, /^작업 개체 도우미 오류:/);
  } else {
    assert.equal(out.signal, 'SIGTERM');
    assert.equal(out.tail, '');
    assert.equal(out.truncated, false);
  }
  // The helper-error early return hides the other two fields. Observe them in a second
  // run without the error property and merge the independently observed decisions.
  let fields = [out.reaped, typeof out.code === 'number', !!out.unconfirmed];
  if (out.unconfirmed) {
    const cleanCase = await holdCase(JSON.stringify({clean: parsed.clean, code: parsed.code}));
    fields = [cleanCase[0], cleanCase[1], true];
  }
  add('hold', [parsed?.clean === true, typeof parsed?.code === 'number', parsed?.error !== undefined], fields);
  return fields;
}
function bodyCase(hasId, hasError, truthy, reaped, tail, reason) {
  let body;
  const date = new Date('2026-01-01T00:00:00.000Z');
  const api = factory({platform: 'linux', pid: 2}, class { toISOString() { return date.toISOString(); } }, {
    writeFileSync: (_file, text) => { body = JSON.parse(text); }, renameSync() {},
  });
  const i18n = truthy ? {key: 'example'} : undefined;
  api.body(reason, {delegationId: hasId ? 0 : undefined, outputFile: 'fake'}, {
    code: null, signal: 'SIGTERM', reaped, truncated: true, tail,
    fileError: hasError ? '' : undefined, fileErrorI18n: i18n,
  });
  if (body) {
    const keys = ['delegationId', 'attempt', 'code', 'signal', 'reaped', 'clean', 'truncated', 'tail', 'fileError'];
    if ('fileErrorI18n' in body) keys.push('fileErrorI18n');
    assert.deepEqual(Object.keys(body), [...keys, 'finishedAt', 'stopReason']);
    assert.deepEqual([body.delegationId, body.attempt, body.code, body.signal, body.reaped,
      body.truncated, body.tail, body.fileError, body.finishedAt, body.stopReason],
    [0, null, null, 'SIGTERM', reaped, true, tail, hasError ? '' : null, date.toISOString(), reason ?? null]);
  }
  add('body', [hasId, hasError, truthy, reaped], [!!body, !!body?.fileErrorI18n, !!body?.clean]);
}
async function ladderCase(windows, initial, first, last, holdClean) {
  let now = 0;
  const events = [];
  const shell = {
    get exitCode() { return (now < 12000 ? initial : first) ? null : 0; },
    signalCode: null,
    stdin: {end: () => events.push(['close', now])},
  };
  const proc = {
    platform: windows ? 'win32' : 'linux',
    kill: (pid, signal) => { assert.equal(pid, -1); events.push([signal, now]); },
  };
  const api = factory(proc, {now: () => now}, {
    readFileSync: () => JSON.stringify({clean: holdClean}),
    spawnSync: () => events.push(['taskkill', now]), systemTaskkillPath: () => 'fake',
    groupAlive: () => now < 5000 ? initial : now < 8000 ? first : last,
    delay: async ms => { events.push(['poll', ms]); now += ms; },
  });
  const clean = await api.reapLadder(shell, 'fake');
  const expectedOrder = windows ? ['close', ...(first ? ['taskkill'] : [])] :
    initial ? ['SIGTERM', ...(first ? ['SIGKILL'] : [])] : [];
  assert.deepEqual(events.filter(([type]) => type !== 'poll').map(([type]) => type), expectedOrder);
  const polls = events.filter(([type]) => type === 'poll').map(([, ms]) => ms);
  const firstPoll = polls[0] ?? 0;
  const reapPoll = polls.find(ms => ms !== firstPoll) ?? 0;
  const sum = ms => ms ? polls.filter(v => v === ms).length * ms : 0;
  add('ladder', [windows, initial, first, last, holdClean],
    ['close', 'taskkill', 'SIGTERM', 'SIGKILL'].map(type => events.some(e => e[0] === type))
      .concat(sum(firstPoll), firstPoll, sum(reapPoll), reapPoll, clean));
}

for (const line of [undefined, '', 'reaped true tree=clean unbound=0', 'reaped true tree=unknown unbound=-1',
  'reaped true tree=left unbound=0', 'reaped false tree=clean unbound=0', 'reaped true tree=clean unbound=-',
  'reaped true tree=clean unbound=+1', 'reaped true tree=clean unbound=１', 'reaped true tree=unknown unbound=1 junk',
  ' reaped true tree=clean unbound=-000 \r\n', '\uFEFFreaped true tree=clean unbound=1\u2029',
  '\u0085reaped true tree=clean unbound=1', 'reaped true tree=clean unbound=1\n2']) reapCase(line);
const whitespace = ['\t', '\n', '\v', '\f', '\r', ' ', '\u00A0', '\u1680',
  ...Array.from({length: 11}, (_, i) => String.fromCharCode(0x2000 + i)),
  '\u2028', '\u2029', '\u202F', '\u205F', '\u3000', '\uFEFF', '\u0085', '\u180E'];
for (const ws of whitespace) {
  reapCase(ws + 'reaped true tree=clean unbound=0' + ws);
  await startCase(ws + '123' + ws, true, false);
}
const stat = fields => '42 (한)😀) ' + fields.join(' ');
const fields = Array.from({length: 22}, (_, i) => String(i));
for (const s of ['', 'no close', ')', ') ', ')'.repeat(4050) + ' ' + fields.join(' '),
  stat(fields.slice(0, 19)), stat(fields.slice(0, 20)), ')'.padEnd(21),
  stat(fields), stat(fields.with(19, '😀')), stat(fields.with(19, '')), stat(fields).replace('😀) ', '😀)🦀')]) await statCase(s);
for (const value of ['', '   ', ' 0 ', '-8', '01', '12\n34', '２０', 'Wed Dec  7 12:00:00 2026', '\0', '😀']) {
  for (const windows of [false, true]) for (const failed of [false, true]) await startCase(value, windows, failed);
}
for (const value of [undefined, '', '{', '\uFEFF{}', '\uFEFF\uFEFF{}', 'null', '1', '[]',
  '{"code":0,"clean":true}', '{"code":null,"clean":1}', '{"code":1.5,"error":null}',
  '{"code":1e400,"clean":true}', '{"code":"1","clean":"true","error":""}', '{"error":{}}']) await holdCase(value);
for (let bits = 0; bits < 16; bits++) {
  const b = Array.from({length: 4}, (_, i) => !!(bits & (1 << i)));
  bodyCase(...b, bits === 15 ? 'x'.repeat(1048576) : '😀\r\n"\\\0\uD800', [undefined, 'stop', 'disconnect'][bits % 3]);
}
for (const hold of [false, true]) for (const [a, b, c] of [[false, false, false], [true, false, false], [true, true, false], [true, true, true]]) {
  for (const windows of [false, true]) await ladderCase(windows, a, b, c, hold);
}
for (let i = 0; i < Number(count); i++) {
  const ws = whitespace[pick(whitespace.length)];
  const number = ['0', '-1', '12345678901234567890', 'x', '', '００'][pick(6)];
  reapCase(ws + 'reaped ' + ['true', 'false'][pick(2)] + ' tree=' + ['clean', 'left', 'unknown', '?'][pick(4)] + ' unbound=' + number + ws);
  await statCase(stat(Array.from({length: pick(25)}, () => [number, '😀', '', 'R', '0'][pick(5)])));
  await startCase(ws + number + ws, pick(2) === 0, pick(5) === 0);
}
console.log(JSON.stringify(cases));
