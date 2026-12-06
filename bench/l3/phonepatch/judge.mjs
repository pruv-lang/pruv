import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [lair, casesPath, runner] = process.argv.slice(2);
const source = readFileSync(join(lair, 'src/remote/phone-events.ts'), 'utf8').split(/\r?\n/);
const lines = readFileSync(new URL('./lair-lines.ts', import.meta.url), 'utf8').split('\n');
let line = 0;
function excerpt(first, last) {
  const checked = [];
  for (let n = first; n <= last; n++) {
    assert.equal(lines[line], source[n - 1], 'phone-events.ts:' + n);
    checked.push(lines[line++]);
  }
  return checked.join('\n');
}
const body = excerpt(50, 50);
const headerJson = excerpt(155, 161);
const makeBase = excerpt(770, 778);
const diff = excerpt(781, 828);
const turnPatch = excerpt(1261, 1286);
assert.deepEqual(lines.slice(line), ['']);

const oracle = new Function('turnContextOf', 'turnOf', 'viewOf', 'rowOf', 'turnPatch',
  stripTypeScriptTypes([body, headerJson, 'class Watch {', makeBase, diff, '}'].join('\n')) +
  '\nreturn { Watch, VIEW_BODY };')(
  () => ({}), turn => turn, (open, _rev, turns) => ({ ...open.view, turns }),
  row => row, (_id, before, after) => ({ before, after }));
const patchTurn = new Function(stripTypeScriptTypes(turnPatch) + '\nreturn turnPatch;')();
const { Watch, VIEW_BODY } = oracle;

const json = value => JSON.stringify(value) ?? '';
const word = text => '@' + Buffer.from(text, 'utf8').toString('hex');
const words = texts => [texts.length, ...texts.map(word)];
const ids = items => words(items.map(item => item.id));
const texts = items => words(items.map(json));
const keys = obj => words(Object.keys(obj));
const values = obj => texts(Object.values(obj));
const object = pairs => Object.fromEntries(pairs.map(([key, value]) => [key, value]));
const items = pairs => pairs.map(([id, value]) => ({ id, value }));
const flag = value => Number(Boolean(value));

function watch(before, after, oldTurns, newTurns, rows = [], fullWindow = false) {
  const host = new Watch();
  host.projectNames = () => ({});
  let removed = false;
  host.sendRaw = (_conn, event) => {
    assert.equal(event.type, 'resync');
    removed = true;
  };
  const base = host.makeBase({ row: rows[0] }, { ...before, turns: oldTurns });
  let start;
  Object.defineProperty(newTurns, 'slice', {
    value(index) {
      start = index < 0 ? Math.max(0, this.length + index) : index;
      return Array.prototype.slice.call(this, fullWindow ? 0 : index);
    },
    configurable: true,
  });
  const open = { row: rows[1], view: after, state: { session: { id: 's', turns: newTurns } } };
  const patch = host.diff({ more: {} }, { base }, open, () => ({ n: 1 }));
  return { patch, removed, start };
}

function reply(old, next) {
  const patch = patchTurn('t', { reply: old }, { reply: next });
  if (Object.hasOwn(patch, 'replyAppend')) {
    assert.equal(old + patch.replyAppend, next);
    return Buffer.byteLength(old);
  }
  return Object.hasOwn(patch, 'reply') ? -2 : -1;
}

// A UTF-16 prefix can end between surrogate halves. The Node result is observable,
// but neither Rust &str nor Pruv str can take that prefix as input.
assert.deepEqual(patchTurn('t', { reply: '\ud83d' }, { reply: '😀' }), {
  turnId: 't', replyAppend: '\ude00',
});

function evaluate([op, ...args]) {
  switch (op) {
    case 'header_key': {
      const [key] = args;
      return [[word(key)], [flag(!VIEW_BODY.has(key))]];
    }
    case 'window_start': {
      const [turnIds, first, count] = args;
      const old = Array.from({ length: count }, (_, i) => ({ id: i ? 'base/' + i : first }));
      const { start } = watch({}, {}, old, turnIds.map(id => ({ id })));
      return [[...words(turnIds), word(first), count], [start]];
    }
    case 'header_changes': {
      const [before, after] = args.map(object);
      const { patch } = watch(before, after, [], []);
      const oldKeys = Object.keys(before);
      const newKeys = Object.keys(after);
      const changed = key => Object.hasOwn(patch?.view ?? {}, key);
      const expected = [
        ...oldKeys.flatMap((key, i) => changed(key) ? [i] : []),
        ...newKeys.flatMap((key, j) => !Object.hasOwn(before, key) && changed(key) ? [oldKeys.length + j] : []),
      ];
      return [[...keys(before), ...values(before), ...keys(after), ...values(after)], expected];
    }
    case 'turns_plan': {
      const [before, after] = args.map(items);
      // This entry takes the already selected window.
      const { patch, removed } = watch({}, {}, before, after, [], true);
      const pairs = (patch?.turns ?? []).map(({ turn, before: old, after: next }) =>
        [after.indexOf(turn ?? next), old === undefined ? -1 : before.indexOf(old)]);
      return [[...ids(before), ...texts(before), ...ids(after), ...texts(after)],
        [flag(removed), pairs.length, ...pairs.map(pair => pair[0]), ...pairs.map(pair => pair[1])]];
    }
    case 'turn_patch_plan': {
      const [oldFields, newFields, oldItems, newItems] = args;
      const before = object(oldFields);
      const after = object(newFields);
      const oldActivity = items(oldItems ?? []);
      const newActivity = items(newItems ?? []);
      if (oldItems !== null) before.activity = oldActivity;
      if (newItems !== null) after.activity = newActivity;
      const patch = patchTurn('t', before, after);
      const fields = Object.keys(after).flatMap((key, i) => Object.hasOwn(patch.fields ?? {}, key) ? [i] : []);
      const activity = (patch.activity ?? []).map(item => newActivity.indexOf(item));
      return [[...keys(before), ...keys(after), ...values(before), ...values(after),
        ...ids(oldActivity), ...texts(oldActivity), ...ids(newActivity), ...texts(newActivity)],
        [flag(Object.hasOwn(patch, 'turn')), fields.length, ...fields, ...activity]];
    }
    case 'reply_delta': {
      const [old, next] = args;
      return [[word(old), word(next)], [reply(old, next)]];
    }
    case 'changed_parts': {
      const [row, baseRow, draft, baseDraft, queue, baseQueue, older, baseOlder, headers, turns, removed] = args;
      const before = { draft: baseDraft, queue: baseQueue, olderTurnIds: baseOlder };
      const after = { draft, queue, olderTurnIds: older };
      for (let i = 0; i < headers; i++) after['field/' + i] = i;
      const oldTurns = removed ? [{ id: 'removed' }] : [];
      const newTurns = Array.from({ length: turns }, (_, i) => ({ id: String(i) }));
      const trace = watch(before, after, oldTurns, newTurns, [baseRow, row]);
      const bits = ['row', 'view', 'draft', 'queue', 'olderTurnIds', 'turns']
        .reduce((sum, field, i) => sum + (Object.hasOwn(trace.patch ?? {}, field) ? 2 ** i : 0), 0);
      assert.equal(trace.patch === null, bits === 0 && !trace.removed);
      return [[...args.slice(0, 8).map(x => word(json(x))), headers, turns, flag(removed)],
        [bits + 64 * flag(trace.removed)]];
    }
    default: throw new Error('unknown operation ' + op);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const requests = cases.map(([op, ...args]) => {
  const [input, expected] = evaluate([op, ...args]);
  return { line: [op, ...input].join(' '), expected };
});
const result = spawnSync(runner, ['cases'], {
  input: requests.map(request => request.line + '\n').join(''),
  encoding: 'utf8', maxBuffer: 32 * 1024 * 1024,
});
assert.equal(result.status, 0, result.error?.message ?? result.stderr);
const output = result.stdout.replace(/\n$/, '').split('\n');
assert.equal(output.length, requests.length);
let differences = 0;
for (const [i, { expected }] of requests.entries()) {
  const actual = output[i] === '' ? [] : output[i].split(' ').map(Number);
  try {
    assert.deepEqual(actual, expected);
  } catch {
    if (++differences <= 3) console.error(JSON.stringify({ case: cases[i], expected, actual }));
  }
}
console.log(JSON.stringify({ cases: cases.length, differences }));
