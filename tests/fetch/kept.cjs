'use strict';
// One connection serves several host calls; a closed or foreign one is replaced.
const assert = require('node:assert/strict');
const http = require('node:http');
const { setTimeout: delay } = require('node:timers/promises');
const m = require(process.argv[2]);

async function main() {
  let connections = 0;
  let open = 0;
  const server = http.createServer((req, res) => res.end(`hello ${req.url}`));
  server.keepAliveTimeout = 60000;
  server.on('connection', (socket) => {
    connections += 1;
    open += 1;
    socket.on('close', () => { open -= 1; });
  });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  const port = server.address().port;
  const kept = m.keptNew();
  const stop = new m.PruvCancel();
  const get = async (target, flag = stop) => {
    const answer = await m.keptGet(kept, flag, port, target, 5000);
    assert.equal(Number(answer.status), 200);
    assert.equal(Buffer.from(answer.body).toString(), `hello ${target}`);
  };

  await get('/one');
  await get('/two');
  assert.equal(connections, 1, 'two calls share one connection');

  server.closeIdleConnections();
  await delay(200);
  await get('/three');
  assert.equal(connections, 2, 'a connection the server closed is replaced');

  const other = new m.PruvCancel();
  await get('/four', other);
  assert.equal(connections, 3, 'another stop flag makes a new connection');

  await delay(200);
  assert.equal(open, 1, 'only the kept connection is open');
  await m.keptDrop(kept);
  await delay(200);
  assert.equal(open, 0, 'dropping the KeptSocket closes it');
  await get('/five', other);
  assert.equal(connections, 4, 'an empty state dials again');

  server.closeAllConnections();
  server.close();
}

main().catch((error) => { console.error(error); process.exit(1); });
