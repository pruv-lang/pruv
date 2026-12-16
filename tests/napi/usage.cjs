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
  if (process.argv[3] !== undefined) {
    console.log(JSON.stringify(await check(Number(process.argv[3]))));
    return;
  }
  assert.equal(await m.usage(-1), null);
  await check(0);
  await check(30000);
}
main().catch(e => { console.error(e); process.exitCode = 1; });
