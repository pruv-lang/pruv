// R-7-9i and R-7-9j. A single libuv worker must remain available throughout this test.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const { Worker, workerData, isMainThread } = require('node:worker_threads');
const { getEventListeners } = require('node:events');
const { setTimeout: delay } = require('node:timers/promises');
const addon = isMainThread ? process.argv[2] : workerData.addon;
const m = require(addon);
const flag = () => new m.PruvCancel();
const count = () => m.gateCounts()[0];
const clean = signal => assert.equal(getEventListeners(signal, 'abort').length, 0);
// Windows Node needs SystemRoot to initialize before evaluating the script. A worker's
// process.env is a plain copy with case-sensitive keys, so match the name case-insensitively.
const systemRoot = process.platform === 'win32'
  ? Object.entries(process.env).find(([k]) => k.toUpperCase() === 'SYSTEMROOT')?.[1] : '';
if (process.platform === 'win32') assert(systemRoot, 'missing SystemRoot for Node');
const run = (script, stop = flag(), data = Buffer.alloc(0), cap = 2 << 20, tail = false,
             timeout = 10000, grace = 2000, kill = 100, mode = Buffer.from('-e')) =>
  m.execute(stop, process.execPath, mode, Buffer.from(script), data, cap, tail, timeout, grace, kill, false, systemRoot);

async function ready(file) {
  const until = Date.now() + 5000;
  while (Date.now() < until) {
    if (fs.existsSync(file) && Number(fs.readFileSync(file)) > 1) return;
    await delay(5);
  }
  assert.fail('missing child PID in '+file);
}
function child(file, ignore) {
  return `const fs=require("fs"); process.on("SIGTERM", () => {
    ${ignore ? '' : 'fs.writeFileSync(' + JSON.stringify(file + '.term') + ',"");process.exit(0);'}
  }); fs.writeFileSync(${JSON.stringify(file)},String(process.pid)); setInterval(()=>{},1000);`;
}
async function jobs() {
  for (const n of [2, 8]) {
    const before = count();
    m.gateArm();
    const pending = Array.from({length:n}, (_, i) => n === 2
      ? m.parallelJob(flag(), i) : m.keyedJob(flag(), String(i), i));
    try {
      m.gateWaitStarted(before + n);
      await Promise.all([fs.promises.stat(__filename), fs.promises.readFile(__filename)]);
    } finally { m.gateRelease(); }
    assert.deepEqual(await Promise.all(pending), Array.from({length:n}, (_,i) => i));
  }
  const before = count();
  m.gateArm();
  const a = m.keyedJob(flag(), 'A', 1);
  m.gateWaitStarted(before + 1);
  const delivery = new AbortController();
  const skipped = m.nextJob(flag(), 'A', 2, delivery.signal);
  const last = m.nextJob(flag(), 'A', 3);
  const settled = [];
  a.then(() => settled.push(1));
  last.then(() => settled.push(3));
  try {
    delivery.abort();
    await assert.rejects(skipped, {name:'AbortError'});
    clean(delivery.signal);
    assert.equal(await m.nextJob(flag(), 'B', 99), 99);
    assert.equal(count(), before + 1);
    assert.deepEqual(settled, []);
  } finally { m.gateRelease(); }
  await Promise.all([a,last]);
  assert.deepEqual(settled,[1,3]);
  assert.equal(count(),before+2);
  const bad = m.keyedJob(flag(), 'A', -1);
  const after = m.nextJob(flag(), 'A', 4);
  await assert.rejects(bad, {code:'InvalidArg'});
  assert.equal(await after,4);
  await assert.rejects(m.keyedJob(flag(), 'A', 5, delivery.signal), {name:'AbortError'});
  clean(delivery.signal);
  await Promise.all(Array.from({length:1000}, (_,i)=>m.numericJob(i)));
  assert.equal(m.laneCount(),0);
}
async function processes(dir) {
  const pre = new AbortController();
  pre.abort();
  const stopped = await run('process.exit(7)', pre.signal);
  assert.equal(stopped.spawned,false);
  assert.equal(stopped.cancelled,true);
  clean(pre.signal);
  const size = 1 << 20;
  const source = `const fs=require('fs');
    if(process.env.PRUV_EXEC_MODE!=='child'||process.env.PRUV_PARENT_ONLY) process.exit(9);
    const b=Buffer.alloc(${size},65);
    fs.writeFileSync(1,b);
    fs.writeFileSync(2,'0123456789');
    const data=fs.readFileSync(0);
    if(!data.equals(Buffer.concat([b,Buffer.from('\\nend\\n')]))) process.exit(8);
    fs.writeFileSync(1,'Z');process.exit(3);`;
  process.env.PRUV_PARENT_ONLY = '1';
  for (const tail of [false,true]) {
    const r = await run(source,flag(),Buffer.alloc(size,65),2*size,tail);
    assert.equal(r.error,0);
    assert.equal(r.code,3);
    assert.equal(r.outLen,size+1);
    assert.equal(r.first,65);
    assert.equal(r.last,90);
    assert.equal(r.errTotal,10);
    assert.equal(r.kept,5);
    assert.equal(r.diagnostic,tail ? 54 : 48);
  }
  const broken = await run('process.exit(0)',flag(),Buffer.alloc(size));
  assert.equal(broken.error,0);
  assert.equal(broken.code,0);
  process.env.PRUV_EXEC_MODE = 'parent';
  const chunks = await m.execute(flag(),process.execPath,Buffer.from('-e'),Buffer.from(`
    const fs=require('fs');
    if(process.env.PRUV_EXEC_MODE!=='child'||process.env.PRUV_PARENT_ONLY!=='1') process.exit(9);
    if(fs.readFileSync(0,'utf8')!=='A'.repeat(70)) process.exit(8);
    fs.writeFileSync(2,'0123');
    setTimeout(()=>fs.writeFileSync(2,'45'),50);`),Buffer.from('A'),10,true,10000,2000,100,true,systemRoot);
  assert.equal(chunks.code,0);
  assert.equal(chunks.errTotal,6);
  assert.equal(chunks.diagnostic,50);
  const exact = await run('process.stdout.write("xy")',flag(),Buffer.alloc(0),2);
  assert.equal(exact.overflow,false);
  assert.equal(exact.outLen,2);
  const empty = await run('process.stdout.write("X")',flag(),Buffer.alloc(0),0);
  assert.equal(empty.overflow,true);
  assert.equal(empty.outLen,0);
  const full = await run('process.stdout.write("abc");setInterval(()=>{},1000)',flag(),Buffer.alloc(0),2);
  assert.equal(full.overflow,true);
  assert.equal(full.outLen,2);
  assert.equal((await run('setInterval(()=>{},1000)',flag(),Buffer.alloc(0),10,false,100)).timedOut,true);
  const invalid = await run('',flag(),Buffer.alloc(0),10,false,5000,100,100,Buffer.from([255]));
  assert.equal(invalid.error,process.platform==='win32' ? 1 : 0);
  const nul = await run('',flag(),Buffer.alloc(0),10,false,5000,100,100,Buffer.from([0]));
  assert.equal(nul.error,1);
  assert.equal(nul.spawned,false);
  // Keep the Windows leaf outside libuv's kill-on-close Job, as in check.cjs.
  // The outer Pruv Job still owns it after the leader exits.
  const start = Date.now();
  const held = await run(`require('child_process').spawn(process.execPath,['-e','setTimeout(()=>{},4000)'],
    {stdio:['ignore','inherit','inherit'],windowsHide:true,detached:process.platform==='win32'}).unref();process.exit(6)`);
  assert.equal(held.code,6);
  const elapsed = Date.now()-start;
  assert.ok(elapsed>=1900 && elapsed<3900, 'grace elapsed: '+elapsed+'ms');
  for (const ignore of [false,true]) {
    const file = path.join(dir, 'child'+ignore);
    const stop = new AbortController();
    const pending = run(child(file,ignore),stop.signal);
    await ready(file);
    const begin = Date.now();
    stop.abort();
    const r = await pending;
    assert.equal(r.cancelled,true);
    assert.ok(Date.now()-begin<500);
    clean(stop.signal);
    if(process.platform!=='win32') assert.equal(fs.existsSync(file+'.term'),!ignore);
    assert.throws(()=>process.kill(Number(fs.readFileSync(file)),0),{code:'ESRCH'});
  }
  if (process.platform === 'win32') {
    const pid = path.join(dir,'descendant');
    const stop = new AbortController();
    const pending = run(`const p=require('child_process').spawn(process.execPath,
      ['-e','setInterval(()=>{},1000)'],{stdio:'ignore',windowsHide:true,detached:true});
      require('fs').writeFileSync(${JSON.stringify(pid)},String(p.pid));`,stop.signal);
    await ready(pid);
    stop.abort();
    assert.equal((await pending).cancelled,true);
    clean(stop.signal);
    // TerminateJobObject can return before the last descendant disappears.
    const leaf = Number(fs.readFileSync(pid));
    const until = Date.now()+2000;
    while (Date.now()<until) {
      try { process.kill(leaf,0); }
      catch (e) { if (e.code==='ESRCH') break; throw e; }
      await delay(5);
    }
    assert.throws(()=>process.kill(leaf,0),{code:'ESRCH'});
  }
  const file = path.join(dir,'worker');
  const worker = new Worker(__filename,{workerData:{file,addon}});
  await ready(file);
  await worker.terminate();
  assert.equal(fs.existsSync(file+'.queued'),false);
  assert.throws(()=>process.kill(Number(fs.readFileSync(file)),0),{code:'ESRCH'});
}
// The default single-flight queue at environment teardown. A head that waits on a child is
// stopped. A head that finishes while another entry's libuv call still holds teardown
// does not start the queued call.
async function teardown(dir) {
  for (const drain of [false, true]) {
    const file = path.join(dir, 'single' + drain);
    const worker = new Worker(__filename, {workerData:{file, addon, drain}});
    await ready(file);
    if (drain) await ready(file + '.plain');
    const exited = worker.terminate();
    if (drain) {
      fs.writeFileSync(file + '.go', '');
      await gone(Number(fs.readFileSync(file)));
      await delay(500);
      assert.equal(fs.existsSync(file + '.queued'), false);
      fs.writeFileSync(file + '.release', '');
    }
    await exited;
    await gone(Number(fs.readFileSync(file)));
    assert.equal(fs.existsSync(file + '.queued'), false);
    assert.equal(fs.existsSync(file + '.plain.queued'), false);
  }
}
async function gone(pid) {
  const until = Date.now() + 5000;
  while (Date.now() < until) {
    try { process.kill(pid, 0); } catch (e) { if (e.code === 'ESRCH') return; throw e; }
    await delay(5);
  }
  assert.fail('child still runs: ' + pid);
}
function waits(file, release) {
  // The last timer keeps a failed run from leaving the child behind.
  return `const fs=require("fs"); fs.writeFileSync(${JSON.stringify(file)},String(process.pid));
    setInterval(()=>{if(fs.existsSync(${JSON.stringify(release)}))process.exit(0);},5);
    setTimeout(()=>process.exit(1),90000);`;
}
function single({file, drain}) {
  const job = f => m.singleJob(flag(), process.execPath, Buffer.from('-e'),
    Buffer.from(waits(f, file + '.go')), systemRoot);
  if (drain) {
    const plain = f => m.singlePlain(process.execPath, ['-e', waits(f, file + '.release')]);
    plain(file + '.plain');
    plain(file + '.plain.queued');
  }
  job(file);
  job(file + '.queued');
}
async function tails(dir) {
  const capture = (script, head, tail, raw=false, stop=flag(), timeout=10000, grace=2000) =>
    m.executeTail(stop, process.execPath, Buffer.from('-e'), Buffer.from(script),
                  raw, head, tail, timeout, grace, 2000);
  const pre = new AbortController();
  pre.abort();
  const skipped = await capture('process.exit(7)', 1, 1, false, pre.signal);
  assert.equal(skipped.cancelled, true);
  assert.equal(skipped.spawned, false);
  assert.equal(skipped.outTotal, 0);
  assert.equal(skipped.outLen, 0);
  assert.deepEqual(Buffer.from(skipped.output), Buffer.from('*'));
  const invalid = await capture(Buffer.from([0]), 2, 2, true);
  assert.equal(invalid.error, 1);
  assert.equal(invalid.spawned, false);
  assert.equal(invalid.outTotal, 0);
  assert.equal(invalid.outLen, 0);
  for (const [data, head, tail] of [['abc',3,2], ['abcde',3,2], ['abcdef',3,2],
                                    ['abcdef',3,0], ['abcdef',0,2], ['abcdef',0,0]]) {
    const r = await capture('process.stdout.write('+JSON.stringify(data)+')', head, tail);
    assert.equal(r.error, 0);
    assert.equal(r.code, 0);
    assert.equal(r.outTotal, data.length);
    assert.equal(r.outLen, Math.min(data.length, head+tail));
    assert.equal(r.overflow, data.length > head+tail);
    assert.equal(Buffer.from(r.output).toString(), '*'+data.slice(0,head)+data.slice(Math.max(head,data.length-tail)));
  }
  const large = await capture(`const fs=require('fs');
    fs.writeFileSync(1,Buffer.from(Array.from({length:200000}, (_,i)=>i%251)));
    fs.writeFileSync(2,'0123456789');
    fs.writeFileSync(1,'\\nEND'); process.exit(3);`, 65536, 8192);
  const data = Buffer.from(Array.from({length:200000}, (_,i)=>i%251));
  assert.equal(large.error, 0);
  assert.equal(large.exited, true);
  assert.equal(large.code, 3);
  assert.equal(large.overflow, true);
  assert.equal(large.outTotal, 200004);
  assert.equal(large.outLen, 73728);
  assert.deepEqual(Buffer.from(large.output), Buffer.concat([
    Buffer.from('*'), data.subarray(0,65536), data.subarray(-8188), Buffer.from('\nEND')]));
  // Reads are smaller than this tail, so they cross the end of the ring.
  const wrapped = await capture(`require('fs').writeFileSync(1,
    Buffer.from(Array.from({length:200000}, (_,i)=>i%251)))`, 1000, 70001);
  assert.equal(wrapped.outTotal, 200000);
  assert.deepEqual(Buffer.from(wrapped.output), Buffer.concat([
    Buffer.from('*'), data.subarray(0,1000), data.subarray(-70001)]));
  assert.equal(large.errTotal, 10);
  assert.equal(Buffer.from(large.diagnostic).toString(), '+6789');
  // Zero grace ends with the leader: all of its output, and nothing a descendant writes afterwards.
  // The descendant leaves libuv's Job on Windows and stays in the group elsewhere.
  const late = `const p=require('child_process').spawn(process.execPath,
    ['-e','setTimeout(()=>process.stdout.write("late"),8000)'],
    {stdio:['ignore','inherit','inherit'],windowsHide:true,detached:process.platform==='win32'});
    p.unref();require('fs').writeFileSync(1,p.pid+':'+'x'.repeat(200000)+'END');process.exit(6)`;
  let started = Date.now();
  const ended = await capture(late, 65536, 8192, false, flag(), 10000, 0);
  assert.ok(Date.now()-started < 6000, 'zero grace waited for a descendant');
  assert.deepEqual([ended.error, ended.code, ended.timedOut], [0, 6, false]);
  assert.equal(Buffer.from(ended.output).subarray(-4).toString(), 'xEND');
  const leaf = Number(Buffer.from(ended.output).subarray(1, 20).toString().split(':')[0]);
  assert(leaf > 1);
  assert.equal(ended.outTotal, String(leaf).length + 200004);
  for (let i=0; i<200; ++i) {
    try { process.kill(leaf,0); } catch (e) { if (e.code==='ESRCH') break; throw e; }
    await delay(10);
  }
  assert.throws(()=>process.kill(leaf,0),{code:'ESRCH'}, 'the descendant outlived the leader');
  // A leader that exits at once can leave all of its output unread.
  for (let i=0; i<10; ++i) {
    const quick = await run(`require('fs').writeFileSync(1,'x'.repeat(8000)+'D');process.exit(0)`,
                            flag(), Buffer.alloc(0), 2 << 20, false, 10000, 0);
    assert.deepEqual([quick.error, quick.code, quick.timedOut, quick.outLen, quick.last],
                     [0, 0, false, 8001, 'D'.charCodeAt(0)]);
  }
  if (process.platform !== 'win32') {
    // proc_exec leaves descendants running. One that never stops writing is cut at the deadline,
    // unless the pipe happens to empty first; a call that reaches the deadline must say so.
    const noisy = `require('child_process').spawn(process.execPath,['-e',
      'const b=Buffer.alloc(65536);for(;;){try{require("fs").writeSync(2,b)}catch(e){if(e.code!=="EAGAIN")process.exit()}}'],
      {stdio:['ignore','ignore','inherit']}).unref();setTimeout(()=>process.exit(0),300)`;
    started = Date.now();
    const cut = await run(noisy, flag(), Buffer.alloc(0), 2 << 20, false, 4000, 0);
    assert.deepEqual([cut.error, cut.code], [0, 0]);
    assert.ok(cut.timedOut || Date.now()-started < 4000, 'a truncated drain did not report the deadline');
  }
  if (process.platform === 'win32') {
    started = Date.now();
    const shell = await m.executeTail(flag(), 'cmd.exe', Buffer.alloc(0),
      Buffer.from('"start /b ping -n 30 127.0.0.1 & echo done"'), true, 4096, 0, 20000, 0, 100);
    assert.ok(Date.now()-started < 10000, 'zero grace waited for a background program');
    assert.deepEqual([shell.error, shell.code, shell.timedOut], [0, 0, false]);
    assert.ok(Buffer.from(shell.output).toString().includes('done'));
    assert.equal((await capture(Buffer.from([255]), 2, 2, true)).error, 1);
    for (const value of ['hello', '"a b"']) {
      const r = await m.executeTail(flag(), 'cmd.exe', Buffer.alloc(0),
        Buffer.from('"echo '+value+'"'), true, 64, 8, 10000, 2000, 100);
      assert.equal(r.error, 0);
      assert.equal(r.code, 0);
      assert.equal(Buffer.from(r.output).toString(), '*'+value+'\r\n');
    }
    return;
  }
  const script = 'process.stdout.write("a b")';
  assert.deepEqual(await capture(script,2,2,true), await capture(script,2,2));
  const cancelFile = path.join(dir, 'tail-cancel');
  const cancel = new AbortController();
  const running = capture(child(cancelFile, false), 1, 1, false, cancel.signal);
  await ready(cancelFile);
  cancel.abort();
  const interrupted = await running;
  assert.equal(interrupted.cancelled, true);
  assert.equal(interrupted.timedOut, false);
  assert.equal(interrupted.error, 0);
  assert.equal(fs.existsSync(cancelFile+'.term'), true);
  const file = path.join(dir, 'tail-term');
  const stop = new AbortController();
  const pending = capture(`const fs=require('fs');
    process.on('SIGTERM',()=>{fs.writeFileSync(1,'abcdef');fs.writeFileSync(2,'error');
      fs.writeFileSync(${JSON.stringify(file)},String(process.pid));setTimeout(()=>process.exit(3),300);});
    setInterval(()=>{},1000);`, 2, 2, false, stop.signal, 1000);
  await ready(file);
  stop.abort();
  const term = await pending;
  assert.equal(term.timedOut, true);
  assert.equal(term.cancelled, true);
  assert.equal(term.code, 3);
  assert.equal(term.error, 0);
  assert.equal(Buffer.from(term.output).toString(), '*abef');
  assert.equal(Buffer.from(term.diagnostic).toString(), '+rror');
  const deafFile = path.join(dir, 'tail-deaf');
  const deaf = new AbortController();
  const endless = capture(`const fs=require('fs'); process.on('SIGTERM',()=>{});
    fs.writeFileSync(${JSON.stringify(deafFile)},String(process.pid));
    for(;;) fs.writeSync(1,'x'.repeat(4096));`, 2, 2, false, deaf.signal, 20000);
  await ready(deafFile);
  deaf.abort();
  const killed = await endless;
  assert.equal(killed.cancelled, true);
  assert.equal(killed.timedOut, false);
  assert.equal(killed.code, -9);
  assert.equal(killed.error, 0);
  // A session leader cannot leave its group.
  const kept = await m.executeTail(flag(), 'perl', Buffer.from('-e'),
    Buffer.from('$SIG{TERM}="IGNORE"; setpgrp(0,getpgrp(getppid())) and die; $|=1; print "kept"; sleep 20'),
    false, 8, 0, 2000, 100, 100);
  assert.equal(kept.timedOut, true);
  assert.equal(kept.code, -9);
  assert.equal(kept.error, 0);
  assert.equal(Buffer.from(kept.output).toString(), '*kept');
  const held = await capture(`const p=require('child_process').spawn(process.execPath,
    ['-e','setTimeout(()=>{},10000)'],{stdio:['ignore','inherit','inherit']});
    require('fs').writeFileSync(1,String(p.pid));p.unref();process.exit(6);`, 32, 0, false, flag(), 5000, 200);
  assert.equal(held.code, 6);
  assert.equal(held.error, 0);
  const pid = Number(Buffer.from(held.output).subarray(1).toString());
  assert(pid > 1);
  for (let i=0; i<100; ++i) {
    try { process.kill(pid,0); } catch (e) { if (e.code==='ESRCH') break; throw e; }
    await delay(10);
  }
  assert.throws(()=>process.kill(pid,0),{code:'ESRCH'});
}
async function main() {
  const dir=fs.mkdtempSync(path.join(os.tmpdir(),'pruv-lanes-'));
  try { await jobs(); await processes(dir); await teardown(dir); await tails(dir); }
  finally { fs.rmSync(dir,{force:true,recursive:true}); }
  // The executor alone must keep this last request alive until settlement.
  process.exitCode=1;
  m.numericJob(5).then(n=>{assert.equal(n,5);process.exitCode=0;});
}
if (isMainThread) main().catch(e=>{console.error(e);process.exitCode=1;});
else if ('drain' in workerData) single(workerData);
else {
  run(child(workerData.file,false));
  run(child(workerData.file+'.queued',false));
}
