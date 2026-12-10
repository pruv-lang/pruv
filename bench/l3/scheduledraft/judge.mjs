// Judges the cases with the pinned Lair source, read from a checkout; no Lair text is stored here.
import assert from 'node:assert';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const [copy, casesPath] = process.argv.slice(2);
// [path, first line, last line, sha256 prefix of those lines]
const PANEL = 'src/renderer/schedule-panel.ts';
const SHARED = 'src/shared/schedules.ts';
const ranges = [
  [SHARED, 11, 11, 'ad0ce4efc20c3787'], [SHARED, 13, 13, '16f00a775e9d3127'], [SHARED, 15, 15, 'a1ac6944228213b5'], [SHARED, 17, 18, 'ce1f8d499811f9d6'],
  [PANEL, 125, 129, '54a873195aff5d14'], [PANEL, 192, 194, '491ece6204cf0f89'], [PANEL, 247, 247, 'e4759d0890ea4a46'], [PANEL, 252, 263, '4594424b4e618420'],
  [PANEL, 279, 314, '31081bdb08b46ae2'], [PANEL, 316, 397, '649c3d97289daba4'],
];
const files = new Map();
const excerpt = ranges.map(([path, first, last, digest]) => {
  if (!files.has(path)) files.set(path, readFileSync(join(copy, path), 'utf8').split(/\r?\n/));
  const text = files.get(path).slice(first - 1, last).join('\n');
  assert.equal(createHash('sha256').update(text).digest('hex').slice(0, 16), digest, `${path}:${first}-${last}`);
  return text;
}).join('\n');

const snapshot = { projects: [{ path: '/git', id: 'project' }], schedules: [] };
const api = runInNewContext(
  stripTypeScriptTypes(excerpt).replace(/^export /gm, '') + '\n({ listOf, timedRepeatOf, inputOf })', {
    t: key => key,
    commonText: key => key,
    app: { snapshot },
    isGit: path => path === '/git',
    draftNoFolder: () => false,
  },
);
const kindNames = ['once', 'hourly', 'daily', 'weekdays', 'weekly'];
const states = ['ready', 'loading', 'failed'];
const tiers = [undefined, 'cheap', 'mid', 'strong'];
const accounts = [null, 'auto', '', 'acct-draft'];
const errorKey = value => value.replace(/^workPanels\.schedule\./, '');
const minuteOf = value => value === null ? NaN : value;

function listSpans(text, stripAuthor) {
  const spans = [], items = api.listOf(text);
  let offset = 0;
  // Locate each returned string in the first comma field with that trimmed value.
  for (const field of text.split(',')) {
    const item = field.trim();
    if (item && items[0] === item) {
      items.shift();
      const start = offset + Buffer.byteLength(field.slice(0, field.length - field.trimStart().length));
      spans.push(start + Number(stripAuthor && item.startsWith('@')), start + Buffer.byteLength(item));
    }
    offset += Buffer.byteLength(field) + 1;
  }
  assert.equal(items.length, 0, 'unresolved list spans');
  return spans;
}

const base = { type: 'ai', name: 'name', prompt: 'prompt', projectPath: '/git', kind: 'once',
  date: '2026-10-01', time: '12:00', account: 'auto', isolate: true, chat: 'new', precheck: '', precheckState: 'ready',
  pick: () => ({ engine: 'codex', model: 'm', problem: '' }) };

function chatClass(chat, missingId, sent) {
  if (sent.kind === 'new') return 'new';
  if (sent.kind === 'none') return 'none';
  if (!Object.hasOwn(sent, 'sessionId')) return 'same';
  const missing = chat === 'missing' && Boolean(missingId);
  assert.equal(sent.sessionId, missing ? missingId : chat.slice(2));
  return missing ? 'missing' : 'prefixed';
}

function judge([op, ...a]) {
  snapshot.schedules = [];
  if (op === 'S' || op === 'U') return listSpans(a[0], op === 'U');
  if (op === 'T') {
    const [kind, date, time, minute] = a;
    const result = api.timedRepeatOf({ date, time, minute: minuteOf(minute) }, kindNames[kind]);
    return typeof result === 'string' ? errorKey(result) : null;
  }
  if (op === 'C') {
    const [chat, chatMissingId] = a;
    return chatClass(chat, chatMissingId, api.inputOf({ ...base, chat, chatMissingId }).chat);
  }
  if (op === 'K') {
    const [name, projectPath, woken, kind, date, time, minute, every, local, timeout,
      state, savedScript, command] = a;
    const result = api.inputOf({
      type: local ? 'local' : 'script', name, prompt: '', projectPath,
      woken: woken ? { repeat: { kind: 'hourly', minute: 1 } } : undefined,
      taskKind: kindNames[kind] ?? 'every', date, time, minute: minuteOf(minute),
      every, timeout, commandState: states[state], savedKind: savedScript ? 'script' : undefined,
      commandError: 'commandFailed', command, url: '',
    });
    if (typeof result === 'string') return errorKey(result);
    // A woken task keeps its saved repeat, which the entry does not read.
    return { every: woken ? null : result.repeat.seconds ?? null, timeout: result.local?.timeoutSeconds ?? null };
  }
  assert.equal(op, 'A');
  const [name, prompt, project, kind, git, event, labels, date, time, minute, pickProblem, tier,
    account, checkLocked, precheckState, precheck, attach, editing, branch, drafts, stopMax,
    stopDate, stopTime, savedUntil, savedDate, savedTime, stopWhen, chat, chatMissingId, fallback,
    savedAccount, savedAny, savedFallback] = a;
  if (savedAccount || savedAny || savedFallback) {
    assert.ok(editing, 'saved schedule facts need an edited schedule');
  }
  if (editing) {
    snapshot.schedules = [{ id: 'sch', prompt: 'saved',
      ...(savedAccount ? { account: ['', 'acct-saved', 'auto', ''][savedAccount] } : {}),
      ...(savedAny ? { engineAny: { tier: 'mid' } } : {}),
      ...(savedFallback ? { startFallback: savedFallback === 2 } : {}) }];
  }
  const result = api.inputOf({
    ...base, name, prompt, projectPath: project && (git ? '/git' : '/plain'),
    kind: kindNames[kind] ?? 'github', event: ['pr-opened', 'checks-failed', 'issue-labeled'][event],
    labels, authors: '@author', date, time, minute: minuteOf(minute),
    pick: () => ({ engine: 'codex', model: 'm', problem: pickProblem ? 'pickProblem' : '' }),
    tier: tiers[tier], account: accounts[account], checkLocked, precheckState: states[precheckState],
    precheckError: 'precheckFailed', precheck, attach, id: editing ? 'sch' : undefined, branch, drafts,
    stopMax, stopDate, stopTime, stopWhen,
    stopUntilSaved: savedUntil ? { date: savedDate, time: savedTime, iso: 'saved-iso' } : undefined,
    chat, chatMissingId, startFallback: [undefined, true, false][fallback],
  });
  if (typeof result === 'string') return errorKey(result);
  const { repeat, precheck: check, precheckClear, stop, engineAny } = result;
  return {
    maxRuns: stop?.maxRuns ?? null,
    branch: Boolean(repeat.branch),
    drafts: Boolean(repeat.drafts),
    precheck: check ? 'send' : precheckClear ? 'clear' : 'omit',
    attach: Boolean(check?.attachOutput),
    until: stop?.until === 'saved-iso' ? 'saved' : stop?.until ? 'built' : 'omit',
    when: Boolean(stop?.when),
    engineAny: engineAny === undefined ? 'omit' : engineAny === null ? 'clear' : engineAny.tier,
    account: result.account,
    startFallback: result.startFallback === undefined ? 'omit' : result.startFallback ?? 'clear',
  };
}

// SD-UTF16 checks the source behavior on strings outside the UTF-8 interface.
const unpaired = '\uD800';
assert.equal(api.listOf(unpaired + ',' + unpaired).join(','), unpaired);
assert.ok(!unpaired.isWellFormed());
// SD-SET checks nonempty output independently of the span reconstruction.
assert.equal(JSON.stringify(api.listOf('a')), '["a"]');
assert.equal(JSON.stringify(listSpans('a', true)), '[0,1]');
assert.equal(JSON.stringify(listSpans('a', false)), '[0,1]');

const errors = [
  'common.prompt.nameRequired', 'err.folder', 'err.dateTime', 'err.minute', 'err.time',
  'local.err.interval', 'local.err.timeout', 'local.loading', 'script.loading', 'commandFailed',
  'local.err.command', 'local.err.oneLine', 'local.err.tooLong', 'err.prompt', 'ghNoGit',
  'err.labels', 'pickProblem', 'err.account', 'precheck.loading', 'precheckFailed',
  'precheck.err.oneLine', 'precheck.err.tooLong', 'stop.errMaxRuns', 'stop.errUntil', 'stop.errWhen',
  'engineAnySameChat',
];
const seen = new Set();
for (const entry of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  const result = judge(entry);
  if ('TKA'.includes(entry[0]) && typeof result === 'string') {
    assert.ok(errors.includes(result), 'unknown error ' + result);
    seen.add(result);
  }
  console.log(JSON.stringify(result));
}
for (const key of errors) assert.ok(seen.has(key), 'missing error coverage for ' + key);
