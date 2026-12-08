// LMAP-UB output judge. Usage: node judge.mjs <lair copy dir> <cases.json> [--print-cuts]
//   -> one `<lair answer>\t<aux>` line per case.
// run.py's lair copy holds blocks_ts.ts = a preamble standing in for the imports of Lair 5144fa1c7 src/backend/engine-children.ts
// (lines 1-15) followed by the file's lines 16 to the end exactly as they are (module state, counts, locks, holds, trackEngineProcess,
// spawnEngine, START_FAILURE_CODES, engineStartFailure, startEngine). Every case loads a fresh instance of the module.
// Answers (tokens joined by `|`, see README "Entries"):
//   S  script of ops against one instance          T  startEngine scenario          N  spawnEngine win32 node pick
//   F  engineStartFailure verdict for one error     C  START_FAILURE_CODES table index
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';
import { readFileSync } from 'node:fs';

const [lair, casesPath] = process.argv.slice(2);
if (casesPath === '-' || process.argv.includes('--print-cuts')) {
  const lines = readFileSync(join(lair, 'src/backend/engine-children.ts'), 'utf8').split('\n');
  process.stdout.write(JSON.stringify([lines.slice(15).join('\n')]));
  process.exit(0);
}
const ENGINES = ['codex', 'claude', 'grok', 'opencode', 'kiro', 'qwen', 'agy', 'gemini', 'copilot', 'cursor'];
const TABLE = ['EACCES', 'ENOENT', 'ETXTBSY', 'EBUSY', 'EPERM', 'ENOEXEC'];
const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
let n = 0;
const load = () => import(pathToFileURL(join(lair, 'blocks_ts.ts')).href + '?c=' + n++);
const { win32 } = await import('node:path');
const hx = s => 'x' + Buffer.from(s, 'utf8').toString('hex');

function makeError(spec) {
  const e = { wire: () => new WE('raw', 'raw', 'raw'), plain: () => new Error('plain'), none: () => null,
    undef: () => undefined, num: () => Object.assign(new Error('n'), { code: 13 }) }[spec.kind];
  if (e) return e();
  if (spec.kind === 'wirecode') return Object.assign(new WE('raw', 'raw', 'raw'), { code: spec.code });
  return Object.assign(new Error('x'), { code: spec.code });
}

async function script(c) {
  const m = await load();
  const notes = [];
  m.onEngineChildrenChange(e => notes.push(e));
  const take = () => { const s = notes.length ? 'n=' + notes.map(e => ENGINES.indexOf(e)).join(',') : 'n=-'; notes.length = 0; return s; };
  const children = [];
  const runs = [];
  const out = [];
  const gate = async (fn, engine, check) => {
    try { await (check ? m.allowInstallCheck(engine, async () => fn()) : fn()); return 0; }
    catch (e) { return /updating/.test(e.wireText) ? 2 : 1; }
  };
  for (const op of c.ops) {
    const E = op.e === undefined ? undefined : ENGINES[op.e];
    switch (op.o) {
      case 'bi': m.beginEngineInstall(E, op.job); out.push('bi'); break;
      case 'ei': m.endEngineInstall(E, op.job); out.push('ei'); break;
      case 'uu': globalThis.__left = op.left; out.push('uu:' + (m.beginEngineUpdateIfIdle(E, op.job) ? 1 : 0)); break;
      case 'rs': out.push('rs:' + (m.reserveEngineUpdate(E) ? 1 : 0)); break;
      case 'rl': m.releaseEngineUpdate(E); out.push('rl'); break;
      case 'ts': {
        const h = {}; children.push({ e: E, h });
        m.trackEngineProcess(E, { once: (ev, fn) => { h[ev] = fn; } });
        out.push('ts:' + take()); break;
      }
      case 'tf': {
        const ch = children[op.k];
        if (ch) { ch.h.close?.(); ch.h.error?.(); }
        out.push('tf:' + take()); break;
      }
      case 'ho': {
        globalThis.__left = op.left;
        let g; let run;
        g = await gate(() => { run = m.holdEngineTerminal(op.s, E).run; }, E, op.check);
        if (g === 0) runs.push(run); else runs.push(null);
        out.push('ho:' + g + ':' + take()); break;
      }
      case 'ra': m.releaseEngineTerminal(op.s); out.push('rt:' + take()); break;
      case 'rr': {
        const r = runs[op.k];
        // a run that was never issued (the k-th call refused or beyond the script) is a number no hold has
        m.releaseEngineTerminal(op.s, r === undefined || r === null ? 1000000 + op.k : r);
        out.push('rt:' + take()); break;
      }
      case 'q': {
        globalThis.__left = op.left;
        const cc = m.engineChildCounts(E);
        const free = await gate(() => m.assertEngineFree(E), E, op.check);
        const open = await gate(() => m.assertEngineOpenable(E), E, op.check);
        out.push(['q', m.engineChildCount(E), cc.requests, cc.terminals, m.engineLocked(E) ? 1 : 0, m.engineInstallOnlyJob(E) ?? '-',
          m.engineGeneration(E), free, open].join(':'));
        break;
      }
      default: throw new Error('op ' + op.o);
    }
  }
  return out.join('|');
}

async function startScenario(m, c) {
  const stop = new Error('STOPPED');
  const ctl = new AbortController();
  if (c.abort === 'before') ctl.abort();
  if (c.abort === 'during') setTimeout(() => ctl.abort(), 100);
  const errs = [];
  let attempt = 0;
  const spawnOnce = () => {
    attempt += 1;
    const spec = attempt === 1 ? c.first : c.second;
    if (spec.kind === 'child') return { id: attempt, pid: 1 };
    const err = makeError(spec); errs.push(err);
    const child = { id: attempt, pid: undefined, once: (ev, fn) => { if (ev === 'error') setTimeout(() => fn(err), 5); } };
    return child;
  };
  try {
    const child = await m.startEngine('codex', spawnOnce, ctl.signal, () => stop);
    return 'child' + child.id;
  } catch (e) {
    if (e === stop) return 'stopped';
    if (e instanceof WE && e.code === 'engine-start-failed') return 'fail' + attempt;
    return 'raw' + attempt;
  }
}

async function nodePick(c) {
  const m = await load();
  const log = []; const present = new Set(c.present.map(f => win32.join(f, 'node.exe')));
  globalThis.__acp = c.acp; globalThis.__log = log; globalThis.__present = present;
  Object.defineProperty(process, 'platform', { value: c.win32 ? 'win32' : 'linux', configurable: true });
  const spawned = [];
  globalThis.__spawned = spawned;
  let res;
  try {
    m.spawnEngine('codex', c.command, [], { env: { PATH: c.path } });
    const file = spawned[0];
    if (file === c.command) res = 'direct';
    else { const i = log.findIndex(f => win32.join(f, 'node.exe') === file); res = 'node:' + i; }
  } catch (e) { res = 'missing'; }
  Object.defineProperty(process, 'platform', { value: 'linux', configurable: true });
  const flags = log.map(f => (present.has(win32.join(f, 'node.exe')) ? '1' : '0')).join('');
  return [res, log.map(hx).join(',') + '#' + flags];
}

const startMod = await load();
const WE = globalThis.__WireError;
const results = new Array(cases.length);
const jobs = [];
for (let i = 0; i < cases.length; i++) {
  const c = cases[i];
  jobs.push((async () => {
    if (c.k === 'S') results[i] = [await script(c), ''];
    else if (c.k === 'T') results[i] = [await startScenario(startMod, c), ''];
    else if (c.k === 'F') {
      const r = startMod.engineStartFailure('codex', makeError(c.err));
      results[i] = [r ? '1' : '0', ''];
    } else if (c.k === 'C') {
      const r = startMod.engineStartFailure('codex', Object.assign(new Error('x'), { code: c.code }));
      results[i] = [r ? String(TABLE.indexOf(c.code)) : '6', ''];
    } else if (c.k === 'N') results[i] = await nodePick(c);
    else throw new Error('case ' + c.k);
  })());
  if (c.k !== 'N' && c.k !== 'S') continue;
  await jobs[jobs.length - 1];   // node cases flip process.platform, scripts import their own instance: run those one by one
}
await Promise.all(jobs);
process.stdout.write(results.map(r => r.join('\t')).join('\n') + '\n');
