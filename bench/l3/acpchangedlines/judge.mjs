import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import * as path from 'node:path';

const [file, ...runners] = process.argv.slice(2);
const source = readFileSync(file, 'utf8');
const projectPath = path.resolve('/synthetic/acp');
const asObject = value => value && typeof value === 'object' ? value : {};
const identity = value => value;
const added = '(before?.added ?? 0) + (newLines.length - head - tail)';
const removed = '(before?.removed ?? 0) + (oldLines.length - head - tail)';

function substitute(text, before, after) {
  assert.equal(text.split(before).length, 2, before);
  return text.replace(before, () => after);
}

function load(text) {
  let notifications;
  const dependencies = {
    'node:path': path,
    './rpc': {
      object: asObject,
      AcpRpc: class {
        child = {};
        async settleLost() {}
        async close() {}
        async request(method, params, timeout, dispatch) {
          switch (method) {
            case 'initialize': return {};
            case 'session/new': return { sessionId: 'synthetic' };
            case 'session/set_mode': return {};
            case 'session/prompt':
              dispatch();
              for (const update of notifications) {
                this.onNotification('session/update', { sessionId: 'synthetic', update });
              }
              return { stopReason: 'end_turn' };
            default: throw new Error('Unexpected fake ACP request: ' + method);
          }
        }
      },
    },
    '../../shared/contracts': { ENGINE_LABELS: { synthetic: 'Synthetic' } },
    '../engine-contract': { ACTIVITY_LIMIT: 1000 },
    '../engine-choice': { engineShellPrefix: () => [] },
    '../shell-delegation-guard': { shellGuardFolder: () => undefined },
    '../app-action-descriptions': { appActionInputForDisplay: () => undefined, appActionRunTitle: () => undefined },
    '../app-rules-delivery': { appRulesText: () => '' },
    '../engine-images': { attachmentNotice: () => '' },
    './local-state': { getLocalProviderViews: () => [] },
    '../../shared/i18n/wire': { wire: identity, wireKo: identity },
  };
  const js = stripTypeScriptTypes(text.replace(/^import (.*) from ('[^']+');$/gm, (line, names, spec) => {
    if (names.startsWith('type ')) return '';
    return 'const ' + names.replace(/, type [\w]+/g, '') + ' = fixtureRequire(' + spec + ');';
  }).replace(/^export /gm, ''));
  const factory = new Function('fixtureRequire', 'changedTotal', 'process', js + '\nreturn runAcpSession;');
  return async (updates, changedTotal) => {
    notifications = updates;
    const events = [];
    const runSession = factory(id => dependencies[id] ?? {}, changedTotal, { env: {} });
    await runSession({ id: 'synthetic', args: [], envFor: () => ({}), modeIds: { run: 'run' } },
      '/synthetic/bin', { projectPath, prompt: 'synthetic', signal: new AbortController().signal,
        onEvent: event => { if (event.kind === 'files' || event.kind === 'changes') events.push(event); } });
    return events;
  };
}

function edit(id, name, oldText, newText, kind = 'edit', status = 'completed') {
  return { sessionUpdate: 'tool_call', toolCallId: String(id), kind, status,
    locations: [{ path: name }], content: [{ type: 'diff', path: name, oldText, newText }] };
}

const fixed = [
  edit(0, 'equal', 'a\nb', 'a\nb'),
  edit(1, 'disjoint', 'a\nb', 'c\nd\ne'),
  edit(2, 'prefix', 'a\nb', 'a\nc\nd'),
  edit(3, 'suffix', 'a\nz', 'b\nc\nz'),
  edit(4, 'overlap', 'a\na', 'a\na\na'),
  edit(5, 'lf', 'a', 'a\n'),
  edit(6, 'crlf', 'a\r\nb\r\n', 'a\nb\r\n'),
  edit(7, 'new', '', 'a\nb'),
  edit(8, 'gone', 'a\nb\nc', '', 'delete'),
  edit(9, 'moved', 'a', 'a', 'move'),
  edit(10, 'disjoint', 'x\nz', 'y\nz', 'edit', 'in_progress'),
  { sessionUpdate: 'tool_call_update', toolCallId: '10', status: 'completed' },
  edit(10, 'disjoint', 'x', 'ignored\nx\ny'),
];
const rows = [
  ['equal', 'modified', 0, 0], ['disjoint', 'modified', 4, 3], ['prefix', 'modified', 2, 1],
  ['suffix', 'modified', 2, 1], ['overlap', 'modified', 1, 0], ['lf', 'modified', 0, 0],
  ['crlf', 'modified', 1, 1], ['new', 'added', 2, 0], ['gone', 'deleted', 0, 3],
  ['moved', 'renamed', 0, 0],
];
const fixtureEvents = [
  ...[...rows, rows[1]].map(([name]) => ({ kind: 'files', paths: [path.join(projectPath, name)] })),
  { kind: 'changes', dropped: 0, changes: rows.map(([name, kind, added, removed]) =>
    ({ path: path.join(projectPath, name), kind, added, removed })) },
];

const seed = 0x414b5301;
let randomState = seed;
function random(modulus) {
  randomState = (Math.imul(randomState, 1664525) + 1013904223) >>> 0;
  return (randomState >>> 8) % modulus;
}
function text() {
  const tokens = ['x', '', 'y', 'z\r', '😀', 'e\u0301'];
  return Array.from({ length: random(11) }, () => tokens[random(tokens.length)]).join('\n') +
    (random(2) ? '\n' : '');
}
const batches = [fixed, ...Array.from({ length: 200 }, () =>
  Array.from({ length: 100 }, (_, i) =>
    edit(i, 'file' + random(11), text(), text(), ['edit', 'delete', 'move'][random(3)])))];

const patch = (left, right) => substitute(substitute(source, added, left), removed, right);
const oracle = load(source);
const expected = [];
for (const batch of batches) expected.push(await oracle(batch));
assert.deepEqual(expected[0], fixtureEvents);
const traced = load(patch('changedTotal(before?.added ?? 0, newLines.length, head, tail)',
  'changedTotal(before?.removed ?? 0, oldLines.length, head, tail)'));
const original = (previous, lines, head, tail) => previous + (lines - head - tail);
// Both subtractions and the exact addition are required at the native boundary.
const safe = (previous, lines, head, tail) =>
  [previous, lines, head, tail].every(value => Number.isSafeInteger(value) && value >= 0) &&
  head <= lines && tail <= lines - head && Number.isSafeInteger(original(previous, lines, head, tail));
const scalars = [];
for (const [index, batch] of batches.entries()) {
  assert.deepEqual(await traced(batch, (...args) => {
    assert.ok(safe(...args));
    scalars.push(args);
    return original(...args);
  }), expected[index]);
}
// Standalone boundaries include the largest exact JS sum and an entirely matched input.
const max = Number.MAX_SAFE_INTEGER;
scalars.push([max - 7, 10, 1, 2], [max, 10, 5, 5], [0, 0, 0, 0]);
const payload = scalars.map(args => args.join(' ')).join('\n') + '\n';
for (const runner of runners) {
  const run = spawnSync(runner, [], { input: payload, encoding: 'utf8', maxBuffer: 16 * 1024 * 1024 });
  if (run.error) throw run.error;
  assert.equal(run.status, 0, run.stderr);
  const actual = run.stdout.trim().split('\n').map(Number);
  assert.deepEqual(actual, scalars.map(args => original(...args)), runner);
  let cursor = 0;
  for (const [index, batch] of batches.entries()) {
    assert.deepEqual(await traced(batch, (...args) => {
      if (!safe(...args)) return original(...args);
      assert.deepEqual(args, scalars[cursor], runner);
      return actual[cursor++];
    }), expected[index], runner);
  }
  assert.equal(cursor, scalars.length - 3);
}
const mutants = [
  ['swapped-counts', patch(added.replace('newLines', 'oldLines'), removed.replace('oldLines', 'newLines'))],
  ['lost-carry', patch('newLines.length - head - tail', 'oldLines.length - head - tail')],
  ['double-suffix', patch(added + ' - tail', removed + ' - tail')],
];
for (const [name, mutant] of mutants) {
  assert.notDeepEqual(await load(mutant)(fixed), fixtureEvents, name);
}
console.log(`AKS seed=${seed} fixed=${fixed.length} seeded=${batches.length * 100 - 100} scalar=${scalars.length} lanes=${runners.length} mutants=${mutants.length}/${mutants.length}`);
