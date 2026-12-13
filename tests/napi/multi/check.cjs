const assert = require('node:assert/strict');
const { deflateRawSync } = require('node:zlib');
const m = require(process.argv[2]);

async function check() {
  await assert.rejects(m.execFile('', []), /requires violated/);
  const pending = m.execFile(process.execPath, ['-e', "process.stdout.write('ok')"]);
  assert(pending instanceof Promise);
  assert.equal(await pending, 'ok');
  if (process.platform === 'win32') {
    assert.equal(m.captureStartId, undefined);
    assert.equal(m.signalRaw, undefined);
    const child = m.taskkill(require('node:path').join(process.env.SystemRoot, 'System32', 'taskkill.exe'), '/?');
    assert(child instanceof m.ProcessHandle);
    assert.equal(await child.wait(), 0);
  } else {
    assert.equal(m.taskkill, undefined);
    assert.equal(typeof m.captureStartId(process.pid), 'string');
    assert.equal(m.signalRaw(process.pid, false, 0), 0);
  }
  const db = m.openStore(process.argv[3]);
  assert.equal(m.readValue(db), 'Pruv 🌳');
  assert.equal(m.closeStore(db), true);
  assert.throws(() => m.readValue(db), /handle closed/);
  const data = Buffer.from('<w:t>🌳</w:t>');
  const compressed = deflateRawSync(data);
  assert.throws(() => m.inflateRaw(compressed, -1), /requires violated/);
  assert.deepEqual(m.inflateRaw(compressed, data.length), data);
  assert.equal(m.inflateRaw(compressed, data.length - 1), null);
  assert.equal(m.localOffsetMinutes(1700000000000), -540);
}

check().catch(error => { console.error(error); process.exitCode = 1; });
