const assert = require("node:assert/strict");
const fs = require("node:fs");
const crypto = require("node:crypto");
const [addon, db, size] = process.argv.slice(2);
const api = require(addon);
const count = Number(size);
const positions = JSON.stringify(Array.from({length:count}, (_, i) => i));
const hash = buf => crypto.createHash("sha256").update(buf).digest("hex");
async function main() {
  const handle = await api.openStore(db);
  for (const search of [false, true]) {
    const args = ["sid", positions, "777", search, count];
    const expected = fs.readFileSync(db + (search ? ".search" : ".detail"));
    const one = api.request(db, ...args);
    assert(one instanceof Promise);
    for (const buf of await Promise.all([one, api.heldRequest(handle, ...args)])) {
      assert(Buffer.isBuffer(buf));
      assert.equal(hash(buf), hash(expected));
    }
    console.log(search ? "search" : "detail", hash(expected));
  }
  assert.equal(await api.columnProbe(db, Buffer.from([255, 0])), true);
  const second = await api.openStore(db);
  const [empty, small] = await Promise.all([
    api.heldRequest(handle, "sid", "[]", "777", false, 0),
    api.heldRequest(second, "sid", "[0,1,2]", "777", true, 3)
  ]);
  assert.deepEqual(JSON.parse(empty), {session: {turns: []}});
  assert.deepEqual(JSON.parse(small), {
    items: JSON.parse(fs.readFileSync(db + ".search")).items.slice(0, 1), total: 1, offset: 0
  });
  assert.equal((await api.heldRequest(second, "sid", "[1]", "777", true, 1)).length, 0);
  assert.equal((await api.heldRequest(second, "sid", "[0,1]", "777", true, 1)).length, 0);
  assert.equal((await api.heldRequest(second, "sid", "[]", "777", true, 1)).length, 0);
  for (const [sid, batch] of [["bad-id", "[0]"], ["null-body", "[0]"], ["bad-index", '["x"]']]) {
    assert.equal((await api.heldRequest(second, sid, batch, "777", true, 1)).length, 0);
  }
  assert(await api.closeStore(second));
  assert.equal((await api.request(db + ".missing", "sid", "[]", "", false, 0)).length, 0);
  await assert.rejects(api.openStore(db + ".missing"), /handle creation failed/);
  assert(!fs.existsSync(db + ".missing"));
  assert.equal((await api.heldRequest(handle, "sid", "{", "", true, 1)).length, 0);
  await assert.rejects(api.heldRequest(handle, "sid", positions, "", true, -1));
  const read = api.heldRequest(handle, "sid", positions, "777", true, count);
  const closed = api.closeStore(handle);
  const late = api.heldRequest(handle, "sid", positions, "777", true, count);
  await Promise.all([read.then(b => assert(b.length)), closed.then(v => assert(v)), assert.rejects(late, /closed/)]);
  await assert.rejects(api.closeStore(handle), /closed/);
}
main().catch(e => { console.error(e); process.exitCode = 1; });
