// R-7-9e: count actual directory callbacks, without relying on timer races.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const m = require(process.argv[2]);

const seen = () => m.gateCounts()[0];
const interrupted = { count: 0, err: 2 }; // read_entries maps Interrupted to READ_FAILED.

async function check(dir) {
  // The child cannot exit successfully until JS has cancelled the worker.
  const ready = path.join(dir, 'ready');
  const release = path.join(dir, 'release');
  const child = `
    const fs = require('node:fs');
    fs.writeFileSync(process.argv[1], '');
    const timer = setInterval(() => {
      if (fs.existsSync(process.argv[2])) clearInterval(timer);
    }, 5);
  `;
  const flag = new m.PruvCancel();
  const result = m.runChild(flag, process.execPath, ['-e', child, ready, release]);
  const deadline = Date.now() + 5000;
  try {
    while (!fs.existsSync(ready) && Date.now() < deadline)
      await new Promise(resolve => setTimeout(resolve, 5));
    assert.ok(fs.existsSync(ready));
    flag.cancel();
  } finally {
    fs.writeFileSync(release, '');
  }
  assert.equal(await result, true);
  fs.unlinkSync(ready);
  fs.unlinkSync(release);
  assert.equal(await m.runChild(new m.PruvCancel(), process.execPath, ['-e', '']), false);

  const size = 256;
  const complete = { count: size, err: 0 };
  for (let i = 0; i < size; i++) fs.writeFileSync(path.join(dir, String(i)), '');
  const stopped = new m.PruvCancel();
  stopped.cancel();
  assert.deepEqual(await m.scanDir(stopped, dir), interrupted);
  assert.equal(seen(), 0);

  const token = new m.PruvCancel();
  assert.deepEqual(await m.scanDir(token, dir), complete);
  assert.deepEqual(await m.scanDir(token, dir), complete);
  assert.equal(seen(), 2 * size);

  // Both workers must have read one entry before the same flag stops them.
  const before = seen();
  m.gateArm();
  const pending = [m.scanDir(token, dir), m.scanDir(token, dir)];
  try {
    m.gateWaitStarted(before + 2);
    token.cancel();
  } finally {
    m.gateRelease();
  }
  assert.deepEqual(await Promise.all(pending), [interrupted, interrupted]);
  assert.equal(seen(), before + 2);
  token.cancel();
  assert.deepEqual(await m.scanDir(token, dir), interrupted);
  assert.equal(seen(), before + 2);
  assert.deepEqual(await m.scanDir(new m.PruvCancel(), dir), complete);

  const controller = new AbortController();
  assert.deepEqual(await m.scanDir(controller.signal, dir), complete);
  const start = seen();
  m.gateArm();
  const running = m.scanDir(controller.signal, dir);
  try {
    m.gateWaitStarted(start + 1);
    controller.abort();
  } finally {
    m.gateRelease();
  }
  assert.deepEqual(await running, interrupted);
  assert.deepEqual(await m.scanDir(controller.signal, dir), interrupted);
  assert.equal(seen(), start + 1);

  const bad = path.join(dir, 'bad');
  fs.mkdirSync(bad);
  // Whichever name the OS returns first must stop the traversal.
  fs.writeFileSync(path.join(bad, '123456789'), '');
  fs.writeFileSync(path.join(bad, 'abcdefghi'), '');
  await assert.rejects(m.scanDir(new m.PruvCancel(), bad), {
    code: 'InvalidArg',
    message: /pruv: invalid representation: (crate::)?readdir_cancel: result field length$/,
  });
  assert.equal(seen(), start + 2);

  // R-6i-1: four children of one `par for` run at once, and one cancel ends all of them.
  const prefix = path.join(dir, 'held');
  const hold = `require('node:fs').writeFileSync(process.argv[1], ''); setTimeout(() => {}, 90000);`;
  const shared = new m.PruvCancel();
  const group = m.runGroup(shared, process.execPath, hold, prefix);
  const started = () => [0, 1, 2, 3].filter(i => fs.existsSync(prefix + i)).length;
  const limit = Date.now() + 30000;
  let atOnce;
  try {
    while (started() < 4 && Date.now() < limit)
      await new Promise(resolve => setTimeout(resolve, 5));
    atOnce = started();
  } finally {
    shared.cancel();
  }
  assert.equal(atOnce, 4);
  assert.deepEqual(await group, { a: 9, b: 9, c: 9, d: 9 });

  await terminal(dir);
}

// R-6l-10: a terminal that prompts and then stays silent, ended by a time limit and by an AbortSignal.
async function terminal(dir) {
  // The child touches its file once the answer arrives, then says nothing more.
  const child = file => `
    process.stdout.write('ready\\n');
    process.stdin.once('data', () => require('node:fs').writeFileSync(${JSON.stringify(file)}, ''));
    setInterval(() => {}, 1000);
  `;
  const session = (signal, file, limit) => m.session(signal, process.execPath, '-e', child(file),
    process.env.SystemRoot || '', Buffer.from('ready'), Buffer.from('x\r'), limit);

  assert.deepEqual(await session(new m.PruvCancel(), path.join(dir, 'limit'), 10000),
    { end: 1, answered: true, gone: true });

  // Two sessions run at once, as a tunnel held open beside a second command does.
  const controller = new AbortController();
  const files = ['first', 'second'].map(name => path.join(dir, name));
  const running = files.map(file => session(controller.signal, file, 60000));
  const limit = Date.now() + 30000;
  let atOnce = false;
  try {
    while (!atOnce && Date.now() < limit) {
      await new Promise(resolve => setTimeout(resolve, 5));
      atOnce = files.every(file => fs.existsSync(file));
    }
  } finally {
    controller.abort();
  }
  assert.ok(atOnce);
  const stopped = { end: 2, answered: true, gone: true };
  assert.deepEqual(await Promise.all(running), [stopped, stopped]);
  assert.equal((await session(controller.signal, path.join(dir, 'late'), 60000)).end, 2);
}

const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'pruv-cancel-'));
check(dir).finally(() => fs.rmSync(dir, { recursive: true, force: true }));
