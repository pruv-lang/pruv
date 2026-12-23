// node usage.cjs /absolute/path/to/addon.node [row count]
const assert = require('node:assert/strict');
const before = process.resourceUsage().maxRSS;
const m = require(process.argv[2]);

async function check(n) {
  const start = process.hrtime.bigint();
  const rows = await m.usage(n);
  const ms = Number(process.hrtime.bigint() - start) / 1e6;
  const peak = process.resourceUsage().maxRSS;
  // Check after sampling so the oracle does not contribute to the peak.
  assert.equal(rows.length, n);
  for (let i = 0; i < n; i++) {
    assert.deepEqual(rows[i], { pid: i, cpu: 1.25, imageName: 'sample-한' });
  }
  return { n, ms, before, peak, growth: peak - before };
}

async function main() {
  if (process.argv[3] !== undefined && process.argv[3] !== '--check-drops') {
    console.log(JSON.stringify(await check(Number(process.argv[3]))));
    return;
  }
  assert.equal(await m.usage(-1), null);
  for (const n of [0, 255, 256, 257]) await check(n);
  // Queue a valid call before each conversion fails, across the scope boundary.
  for (const index of [255, 256, 257, 300]) {
    const bad = assert.rejects(m.usage(-index), { code: 'InvalidArg', message: 'expected a safe integer in range' });
    await Promise.all([bad, check(3)]);
    if (process.argv[3] === '--check-drops') assert.equal(m.usageLive(), 0, 'leaked rows at ' + index);
  }
  await check(30000);
}
main().catch(e => { console.error(e); process.exitCode = 1; });
