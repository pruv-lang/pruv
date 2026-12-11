import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { homedir } from 'node:os';
import { join } from 'node:path';

const revision = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c';
const source = 'src/desktop/browser/nav-history.ts';
const pin = '2799cfd123d03e4edf57b0fb1b8981991b5f3d96f150f491c5ef5cf2305de595';
const [mode, location, seedArg, countArg, rust, llvm] = process.argv.slice(2);
function read(path) {
  return mode === 'copy' ? readFileSync(join(location, path)) :
    execFileSync('git', ['-C', location, 'show', `${revision}:${path}`]);
}
const blob = read(source);
assert.equal(createHash('sha256').update(blob).digest('hex'), pin);
const bridge = read('src/shared/preview-bridge.ts').toString();
assert.match(bridge, /^export const NAV_HISTORY_LIMIT = 15;$/m);
console.log(`${mode} pin ${revision}:${source} SHA-256 ${pin}; NAV_HISTORY_LIMIT=15`);
if (!rust) process.exit(0);

const requireTs = createRequire(import.meta.url);
const ts = requireTs(process.env.GROK_TS_TRANSPILER || 'typescript');
function moduleOf(input, imports = {}) {
  const { outputText } = ts.transpileModule(input, {
    compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
  });
  const exports = {};
  new Function('exports', 'require', outputText)(exports, name => {
    assert.ok(Object.hasOwn(imports, name), `unexpected import: ${name}`);
    return imports[name];
  });
  return exports;
}

// The provider-key registry starts empty in this synthetic host.
const provider = { redactProviderKeys: value => value };
const diagnostic = read('src/backend/diagnostics.ts').toString();
const redactConstants = diagnostic.match(/^const (REDACTED|EMAIL|HOME) = .*;$/gm);
assert.equal(redactConstants.length, 3);
const redactFunction = diagnostic.match(/^export function redact\(.*?^}/ms)[0];
const diagnostics = moduleOf('import { homedir } from "node:os";\n' +
  redactConstants.join('\n') + '\n' + redactFunction, { 'node:os': { homedir } });
const masking = moduleOf(read('src/desktop/browser/net-redact.ts').toString(), {
  '../../backend/diagnostics': diagnostics, '../../backend/provider-accounts': provider,
});
const input = blob.toString();
function load(add) {
  let variant = input;
  if (add) {
    for (const [from, to] of [
      ['active + sign * step', 'addIndex(active, sign * step)'],
      ['history.getActiveIndex() + offset', 'addIndex(history.getActiveIndex(), offset)'],
    ]) {
      assert.equal(variant.split(from).length, 2);
      variant = variant.replace(from, to);
    }
    variant = 'import { addIndex } from "judge:add";\n' + variant;
  }
  return moduleOf(variant, {
    '../../shared/i18n/desktop': { t: key => key },
    '../../shared/preview-bridge': { NAV_HISTORY_LIMIT: 15 },
    './net-redact': masking, 'judge:add': { addIndex: add },
  });
}

function entries(count, salt = '') {
  return Array.from({ length: count }, (_, i) => {
    const url = `https://reader:sample@history.invalid/${salt}${i}?passcode=sample&keep=yes`;
    return {
      url: i % 7 === 0 ? url + 'x'.repeat(520) : url,
      title: i % 2 === 0 ? url + ' – sample' :
        'history.invalid/?passcode=example note@unit.invalid ' + 'β'.repeat(i % 7 === 0 ? 220 : 2),
    };
  });
}
const readHistory = { action: 'read' };
const go = (offset, url) => ({ action: 'history', offset, url });
const replace = (index, entry) => ({ action: 'replace', index, entry });
const long = entries(41);
const expected = masking.redactUrl(long[21].url).slice(0, 500);
const fixed = [
  ['empty', [], -1, [readHistory, go(1)]],
  ['negative-active', entries(4), -2, [readHistory, go(1), go(3)]],
  ['first', entries(20), 0, [readHistory, go(-1), go(1), readHistory]],
  ['last', entries(20), 19, [readHistory, go(1), go(-1), readHistory]],
  ['middle-14-15-16', long, 20, [readHistory, go(-16), go(16), go(14), go(-14), go(15), go(-15)]],
  ['missing-midway', long.with(22, undefined), 20, [readHistory, go(2, 'missing')]],
  ['redacted-match', long, 20, [readHistory, go(1, expected), go(-1), readHistory]],
  ['changed-url', long, 20, [readHistory, replace(21, long[22]), go(1, expected), readHistory]],
  ['offset-shape', long, 20, [go(0), go(-0), go(0.5), go(-0.5), go(NaN), go(Infinity),
    go(Number.MAX_SAFE_INTEGER), go(Number.MAX_VALUE), go('1'), go(null), go(1n)]],
  ['signed-zero-active', long, -0, [readHistory, go(-0), go(0)]],
  ['unsafe-sum', long, Number.MAX_SAFE_INTEGER, [readHistory, go(1), go(-1)]],
  ['unsafe-operand', long, Number.MAX_SAFE_INTEGER + 1, [readHistory, go(-1)]],
  ['other-actions', long, 20, [readHistory, ...['back', 'forward', 'reload', 'reload-hard', 'stop']
    .map(action => ({ action })), readHistory]],
];

let seed = Number(seedArg);
function pick(n) {
  seed ^= seed << 13;
  seed ^= seed >>> 17;
  seed ^= seed << 5;
  return (seed >>> 0) % n;
}
const fixtures = [...fixed];
for (let i = 0; i < Number(countArg); i++) {
  const count = pick(46);
  const rows = entries(count, `${i}-`);
  if (count && pick(3) === 0) rows[pick(count)] = undefined;
  const active = pick(count + 4) - 2;
  const offset = pick(37) - 18;
  const target = rows[active + offset];
  const url = target && masking.redactUrl(target.url).slice(0, 500);
  fixtures.push([`seeded-${i}`, rows, active, [readHistory, go(offset, pick(2) ? url : undefined),
    go(pick(37) - 18, pick(2) ? 'wrong' : undefined), readHistory]]);
}

function execute(api, [, rows, initial, actions]) {
  const records = rows.slice();
  const calls = [], outputs = [];
  let active = initial, refused = 0;
  const navigationHistory = {
    length() { calls.push(['length']); return records.length; },
    getActiveIndex() { calls.push(['getActiveIndex']); return active; },
    getEntryAtIndex(index) { calls.push(['getEntryAtIndex', index]); return records[index]; },
    goToIndex(index) { calls.push(['goToIndex', index]); active = index; },
    goBack() { calls.push(['goBack']); active--; },
    goForward() { calls.push(['goForward']); active++; },
  };
  const contents = { navigationHistory };
  for (const method of ['reload', 'reloadIgnoringCache', 'stop']) {
    contents[method] = () => calls.push([method]);
  }
  for (const target of actions) {
    try {
      if (target.action === 'read') outputs.push(api.readNavHistory(contents));
      else if (target.action === 'replace') records[target.index] = target.entry;
      else {
        api.navigateAction(contents, target, () => { refused++; calls.push(['refused']); });
        outputs.push(null);
      }
    } catch (error) {
      outputs.push({ name: error.name, message: error.message });
    }
  }
  return { outputs, calls, active, refused };
}

function checkedAdd(resolve) {
  return (active, displacement) => {
    const sum = active + displacement;
    if (!Number.isSafeInteger(active) || !Number.isSafeInteger(displacement) ||
        !Number.isSafeInteger(sum) || Object.is(sum, -0)) return sum;
    return resolve(active, displacement, sum);
  };
}

const original = load();
const expectedResults = fixtures.map(fixture => execute(original, fixture));
const pairs = new Map();
const key = (a, d) => `${a} ${d}`;
const control = load(checkedAdd((a, d, sum) => {
  pairs.set(key(a, d), sum);
  return sum;
}));
fixtures.forEach((fixture, i) => assert.deepEqual(execute(control, fixture), expectedResults[i], fixture[0]));
const extremes = [
  '9223372036854775807 0', '-9223372036854775808 0',
  '9223372036854775807 -9223372036854775808',
  '-9223372036854775808 9223372036854775807',
  '9223372036854775806 1', '-9223372036854775807 -1',
  '0 9223372036854775807', '0 -9223372036854775808',
];
for (const pair of extremes) {
  const [a, d] = pair.split(' ').map(BigInt);
  pairs.set(pair, a + d);
}
const payload = [...pairs.keys()].join('\n') + '\n';
for (const [lane, exe, select] of [['hand', rust, 'hand'], ['Rust', rust, 'gen'], ['LLVM', llvm, 'gen']]) {
  const values = execFileSync(exe, ['cases', select], { input: payload, encoding: 'utf8', maxBuffer: 24 << 20 })
    .trimEnd().split('\n');
  assert.equal(values.length, pairs.size);
  const lookup = new Map();
  [...pairs].forEach(([token, expectedValue], i) => {
    assert.equal(values[i], String(expectedValue), `${lane} ${token}`);
    lookup.set(token, Number(values[i]));
  });
  const api = load(checkedAdd((a, d) => {
    const token = key(a, d);
    assert.ok(lookup.has(token), `unprepared pair ${token}`);
    return lookup.get(token);
  }));
  fixtures.forEach((fixture, i) => assert.deepEqual(execute(api, fixture), expectedResults[i], fixture[0]));
  console.log(`${lane}: ${fixtures.length} complete traces, ${pairs.size} exact pairs, zero differences`);
}
for (const [name, api, witness] of [
  ['reverse-direction', load(checkedAdd((a, d, sum) => 2 * a - sum)), 'middle-14-15-16'],
  ['first-entry-base', load(checkedAdd((a, d) => d)), 'middle-14-15-16'],
  ['skip-fifteenth', {
    ...original, readNavHistory: load(checkedAdd((a, d, sum) => Math.abs(d) === 15 ? -1 : sum)).readNavHistory,
  }, 'middle-14-15-16'],
]) {
  const i = fixtures.findIndex(([label]) => label === witness);
  assert.notDeepEqual(execute(api, fixtures[i]), expectedResults[i], name);
  console.log(`mutant ${name}: killed by ${witness}`);
}
const visits = expectedResults.reduce((sum, row) =>
  sum + row.calls.filter(([method]) => method === 'getEntryAtIndex').length, 0);
console.log(`seed ${seedArg}; ${fixed.length} fixed + ${countArg} seeded; ${visits} host entry reads`);
