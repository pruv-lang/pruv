// R-7-11. A live timer keeps the loop running while the unref'd queue drains.
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { setImmediate: turn, setTimeout: delay } = require('node:timers/promises');
const addon = require(process.argv[2]);
const { watchOpen, PruvWatch } = addon;
const root = path.dirname(process.argv[2]);
const write = (dir, name) => fs.writeFileSync(path.join(dir, name), 'x');

function rename(parent, dir) {
  fs.renameSync(dir, dir + '-moved');
  fs.renameSync(parent, parent + '-moved');
}

async function lost(dir) {
  // Retain a cycle through the callback, with no external strong reference.
  const w = watchOpen(dir, {recursive: true}, function () { assert.equal(this, w); });
  await w.ready;
  write(dir, 'gc');
  return new WeakRef(w);
}

async function main() {
  assert.equal(addon.identity(7), 7);
  for (const opts of [null, [], {recursive: 1}, {windowMs: -1}, {maxNames: 1.5},
                      {names: [1]}, {hide: {dot: 0}}, {ignoreSuffixes: 'x'}]) {
    assert.throws(() => watchOpen(root, opts, () => {}), {code: 'invalid'});
  }
  assert.throws(() => watchOpen(root, {}, null), {code: 'invalid'});
  assert.throws(() => watchOpen(path.join(root, 'missing'), {}, () => {}), {code: 'not_found'});
  for (const mode of ['explicit', 'gc', 'callback', 'filter', 'early']) {
    const parent = path.join(root, mode);
    const dir = path.join(parent, 'dir');
    fs.mkdirSync(path.join(dir, 'refs/heads'), {recursive: true});
    if (mode === 'gc') {
      const weak = await lost(dir);
      for (let i = 0; i < 50; i++) {
        await turn();
        global.gc();
        await turn();
        if (!weak.deref()) break;
      }
      assert.equal(weak.deref(), undefined);
      await turn();
      rename(parent, dir);
      continue;
    }
    const seen = [];
    const filter = mode === 'filter';
    // FSEvents can also report changes to the containing directories.
    const options = filter ? {names: ['HEAD']} : {recursive: true, names: ['refs/heads/x', 'second']};
    const w = watchOpen(dir, options, function (b) {
      assert.equal(this, w);
      assert.equal(b.kind, 'names');
      assert.equal(b.reason, null);
      assert.equal(b.overflow, false);
      assert(Buffer.isBuffer(b.names));
      seen.push(...b.names.toString().split('\0'));
      if (mode === 'callback') {
        write(dir, 'second');
        this.close();
      }
    });
    assert(w instanceof PruvWatch);
    if (mode === 'early') w.close();
    await w.ready;
    if (filter) {
      for (const name of ['HEAD.lock', 'HEADX', 'refs/heads/x']) write(dir, name);
      await delay(250);
      assert.deepEqual(seen, []);
    }
    write(dir, filter ? 'HEAD' : 'refs/heads/x');
    if (mode === 'explicit') {
      // Let the producer enqueue while the JS thread cannot dispatch.
      Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 250);
    } else if (mode !== 'early') {
      for (let i = 0; !seen.length && i < 250; i++) await delay(20);
      await delay(150);
      assert.deepEqual([...new Set(seen)], [filter ? 'HEAD' : 'refs/heads/x']);
    }
    w.close();
    w.close();
    rename(parent, dir);
    const count = seen.length;
    for (let i = 0; i < 6; i++) await turn();
    await delay(100);
    assert.equal(seen.length, count);
    if (mode === 'explicit' || mode === 'early') assert.equal(count, 0);
  }
  // A thrown callback reaches the uncaught exception handler with its identity intact.
  const thrown = new Error('watch callback');
  const throwing = watchOpen(root, {names: ['throw-test']}, function () {
    this.close();
    throw thrown;
  });
  await throwing.ready;
  const caught = new Promise(resolve => process.once('uncaughtException', resolve));
  write(root, 'throw-test');
  assert.equal(await caught, thrown);
  global.liveWatch = watchOpen(root, {}, () => {});
  await global.liveWatch.ready;
  console.log('watch: close, GC, queued delivery, exact names, unref passed');
}

const timeout = setTimeout(() => { throw Error('watch timeout'); }, 30000);
// A failed setup must not be swallowed by the callback exception listener.
main().catch(error => {
  process.exitCode = 1;
  console.error(error);
}).finally(() => clearTimeout(timeout));
