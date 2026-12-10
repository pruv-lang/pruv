import assert from 'node:assert/strict';
import {readFileSync, writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {join, resolve} from 'node:path';
import {parseArgs} from 'node:util';

const {values: options, positionals: [wirePath]} = parseArgs({
  options: {'lair-copy': {type: 'string'}, seed: {type: 'string', default: '2026'},
    random: {type: 'string', default: '2000'}},
  allowPositionals: true,
});
assert.ok(options['lair-copy'] && wirePath, 'usage: judge.mjs --lair-copy DIR [--seed N] [--random N] WIRE');
const seed = Number(options.seed);
const randomCount = Number(options.random);
assert.ok(Number.isSafeInteger(seed) && Number.isSafeInteger(randomCount) && randomCount >= 0);

// run.py asserts the judged ranges (number + sha256) on this copy before it runs the judge.
const cut = (path, first, last) =>
  readFileSync(join(options['lair-copy'], path), 'utf8').split('\n').slice(first - 1, last).join('\n');
const evalLine = (line, name) => new Function(stripTypeScriptTypes(line.replace(/^export /, '')) + '\nreturn ' + name + ';')();
const excerpt = cut('src/backend/grok-worker.ts', 39, 127);
const targetMax = evalLine(cut('src/shared/delegation-types.ts', 67, 67), 'DELEGATION_ACTIVITY_TARGET_MAX');
const kinds = evalLine(cut('src/shared/schedule-lists.ts', 19, 19), 'WORKER_ACTIVITY_KINDS');
const pascal = word => word[0].toUpperCase() + word.slice(1);

const calls = [];
const R = {
  textOnly: 'T', toolUnavailable: () => 'U', inputTooLong: 'L', needPath: 'P',
  outside: raw => { calls.push(['outside-message', raw]); return 'O'; },
};
const stubs = {
  engineText: () => R,
  ENGINE_TEXT: {grokWorker: {}},
  realpath: async path => path,
  within: () => { calls.push(['read']); return true; },
  checkWritePath: async (_root, _dir, raw) => { calls.push(['write', raw]); return {ok: true}; },
  resolve,
  DELEGATION_ACTIVITY_TARGET_MAX: targetMax,
};
const ts = new Function(...Object.keys(stubs), stripTypeScriptTypes(
  excerpt.replace(/^export /m, '')
) + '\nreturn {judge, judgeWrite, workerBoundary, workerWebOn, acpTarget, ACP_KIND, READ_TOOLS, WEB_TOOLS, WRITE_TOOLS, COMMAND_TOOL, MAX_COMMAND, MAX_FAILURES, MAX_FAILURE_TEXT};'
)(...Object.values(stubs));

const rows = [];
const row = (...fields) => rows.push(fields.join(' '));
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const rawWord = value => value == null || value === '' ? 'M' : typeof value === 'string' ? 'T' + hex(value) : 'N';
const unverifiable = value => value.startsWith('~') || /[$%]/.test(value);
const modes = ['research', 'generate', 'write', 'check'];
const bits = [false, true];
const tools = ['', ...Object.keys(ts.READ_TOOLS), ...ts.WEB_TOOLS, ...ts.WRITE_TOOLS, ts.COMMAND_TOOL];
const toolNames = ['None', ...tools.slice(1).map(name => name.split('_').map(pascal).join(''))];
const inherited = ['constructor', 'toString', 'hasOwnProperty', '__proto__'];
const toolCases = [...tools, ...inherited, 'unknown_tool'];
const rawCases = [undefined, null, '', 0, 7, 'a', '~x', 'a$b', '%x', 'a/b'];
const webStates = [
  ['policy', {}], ['policy', {off: false}], ['policy', {off: true}],
  ['policy', undefined], ['none', {}],
];
const makeInput = (mode, shell, [webCapability, web]) => ({
  mode, capabilities: {shell: shell ? 'approval' : 'none', web: webCapability},
  web, directory: '/work', instructionLanguage: 'en',
});
const refusals = {T: 'TextOnly', U: 'Unavailable', L: 'TooLong', P: 'NeedPath', O: 'Outside'};

async function observe(mode, tool, shell, webState, truncated, raw) {
  const input = makeInput(mode, shell, webState);
  const field = Object.hasOwn(ts.READ_TOOLS, tool) ? ts.READ_TOOLS[tool] : 'file_path';
  calls.length = 0;
  const result = await ts.judge(input, '/work', tool, {[field]: raw}, truncated);
  const checks = calls.filter(([call]) => call === 'read' || call === 'write');
  assert.ok(checks.length <= 1);
  let expected;
  if (result === undefined) {
    expected = checks.length === 0 ? 'Allow' : checks[0][0] === 'read' ? 'CheckRead' : 'CheckWrite';
  } else {
    assert.equal(checks.length, 0);
    expected = refusals[result];
    assert.ok(expected);
  }
  if (inherited.includes(tool) && mode !== 'generate') {
    assert.equal(expected, truncated ? 'TooLong' : 'NeedPath');
    expected = 'Unavailable'; // KD-a
  }
  row('J', mode, hex(tool), +shell, +ts.workerWebOn(input), +truncated, rawWord(raw), expected);
}

for (const tool of toolCases) row('T', hex(tool), toolNames[Math.max(0, tools.indexOf(tool))]);
for (const [i, constant] of [ts.MAX_COMMAND, ts.MAX_FAILURES, ts.MAX_FAILURE_TEXT, targetMax].entries())
  row('C', i, constant);

const guards = {app: 'App', 'engine-rule': 'EngineRule', none: 'Open'};
for (const mode of modes) {
  for (const web of bits) {
    const b = ts.workerBoundary(mode, web);
    const dims = [b.read.files, b.read.shell, b.write.files, b.write.shell, b.shell, b.network.shell, b.network.web];
    row('B', mode, +web, dims.map(means => {
      assert.ok(means.length === 1 && guards[means[0]]);
      return guards[means[0]];
    }).join(','));
  }
  for (const tool of toolCases)
    for (const shell of bits)
      for (const webState of webStates)
        for (const truncated of bits)
          for (const raw of rawCases) await observe(mode, tool, shell, webState, truncated, raw);
}

function kindRow(kind) {
  let value = ts.ACP_KIND[kind] ?? 'other';
  if (inherited.includes(kind)) {
    assert.equal(value, Reflect.get(Object.prototype, kind, ts.ACP_KIND)); // KD-a
    value = 'other';
  }
  assert.ok(kinds.includes(value));
  row('K', hex(kind), pascal(value));
}
for (const kind of [...Object.keys(ts.ACP_KIND), '', 'unknown', ...inherited]) kindRow(kind);

const targetNames = ['command', 'file_path', 'path', 'pattern', 'url', 'query'];
const targetFields = ['Command', 'FilePath', 'Path', 'Pattern', 'Url', 'Query'];
function target(raw) {
  const choices = targetNames.map(name => typeof raw?.[name] === 'string' ? raw[name] : '');
  const observed = ts.acpTarget(raw);
  if (observed === undefined) {
    assert.ok(choices.every(value => !value));
    row('A', ...choices.map(hex), 'none');
    return;
  }
  const index = choices.findIndex(value => value && value.startsWith(observed));
  assert.ok(index >= 0);
  let kept = observed;
  if (/[\uD800-\uDBFF]$/.test(kept)) {
    assert.match(choices[index].slice(kept.length, kept.length + 1), /^[\uDC00-\uDFFF]$/);
    kept = kept.slice(0, -1); // KD-b
  }
  row('A', ...choices.map(hex), targetFields[index] + ',' + Buffer.byteLength(kept));
}

target(undefined);
target({command: 7, path: null, url: ''});
const targetTexts = [0, 1, 499, 500, 501, 1000].map(n => 'a'.repeat(n));
for (const char of ['é', '한', '😀']) {
  for (const n of [498, 499, 500]) targetTexts.push('a'.repeat(n) + char + 'z');
  targetTexts.push(char.repeat(501));
}
for (const [index, field] of targetNames.entries()) {
  for (const value of targetTexts) {
    const raw = Object.fromEntries(targetNames.map((name, i) =>
      [name, i < index ? [null, '', 0][i % 3] : i === index ? value : 'later ' + name]));
    target(raw);
  }
}
for (const value of targetTexts) target({command: value});

async function writeRow(file, path) {
  calls.length = 0;
  const result = await ts.judgeWrite(makeInput('write', false, webStates[0]), '/work', {file_path: file, path}, false);
  const selected = result === R.needPath ? 'None' : calls[0][1] === String(file) ? 'FilePath' : 'Path';
  row('W', rawWord(file), rawWord(path), selected);
}
for (const file of [undefined, null, '', 0, 'file path'])
  for (const path of [undefined, null, '', 7, 'second path']) await writeRow(file, path);

const pathRow = value => row('P', hex(value), +unverifiable(value));

// Fixed cases (LMAPWXWY-T1): boundaries the random generators rarely make.
const beforeFixed = rows.length;
for (const kind of ['list', 'Read', 'read ', 'delete', 'move']) kindRow(kind);
target({});
target(Object.fromEntries(targetNames.map(name => [name, ''])));
for (const name of targetNames) target({[name]: 'only ' + name});
for (let i = 0; i + 1 < targetNames.length; i++)
  target({[targetNames[i]]: 'first', [targetNames[i + 1]]: 'second'});
for (const value of ['a'.repeat(499) + '😀', 'a'.repeat(498) + '😀', 'a'.repeat(500), 'a'.repeat(501),
  '😀'.repeat(250), '😀'.repeat(250) + 'a', 'a' + '😀'.repeat(250), '한'.repeat(500), '한'.repeat(501), 'é'.repeat(500)])
  target({command: value});
for (const value of ['', '~', '~/a', 'a~', '$', '%', 'a$b%', 'a%', '$a', 'a/~']) pathRow(value);
for (const [file, path] of [['a', 'b'], ['a', undefined], [undefined, 'b'], [undefined, undefined], [0, 'b'], ['', 7],
  [null, '~'], ['~x', 'ok']]) await writeRow(file, path);
const fixed = rows.length - beforeFixed;

let state = seed >>> 0;
function pick(values) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return values[Math.floor(state / 2 ** 32 * values.length)];
}

for (const value of ['', 'normal', '~', 'a~', '$', '%', '~%$', 'é /하위\t$file', '😀\npath']) pathRow(value);
for (let i = 0; i < randomCount; i++) {
  const path = Array.from({length: pick([0, 1, 4, 12])}, () => pick(['x', '~', '$', '%', '/', ' ', '한'])).join('');
  pathRow(path);
  await observe(modes[pick([0, 1, 2, 3])], pick(toolCases), pick(bits), pick(webStates), pick(bits), pick([...rawCases, path]));
  const first = pick(targetNames);
  target({[first]: pick(targetTexts), query: 'fallback', ...(first === 'query' ? {query: path} : {})});
}
writeFileSync(wirePath, rows.join('\n') + '\n');
console.log(rows.length + ' cases (' + fixed + ' fixed)');
