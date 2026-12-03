// LMAP-G output judge. Usage: node judge.mjs <lair copy dir> <cases.json> <lists.json> -> one expected line per case.
// keymap.ts runs as written (Node strips the types; `export { KEYS }` is appended so run.py can list every key).
// quit-wait.ts runs as written too: its two import lines become stubs over a scripted world (instance.json reads,
// the result file, process.kill, Date.now, setInterval), and the real `waitForQuit` is driven one tick at a time.
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [lair, casesPath, listsPath] = process.argv.slice(2);
const src = f => readFileSync(join(lair, f), 'utf8');
const load = ts => import('data:text/javascript,' + encodeURIComponent(stripTypeScriptTypes(ts)));

const keymap = await load(src('src/desktop/secure-desktop/keymap.ts') + '\nexport { KEYS };\n');

// ---------------------------------------------------------------- the scripted world for quit-wait.ts
const world = { now: 0, instance: null, result: null, gone: false, instanceReads: 0, tick: null };
const enoent = () => Object.assign(new Error('ENOENT'), { code: 'ENOENT' });
globalThis.__quitFs = {
  readFileSync(path) {
    const p = String(path);
    if (p.endsWith('instance.json')) {
      // first read of a tick is `record`, the second (recordStillChanged) is `recheck`
      const r = world.tick === null ? world.instance : (world.instanceReads++ === 0 ? world.tick.record : world.tick.recheck);
      return fileOf(r);
    }
    if (p.endsWith('.json')) return fileOf(world.result);
    throw new Error(`unexpected read ${p}`);
  },
  rmSync() {}, mkdirSync() {}, readdirSync() { return []; }, renameSync() {}, statSync() { throw enoent(); }, writeFileSync() {},
};
// A file is {t:'missing'} | {t:'eacces'} | {t:'text', v} (raw file text).
function fileOf(f) {
  if (f.t === 'missing') throw enoent();
  if (f.t === 'eacces') throw Object.assign(new Error('EACCES'), { code: 'EACCES' });
  return f.v;
}
const quitSrc = src('src/desktop/quit-wait.ts')
  .replace(/^import \{([^}]*)\} from 'node:fs';$/m, 'const {$1} = globalThis.__quitFs;')
  .replace(/^import \{ join \} from 'node:path';$/m, "const join = (...p) => p.join('/');");
if (!quitSrc.includes('globalThis.__quitFs') || quitSrc.includes("from 'node:")) throw new Error('import cut failed');
const quit = await load(quitSrc);

Date.now = () => world.now;
let callback = null;
globalThis.setInterval = f => { callback = f; return 1; };
globalThis.clearInterval = () => { callback = null; };
process.kill = (pid, sig) => {
  if (sig !== 0) throw new Error('signal');
  if (world.gone === 'esrch') throw Object.assign(new Error('ESRCH'), { code: 'ESRCH' });
  if (world.gone === 'eperm') throw Object.assign(new Error('EPERM'), { code: 'EPERM' });
  return true;
};
let message = null;
console.error = m => { message = String(m); };
const reason = (code) => {
  if (message === null) return code === 0 ? 'gone' : '?';
  if (message.includes('기다릴 실행 기록이 없어')) return 'norecord';
  if (message.includes('계속 작업')) return 'cancelled';
  if (message.includes('실행 기록이 바뀐')) return 'changed';
  if (message.includes('15초')) return 'nodelivery';
  if (message.includes('300초')) return 'timeout';
  return '?';
};

function runQuit(c) {
  let exited = null;
  const host = { exit(code) { exited = code; } };
  callback = null; message = null;
  world.tick = null; world.now = c.t0; world.instance = c.start; world.gone = c.startGone;
  quit.waitForQuit(host, '/data', '00000000-0000-0000-0000-000000000000');
  if (exited !== null) return `0 x${exited}:${reason(exited)}`;
  let waits = 0;
  for (const t of c.ticks) {
    world.tick = t; world.instanceReads = 0; world.now = t.now; world.result = t.seen; world.gone = t.gone;
    message = null;
    callback();
    if (exited !== null) return `${waits} x${exited}:${reason(exited)}`;
    waits += 1;
  }
  return `${waits} wait`;
}

writeFileSync(listsPath, JSON.stringify({ keys: Object.entries(keymap.KEYS).map(([k, v]) => [k, v.vk, v.extended]) }));

const out = [];
for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  if (c.p === 'K') { const k = keymap.secureKey(c.code); out.push(k === null ? 'none' : `${k.vk} ${k.extended ? 1 : 0}`); }
  else if (c.p === 'Q') out.push(runQuit(c));
  else throw new Error(`bad case ${c.p}`);
}
process.stdout.write(out.join('\n') + '\n');
