// R-6l-13. State transitions are synchronized with the child or the test poll counter.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const {setTimeout: delay} = require('node:timers/promises');
const {Worker, isMainThread, workerData, parentPort} = require('node:worker_threads');
const addon = isMainThread ? process.argv[2] : workerData.addon;
const m = require(addon);
const flag = () => new m.PruvCancel();
const read = (s, stop = flag()) => m.next(s, stop);
const open = script => m.openLive('/bin/sh', Buffer.from(script));
const perl = code => open("exec perl -e 'alarm 20; $|=1; " + code + "'");
async function until(test, reason) {
  const end = Date.now() + 10000;
  while (!test()) {
    assert(Date.now() < end, reason);
    await delay(10);
  }
}
function gone(pid) {
  try { process.kill(pid, 0); return false; }
  catch (e) { if (e.code === 'ESRCH') return true; throw e; }
}
async function waiting(s, stop, polls = 1) {
  const target = m.liveWaits() + polls;
  const result = read(s, stop);
  await until(() => m.liveWaits() >= target, 'reader did not enter poll');
  return {result};
}

async function run(dir) {
  if (process.platform === 'win32') {
    assert.equal(await m.spawnError('cmd.exe', Buffer.alloc(0)), 2);
    return;
  }
  assert.equal(await m.spawnError('/bin/sh', Buffer.from([0])), 1);
  assert.equal(await m.spawnError(path.join(dir, 'missing'), Buffer.alloc(0)), 2);
  assert.equal(await m.spawnError('/usr/bin/true', Buffer.from([255])), 0);
  console.log('spawn errors and raw bytes passed');

  const ready = name => path.join(dir, name);
  const go = ready('go');
  const s = perl('until (-e "' + go + '") { select undef,undef,undef,0.01; } print "hello"; sleep 15');
  const pre = flag();
  pre.cancel();
  assert.equal(await read(s, pre), -1);
  const stop = flag();
  const blocked = await waiting(s, stop);
  assert.throws(() => read(s), /state busy/);
  stop.cancel();
  assert.equal(await blocked.result, -1);
  const resumed = await waiting(s, flag());
  fs.writeFileSync(go, '');
  assert.equal(await resumed.result, 5);
  assert.equal(m.liveByte(s, 0), 42);
  assert.equal(m.liveByte(s, 1), 104);
  assert.equal(m.liveByte(s, 5), 111);
  assert.equal(await m.finish(s), -15);
  assert.equal(await m.finish(s), -100);
  console.log('pre-cancel, wake, resume and single consumption passed');

  const closed = perl('$SIG{TERM}=sub { exit 17 }; close STDOUT; sleep 15');
  const controller = new AbortController();
  const eof = await waiting(closed, controller.signal, 2);
  controller.abort();
  assert.equal(await eof.result, -1);
  assert.equal(await m.finish(closed), 17);
  const release = ready('release');
  const quiet = perl('close STDOUT; until (-e "' + release + '") { select undef,undef,undef,0.01; } exit 18');
  const token = flag();
  const first = await waiting(quiet, token, 2);
  token.cancel();
  assert.equal(await first.result, -1);
  const retry = await waiting(quiet, flag());
  fs.writeFileSync(release, '');
  assert.equal(await retry.result, 0);
  assert.equal(await m.finish(quiet), 18);
  console.log('EOF before exit, cancellation and watcher reuse passed');

  const late = perl('my $pid=$$; if (fork) { exit 23; } while (getppid()==$pid) { select undef,undef,undef,0.01; } print "late";');
  assert.equal(await read(late), 4);
  assert.equal(await read(late), 0);
  assert.equal(await read(late), 0);
  assert.equal(await read(late, pre), -1);
  assert.equal(await m.finish(late), 23);
  console.log('inherited stdout, repeated EOF and exit status passed');

  const failed = open('exit 7');
  assert.equal(await read(failed), 0);
  m.failNextKill();
  assert.equal(await m.finish(failed), -106);
  assert.equal(await m.finish(failed), -100);
  console.log('KILL failure after observed exit passed');

  const verbose = perl('$SIG{TERM}=sub { print "x" x 1048576 or exit 44; exit 33 }; print "+"; sleep 15');
  assert.equal(await read(verbose), 1);
  assert.equal(await m.finish(verbose), 33);
  const deaf = perl('$SIG{TERM}="IGNORE"; print "+"; close STDOUT; sleep 15');
  assert.equal(await read(deaf), 1);
  assert.equal(await m.finish(deaf), -9);
  console.log('TERM drain and forced KILL after EOF passed');

  // A moved leader rejects a group TERM. Its normal exit must still win over KILL.
  const moved = perl('setpgrp(0,getpgrp(getppid())) or die; print "+"; sleep 1; print "y" x 1048576; exit 19');
  assert.equal(await read(moved), 1);
  assert.equal(await m.finish(moved), 19);
  const escaped = perl('setpgrp(0,getpgrp(getppid())) or die; print "+"; sleep 15');
  assert.equal(await read(escaped), 1);
  assert.equal(await m.finish(escaped), -9);
  console.log('rejected group TERM and direct KILL fallback passed');

  assert.equal(await m.first(flag(), '/bin/sh', Buffer.from('printf hey')), 3);
  const filled = await m.firstInto(flag(), '/bin/sh', Buffer.from('printf hey'), 8);
  assert.equal(filled.used, 1);
  assert.equal(filled.out.toString(), 'h');
  for (const mode of ['exited', 'gc', 'teardown', 'reading', 'stateless']) {
    const file = ready(mode);
    const script = mode === 'exited'
      ? `exec perl -e '
          my $p=$$;
          if (fork) { exit 29; }
          while (getppid()==$p) { select undef,undef,undef,0.01; }
          $SIG{TERM}=sub { open T, ">", "${file}.term"; close T; exit 1 };
          open F, ">", "${file}" or die; print F "$p $$"; close F;
          sleep 15'`
      : `sleep 15 & echo "$$ $!" > "${file}"; wait; echo done > "${file}.done"`;
    let state, worker;
    if (['teardown', 'reading', 'stateless'].includes(mode)) {
      worker = new Worker(__filename, {workerData: {addon, script, mode}});
      await new Promise((resolve, reject) => worker.once('message', resolve).once('error', reject));
    } else {
      state = open(script);
    }
    await until(() => fs.existsSync(file) && fs.readFileSync(file, 'utf8').includes(' '), 'missing PIDs');
    const pids = fs.readFileSync(file, 'utf8').trim().split(' ').map(Number);
    assert(pids.length === 2 && pids.every(pid => pid > 1));
    if (worker) {
      await worker.terminate();
      assert(!fs.existsSync(file + '.done'), 'worker waited for natural exit');
    } else if (mode === 'exited') {
      assert.equal(await m.finish(state), 29);
    } else {
      state = null;
    }
    await until(() => { global.gc(); return pids.every(gone); }, mode + ' leaked a process');
    assert(!fs.existsSync(file + '.term'), 'group received TERM after leader exit');
    console.log(mode + ' group cleanup passed');
  }
}
if (!isMainThread) {
  if (workerData.mode === 'stateless') {
    const target = m.liveWaits() + 1;
    m.first(flag(), '/bin/sh', Buffer.from(workerData.script));
    until(() => m.liveWaits() >= target, 'reader did not enter poll').then(() => parentPort.postMessage('stateless'));
  } else if (workerData.mode === 'reading') {
    global.state = open(workerData.script);
    waiting(global.state, flag()).then(() => parentPort.postMessage('reading'));
  } else {
    global.state = open(workerData.script);
    parentPort.postMessage('ready');
  }
  setInterval(() => {}, 1000);
} else {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'pruv-live-'));
  run(dir).catch(e => { console.error(e); process.exitCode = 1; })
    .finally(() => fs.rmSync(dir, {recursive:true, force:true}));
}
