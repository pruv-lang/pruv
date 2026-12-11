import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const [source, output, lane] = process.argv.slice(2);
const read = (name) => readFileSync(join(source, 'src', name), 'utf8').split('\n');
const take = (lines, first, last = first) => lines.slice(first - 1, last).join('\n');
const terminal = read('renderer/terminal.ts');
const handler = read('renderer/screen-ai-terminal.ts');
const result = read('renderer/screen-ai-result.ts');
const wire = read('shared/app-action-wire.ts');
const commandSpec = read('shared/screen-ai-commands.ts');
const commands = read('renderer/screen-ai-commands.ts');
const paths = read('renderer/project-paths.ts');

const registration = take(commands, 830);
assert.match(registration, /'terminal-read': terminalRead,/);
const request = take(handler, 205);
const countExpression = request.match(/recentOutput\(state, (.+)\)\.split/)[1];
const baseline = new Function('offset', 'lines', `return ${countExpression}`);
const original = take(handler, 194, 237);
const sourceLine = (text, line, changed) => text.replace(take(handler, line), changed(take(handler, line)));
const replaceCount = (expression) => original.replace(request, request.replace(countExpression, expression));
const port = replaceCount('historyWindow(offset, lines)');
const included = [
  take(terminal, 26), take(handler, 29, 32), take(handler, 36, 110),
  take(terminal, 1234, 1247), take(result, 25, 45), take(result, 82),
  take(wire, 94), take(wire, 99), take(commandSpec, 359), take(paths, 32, 42),
].join('\n');

const rows = (count) => Array.from({ length: count }, (_, i) => ({ cells: `L${i + 1}` }));
const fixture = (name, history, args = {}, expected = {}) => ({ name, history, args, expected });
const cases = [];
for (const offset of [0, 2]) {
  for (const delta of [-1, 0, 1]) {
    const first = delta > 0 ? 2 : 1;
    const last = 3 + delta;
    const text = rows(last).slice(first - 1).map((row) => row.cells).join('\n');
    cases.push(fixture(`threshold ${offset}/${delta}`, rows(offset + 3 + delta), { offset, lines: 3 },
      { count: offset + 4, data: { id: 'visible', text, lines: last - first + 1,
        ...(delta > 0 ? { nextOffset: offset + 3 } : {}) } }));
  }
}

cases.push(
  fixture('default', rows(2), {}, { count: 61, data: { id: 'visible', text: 'L1\nL2', lines: 2 } }),
  fixture('maximum', rows(5201), { offset: 5000, lines: 200 }, { count: 5201, nextOffset: 5200 }),
  fixture('successive', rows(8), { lines: 3 },
    { count: 4, data: { id: 'visible', text: 'L6\nL7\nL8', lines: 3, nextOffset: 3 },
      second: { id: 'visible', text: 'L3\nL4\nL5', lines: 3, nextOffset: 6 } }),
  fixture('trim and fold', [
    { cells: 'older' }, { cells: 'left   ' }, { cells: '  right ', wrap: true },
    { cells: 'newer ' }, { cells: '  ' }, { cells: '' },
  ], { lines: 2 }, { count: 3, data: { id: 'visible', text: 'left     right\nnewer', lines: 2, nextOffset: 2 } }),
  fixture('empty buffer', [], { lines: 3 }, { count: 4, data: { id: 'visible', text: '', lines: 0 } }),
  fixture('blank buffer', [{ cells: '  ' }], { lines: 3 }, { count: 4, data: { id: 'visible', text: '', lines: 0 } }),
  fixture('offset beyond output', rows(2), { lines: 3, offset: 4 },
    { count: 8, data: { id: 'visible', text: '', lines: 0 } }),
  fixture('clipped line', [{ cells: '한'.repeat(1600) + 'TAIL' }], { lines: 1 }, { count: 2, clipped: true }),
  fixture('byte-cap drops older line', [{ cells: '한'.repeat(1600) }, { cells: 'new' }],
    { lines: 2 }, { count: 3, data: { id: 'visible', text: 'new', lines: 1, truncated: true, nextOffset: 1 } }),
  fixture('child scope', rows(1), { id: 'child-term', targetSessionId: 'child', lines: 1 },
    { count: 2, data: { id: 'child-term', text: 'L1', lines: 1 } }),
  fixture('bad lines before scope', [], { lines: 0, offset: -1, targetSessionId: 'stranger' },
    { failure: 'invalid', parameter: 'lines' }),
  fixture('fractional lines', [], { lines: 2.5 }, { failure: 'invalid', parameter: 'lines' }),
  fixture('too many lines', [], { lines: 201 }, { failure: 'invalid', parameter: 'lines' }),
  fixture('bad offset before scope', [], { offset: -1, targetSessionId: 'stranger' },
    { failure: 'invalid', parameter: 'offset' }),
  fixture('too far', [], { offset: 5001 }, { failure: 'invalid', parameter: 'offset' }),
  fixture('unknown caller', [], {}, { failure: 'callerGone' }),
  fixture('unauthorized session', [], { id: 'foreign', targetSessionId: 'stranger' },
    { failure: 'terminalTargetUnknown' }),
  fixture('foreign terminal', [], { id: 'foreign' }, { failure: 'terminalNotFound' }),
  fixture('missing terminal', [], { id: 'missing' }, { failure: 'terminalNotFound' }),
  fixture('terminal without buffer', [], { id: 'closed' }, { failure: 'terminalNotOpen' }),
);

function register(readBody, count, historyWindow) {
  const script = `${included}
    const actualOutput = recentOutput;
    const observeOutput = (state, count) => {
      recordCount(count);
      return actualOutput(state, count);
    };
    ${readBody.replace('recentOutput(state,', 'observeOutput(state,')}
    ({ ${registration} })`;
  const scope = {
    TextEncoder, recordCount: count, historyWindow,
    window: { lair: { hostPlatform: 'linux' } },
    t: (key) => key, keyed: (key, params) => ({ key, ...(params ? { params } : {}) }),
    keyedText: (message) => message.key, hostSupports: () => true,
    GUEST_FEATURE_SESSION_PROJECT: 'session-project', app: {},
  };
  const registrationObject = runInNewContext(stripTypeScriptTypes(script.replace(/^[ \t]*export /gm, '')), scope);
  return { read: registrationObject['terminal-read'], app: scope.app };
}

function attach(app, history) {
  const caller = { id: 'caller', projectId: 'p1', projectPath: '/fixture/project' };
  const child = { id: 'child', parentId: 'caller', projectId: 'p1', projectPath: '/fixture/project' };
  const stranger = { id: 'stranger', projectId: 'p2', projectPath: '/fixture/other' };
  app.snapshot = {
    sessions: [caller, child, stranger],
    projects: [{ id: 'p1', path: caller.projectPath }, { id: 'p2', path: stranger.projectPath }],
  };
  const term = { buffer: { active: {
    length: history.length,
    getLine: (index) => {
      const row = history[index];
      if (!row) return undefined;
      return {
        isWrapped: row.wrap ?? false,
        translateToString: (trim) => trim ? row.cells.replace(/ +$/, '') : row.cells,
      };
    },
  } } };
  app.panes = [
    { terminal: { id: 'visible', cwd: '/fixture/project/src', term } },
    { terminal: { id: 'child-term', sessionId: child.id, cwd: caller.projectPath, term } },
    { terminal: { id: 'foreign', sessionId: stranger.id, cwd: stranger.projectPath, term } },
    { terminal: { id: 'closed', cwd: caller.projectPath } },
  ];
}

async function runHost(body, evaluator) {
  const counts = [];
  const { read: performRead, app } = register(body, (count) => counts.push(count), evaluator);
  const traces = [];
  for (const { name, history, args, expected } of cases) {
    attach(app, history);
    const context = name === 'unknown caller' ? {} : { sessionId: 'caller' };
    counts.length = 0;
    const answer = await performRead({ id: 'visible', ...args }, undefined, context);
    const trace = [structuredClone(answer), counts.slice()];
    if (expected.second && Number.isInteger(answer.data?.nextOffset)) {
      const older = await performRead({ id: 'visible', ...args, offset: answer.data.nextOffset }, undefined, context);
      trace.push(structuredClone(older), counts.slice(1));
    }
    traces.push({ name, trace });
  }
  return traces;
}

function checkFixed(traces) {
  for (const [i, { name, expected }] of cases.entries()) {
    const [answer, counts, second, nextCounts] = traces[i].trace;
    if (expected.failure) {
      assert.equal(answer.ok, false, name);
      assert.equal(answer.messageI18n.key, `appActions.screen.${expected.failure}`, name);
      if (expected.parameter) assert.equal(answer.messageI18n.params.name, expected.parameter, name);
      if (expected.failure === 'terminalNotFound') assert.equal(answer.data.reason, 'terminal-not-found', name);
      assert.deepEqual(counts, [], name);
    } else {
      assert.deepEqual(counts, [expected.count], name);
      assert.equal(answer.ok, true, name);
      assert.equal(answer.status, 'done', name);
      if (expected.data) assert.deepEqual(answer.data, expected.data, name);
      if (expected.nextOffset) assert.equal(answer.data.nextOffset, expected.nextOffset, name);
      if (expected.second) {
        assert.deepEqual(second.data, expected.second, name);
        assert.deepEqual(nextCounts, [7], name);
      }
      if (expected.clipped) {
        assert.equal(answer.data.lines, 1, name);
        assert(answer.data.text.startsWith('\uE000') && answer.data.text.endsWith('TAIL'), name);
        assert.equal(answer.data.clippedLine, true, name);
        assert.equal(answer.data.clippedLineNote, 'appActions.screen.terminalReadClippedLine', name);
        assert.equal('nextOffset' in answer.data, false, name);
        assert.equal('truncated' in answer.data, false, name);
        assert(new TextEncoder().encode(JSON.stringify(answer.data)).length <= 3000, name);
      }
    }
  }
}

const fixed = [[0, 1], [0, 60], [0, 200], [1, 1], [4999, 199], [5000, 1], [5000, 200]];
let seed = 0xeb23d01a;
function random() {
  seed ^= seed << 13;
  seed ^= seed >>> 17;
  seed ^= seed << 5;
  return seed >>> 0;
}
const mixed = Array.from({ length: 20000 }, () => [random() % 5001, 1 + random() % 200]);
const pairKey = (offset, lines) => `${offset} ${lines}`;
const traces = await runHost(original, () => assert.fail('original entered the replacement core'));
checkFixed(traces);
if (!lane) {
  const hostPairs = new Map();
  const reviewed = await runHost(port, (offset, lines) => {
    assert(Number.isInteger(offset) && offset >= 0 && offset <= 5000);
    assert(Number.isInteger(lines) && lines >= 1 && lines <= 200);
    const count = baseline(offset, lines);
    hostPairs.set(pairKey(offset, lines), count);
    return count;
  });
  assert.deepEqual(reviewed, traces, 'port must preserve complete host traces');
  for (const [label, changed, witness] of [
    ['no lookahead', replaceCount('offset + lines'), 'threshold 0/1'],
    ['ignore offset', replaceCount('lines + 1'), 'threshold 2/1'],
    ['emit lookahead', sourceLine(port, 208, (line) => line.replace(/= .+;/, '= text;')), 'threshold 0/1'],
  ]) {
    const mutated = await runHost(changed, baseline);
    const i = cases.findIndex(({ name }) => name === witness);
    const [actual] = mutated[i].trace;
    const [expected] = traces[i].trace;
    assert.notDeepEqual(actual.data, expected.data, witness);
    console.log(`KILL ${label}: ${witness}`);
  }
  const inputs = [...fixed, ...mixed];
  writeFileSync(join(output, 'input.txt'), [...inputs.map((pair) => pairKey(...pair)), ...hostPairs.keys()].join('\n') + '\n');
  writeFileSync(join(output, 'mixed.txt'), mixed.map((pair) => pairKey(...pair)).join('\n') + '\n');
  writeFileSync(join(output, 'expected.txt'), [...inputs.map((pair) => baseline(...pair)), ...hostPairs.values()].join('\n') + '\n');
  console.log(`PASS oracle: seed 0xeb23d01a, ${fixed.length} fixed + ${mixed.length} seeded + ${hostPairs.size} host pairs, ${cases.length} fixtures including one successive read`);
} else {
  const keys = readFileSync(join(output, 'input.txt'), 'utf8').trimEnd().split('\n');
  const values = readFileSync(lane, 'utf8').trimEnd().split('\n');
  const pairs = new Map(keys.map((key, i) => [key, Number(values[i])]));
  const actual = await runHost(port, (offset, lines) => {
    const key = pairKey(offset, lines);
    assert(pairs.has(key), 'host pair missing from lane output');
    return pairs.get(key);
  });
  assert.deepEqual(actual, traces, 'lane must preserve complete host traces');
  console.log('PASS lane terminal responses and requested counts');
}
