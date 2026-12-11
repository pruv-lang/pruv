import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [mode, dir, seedArg, countArg, ...runners] = process.argv.slice(2);
const commit = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c';
const digest = value => createHash('sha256').update(value).digest('hex');
function pinned(path, hash) {
  assert.ok(mode === '--lair' || mode === '--lair-copy');
  const bytes = mode === '--lair'
    ? execFileSync('git', ['-C', dir, 'show', `${commit}:${path}`])
    : readFileSync(join(dir, path));
  assert.equal(digest(bytes), hash, path);
  return bytes.toString('utf8');
}
const pin = '3cb45a58153a2fc09965342b7a591bcabfee06fe01e1d549c1c49938b0f98e6a';
const source = pinned('src/host/app-action-bridge.ts', pin);
const executor = pinned('src/backend/app-actions.ts', 'b614007320fa8620efa727631da1aab85a58e792d8329f9b6687cec79fb621c7');
const helpers = pinned('src/backend/requests/ai-result.ts', 'df17048be7c8b6dfebd26d59ced06cbecc0b47d92e1590d6db66defe3b9ff070');

function evaluate(text, names, imports = {}) {
  const local = text.replace(/^import .+;$/gm, '').replace(/^export /gm, '');
  return new Function(...Object.keys(imports), `${stripTypeScriptTypes(local)}\nreturn {${names}};`)(...Object.values(imports));
}
function replaceOnce(text, before, after) {
  assert.equal(text.split(before).length, 2, before);
  return text.replace(before, after);
}

const cap = executor.match(/^const RESULT_BYTES = .*;$/m)[0];
const shrink = executor.match(/^function shrinkPage\(.*?^}/ms)[0];
const largest = helpers.match(/^export function largestFit\(.*?^}/ms)[0];
const { shrinkPage } = evaluate(`${cap}\n${largest}\n${shrink}`, 'shrinkPage', {
  isRecord: x => x !== null && typeof x === 'object' && !Array.isArray(x),
  // All fixture content is synthetic; the bridge has already dropped share keys.
  redactValue: envelope => envelope,
});
const bridgeImports = {
  APP_ACTION_CHANNELS: ['bridge', 'request'],
  BOARD_CHANNELS: {}, NOTE_CHANNELS: {}, HISTORY_CHANNELS: {}, APP_SETTING_CHANNELS: {},
  wire: (key, args) => ({ key, args }), wireKo: text => text.key,
  wireOf: () => undefined, describeReceived: value => typeof value,
};
const sites = [260, 293, 337];
function changed(min, defaultMutant = false, continuationMutant = false) {
  const lines = source.split('\n');
  for (const line of sites) {
    assert.match(lines[line - 1], /^  const from = Math\.min\(/);
    lines[line - 1] = lines[line - 1].replace('Math.min(', 'pageStart(');
  }
  let patched = lines.join('\n');
  if (defaultMutant) patched = replaceOnce(patched, 'isPosition(ask.offset) ? ask.offset : 0', 'isPosition(ask.offset) ? ask.offset : 1');
  if (continuationMutant) patched = replaceOnce(patched, 'end < lines.length ? { nextOffset: end }', 'end <= lines.length ? { nextOffset: end }');
  return evaluate(patched, 'createAppActionBridge', { ...bridgeImports, pageStart: min }).createAppActionBridge;
}
const oracle = evaluate(source, 'createAppActionBridge', bridgeImports).createAppActionBridge;

const max = Number.MAX_SAFE_INTEGER;
const max32 = 0xffffffff;
const key = (a, b) => `${a} ${b}`;
const fixed = [[0, 0], [0, max], [max, 0], [max, max], [2, 3], [3, 3], [4, 3], [max32 + 1, max32]];
const count = Number(countArg);
let seed = Number(seedArg);
assert.ok(Number.isInteger(seed) && seed > 0 && seed <= 0xffffffff);
assert.ok(Number.isSafeInteger(count) && count >= 20000);
function word() {
  seed ^= seed << 13;
  seed ^= seed >>> 17;
  seed ^= seed << 5;
  return seed >>> 0;
}
function wide() { return (word() & 0x1fffff) * 2 ** 32 + word(); }
const rows = fixed.slice();
for (let i = 0; i < count; i++) {
  const length = word() % 800;
  const a = wide(), b = wide();
  rows.push(i % 4 === 0 ? [word() % 1000, length] : i % 4 === 1 ? [a, length] : i % 4 === 2 ? [a, b] : [length, length]);
}
const bridgePairs = new Map();

function adapter(native, limit = max) {
  return (a, b) => {
    if (Object.is(a, -0) || a > limit || b > limit) return Math.min(a, b);
    return native(a, b);
  };
}

async function trace(create, testInvariants = false) {
  const traces = [];
  let pageCalls = 0;
  async function call(kind, data, args, shouldRead = true) {
    const reads = [];
    const origin = { kind: 'local' };
    const handle = create({
      getQuitting: () => false, resolveOrigin: () => origin, backendOptions: () => ({}),
      assertChannel: (_origin, channel, inputs) => reads.push(['assert', channel, inputs]),
      computers: { resolve: () => ({ local: true }) },
      appRequest: async (_origin, request) => { reads.push(['request', request]); return data; },
      runBridge: async (channel, _origin, inputs) => { reads.push(['bridge', channel, inputs]); return data; },
    }).handle;
    const channel = kind === 'sessionTurns' ? 'bridge' : 'request';
    const reply = await handle({ channel, kind, args, id: 'call', sessionId: 's', turnId: 't', sentFrom: { via: 'local' } });
    assert.equal(reply.ok, shouldRead, `${kind}: ${JSON.stringify(reply)}`);
    assert.equal(reads.length, shouldRead ? 2 : 0);
    traces.push({ reply, reads });
    pageCalls++;
    return reply.result;
  }
  const kinds = [
    { kind: 'sessionTurns', name: 'activity', args: offset => ({ turnIds: ['t'], activityOffset: offset }), wrap: activity => [{ id: 't', activity }] },
    { kind: 'snapshot', name: 'items', args: offset => ({ part: 'items', offset }), wrap: items => ({ items }) },
    { kind: 'share-list', name: 'shares', args: offset => ({ offset }), wrap: shares => ({ shares }) },
  ];
  for (const { kind, name, args, wrap } of kinds) {
    for (const n of [0, 3, 200, 400, 403]) {
      const data = Array.from({ length: n }, (_, i) => ({ id: `row-${i}`, kind: 'note', status: 'done',
        ...(kind === 'share-list' ? { key: 'synthetic-key', label: 's'.repeat(700) }
          : i === 0 ? { imagePath: '界'.repeat(1200), title: 'title', detail: 'detail' } : {}) }));
      const pageAt = offset => call(kind, wrap(data), args(offset));
      for (const offset of [0, -0, Math.max(n - 1, 0), n, n + 1, max32 + 1, max]) {
        const page = await pageAt(offset);
        if (!testInvariants) continue;
        const start = Math.min(kind === 'share-list' && Object.is(offset, -0) ? 0 : offset, n);
        assert.ok(Object.is(page.offset, start));
        assert.equal(page.total, n);
        const end = kind === 'share-list' ? n : Math.min(start + 200, n);
        assert.deepEqual(page[name].map(row => row.id), data.slice(start, end).map(row => row.id));
        assert.equal(Object.hasOwn(page, 'nextOffset'), end < n);
        if (start === 0 && n > 0 && kind !== 'share-list') assert.equal(page[name][0].tooLarge, true);
        if (kind === 'share-list') assert.ok(page.shares.every(row => !Object.hasOwn(row, 'key')));
      }

      let offset = 0;
      const seen = [];
      for (let step = 0; ; step++) {
        assert.ok(step <= n + 1, `${kind}: repeated continuation`);
        const raw = await pageAt(offset);
        const limited = kind === 'share-list' && Buffer.byteLength(JSON.stringify(raw)) > 4096;
        const page = limited ? shrinkPage(raw, false, args(offset), 'done', s => s)?.result : raw;
        assert.ok(page, 'share page must fit after trimming');
        if (limited) traces.push({ serializedSharePage: page });
        seen.push(...page[name].map(row => row.id));
        if (!Object.hasOwn(page, 'nextOffset')) break;
        assert.ok(page.nextOffset > offset && page.nextOffset < n, `${kind}: invalid continuation`);
        offset = page.nextOffset;
      }
      assert.deepEqual(seen, data.map(row => row.id));
    }
  }

  for (const offset of [-1, 0.5, '2', null, NaN, Infinity, max + 1]) {
    await call('sessionTurns', [], { turnIds: ['t'], activityOffset: offset }, false);
    const result = await call('snapshot', { items: [{ id: 'first' }] }, { part: 'items', offset });
    assert.equal(result.offset, 0);
    const share = await call('share-list', { shares: [{ id: 'first', key: 'synthetic-key' }] }, { offset });
    assert.equal(share.offset, 0);
  }
  for (const args of [{ turnIds: [], activityOffset: 0 }, { turnIds: ['t', 'u'], activityOffset: 0 },
    { turnIds: ['t'], activityId: 'row', activityOffset: 0 }, { turnIds: ['t'], activityId: '' },
    { turnIds: [0], activityOffset: 0 }]) {
    await call('sessionTurns', [], args, false);
  }
  await call('sessionTurns', [{ id: 't', activity: [{ id: 'line', detail: undefined }] }], { turnIds: ['t'], activityId: 'line' });
  await call('snapshot', { items: [{ id: 'first' }] }, { part: 'items', item: -0 });
  return { traces, pageCalls };
}

const original = await trace(oracle, true);
const probe = await trace(changed(adapter((a, b) => {
  bridgePairs.set(key(a, b), [a, b]);
  return Math.min(a, b);
})));
assert.deepEqual(probe, original, 'probe preserved complete replies and dispatches');

const mutants = [
  ['clamp-to-last-row', changed((a, b) => Math.min(a, Math.max(0, b - 1)))],
  ['default-skips-first', changed(Math.min, true)],
  ['exact-end-continuation', changed(Math.min, false, true)],
];
for (const [name, mutant] of mutants) {
  await assert.rejects(async () => assert.deepEqual(await trace(mutant, true), original), { name: 'AssertionError' }, name);
}
const fixture = [...rows, ...bridgePairs.values()];
for (const runner of runners) {
  const input = fixture.map(([a, b]) => key(a, b)).join('\n') + '\n';
  const actual = execFileSync(runner, { input, encoding: 'utf8' }).trimEnd().split('\n');
  assert.equal(actual.length, fixture.length);
  for (const [i, [a, b]] of fixture.entries()) assert.equal(actual[i], String(Math.min(a, b)), `${runner} row ${i}`);
  const table = new Map(fixture.map(([a, b], i) => [key(a, b), Number(actual[i])]));
  const native = (a, b) => {
    assert.ok(table.has(key(a, b)), `unjudged host pair ${key(a, b)}`);
    return table.get(key(a, b));
  };
  for (const limit of [max, max32]) {
    assert.deepEqual(await trace(changed(adapter(native, limit)), true), original, `${runner} host limit ${limit}`);
  }
}
console.error(`AJU oracle ${pin}; seed ${seedArg}; ${fixed.length} fixed + ${count} seeded + ${bridgePairs.size} host pairs; ${original.pageCalls} host calls; ${mutants.length}/3 mutants killed; ${runners.length} native lanes`);
console.log(JSON.stringify(rows.map(([a, b]) => [a, b, Math.min(a, b)])));
