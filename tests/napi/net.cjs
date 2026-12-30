// R-7-9: entries whose only wait is the network. Run with UV_THREADPOOL_SIZE=2.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const net = require('node:net');
const m = require(process.argv[2]);

const held = [];
let wake = () => {};
const server = net.createServer(socket => { held.push(socket); wake(); });
const connected = n => new Promise(resolve => {
  wake = () => { if (held.length >= n) resolve(); };
  wake();
});
const finish = () => held.shift().end('abc');
// A file read needs a free libuv thread, so it hangs if waiting calls hold them all.
const read = () => fs.promises.readFile(__filename);

async function main(port) {
  // Without a state, two calls of one export overlap on the two libuv threads.
  const shared = {
    hear: () => m.hear(port),
    hearStop: () => m.hearStop(new m.PruvCancel(), port),
  };
  for (const [name, call] of Object.entries(shared)) {
    const calls = [call(), call()];
    await connected(2);
    finish();
    finish();
    assert.deepEqual(await Promise.all(calls), [3, 3], name);
  }

  // With a state, one call of an export runs at a time (R-7-9d).
  const single = [1, 2, 3].map(n => m.hearState(m.make(n), port));
  for (let i = 0; i < single.length; i += 1) {
    await connected(1);
    await read();
    assert.equal(held.length, 1, 'hearState: one call at a time');
    finish();
  }
  assert.deepEqual(await Promise.all(single), [3, 3, 3]);
  // A rejected call hands the queue to the next one.
  const rejected = assert.rejects(m.hearState(m.make(1), 0));
  const next = m.hearState(m.make(2), port);
  await rejected;
  await connected(1);
  finish();
  assert.equal(await next, 3);

  const lanes = {
    hearPool: () => m.hearPool(port),
    hearStopPool: () => m.hearStopPool(new m.PruvCancel(), port),
    hearStatePool: () => m.hearStatePool(m.make(1), new m.PruvCancel(), port),
  };
  for (const [name, call] of Object.entries(lanes)) {
    const calls = [call(), call(), call()];
    await connected(3);
    await read();
    for (let i = 0; i < calls.length; i += 1) finish();
    assert.deepEqual(await Promise.all(calls), [3, 3, 3], name);
  }
  for (const call of [() => m.rows(port), () => m.rowsStop(new m.PruvCancel(), port)]) {
    const table = call();
    await connected(1);
    finish();
    assert.deepEqual(await table, [{ n: 3 }]);
  }
  server.close();
  console.log('PASS net');
}

server.listen(0, '127.0.0.1', () => main(server.address().port).catch(error => {
  console.error(error);
  process.exit(1);
}));
