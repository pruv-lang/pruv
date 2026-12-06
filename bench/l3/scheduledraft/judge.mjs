
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const [copy, casesPath] = process.argv.slice(2);
const ranges = [
  ['src/renderer/schedule-panel.ts', [[126, 130], [277, 277], [282, 293], [309, 343], [345, 420]]],
  ['src/shared/schedules.ts', [[9, 9], [11, 11], [13, 13], [15, 16]]],
];
const pinned = readFileSync(new URL('./lair-lines.ts', import.meta.url), 'utf8').split('\n');
const excerpt = [];
for (const [file, spans] of ranges) {
  const lines = readFileSync(join(copy, file), 'utf8').split(/\r?\n/);
  for (const [start, end] of spans) {
    for (let n = start; n <= end; n++) {
      if (lines[n - 1] !== pinned[excerpt.length]) throw Error('Pinned excerpt mismatch at ' + file + ':' + n);
      excerpt.push(lines[n - 1]);
    }
  }
}
if (pinned.length !== excerpt.length + 1 || pinned.at(-1) !== '') throw Error('Wrong pinned excerpt length');

const api = runInNewContext(
  stripTypeScriptTypes(excerpt.join('\n')).replace(/^export const /gm, 'const ') +
  '\n({ listOf, timedRepeatOf, inputOf })', {
    t: key => key,
    commonText: key => key,
    app: { snapshot: { projects: [{ path: '/git', id: 'project' }], schedules: [] } },
    isGit: path => path === '/git',
    draftNoFolder: () => false,
  },
);
const kindNames = ['once', 'hourly', 'daily', 'weekdays', 'weekly'];
const states = ['ready', 'loading', 'failed'];
const errors = [
  null, 'common.prompt.nameRequired', 'err.folder', 'err.dateTime', 'err.minute', 'err.time',
  'local.err.interval', 'local.err.timeout', 'local.loading', 'script.loading', 'commandFailed',
  'local.err.command', 'local.err.oneLine', 'local.err.tooLong', 'err.prompt', 'ghNoGit',
  'err.labels', 'pickProblem', 'err.account', 'precheck.loading', 'precheckFailed',
  'precheck.err.oneLine', 'precheck.err.tooLong', 'stop.errMaxRuns', 'stop.errUntil', 'stop.errWhen',
];
function errorCode(value) {
  if (typeof value !== 'string') return 0;
  const code = errors.indexOf(value.replace(/^workPanels\.schedule\./, ''));
  if (code < 1) throw Error('Unknown error ' + value);
  return code;
}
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
  if (items.length) throw Error('Unresolved list spans');
  return spans;
}
function judge([op, ...a]) {
  if (op === 'S' || op === 'U') return listSpans(a[0], op === 'U');
  if (op === 'T') {
    const [kind, date, time, minute] = a;
    return errorCode(api.timedRepeatOf({ date, time, minute: minute === -1 ? NaN : minute }, kindNames[kind]));
  }
  if (op === 'K') {
    const [name, projectPath, woken, kind, date, time, minute, every, local, timeout,
      state, savedScript, command] = a;
    const result = api.inputOf({
      type: local ? 'local' : 'script', name, prompt: '', projectPath,
      woken: woken ? { repeat: { kind: 'hourly', minute: 1 } } : undefined,
      taskKind: kindNames[kind] ?? 'every', date, time, minute: minute === -1 ? NaN : minute,
      every, timeout, commandState: states[state], savedKind: savedScript ? 'script' : undefined,
      commandError: 'commandFailed', command, url: '',
    });
    const code = errorCode(result);
    return code ? [code, 0, 0] : [0, result.repeat.seconds ?? 0, result.local?.timeoutSeconds ?? 0];
  }
  const base = { type: 'ai', name: 'name', prompt: 'prompt', projectPath: '/git',
    kind: 'once', date: '2026-10-01', time: '12:00', account: undefined, isolate: true, chat: 'new',
    pick: () => ({ engine: 'engine', model: 'model' }) };
  if (op === 'C') {
    const [chat, chatMissingId] = a;
    const result = api.inputOf({ ...base, chat, chatMissingId }).chat;
    if (result.kind === 'new') return 0;
    if (result.kind === 'none') return 1;
    if (!Object.hasOwn(result, 'sessionId')) return 4;
    const missing = chat === 'missing' && Boolean(chatMissingId);
    if (result.sessionId !== (missing ? chatMissingId : chat.slice(2))) throw Error('Wrong session ID');
    return missing ? 2 : 3;
  }
  if (op !== 'A') throw Error('Unknown operation ' + op);
  const [name, prompt, project, kind, git, event, labels, date, time, minute, pickProblem,
    accountUnset, checkLocked, precheckState, precheck, attach, editing, branch, drafts,
    stopMax, stopDate, stopTime, saved, savedDate, savedTime, stopWhen] = a;
  const result = api.inputOf({
    ...base, name, prompt, projectPath: project && (git ? '/git' : '/plain'),
    kind: kindNames[kind] ?? 'github', event: ['pr-opened', 'checks-failed', 'issue-labeled'][event],
    labels, authors: '@author', date, time, minute: minute === -1 ? NaN : minute,
    pick: () => pickProblem ? { problem: 'pickProblem' } : base.pick(),
    account: accountUnset ? null : undefined, checkLocked, precheckState: states[precheckState],
    precheckError: 'precheckFailed', precheck, attach, id: editing ? '' : undefined, branch, drafts,
    stopMax, stopDate, stopTime, stopWhen,
    stopUntilSaved: saved ? { date: savedDate, time: savedTime, iso: 'saved-iso' } : undefined,
  });
  const code = errorCode(result);
  if (code) return [code, 0, 0];
  const { repeat, precheck: check, precheckClear, stop } = result;
  const flags = [repeat.branch, repeat.drafts, check, check?.attachOutput, precheckClear,
    stop?.until === 'saved-iso', stop?.until && stop.until !== 'saved-iso', stop?.when];
  return [0, stop?.maxRuns ?? 0, flags.reduce((sum, on, i) => sum + (on ? 1 << i : 0), 0)];
}

// Ensure each error code is exercised by the generated suite.
// SD-UTF16 checks the source behavior on strings outside the UTF-8 interface.
const unpaired = '\uD800';
if (api.listOf(unpaired + ',' + unpaired).join(',') !== unpaired || unpaired.isWellFormed()) {
  throw Error('SD-UTF16 source or UTF-8 domain mismatch');
}
// SD-SET checks nonempty output independently of the span reconstruction.
if (JSON.stringify(api.listOf('a')) !== '["a"]' ||
    JSON.stringify(listSpans('a', true)) !== '[0,1]' ||
    JSON.stringify(listSpans('a', false)) !== '[0,1]') {
  throw Error('SD-SET singleton witness mismatch');
}
const seen = new Set();
for (const entry of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  const result = judge(entry);
  if (entry[0] === 'T') seen.add(result);
  if (entry[0] === 'K' || entry[0] === 'A') seen.add(result[0]);
  console.log(JSON.stringify(result));
}
for (let code = 0; code < errors.length; code++) {
  if (!seen.has(code)) throw Error('Missing error-table coverage for ' + code);
}
