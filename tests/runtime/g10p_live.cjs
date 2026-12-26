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
