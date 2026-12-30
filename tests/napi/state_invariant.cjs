// R-7-9m: a state with a struct invariant stays inside its Node object between calls.
'use strict';
const assert = require('node:assert/strict');
const m = require(process.argv[2]);

const open = script => m.openLines(process.env.PRUV_PYTHON,
  Buffer.from(`import sys, time\nout = sys.stdout.buffer\n${script}`));
const flag = () => new AbortController().signal;

(async () => {
  const s = open("out.write(b'ab\\ncd'); out.flush(); time.sleep(0.2)\nout.write(b'ef\\ngh'); out.flush(); time.sleep(10)\n");
  let lines = 0;
  for (let turn = 0; lines < 2 || m.pending(s) < 2; turn++) {
    const got = await m.feed(s, flag());
    assert(got >= 0 && turn < 100, `feed: ${got}`);
    lines += got;
    // Proved from the invariant that the previous call left behind.
    assert.equal(m.lineEnds(s), 0);
  }
  assert.equal(m.liveWatch(s), 0);
  assert.equal(await m.tailLines(s), 0);
  assert.equal(lines, 2);
  assert.equal(m.pending(s), 2);

  // The host can neither build the object nor pass a look-alike.
  for (const forged of [{}, Object.create(m.Lines.prototype), { line: Buffer.from('\n'), used: 1 }])
    assert.throws(() => m.pending(forged));

  // A running writer holds the state, and a cancelled one leaves it failed.
  const delivery = new AbortController();
  const running = m.feed(s, flag(), delivery.signal);
  assert.throws(() => m.pending(s), /state busy/);
  delivery.abort();
  await assert.rejects(running, { name: 'AbortError' });
  assert.throws(() => m.pending(s), /state failed/);

  // A writer that fails leaves the state failed too.
  const t = open('time.sleep(0)\n');
  m.poke(t, 3);
  assert.equal(m.pending(t), 3);
  assert.equal(m.lineEnds(t), 0);
  assert.throws(() => m.poke(t, 5000), /requires violated/);
  assert.throws(() => m.pending(t), /state failed/);
  console.log('PASS state invariant');
})();
