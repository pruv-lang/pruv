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
// Windows has no POSIX shell. Its children are Python scripts passed with the same -c.
const win = process.platform === 'win32';
const shell = win ? process.env.PRUV_PYTHON : '/bin/sh';
const open = script => m.openLive(shell, Buffer.from(script));
const python = code => open('import os,subprocess,sys,time\n' + code);
const say = text => win ? `import sys;sys.stdout.write('${text}')` : 'printf ' + text;
const pause = file => win ? `while not os.path.exists(${JSON.stringify(file)}): time.sleep(0.01)\n`
  : 'until (-e "' + file + '") { select undef,undef,undef,0.01; } ';
const sayAfter = (file, text) => win
  ? python(pause(file) + `os.write(1,b'${text}')\ntime.sleep(${text === 'hello' ? 15 : 0})`)
  : perl(pause(file) + 'print "' + text + '";' + (text === 'hello' ? ' sleep 15' : ''));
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

async function parallelReaders(dir) {
  const gates = ['left', 'right'].map(name => path.join(dir, name));
  const [a, b] = gates.map((file, i) => sayAfter(file, i ? 'B' : 'A'));
  // Failed submission and a failed borrow both leave the state available.
  assert.throws(() => m.parallelNext(a, flag(), {}));
  await assert.rejects(m.parallelUsed(a), /requires/);
  const target = m.liveWaits() + 2;
  const left = m.parallelNext(a, flag());
  const right = m.parallelNext(b, flag());
  await until(() => m.liveWaits() >= target, 'parallel readers did not both enter poll');
  assert.throws(() => m.parallelNext(a, flag()), /state busy/);
  fs.writeFileSync(gates[1], '');
  assert.equal(await right, 1);
  assert.equal(m.liveByte(b, 1), 66);
  assert.throws(() => m.parallelNext(a, flag()), /state busy/);
  fs.writeFileSync(gates[0], '');
  assert.equal(await left, 1);
  assert.equal(m.liveByte(a, 1), 65);
  assert.equal(await m.parallelUsed(a), 2);
  assert.equal(await m.parallelDrop(b), 2);
  assert.throws(() => m.parallelUsed(b), /state consumed/);

  // Force a real pool queue without relying on libuv or timing.
  m.gateArm();
  const jobs = Array.from({length:64}, () => m.holdPool());
  try {
    m.gateWaitStarted(64);
    const delivery = new AbortController();
    const pending = m.parallelNext(a, flag(), delivery.signal);
    assert.throws(() => m.liveByte(a, 1), /state busy/);
    delivery.abort();
    await assert.rejects(pending, {name:'AbortError'});
    assert.equal(m.liveByte(a, 1), 65);
  } finally { m.gateRelease(); }
  await Promise.all(jobs);
  assert.equal(await m.parallelNext(a, flag()), 0);
  assert.equal(await m.finish(a), 0);
  const c = open(say('C'));
  const filled = await m.parallelInto(c, flag(), 8);
  assert.equal(filled.out.toString(), 'C');
  assert.equal(await m.parallelUsed(c), 2);
  assert.equal(await m.parallelNext(c, flag()), 0);
  assert.equal(await m.finish(c), 0);
  console.log('parallel poll, busy, queued delivery abort and state reuse passed');
}

// Windows ends the Job at once, so there is no TERM or grace period to observe.
async function windowsExit(ready) {
  const closed = ready('closed'), release = ready('release');
  const quiet = python(`os.close(1)\nopen(${JSON.stringify(closed)},'w').close()\n${pause(release)}os._exit(18)`);
  await until(() => fs.existsSync(closed), 'stdout was not closed');
  const token = flag();
  const first = await waiting(quiet, token);
  token.cancel();
  assert.equal(await first.result, -1);
  const retry = await waiting(quiet, flag());
  fs.writeFileSync(release, '');
  assert.equal(await retry.result, 0);
  assert.equal(await m.finish(quiet), 18);
  console.log('EOF before exit and cancellation passed');

  const leader = ready('leader'), go = ready('late');
  const late = python(`open(${JSON.stringify(leader)},'w').write(str(os.getpid())+' ')
subprocess.Popen([sys.executable,'-c',${JSON.stringify('import os,time\n' + pause(go) + "os.write(1,b'late')")}],close_fds=False)
os.write(1,b'a')
os._exit(23)`);
  await until(() => fs.existsSync(leader) && fs.readFileSync(leader, 'utf8').includes(' '), 'missing PID');
  await until(() => gone(Number(fs.readFileSync(leader, 'utf8'))), 'leader did not exit');
  // What the leader wrote comes first, then its exit is reported once.
  assert.equal(await read(late), 1);
  assert.equal(await read(late), -3);
  const held = await waiting(late, flag());
  fs.writeFileSync(go, '');
  assert.equal(await held.result, 4);
  assert.equal(await read(late), 0);
  assert.equal(await read(late), 0);
  const pre = flag();
  pre.cancel();
  assert.equal(await read(late, pre), -1);
  assert.equal(await m.finish(late), 23);
  console.log('inherited stdout, repeated EOF and exit status passed');

  const exit = ready('exit');
  const orphan = python(`subprocess.Popen([sys.executable,'-c','import time;time.sleep(15)'],close_fds=False)
${pause(exit)}os._exit(29)`);
  const blocked = await waiting(orphan, flag());
  fs.writeFileSync(exit, '');
  assert.equal(await blocked.result, -3);
  assert.equal(await m.finish(orphan), 29);
  console.log('leader exit reported to a blocked read passed');

  const failed = python('os._exit(7)');
  assert.equal(await read(failed), 0);
  m.failNextKill();
  assert.equal(await m.finish(failed), -106);
  assert.equal(await m.finish(failed), -100);
  const verbose = python("while True: os.write(1,b'x'*65536)");
  assert(await read(verbose) > 0);
  assert.equal(await m.finish(verbose), 1);
  console.log('KILL failure and ending a blocked writer passed');
}

async function run(dir) {
  assert.equal(await m.spawnError(shell, Buffer.from([0])), 1);
  assert.equal(await m.spawnError(path.join(dir, 'missing'), Buffer.alloc(0)), 2);
  assert.equal(await m.spawnError(win ? shell : '/usr/bin/true', Buffer.from([255])), win ? 1 : 0);
  console.log('spawn errors and raw bytes passed');
  await parallelReaders(dir);

  const ready = name => path.join(dir, name);
  const go = ready('go');
  const s = sayAfter(go, 'hello');
  const pre = flag();
  pre.cancel();
  assert.equal(await read(s, pre), -1);
  const stop = flag();
  const blocked = await waiting(s, stop);
  assert.throws(() => read(s), /state busy/);
  // Without a lane the next state stays queued behind the blocked export.
  const queued = open(say('Q'));
  const skip = new AbortController();
  const skipped = m.next(queued, flag(), skip.signal);
  assert.throws(() => m.liveByte(queued, 1), /state busy/);
  skip.abort();
  await assert.rejects(skipped, {name:'AbortError'});
  assert.equal(m.liveByte(queued, 1), 42);
  stop.cancel();
  assert.equal(await blocked.result, -1);
  assert.equal(await read(queued), 1);
  assert.equal(m.liveByte(queued, 1), 81);
  assert.equal(await read(queued), 0);
  assert.equal(await m.finish(queued), 0);
  const resumed = await waiting(s, flag());
  fs.writeFileSync(go, '');
  assert.equal(await resumed.result, 5);
  assert.equal(m.liveByte(s, 0), 42);
  assert.equal(m.liveByte(s, 1), 104);
  assert.equal(m.liveByte(s, 5), 111);
  assert.equal(await m.finish(s), win ? 1 : -15);
  assert.equal(await m.finish(s), -100);
  console.log('pre-cancel, wake, resume and single consumption passed');
  await (win ? windowsExit : unixExit)(ready, pre);

  assert.equal(await m.first(flag(), shell, Buffer.from(say('hey'))), 3);
  const filled = await m.firstInto(flag(), shell, Buffer.from(say('hey')), 8);
  assert.equal(filled.used, 1);
  assert.equal(filled.out.toString(), 'h');
  for (const mode of ['exited', 'gc', 'teardown', 'reading', 'stateless', 'parallel', 'buffered', 'statelessInto']) {
    const file = ready(mode);
    const script = win ? windowsGroup(file, mode === 'exited') : mode === 'exited'
      ? `exec perl -e '
          my $p=$$;
          if (fork) { exit 29; }
          while (getppid()==$p) { select undef,undef,undef,0.01; }
          $SIG{TERM}=sub { open T, ">", "${file}.term"; close T; exit 1 };
          open F, ">", "${file}" or die; print F "$p $$"; close F;
          sleep 15'`
      : `sleep 15 & echo "$$ $!" > "${file}"; wait; echo done > "${file}.done"`;
    let state, worker;
    const files = ['parallel', 'buffered'].includes(mode) ? [file, file + '-second'] : [file];
    if (mode !== 'exited' && mode !== 'gc') {
      const scripts = files.map(name => win ? windowsGroup(name) : script.replaceAll(file, name));
      worker = new Worker(__filename, {workerData: {addon, scripts, mode}});
      await new Promise((resolve, reject) => worker.once('message', resolve).once('error', reject));
    } else {
      state = open(script);
    }
    await until(() => files.every(f => fs.existsSync(f) && fs.readFileSync(f, 'utf8').includes(' ')), 'missing PIDs');
    const pids = files.flatMap(f => fs.readFileSync(f, 'utf8').trim().split(' ').map(Number));
    assert(pids.length === 2 * files.length && pids.every(pid => pid > 1));
    if (win && mode === 'exited') await until(() => gone(pids[0]), 'leader did not exit');
    if (worker) {
      await worker.terminate();
      assert(files.every(f => !fs.existsSync(f + '.done')), 'worker waited for natural exit');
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

function windowsGroup(file, exited) {
  const name = JSON.stringify(file);
  return `import os,subprocess,sys
p=subprocess.Popen([sys.executable,'-c','import time;time.sleep(15)'],close_fds=False)
f=open(${name},'w');f.write(str(os.getpid())+' '+str(p.pid));f.close()
${exited ? 'os._exit(29)' : `p.wait();open(${name}+'.done','w').close()`}`;
}

async function unixExit(ready, pre) {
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

  const go = ready('late');
  const late = perl('if (fork) { print "a"; exit 23; } until (-e "' + go + '") { select undef,undef,undef,0.01; } print "late";');
  // What the leader wrote comes first, then its exit is reported once.
  assert.equal(await read(late), 1);
  assert.equal(await read(late), -3);
  const held = await waiting(late, flag());
  fs.writeFileSync(go, '');
  assert.equal(await held.result, 4);
  assert.equal(await read(late), 0);
  assert.equal(await read(late), 0);
  assert.equal(await read(late, pre), -1);
  assert.equal(await m.finish(late), 23);
  console.log('inherited stdout, repeated EOF and exit status passed');

  const exit = ready('exit');
  const orphan = perl('if (fork) { until (-e "' + exit + '") { select undef,undef,undef,0.01; } exit 29; } sleep 15');
  const blocked = await waiting(orphan, flag());
  fs.writeFileSync(exit, '');
  assert.equal(await blocked.result, -3);
  assert.equal(await m.finish(orphan), 29);
  console.log('leader exit reported to a blocked read passed');

  // A first read can find the leader still exiting. Without a descendant that
  // must not be reported as -3.
  for (let i = 0; i < 400; i++) {
    const brief = open('exit 7');
    await delay(i % 9);
    assert.equal(await read(brief), 0, 'no descendant, round ' + i);
    assert.equal(await m.finish(brief), 7);
  }
  console.log('no -3 without a descendant passed');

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

  // The child leads its own session, so it cannot leave its group: group signals reach it.
  const kept = perl('$SIG{TERM}="IGNORE"; setpgrp(0,getpgrp(getppid())) and die; print "+"; sleep 1; print "y" x 1048576; exit 19');
  assert.equal(await read(kept), 1);
  assert.equal(await m.finish(kept), 19);
  console.log('leader stayed in its group; exit after ignored TERM won over KILL');
}
if (!isMainThread) {
  const {mode, scripts} = workerData;
  if (mode === 'teardown') {
    global.state = open(scripts[0]);
    parentPort.postMessage('ready');
  } else {
    const target = m.liveWaits() + scripts.length;
    if (mode === 'stateless') m.first(flag(), shell, Buffer.from(scripts[0]));
    else if (mode === 'statelessInto') m.firstInto(flag(), shell, Buffer.from(scripts[0]), 8);
    else {
      global.states = scripts.map(open);
      for (const state of global.states) {
        if (mode === 'reading') read(state);
        else if (mode === 'buffered') m.parallelInto(state, flag(), 8);
        else m.parallelNext(state, flag());
      }
    }
    until(() => m.liveWaits() >= target, 'reader did not enter poll').then(() => parentPort.postMessage(mode));
  }
  setInterval(() => {}, 1000);
} else {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'pruv-live-'));
  run(dir).catch(e => { console.error(e); process.exitCode = 1; })
    .finally(() => fs.rmSync(dir, {recursive:true, force:true}));
}
