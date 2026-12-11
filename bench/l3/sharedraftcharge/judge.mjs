import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const [sharesFile, formatFile, ...lanes] = process.argv.slice(2);
const shares = readFileSync(sharesFile, 'utf8');
const format = readFileSync(formatFile, 'utf8');
const limitsSource = format.match(/export const SHARE_LIMITS = (\{[\s\S]*?\}) as const;/)[1];
const limits = new Function(`return (${limitsSource});`)();
const CAP = limits.draftBytes;
const LIFE = limits.draftMs;
assert.equal(CAP, 64 * 1024 * 1024);
assert.equal(limits.drafts, 20);

const changed = (source, before, after) => {
  assert.equal(source.split(before).length, 2, before);
  return source.replace(before, after);
};

function compile(source) {
  const body = source.replace(/^import .*;\r?$/gm, '').replace(/^export /gm, '');
  return new Function('randomUUID', 'WireError', 'wire', 'ShareStore', 'buildShare',
    'SHARE_LIMITS', 'Date', 'addBytes', stripTypeScriptTypes(body) + '\nreturn createShareRequests;');
}

const oracle = compile(shares);
const adapted = compile(changed(changed(shares, 'built.size + built.rawSize',
  'addBytes(built.size, built.rawSize)'), 'sum + entry.bytes', 'addBytes(sum, entry.bytes)'));
const mutants = {
  dropRaw: compile(changed(shares, 'built.size + built.rawSize', 'built.size')),
  lastOnly: compile(changed(shares, 'sum + entry.bytes', 'entry.bytes')),
  evictAtCap: compile(changed(shares, 'held + bytes > SHARE_LIMITS.draftBytes',
    'held + bytes >= SHARE_LIMITS.draftBytes')),
};

class WireError extends Error {
  constructor(key, message, code) {
    super(message);
    this.key = key;
    this.code = code;
  }
}

const start = 1_700_000_000_000;

async function run(factory, { previews, probes }, addBytes) {
  let now = start;
  let nextId = 0;
  let builderInput;
  let ownerPresent = true;
  const storeCalls = [];
  const audits = [];
  const session = { id: 's', title: 'Synthetic session', turns: [{ id: 't' }] };
  const share = factory(
    () => `00000000-0000-4000-8000-${String(++nextId).padStart(12, '0')}`,
    WireError,
    (key, params) => ({ key, params }),
    class {
      async create(request) {
        storeCalls.push(request);
        const { envelope, sessionId, title, expiryDays } = request;
        return {
          id: `share-${storeCalls.length}`, sessionId, title, publicTitle: envelope.title,
          createdAt: now, expiresAt: now + expiryDays * 86_400_000, key: 'fixture',
          size: envelope.size, turns: envelope.turns.length, files: 0,
          masked: envelope.masked, opens: 0,
        };
      }
    },
    async ({ session, turnIds, files, foreign, language }) => {
      assert.deepEqual([session.id, turnIds, files, foreign, language], ['s', ['t'], [], false, 'en']);
      const { size, rawSize, gone } = builderInput;
      ownerPresent = !gone;
      return {
        size, rawSize,
        masked: { title: `masked-${nextId}`, turns: ['t'], size, masked: true },
        raw: { title: `raw-${nextId}`, turns: ['t'], size: rawSize, masked: false },
        files: [], skipped: [], sections: [], findings: [], images: [],
      };
    },
    limits,
    class extends Date { static now() { return now; } },
    addBytes,
  )({
    hasSession: () => ownerPresent,
    session: id => id === 's' ? session : undefined,
    storeTemporary: () => false,
    sessionIsTemporary: () => false,
    closing: () => false,
    inMaintenance: () => false,
    foreignOwned: () => false,
    screenLanguage: () => 'en',
    orgPolicy: () => ({ shareMaxDays: 7, shareAllowRaw: true, shareRemoteDevices: false }),
    audit: input => audits.push(input),
  });

  async function handle(request) {
    try {
      return { reply: await share.handle(request, false) };
    } catch (error) {
      if (!(error instanceof WireError)) throw error;
      return { refusal: error.key, code: error.code, message: error.message };
    }
  }

  const replies = [];
  for (const input of previews) {
    now = start + input.at;
    ownerPresent = true;
    builderInput = input;
    replies.push(await handle({
      kind: 'share-preview', sessionId: 's', turnIds: input.noTurns ? [] : ['t'], files: [],
    }));
  }
  const creations = [];
  for (const { index, at, mask, repeat } of probes) {
    const draftId = replies[index].reply?.draftId ?? 'no-such-draft';
    const request = { kind: 'share-create', draftId, mask, confirmRaw: true, expiryDays: 7 };
    now = start + at;
    creations.push(await handle(request));
    if (repeat) {
      creations.push(await handle(request));
      creations.push(await handle({ ...request, mask: !mask }));
    }
  }
  return { replies, creations, storeCalls, audits };
}

const preview = (size, rawSize = 0, at = 0) => ({ size, rawSize, at });
const probe = (index, at = 0, mask = true, repeat = false) => ({ index, at, mask, repeat });
const fixed = [];

for (const delta of [-1, 0, 1]) {
  // Every probe replays from a fresh map, so confirming one ID cannot affect another witness.
  const previews = [preview(5, 11), preview(27, 2), preview(CAP - 45 + delta)];
  for (const index of [0, 1, 2]) {
    fixed.push({
      name: `cap${delta >= 0 ? '+' : ''}${delta}/id${index}`, previews,
      probes: [probe(index, 0, index !== 1, index === 2)], expired: delta > 0 && index === 0,
    });
  }
}
for (const retained of [19, 20]) {
  const previews = Array.from({ length: retained + 1 }, (_, i) => preview(i + 1, 5));
  for (const index of [0, 1, retained]) {
    fixed.push({ name: `retained-${retained}/id${index}`, previews, probes: [probe(index)],
      expired: retained === 20 && index === 0 });
  }
}
for (const index of [0, 1, 2, 3]) {
  fixed.push({
    name: `evict-twice/id${index}`,
    previews: [preview(7, 11), preview(13, 20), preview(59, 7), preview(CAP - 70, 4)],
    probes: [probe(index)], expired: index < 2,
  });
}
fixed.push(
  { name: 'expiry-before', previews: [preview(4, 9)], probes: [probe(0, LIFE - 1)], expired: false },
  { name: 'expiry-at-now', previews: [preview(4, 9)], probes: [probe(0, LIFE)], expired: true },
  { name: 'prune-before-charge', previews: [preview(CAP, 0), preview(4, 9, LIFE)],
    probes: [probe(0, LIFE), probe(1, LIFE)], expired: true },
  { name: 'preserve-js-domain', previews: [preview(0.25, 0.5), preview(-1, 2),
    preview(Number.MAX_SAFE_INTEGER, 1), preview(0, 0)], probes: [probe(3)], expired: false },
  { name: 'builder-and-turn-refusals',
    previews: [{ ...preview(3), gone: true }, { ...preview(5), noTurns: true }, preview(2)],
    probes: [probe(0), probe(1), probe(2)], expired: true },
);

const seed = 0xa4e0d041;
let random = seed;
function draw(modulus) {
  random ^= random << 13;
  random ^= random >>> 17;
  random ^= random << 5;
  return (random >>> 0) % modulus;
}

function generated(index) {
  const count = 1 + draw(25);
  let at = 0;
  const previews = Array.from({ length: count }, () => {
    at += draw(11) === 0 ? LIFE : draw(5);
    return preview(draw(CAP / 4), draw(CAP / 4), at);
  });
  const confirmAt = at + (draw(7) === 0 ? LIFE : draw(5));
  return {
    name: `seed-${index}`, previews,
    probes: [probe(draw(count), confirmAt, draw(2) === 0), probe(count - 1, confirmAt, true, true)],
  };
}

const targetMax = 2n ** 64n - 1n; // R-6p-5: the Pruv entry is 64-bit.
function adaptedAdd(invoke) {
  return (left, right) => {
    if (!Number.isSafeInteger(left) || left < 0 || Object.is(left, -0)
        || !Number.isSafeInteger(right) || right < 0 || Object.is(right, -0)
        || right > Number.MAX_SAFE_INTEGER - left || BigInt(left) + BigInt(right) > targetMax) {
      return left + right;
    }
    return invoke(left, right);
  };
}

for (const pair of [[0.25, 0.5], [-1, 2], [-0, -0], [5, NaN], [Number.MAX_SAFE_INTEGER, 1]]) {
  assert.ok(Object.is(adaptedAdd(() => assert.fail('invalid native addends'))(...pair), pair[0] + pair[1]));
}

const killed = new Map();
for (const test of fixed) {
  const expected = await run(oracle, test);
  const first = expected.creations[0];
  assert.equal(first.refusal?.key === 'wireWork.share.draftExpired', test.expired, test.name);
  for (const [name, mutant] of Object.entries(mutants)) {
    if (!killed.has(name) && JSON.stringify(await run(mutant, test)) !== JSON.stringify(expected)) {
      killed.set(name, test.name);
    }
  }
}
assert.equal(killed.size, Object.keys(mutants).length);
console.log(`JS mutations: ${JSON.stringify(Object.fromEntries(killed))}`);

const randomCount = Number(process.env.LMAP_RANDOM ?? 20_000);
const traces = [...fixed, ...Array.from({ length: randomCount }, (_, i) => generated(i))];
let calls = 0;
let busiest = 0;
for (let start = 0; start < traces.length; start += 500) {
  const batch = traces.slice(start, start + 500);
  const pairs = [];
  const expected = [];
  for (const test of batch) {
    expected.push(await run(oracle, test));
    const perPreview = new Map();
    let previewIndex = -1;
    const marked = { ...test, previews: test.previews.map(input => ({
      ...input, get at() { previewIndex += 1; return input.at; },
    })) };
    const observed = await run(adapted, marked, adaptedAdd((left, right) => {
      pairs.push([left, right]);
      perPreview.set(previewIndex, (perPreview.get(previewIndex) ?? 0) + 1);
      return left + right;
    }));
    assert.deepEqual(observed, expected.at(-1), test.name);
    busiest = Math.max(busiest, ...perPreview.values());
  }
  calls += pairs.length;
  const input = pairs.map(pair => pair.join(' ')).join('\n') + '\n';
  for (const lane of lanes) {
    const { status, stdout, stderr, error } = spawnSync(lane, { input, encoding: 'utf8' });
    if (status !== 0) throw new Error(`${lane}: ${error ?? stderr}`);
    const values = stdout.trim().split('\n').map(Number);
    assert.equal(values.length, pairs.length, lane);
    let i = 0;
    for (const [index, test] of batch.entries()) {
      const observed = await run(adapted, test, adaptedAdd((left, right) => {
        assert.deepEqual([left, right], pairs[i], `${lane}: ${test.name}, invocation ${i}`);
        const result = values[i++];
        assert.equal(result, left + right, `${lane}: ${test.name}, sum ${i}`);
        return result;
      }));
      assert.deepEqual(observed, expected[index], `${lane}: ${test.name}`);
    }
    assert.equal(i, pairs.length, lane);
  }
}
console.log(`seed 0x${seed.toString(16)}: ${fixed.length} fixed + ${randomCount} seeded full traces per lane; `
  + `${lanes.length} native lanes; ${calls} native additions per lane, max ${busiest} per preview`);
