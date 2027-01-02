// R-6l-13. State transitions are synchronized with the child or the test poll counter.
const assert = require('node:assert/strict');
const {spawnSync} = require('node:child_process');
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

  // A leader has its status, which is what signal 0 asks, before it has ended.
  // End in between reports that status, not the one the Job gives. The fiber
  // callback is Sleep itself, which ExitProcess runs: it holds the leader there.
  const now = ready('ending-now'), file = ready('ending');
  const ending = python(`import ctypes
k=ctypes.WinDLL('kernel32')
k.FlsAlloc.argtypes=[ctypes.c_void_p]
k.FlsSetValue.argtypes=[ctypes.c_uint,ctypes.c_void_p]
assert k.FlsSetValue(k.FlsAlloc(ctypes.cast(k.Sleep,ctypes.c_void_p)),1000)
open(${JSON.stringify(file)},'w').write(str(os.getpid())+' ')
${pause(now)}os._exit(29)`);
  await until(() => written(file), 'missing PID');
  const endingPid = pidOf(file);
  fs.writeFileSync(now, '');
  await until(() => gone(endingPid), 'leader did not exit');
  assert.equal(await m.finish(ending), 29);
  console.log('status of an ending leader passed');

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

// Every byte sent arrives once and in order: the child checks the pattern.
const pattern = n => Buffer.from(Array.from({length: n}, (_, i) => i % 251));

async function sendAll(s, data) {
  let at = 0, waits = 0;
  while (at < data.length) {
    const sent = await m.send(s, data, at);
    assert(sent >= 0, 'write failed: ' + sent);
    at += sent;
    if (at === data.length) break;
    // A short write: the read reports room for more.
    assert.equal(await read(s), -4);
    waits++;
  }
  return waits;
}

// The next `length` bytes of stdout, which follow the `before` bytes already read.
async function readText(s, length, before = 0) {
  let got = 0;
  while (got < length) {
    const n = await read(s);
    assert(n > 0, 'read ended early: ' + n);
    got += n;
  }
  assert.equal(got, length);
  return Buffer.from(Array.from({length}, (_, i) => m.liveByte(s, 1 + before + i))).toString();
}

const openPipe = script => m.openPipe(shell, Buffer.from(script));
const script = (unix, windows) => win ? 'import os,subprocess,sys,time\n' + windows : "exec perl -e 'alarm 20; $|=1; " + unix + "'";

// The pid is the child's own and stays until End, also after the leader exited.
async function leaderPid(ready) {
  const go = ready('pid');
  const s = openPipe(script(
    `print $$; until (-e "${go}") { select undef,undef,undef,0.01; } exit 11`,
    `os.write(1, str(os.getpid()).encode())\n${pause(go)}os._exit(11)`));
  const pid = await m.livePid(s);
  const length = await read(s);
  assert(length > 0, 'no pid from the child');
  assert.equal(Buffer.from(Array.from({length}, (_, i) => m.liveByte(s, 1 + i))).toString(), String(pid));
  const start = await m.liveStart(s);
  assert.notEqual(start, '');
  fs.writeFileSync(go, '');
  assert.equal(await read(s), 0);
  assert.equal(await m.livePid(s), pid);
  // The leader has exited and End has not run: only Linux still identifies it.
  assert.equal(await m.liveStart(s), process.platform === 'linux' ? start : '');
  // On Unix the unreaped leader still holds the number.
  if (!win) assert(!gone(pid), 'the exited leader lost its number');
  assert.equal(await m.finish(s), 11);
  assert.equal(await m.livePid(s), -1);
  assert.equal(await m.liveStart(s), '');
  console.log('leader pid passed');
}

async function duplex(ready) {
  // Lines go both ways while the child runs, and EOF ends it.
  const echo = openPipe(script(
    'while (sysread(STDIN, my $b, 4096)) { syswrite(STDOUT, $b) } exit 6',
    `while True:
    b = os.read(0, 4096)
    if not b: break
    os.write(1, b)
os._exit(6)`));
  assert.equal(await m.send(echo, Buffer.from('ping'), 0), 4);
  assert.equal(await readText(echo, 4), 'ping');
  assert.equal(await m.hangUp(echo), 0);
  assert.equal(await m.send(echo, Buffer.from('late'), 0), -1);
  assert.equal(await read(echo), 0);
  assert.equal(await m.finish(echo), 6);
  console.log('duplex lines and stdin EOF passed');

  // A child that does not read: writes are partial, then zero, and stdout goes on.
  const go = ready('reader');
  const big = pattern(3 * 1048576);
  const slow = openPipe(script(
    `until (-e "${go}") { select undef,undef,undef,0.01; } print "up";
     my ($n, $ok) = (0, 1);
     while (sysread(STDIN, my $b, 65536)) {
       for my $c (unpack("C*", $b)) { $ok = 0 if $c != $n % 251; $n++ } }
     print "$n $ok"; exit 0`,
    `${pause(go)}os.write(1, b'up')
n, ok = 0, 1
while True:
    b = os.read(0, 65536)
    if not b: break
    ok &= b == bytes((n + i) % 251 for i in range(len(b)))
    n += len(b)
os.write(1, ('%d %d' % (n, ok)).encode())
os._exit(0)`));
  const first = await m.send(slow, big, 0);
  assert(first > 0 && first < big.length, 'first write took ' + first);
  let taken = first;
  for (let n = 1; n > 0 && taken < big.length; taken += n) n = await m.send(slow, big, taken);
  assert(taken < 1048576, 'an unread pipe took ' + taken);
  fs.writeFileSync(go, '');
  // With no room for stdout, 'up' stays in the pipe and the read reports stdin.
  const stop = flag();
  assert.equal(await m.waitRoom(slow, stop), -4);
  assert.equal(await readText(slow, 2), 'up');
  const waits = await sendAll(slow, big.subarray(taken));
  assert(waits > 0);
  assert.equal(await m.hangUp(slow), 0);
  const want = big.length + ' 1';
  assert.equal(await readText(slow, want.length, 2), want);
  assert.equal(await read(slow), 0);
  assert.equal(await m.finish(slow), 0);
  console.log('partial writes, -4 and ordered delivery passed');

  // A child that is gone: the write fails and the host lives.
  const gone = openPipe(script('exit 9', 'os._exit(9)'));
  assert.equal(await read(gone), 0);
  assert.equal(await m.send(gone, big, 0), -1);
  assert.equal(await m.send(gone, big, 0), -1);
  assert.equal(await m.finish(gone), 9);
  console.log('write after the child exited passed');

  // The tail keeps the last 16 KiB, and nobody has to read for the child to finish.
  const wrote = ready('wrote');
  const noisy = openPipe(script(
    `for my $i (0..255) { print STDERR pack("C*", map { ($i * 4096 + $_) % 251 } 0..4095) }
     open F, ">", "${wrote}" or die; close F; exit 3`,
    `for i in range(256): os.write(2, bytes((i * 4096 + j) % 251 for j in range(4096)))
open(${JSON.stringify(wrote)}, 'w').close()
os._exit(3)`));
  await until(() => fs.existsSync(wrote), 'the child waited on stderr');
  assert.equal(await read(noisy), 0);
  assert.equal(await m.finish(noisy), 3);
  assert.equal(m.logLen(noisy), 16384);
  const tail = pattern(1048576).subarray(-16384);
  for (const i of [0, 1, 4095, 4096, 8191, 16382, 16383]) assert.equal(m.logByte(noisy, i), tail[i]);
  console.log('stderr tail passed');

  // A descendant holding stdin, stdout and stderr stalls neither read, write nor end.
  const held = openPipe(script(
    'print STDERR "note"; if (fork) { exit 31; } sleep 15',
    `os.write(2, b'note')
subprocess.Popen([sys.executable,'-c','import time;time.sleep(15)'],close_fds=False)
os._exit(31)`));
  assert.equal(await read(held), -3);
  assert(await m.send(held, big, 0) > 0);
  assert(await m.send(held, big, 0) >= 0);
  let started = Date.now();
  assert.equal(await m.finish(held), 31);
  assert(Date.now() - started < 5000, 'end waited for a descendant');
  assert.equal(m.logLen(held), 4);

  // With no room for stdout, the exit of the leader is still reported.
  const left = openPipe(script('print "x"; exit 8', "os.write(1, b'x')\nos._exit(8)"));
  assert.equal(await m.waitRoom(left, flag()), -3);
  assert.equal(await readText(left, 1), 'x');
  assert.equal(await read(left), 0);
  assert.equal(await m.finish(left), 8);
  console.log('descendant holding the pipes passed');

  if (!win) {
    // Outside the group nothing kills it: end stops its own reader.
    const out = ready('escaped');
    const escaped = openPipe(script(
      `use POSIX; print STDERR "gone"; if (fork) { until (-s "${out}") { select undef,undef,undef,0.01; } exit 32; }
       setsid(); open F, ">", "${out}" or die; print F $$; close F; close STDOUT; sleep 15`, ''));
    assert.equal(await read(escaped), 0);
    started = Date.now();
    assert.equal(await m.finish(escaped), 32);
    assert(Date.now() - started < 5000, 'end waited for an escaped descendant');
    assert.equal(m.logLen(escaped), 4);
    process.kill(Number(fs.readFileSync(out, 'utf8')), 'SIGKILL');
    console.log('escaped descendant holding stderr passed');
  }
}

async function run(dir) {
  assert.equal(await m.spawnError(shell, Buffer.from([0])), 1);
  assert.equal(await m.spawnError(path.join(dir, 'missing'), Buffer.alloc(0)), 3);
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
  await leaderPid(ready);
  await duplex(ready);
  await (win ? windowsEnd : unixStdin)(ready);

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
          select undef,undef,undef,0.01 for 1..1500'`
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
    // End sends TERM to what the leader left behind; Drop sends none.
    assert.equal(fs.existsSync(file + '.term'), !win && mode === 'exited', mode + ' TERM');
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

// R-6l-13 End: TERM is pending before stdin reaches end of file.
async function unixStdin(ready) {
  // Blocked in a read of stdin when End runs.
  const seen = ready('seen'), blocked = ready('reading');
  const s = openPipe(`exec perl -e 'alarm 20; $|=1; my $t = 0; $SIG{TERM}=sub { $t = 1 };
    open F, ">", "${blocked}" or die; close F;
    while (1) { my $n = sysread(STDIN, my $b, 4096); next if !defined $n; last unless $n }
    open F, ">", "${seen}" or die; print F $t ? "term" : "eof"; close F; exit 7'`);
  await until(() => fs.existsSync(blocked), 'the child did not start');
  // Without end of file the child would be killed at the end of the grace.
  assert.equal(await m.finish(s), 7);
  assert.equal(fs.readFileSync(seen, 'utf8'), 'term');

  // What a short write took is still read, up to end of file, after TERM.
  const count = ready('count'), armed = ready('unread');
  const full = openPipe(`exec perl -e 'alarm 20; $|=1; my ($t, $n) = (0, 0); $SIG{TERM}=sub { $t = 1 };
    open F, ">", "${armed}" or die; close F;
    select undef,undef,undef,0.01 until $t;
    while (1) { my $got = sysread(STDIN, my $b, 65536); next if !defined $got; last unless $got; $n += $got }
    open F, ">", "${count}" or die; print F $n; close F; exit 9'`);
  await until(() => fs.existsSync(armed), 'the child did not start');
  const big = pattern(3 * 1048576);
  const taken = await m.send(full, big, 0);
  assert(taken > 0 && taken < big.length, 'first write took ' + taken);
  assert.equal(await m.finish(full), 9);
  assert.equal(Number(fs.readFileSync(count, 'utf8')), taken);
  console.log('TERM before end of file on stdin passed');
}

// R-6l-13 End on Windows: the child never reads the end of its stdin, and no
// process of the Job is left, so its folder can be removed at once.
async function windowsEnd(ready) {
  const eof = ready('eof'), up = ready('up');
  const reader = openPipe(`import os
open(${JSON.stringify(up)},'w').close()
while os.read(0, 4096): pass
open(${JSON.stringify(eof)},'w').close()`);
  await until(() => fs.existsSync(up), 'the child did not start');
  assert(await m.send(reader, pattern(1048576), 0) > 0);
  assert.equal(await m.finish(reader), 1);
  assert(!fs.existsSync(eof), 'the child read end of file');

  // Each member keeps the folder as its current one.
  const member = 'process.stdout.write(process.pid + " "); setTimeout(() => {}, 15000)';
  const members = 3;
  for (let round = 0; round < 20; round++) {
    const dir = ready('held-' + round);
    fs.mkdirSync(dir);
    const s = open(`import subprocess,time
for i in range(${members}):
    subprocess.Popen([${JSON.stringify(process.execPath)},'-e',${JSON.stringify(member)}],cwd=${JSON.stringify(dir)},close_fds=False)
time.sleep(15)`);
    let text = '';
    while (text.split(' ').length <= members) {
      const n = await read(s);
      assert(n > 0, 'read ended early: ' + n);
      const at = 1 + text.length;
      for (let i = 0; i < n; i++) text += String.fromCharCode(m.liveByte(s, at + i));
    }
    assert.equal(await m.finish(s), 1);
    fs.rmdirSync(dir);
    assert(text.trim().split(' ').every(pid => gone(Number(pid))), 'a member survived End');
  }
  console.log('End left no process of the Job passed');
}

// finish ends with a grace of 3000 ms, finishNow with none.
async function timed(s, end = m.finish) {
  const started = Date.now();
  const code = await end(s);
  return {code, ms: Date.now() - started};
}

// R-6l-13 End: the group gets TERM and keeps the grace while a member runs.
async function unixGrace(ready) {
  // Perl runs a handler between operations, so a TERM that lands just before one
  // long sleep would wait for its end: these wait in short steps.
  const idle = 'select undef,undef,undef,0.01 for 1..1500';
  // The leader exits 31; `body` runs in its descendant after that.
  const orphaned = body => perl('my $p=$$; if (fork) { exit 31 } while (getppid()==$p) { select undef,undef,undef,0.01; } ' + body);
  const touch = file => `open F, ">", "${file}" or die; print F $$; close F;`;
  const quiet = 'close STDOUT; close STDERR;';
  const pidIn = file => Number(fs.readFileSync(file, 'utf8'));
  const present = file => until(() => fs.existsSync(file) && fs.readFileSync(file, 'utf8') !== '', 'no ' + path.basename(file));

  // The leader is gone before End, with and without a read having seen that.
  for (const seen of [false, true]) {
    const trapped = ready('trapped-' + seen), term = ready('term-' + seen);
    const s = orphaned(`$SIG{TERM}=sub { ${touch(term)} exit 0 }; ${seen ? 'print "+";' : ''} ${touch(trapped)} ${idle}`);
    await present(trapped);
    if (seen) {
      assert.equal(await read(s), 1);
      assert.equal(await read(s), -3);
    }
    const end = await timed(s);
    assert.equal(end.code, 31);
    assert(fs.existsSync(term), 'the descendant did not see TERM');
    assert(end.ms < 2000, 'end outlasted the descendant: ' + end.ms);
  }
  console.log('TERM after leader exit passed');

  // The leader dies on TERM first. Its descendants hold no stream of its and
  // still finish a slow trap, one after the other.
  const marks = ['first', 'second'].map(name => ready(name)), armed = ['armed', 'armed-too'].map(name => ready(name));
  const cleanup = (i, seconds) => `${quiet} $SIG{TERM}=sub { select undef,undef,undef,${seconds}; open T, ">", "${marks[i]}" or die; close T; exit 0 }; ${touch(armed[i])} ${idle}; exit 0`;
  const slow = perl(`if (!fork) { ${cleanup(0, 0.4)} } if (!fork) { ${cleanup(1, 0.9)} } print "+"; sleep 15`);
  assert.equal(await read(slow), 1);
  await Promise.all(armed.map(present));
  const trapped = await timed(slow);
  assert.equal(trapped.code, -15);
  assert(marks.every(mark => fs.existsSync(mark)), 'a trap did not finish');
  assert(trapped.ms >= 850 && trapped.ms < 2500, 'grace of slow descendants: ' + trapped.ms);
  console.log('grace for redirected descendants passed');

  // Deaf descendants, with and without the pipes: KILL after the grace, or at once for 0.
  for (const [name, streams] of [['held', ''], ['redirected', quiet]]) {
    for (const [end, from, to] of [[m.finish, 2900, 8000], [m.finishNow, 0, 1500]]) {
      const file = ready(`deaf-${name}-${to}`);
      const deaf = orphaned(`$SIG{TERM}="IGNORE"; ${streams} ${touch(file)} sleep 15`);
      await present(file);
      const killed = await timed(deaf, end);
      assert.equal(killed.code, 31);
      assert(killed.ms >= from && killed.ms < to, `KILL of a ${name} descendant: ${killed.ms}`);
      await until(() => gone(pidIn(file)), 'the descendant survived');
    }
  }
  console.log('KILL after the grace and at once for 0 passed');

  // A member started during the grace, by one that then exits, is waited for.
  const born = ready('born'), trapping = ready('trapping');
  const late = orphaned(`$SIG{TERM}=sub { if (fork) { exit 0 } ${touch(born)} ${idle}; exit 0 }; ${touch(trapping)} ${idle}`);
  await present(trapping);
  const waited = await timed(late);
  assert.equal(waited.code, 31);
  assert(waited.ms >= 2900 && waited.ms < 8000, 'the grace of a late member: ' + waited.ms);
  await until(() => gone(pidIn(born)), 'the late member survived');
  console.log('grace for a member started during it passed');

  // A member that exited, held by a parent that left the group without
  // reaping it, neither delays end nor fails the KILL.
  const holder = ready('holder');
  const held = orphaned(`use POSIX; if (!fork) { ${idle}; exit 0 } setsid(); ${touch(holder)} ${idle}`);
  await present(holder);
  const reaped = await timed(held);
  assert.equal(reaped.code, 31);
  assert(reaped.ms < 2000, 'end waited for an exited member: ' + reaped.ms);
  process.kill(pidIn(holder), 'SIGKILL');
  console.log('unreaped member passed');

  // Nothing left to wait for: after -3 with stdout unread, after 0, after the
  // descendant behind a -3 has gone by itself, and with an escaped descendant
  // that still holds stdout.
  const unread = perl('print "x"; exit 8');
  assert.equal(await m.waitRoom(unread, flag()), -3);
  const done = open('exit 7');
  assert.equal(await read(done), 0);
  const release = ready('released'), freed = ready('freed');
  const gonePipe = orphaned(`print "+"; ${touch(freed)} until (-e "${release}") { select undef,undef,undef,0.01; }`);
  await present(freed);
  assert.equal(await read(gonePipe), 1);
  assert.equal(await read(gonePipe), -3);
  fs.writeFileSync(release, '');
  await until(() => gone(pidIn(freed)), 'the descendant did not exit');
  const out = ready('outside');
  const outside = perl(`use POSIX; my $p=$$; if (fork) { exit 33 } setsid(); while (getppid()==$p) { select undef,undef,undef,0.01; } ${touch(out)} sleep 15`);
  await present(out);
  for (const [s, code] of [[unread, 8], [done, 7], [gonePipe, 31], [outside, 33]]) {
    const end = await timed(s);
    assert.equal(end.code, code);
    assert(end.ms < 1500, 'end waited with nothing to wait for: ' + end.ms);
  }
  process.kill(pidIn(out), 'SIGKILL');
  console.log('no delay without descendants passed');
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
  await unixGrace(ready);
}

// R-7-9l. Hosts where a loop read waits on the event loop; elsewhere it uses the pool.
const loops = (win || process.platform === 'darwin' || (process.platform === 'linux' && ['x64', 'arm64'].includes(process.arch))) &&
  Number(process.versions.uv.split('.')[1]) >= 48;

// Every wait of the loop cases has a limit.
async function within(promise, reason, ms = 10000) {
  let timer;
  const limit = new Promise((_, reject) => { timer = setTimeout(() => reject(new Error('timed out: ' + reason)), ms); });
  try { return await Promise.race([promise, limit]); }
  finally { clearTimeout(timer); }
}

async function turns(count = 3) {
  for (let i = 0; i < count; i++) await new Promise(resolve => setImmediate(resolve));
}

function watch(result) {
  const seen = {done: false, result};
  result.then(() => { seen.done = true; }, () => { seen.done = true; });
  return seen;
}

// Starts a read and returns once it waits: a loop read on the event loop, with
// no blocking poll on any thread, a pool read in its blocking poll.
async function started(entry, ...args) {
  const waits = m.liveWaits();
  const pending = watch(entry(...args));
  if (loops && [m.loopNext, m.loopRoom, m.loopTake].includes(entry)) {
    await turns();
    assert.equal(m.liveWaits(), waits, 'a loop read blocked a thread');
  } else {
    await until(() => m.liveWaits() > waits, 'reader did not enter poll');
  }
  assert(!pending.done, 'the read did not wait');
  return pending;
}

const written = file => fs.existsSync(file) && fs.readFileSync(file, 'utf8').includes(' ');
const pidOf = file => Number(fs.readFileSync(file, 'utf8').trim());
// A child that records its PID and then runs the given code.
const pidChild = (file, unix, windows) => win
  ? python(`open(${JSON.stringify(file)},'w').write(str(os.getpid())+' ')\n${windows}`)
  : perl(`open F, ">", "${file}" or die; print F "$$ "; close F; ${unix}`);
// The same with stdin as a pipe: it ends at end of file.
const pidReader = (file, text) => openPipe(script(
  `open F, ">", "${file}" or die; print F "$$ "; close F; ${text ? 'print "x"; ' : ''}while (sysread(STDIN, my $b, 4096)) {} exit 0`,
  `open(${JSON.stringify(file)},'w').write(str(os.getpid())+' ')
${text ? "os.write(1,b'x')\n" : ''}while os.read(0, 4096): pass
os._exit(0)`));
const endless = () => win ? python("while True: os.write(1,b'y\\n'*2048)") : open("exec perl -e 'alarm 20; exec q(yes)'");

// count, 0, -1, -3 and -4 are the same on the loop entry and on the pool entry.
async function loopCodes(kind, next, room, ready) {
  const go = ready(kind + '-count');
  const s = sayAfter(go, 'hello');
  const pre = flag();
  pre.cancel();
  assert.equal(await within(next(s, pre), 'pre-cancelled read'), -1);
  const stop = flag();
  const cancelled = await started(next, s, stop);
  stop.cancel();
  assert.equal(await within(cancelled.result, 'cancelled read'), -1);
  const counted = await started(next, s, flag());
  fs.writeFileSync(go, '');
  assert.equal(await within(counted.result, 'resumed read'), 5);
  assert.equal(m.liveByte(s, 1), 104);
  assert.equal(m.liveByte(s, 5), 111);
  assert.equal(await within(m.finish(s), 'finish'), win ? 1 : -15);

  const exit = ready(kind + '-exit'), more = ready(kind + '-more');
  const late = win ? python(`os.write(1,b'a')
subprocess.Popen([sys.executable,'-c',${JSON.stringify('import os,time\n' + pause(more) + "os.write(1,b'late')")}],close_fds=False)
${pause(exit)}os._exit(23)`)
    : perl('if (fork) { print "a"; ' + pause(exit) + 'exit 23; } ' + pause(more) + 'print "late";');
  assert.equal(await within(next(late, flag()), 'first byte'), 1);
  const exited = await started(next, late, flag());
  fs.writeFileSync(exit, '');
  assert.equal(await within(exited.result, 'leader exit'), -3);
  const held = await started(next, late, flag());
  fs.writeFileSync(more, '');
  assert.equal(await within(held.result, 'late output'), 4);
  assert.equal(await within(next(late, flag()), 'end of output'), 0);
  assert.equal(await within(next(late, flag()), 'end of output again'), 0);
  assert.equal(await within(next(late, pre), 'pre-cancelled read at the end'), -1);
  assert.equal(await within(m.finish(late), 'finish'), 23);

  const up = ready(kind + '-reader');
  const big = pattern(3 * 1048576);
  const slow = openPipe(script(
    pause(up) + 'while (sysread(STDIN, my $b, 65536)) {} exit 0',
    `${pause(up)}while os.read(0, 65536): pass\nos._exit(0)`));
  const taken = await within(m.send(slow, big, 0), 'short write');
  assert(taken > 0 && taken < big.length, 'first write took ' + taken);
  const roomy = room(slow, flag());
  await turns();
  fs.writeFileSync(up, '');
  assert.equal(await within(roomy, 'stdin room'), -4);
  assert.equal(await within(m.hangUp(slow), 'hang up'), 0);
  assert.equal(await within(next(slow, flag()), 'reader exit'), 0);
  assert.equal(await within(m.finish(slow), 'finish'), 0);

  if (!win) {
    const drop = ready(kind + '-drop');
    const closing = openPipe("exec perl -e 'alarm 20; " + pause(drop) + "close STDIN; sleep 15'");
    let at = await within(m.send(closing, big, 0), 'short write');
    assert(at > 0 && at < big.length, 'first write took ' + at);
    let report = room(closing, flag());
    await turns();
    fs.writeFileSync(drop, '');
    // Room reported before the child closed is filled again.
    for (;;) {
      assert.equal(await within(report, 'closed stdin'), -4);
      const sent = await within(m.send(closing, big, at), 'write');
      if (sent < 0) { assert.equal(sent, -1); break; }
      at += sent;
      assert(at < big.length, 'an unread pipe took everything');
      report = room(closing, flag());
    }
    assert.equal(await within(m.send(closing, big, at), 'write again'), -1);
    const stopQuiet = flag();
    const quiet = await started(next, closing, stopQuiet);
    stopQuiet.cancel();
    assert.equal(await within(quiet.result, 'read after closed stdin'), -1);
    await within(m.finish(closing), 'finish');
  }
  console.log(kind + ' result codes passed');
}

async function loopAbort(kind, next, ready) {
  const never = ready(kind + '-never');
  const s = sayAfter(never, 'A');
  // As the stop flag an AbortSignal ends the read with -1 and keeps the state.
  assert.equal(await within(next(s, AbortSignal.abort()), 'aborted stop'), -1);
  const early = new AbortController();
  const first = next(s, early.signal);
  early.abort();
  assert.equal(await within(first, 'stop before the first tick'), -1);
  const running = new AbortController();
  const second = await started(next, s, running.signal);
  running.abort();
  assert.equal(await within(second.result, 'stop while waiting'), -1);
  // An aborted delivery signal skips the call and leaves the state alone.
  await within(assert.rejects(next(s, flag(), AbortSignal.abort()), {name:'AbortError'}), 'aborted delivery');
  assert.equal(m.liveByte(s, 0), 42);
  await within(m.finish(s), 'finish');

  // Before the first tick the call may or may not have started: it is not busy afterwards.
  const t = sayAfter(never, 'B');
  const both = new AbortController();
  const third = next(t, both.signal, both.signal);
  both.abort();
  await within(assert.rejects(third, {name:'AbortError'}), 'abort before the first tick');
  // The call releases the state once its completion callback has returned.
  await turns();
  try { assert.equal(m.liveByte(t, 0), 42); }
  catch (e) { assert.match(e.message, /state failed/); }

  // A running inout call that is cancelled leaves the state failed.
  const u = sayAfter(never, 'C');
  const linked = new AbortController();
  const fourth = await started(next, u, linked.signal, linked.signal);
  linked.abort();
  await within(assert.rejects(fourth.result, {name:'AbortError'}), 'abort while waiting');
  await turns();
  assert.throws(() => next(u, flag()), /state failed/);

  // Delivery alone does not stop a running read: it rejects once the read ends.
  const go = ready(kind + '-delivery');
  const v = sayAfter(go, 'D');
  const delivery = new AbortController();
  const fifth = await started(next, v, flag(), delivery.signal);
  delivery.abort();
  await turns();
  assert(!fifth.done, 'delivery abort did not wait for the read');
  fs.writeFileSync(go, '');
  await within(assert.rejects(fifth.result, {name:'AbortError'}), 'delivery abort');
  console.log(kind + ' abort passed');
}

async function loopConcurrency(ready) {
  // Two waits on one flag.
  const left = ready('shared-left'), never = ready('shared-never');
  const a = sayAfter(left, 'A'), b = sayAfter(never, 'B'), c = sayAfter(never, 'C');
  const token = flag();
  const first = await started(m.loopNext, a, token);
  const second = await started(m.loopNext, b, token);
  fs.writeFileSync(left, '');
  assert.equal(await within(first.result, 'first of two'), 1);
  const third = await started(m.loopNext, c, token);
  assert(!second.done);
  token.cancel();
  assert.deepEqual(await within(Promise.all([second.result, third.result]), 'shared cancel'), [-1, -1]);
  assert.equal(await within(m.loopNext(b, token), 'cancelled flag'), -1);
  await within(m.finish(b), 'finish');
  await within(m.finish(c), 'finish');
  console.log('two reads on one cancel passed');

  // More pending reads than the pool has threads.
  const all = ready('all'), one = ready('one');
  const states = Array.from({length: 65}, (_, i) => sayAfter(i < 64 ? all : one, 'x'));
  let done = 0;
  const reads = states.map(s => m.loopNext(s, flag()).then(n => { done++; return n; }));
  await turns();
  assert.equal(done, 0);
  fs.writeFileSync(one, '');
  if (loops) {
    assert.equal(await within(reads[64], 'the 65th read waited for a pool thread'), 1);
    assert.equal(done, 1);
  }
  fs.writeFileSync(all, '');
  assert.deepEqual(await within(Promise.all(reads), '65 reads'), Array(65).fill(1));
  for (const s of states) {
    assert.equal(await within(m.loopNext(s, flag()), 'end of output'), 0);
    assert.equal(await within(m.finish(s), 'finish'), 0);
  }
  console.log('65 pending reads passed');

  if (loops) {
    // With every pool thread held, a loop read still completes.
    const s = open(say('z'));
    m.gateArm();
    const jobs = Array.from({length: 64}, () => m.holdPool());
    try {
      m.gateWaitStarted(64);
      const waits = m.liveWaits();
      assert.equal(await within(m.loopNext(s, flag()), 'a loop read used the pool'), 1);
      assert.equal(m.liveWaits(), waits);
    } finally { m.gateRelease(); }
    await within(Promise.all(jobs), 'held jobs');
    assert.equal(await within(m.loopNext(s, flag()), 'end of output'), 0);
    assert.equal(await within(m.finish(s), 'finish'), 0);
    console.log('loop read beside a full pool passed');
  }
}

// Output that is always ready must not starve a timer, within one call or across calls.
async function loopFairness() {
  for (const inside of [true, false]) {
    // Each step is printed as it ends, so that a failure or a hang says where the time went.
    const from = Date.now();
    const mark = what => console.log('flood inside=' + inside + ': ' + what + ' at ' + (Date.now() - from) + ' ms');
    const s = endless();
    mark('spawned');
    assert(await within(m.loopTake(s, flag()), 'first output') > 0);
    mark('first output');
    const stop = flag();
    let ticks = 0, reads = 0, timer;
    // Reads delivered to JS between two turns of the loop, which no load on the
    // machine changes: a read that is taken up from inside the last one keeps
    // every timer waiting.
    let inTurn = 0, most = 0, turn;
    const turned = () => { most = Math.max(most, inTurn); inTurn = 0; turn = setImmediate(turned); };
    turn = setImmediate(turned);
    const ticked = new Promise(resolve => { timer = setInterval(() => { mark('tick'); if (++ticks === 5) resolve(); }, 5); });
    const again = async () => {
      for (;;) {
        const n = await m.loopTake(s, stop);
        if (n <= 0) return n;
        reads++;
        inTurn++;
      }
    };
    const flood = watch(inside ? m.loopFlood(s, stop) : again());
    try { await within(ticked, 'the interval did not tick during the flood'); }
    finally {
      clearInterval(timer);
      clearImmediate(turn);
      most = Math.max(most, inTurn);
      mark(ticks + ' ticks, ' + reads + ' reads from JS, at most ' + most + ' in one turn');
    }
    assert(most <= 64, 'reads in one turn of the loop: ' + most);
    assert(!flood.done, 'the flood ended by itself');
    stop.cancel();
    assert.equal(await within(flood.result, 'cancel during a flood'), -1);
    mark('cancelled');
    await within(m.finish(s), 'finish');
    mark('finished');
  }
  console.log('flood keeps timers running and is cancelled');
}

async function loopReentry(ready) {
  const go = ready('busy');
  const s = sayAfter(go, 'hello');
  const pending = m.loopNext(s, flag());
  const others = [() => m.loopNext(s, flag()), () => m.parallelNext(s, flag()), () => m.next(s, flag()),
    () => m.liveByte(s, 1), () => m.finish(s)];
  for (const other of others) assert.throws(other, /state busy/);
  await turns();
  for (const other of others) assert.throws(other, /state busy/);
  const stop = flag();
  let inner;
  const chained = pending.then(n => {
    assert.equal(n, 5);
    inner = watch(m.loopNext(s, stop));
    assert.throws(() => m.loopNext(s, flag()), /state busy/);
  });
  fs.writeFileSync(go, '');
  await within(chained, 're-entry from then');
  await turns();
  assert(!inner.done);
  stop.cancel();
  assert.equal(await within(inner.result, 'read started from then'), -1);
  await within(m.finish(s), 'finish');

  const busy = endless();
  const token = flag();
  const chain = left => m.loopTake(busy, token).then(n => {
    assert(n > 0, 'chained read: ' + n);
    return left ? chain(left - 1) : n;
  });
  assert(await within(chain(200), 'chain of reads') > 0);
  await within(m.finish(busy), 'finish');
  console.log('state busy and re-entry passed');
}

// Descriptor numbers come back from one child to the next.
async function loopCycles() {
  const token = flag();
  const cycle = async i => {
    const s = i % 2 ? open(say('x'))
      : win ? python("time.sleep(0.002)\nos.write(1,b'x')") : perl('select undef,undef,undef,0.002; print "x"');
    assert.equal(await within(m.loopNext(s, token), 'cycle ' + i), 1);
    assert.equal(m.liveByte(s, 1), 120);
    assert.equal(await within(m.loopNext(s, token), 'cycle end ' + i), 0);
    assert.equal(await within(m.finish(s), 'cycle finish ' + i), 0);
  };
  const descriptors = () => win ? 0 : fs.readdirSync('/dev/fd').length;
  for (let i = 0; i < 4; i++) await cycle(i);
  await turns();
  const before = descriptors();
  for (let i = 0; i < 200; i++) await cycle(i);
  await until(() => { global.gc(); return descriptors() <= before + 4; }, 'descriptors leaked');
  console.log('sequential spawn, read and end cycles passed');
}

async function loopCollected(ready) {
  const file = ready('collected'), go = ready('collected-go');
  let s = pidChild(file, pause(go) + 'print "x"; sleep 15', `${pause(go)}os.write(1,b'x')\ntime.sleep(15)`);
  await until(() => written(file), 'missing PID');
  const pid = pidOf(file);
  const pending = await started(m.loopNext, s, flag());
  s = null;
  for (let i = 0; i < 5; i++) { global.gc(); await turns(); }
  assert(!gone(pid), 'a pending read lost its child');
  fs.writeFileSync(go, '');
  assert.equal(await within(pending.result, 'read of a collected state'), 1);
  await until(() => { global.gc(); return gone(pid); }, 'a collected state leaked its child');
  console.log('collection during a pending read passed');
}

// A process the loop has read is then read on the pool, through the same pipe.
async function adoptedPoolRead(ready) {
  const go = ready('adopted');
  const s = sayAfter(go, 'hello');
  const stop = flag();
  const first = await started(m.loopNext, s, stop);
  stop.cancel();
  assert.equal(await within(first.result, 'cancelled loop read'), -1);
  const halt = flag();
  const cancelled = await started(m.next, s, halt);
  halt.cancel();
  assert.equal(await within(cancelled.result, 'cancelled pool read'), -1);
  const pooled = await started(m.next, s, flag());
  fs.writeFileSync(go, '');
  assert.equal(await within(pooled.result, 'pool read after a loop read'), 5);
  assert.equal(m.liveByte(s, 1), 104);
  await within(m.finish(s), 'finish');
  console.log('pool read after a loop read passed');
}

// Each call may bring another cancel: what the loop keeps for the process
// follows it, and keeps no descriptor of an old one.
async function loopCancels(ready) {
  const go = ready('cancels');
  const s = sayAfter(go, 'hello');
  const descriptors = () => win ? 0 : fs.readdirSync('/dev/fd').length;
  let before;
  for (let i = 0; i < 60; i++) {
    const stop = flag();
    const pending = await started(m.loopNext, s, stop);
    stop.cancel();
    assert.equal(await within(pending.result, 'cancel ' + i), -1);
    if (i === 3) before = descriptors();
  }
  await until(() => { global.gc(); return descriptors() <= before + 4; }, 'cancel descriptors leaked');
  const first = flag();
  const last = await started(m.loopNext, s, first);
  fs.writeFileSync(go, '');
  assert.equal(await within(last.result, 'read after cancels'), 5);
  // The cancel of an earlier call no longer reaches the read that waits now.
  const second = flag();
  const next = await started(m.loopNext, s, second);
  let settled = false;
  next.result.then(() => { settled = true; });
  first.cancel();
  await delay(50);
  assert(!settled, 'the cancel of an earlier call ended a later read');
  second.cancel();
  assert.equal(await within(next.result, 'cancel of the waiting read'), -1);
  await within(m.finish(s), 'finish');
  console.log('one process under many cancels passed');
}

// A worker that is terminated, or exits, runs its environment cleanup. The
// children sleep past every limit here, so only that cleanup can end them.
async function loopWorkers(ready) {
  for (const how of ['terminate', 'exit']) {
    for (const when of ['before', 'waiting', 'then']) {
      const files = [0, 1].map(i => ready(`${how}-${when}-${i}`));
      const worker = new Worker(__filename, {workerData: {addon, mode: 'loop-teardown', how, when, files}});
      const exit = new Promise((resolve, reject) => worker.once('exit', resolve).once('error', reject));
      if (how === 'terminate') {
        await within(new Promise((resolve, reject) => worker.once('message', resolve).once('error', reject)),
          `worker ${when} did not start`);
        await within(worker.terminate(), `terminate ${when}`);
      }
      await within(exit, `worker ${how} ${when}`);
      assert(files.every(written), 'missing PIDs');
      const pids = files.map(pidOf);
      await until(() => pids.every(gone), `worker ${how} ${when} leaked a process`);
      console.log(`worker ${how} ${when} cleanup passed`);
    }
  }
}

async function loopWorker() {
  const {how, when, files} = workerData;
  const token = flag();
  const states = files.map(file => pidChild(file, (when === 'then' ? 'print "x"; ' : '') + 'sleep 15',
    `${when === 'then' ? "os.write(1,b'x')\n" : ''}time.sleep(15)`));
  await until(() => files.every(written), 'missing PIDs');
  setInterval(() => {}, 1000);
  const read = () => states.map(s => m.loopNext(s, token));
  const leave = () => {
    if (how === 'exit') process.exit(0);
    parentPort.postMessage(when);
    // No turn of the loop happens before termination.
    for (;;) {}
  };
  if (when === 'then') {
    await Promise.all(read());
    read();
  } else {
    read();
    if (when === 'waiting') await turns();
  }
  leave();
}

// process.exit of the main thread runs no environment cleanup, so these
// children end by the end of file on their stdin.
async function loopExit(when, files) {
  const token = flag();
  const states = files.map(file => pidReader(file, when === 'then' || when === 'idle'));
  await until(() => files.every(written), 'missing PIDs');
  const read = () => states.map(s => m.loopNext(s, token));
  if (when === 'idle') {
    // What the loop keeps between reads does not keep the process running.
    await within(Promise.all(read()), 'first reads');
    process.exitCode = 7;
    return;
  }
  if (when === 'then') {
    await within(Promise.all(read()), 'first reads');
    read();
  } else {
    read();
    if (when === 'waiting') await turns();
  }
  process.exit(7);
}

async function loopProcessExit(ready) {
  for (const when of ['before', 'waiting', 'then', 'idle']) {
    const files = [0, 1].map(i => ready(`process-${when}-${i}`));
    const ended = spawnSync(process.execPath, [__filename, addon, 'loop-exit', when, ...files],
      {stdio: 'inherit', timeout: 10000});
    assert.equal(ended.status, 7, `process.exit ${when}: ${ended.status} ${ended.signal}`);
    const pids = files.map(pidOf);
    await until(() => pids.every(gone), `process.exit ${when} left a process`);
    console.log(`process.exit ${when} passed`);
  }
}

async function loopRun(dir) {
  const ready = name => path.join(dir, name);
  for (const [kind, next, room] of [['loop', m.loopNext, m.loopRoom], ['parallel', m.parallelNext, m.parallelRoom]]) {
    await loopCodes(kind, next, room, ready);
    await loopAbort(kind, next, ready);
  }
  await loopConcurrency(ready);
  await loopFairness();
  await loopReentry(ready);
  await loopCycles();
  await loopCollected(ready);
  await adoptedPoolRead(ready);
  await loopCancels(ready);
  await loopWorkers(ready);
  await loopProcessExit(ready);
}

if (!isMainThread && workerData.mode === 'loop-teardown') {
  loopWorker();
} else if (!isMainThread) {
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
} else if (process.argv[3] === 'loop-exit') {
  loopExit(process.argv[4], process.argv.slice(5)).catch(e => { console.error(e); process.exit(1); });
} else {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'pruv-live-'));
  (process.argv[3] === 'loop' ? loopRun : run)(dir).catch(e => { console.error(e); process.exitCode = 1; })
    .finally(() => fs.rmSync(dir, {recursive:true, force:true}));
}
