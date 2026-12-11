import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const revision = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c';
const path = 'src/backend/test-limits.ts';
const expectedHash = '5567902d664414554fda80b7ffdde8dbd0e0acb5da2ce4ea934837396c7550ca';
const [mode, directory, seedArg, countArg] = process.argv.slice(2);
const blob = mode === 'copy' ? readFileSync(join(directory, path))
  : execFileSync('git', ['-C', directory, 'cat-file', 'blob', `${revision}:${path}`]);
const digest = createHash('sha256').update(blob).digest('hex');
assert.equal(digest, expectedHash);

const js = stripTypeScriptTypes(blob.toString('utf8'));
const moduleUrl = `data:text/javascript;base64,${Buffer.from(js).toString('base64')}`;
process.env.LAIR_NEXT_PACKAGED = '0';
process.env.LAIR_NEXT_TEST_LIMITS = 'codex+credits,claude';
const { withTestLimits } = await import(`${moduleUrl}#active`);
const info = Object.freeze({ state: 'ready', models: Object.freeze(['synthetic']) });
assert.equal(withTestLimits('grok', info, 0), info);
const noCredits = withTestLimits('claude', info, 0);
assert.equal('credits' in noCredits.limits, false);
process.env.LAIR_NEXT_PACKAGED = '1';
const { withTestLimits: packaged } = await import(`${moduleUrl}#packaged`);
assert.equal(packaged('codex', info, 0), info);

const minimum = -8640000000000000;
const maximum = 8639999992800000;
const day = Date.UTC(2024, 1, 29);
const fixed = [
  ['minimum', minimum, minimum + 7200000],
  ['maximum', maximum, 8640000000000000],
  ['minute-before', 59999, 7260000],
  ['exact-minute', 60000, 7260000],
  ['minute-after', 60001, 7320000],
  ['negative-before', -7260001, -60000],
  ['negative-exact', -7260000, -60000],
  ['negative-after', -7259999, 0],
  ['epoch-before', -7200001, 0],
  ['epoch-exact', -7200000, 0],
  ['epoch-after', -7199999, 60000],
  ['now-zero', 0, 7200000],
  ['leap-midnight', day - 7200001, day],
  ['month-rollover', day + 86400000 - 7200001, day + 86400000],
  ['year-rollover', Date.UTC(2024, 11, 31, 23, 59, 59, 999), Date.UTC(2025, 0, 1, 2)],
];

const seed = Number(seedArg);
const count = Number(countArg);
let state = seed;
function next() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return BigInt(state >>> 0);
}

function* fixtures() {
  yield* fixed;
  for (let i = 0; i < 60000; i++) {
    yield [`negative-end-${i}`, minimum + i];
    yield [`positive-end-${i}`, maximum - 60000 + i];
  }
  const width = BigInt(maximum) - BigInt(minimum) + 1n;
  for (let i = 0; i < count; i++) {
    const sample = (next() << 32n) | next();
    yield [`seed-${i}`, Number(BigInt(minimum) + sample % width)];
  }
}

console.log(JSON.stringify({ revision, path, digest, seed, count, fixed: fixed.length, residues: 120000 }));
for (const [name, now, witness] of fixtures()) {
  const output = withTestLimits('codex', info, now);
  const reset = Date.parse(output.limitResetsAt);
  const shifted = BigInt(now) + 7200000n;
  const quotient = shifted / 60000n;
  const integerCeiling = (quotient + (shifted % 60000n > 0n ? 1n : 0n)) * 60000n;
  const checkedAt = new Date(now).toISOString();
  const resetsAt = new Date(Number(integerCeiling)).toISOString();
  assert.deepEqual(output, {
    models: info.models, state: 'usage-limit', limitResetsAt: resetsAt,
    limits: {
      checkedAt,
      windows: [{ id: 'five_hour', minutes: 300, usedPercent: 100, resetsAt, checkedAt }],
      credits: { hasCredits: true, unlimited: false, balance: '10' },
    },
  }, name);
  if (witness !== undefined) assert.equal(reset, witness, name);
  console.log(`${name}\t${now}\t${reset}`);
}
