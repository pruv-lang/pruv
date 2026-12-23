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
async function main() {
  const dir=fs.mkdtempSync(path.join(os.tmpdir(),'pruv-lanes-'));
  try { await jobs(); await processes(dir); }
  finally { fs.rmSync(dir,{force:true,recursive:true}); }
  // The executor alone must keep this last request alive until settlement.
  process.exitCode=1;
  m.numericJob(5).then(n=>{assert.equal(n,5);process.exitCode=0;});
}
if (isMainThread) main().catch(e=>{console.error(e);process.exitCode=1;});
else {
  run(child(workerData.file,false));
  run(child(workerData.file+'.queued',false));
}
