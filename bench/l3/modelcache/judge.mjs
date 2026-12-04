// LMAP-DY output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case.
// run.py's lair copy holds cache.ts: Lair b64726c5 src/backend/engine-model-cache.ts with only the `import type` line left
// out (the other lines asserted once each and run as written; Node strips the types). spec.ts is the same text: no known
// difference (README.md "Intent / bug / accident"); account_start is judged by its spec (the text after the first ':').
// Texts go out as UTF-8 hex, lists as `_` (empty) or comma-joined.
//
//   K: modelKey(engine, account)                                   -> hex key
//   S: the account part `key.slice(key.indexOf(':') + 1)`          -> hex, or `-` without a ':'
//   O: readSaved through the cache: rows {e: value}, load([]), withSaved('e', {models: []}) returns a list -> 1 else 0
//   L: rows {keys[i]: values[i]}, load(known): per key removed 0 / withSaved gives a list 1 / else 2
//   F: rows {keys[i]: a valid row}, load(every account part), forgetAccount(account) -> removed key indices
//   Q: rows {e: {models: before}}, remember('e', after) does not write -> 1 else 0 (asserts the host texts are
//      JSON.stringify of before / after)
//   A: rows {showing[i]: a valid row}, load(every account part), withSaved(key, {}) per showing key in order, then
//      aiSource(engine, models) -> `<0 reported / 1 saved / 2 fallback>|<savedAccounts hex>`
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const mods = [await load('cache.ts'), await load('spec.ts')];
const hex = s => Buffer.from(s, 'utf8').toString('hex');
const SOURCE = { reported: '0', saved: '1', fallback: '2' };
const VALID = { models: [{ id: 'm', label: 'M' }], checkedAt: '' };

function cache(m, rows) {
  const log = { saved: [], removed: [] };
  const store = {
    readEngineModels: () => new Map(rows),
    saveEngineModels: (key, value) => log.saved.push(key),
    removeEngineModels: key => log.removed.push(key),
  };
  return [m.createEngineModelCache(store), log];
}

const parts = keys => keys.filter(k => k.includes(':')).map(k => k.slice(k.indexOf(':') + 1));

function run(m, c) {
  if (c.p === 'K') return hex(m.modelKey(c.engine, c.account ?? undefined));
  if (c.p === 'S') { const at = c.key.indexOf(':'); return at < 0 ? '-' : 'x' + hex(c.key.slice(at + 1)); }
  if (c.p === 'O') {
    const [x] = cache(m, [['e', c.value]]);
    x.load([]);
    return x.withSaved('e', { models: [] }).models?.length ? '1' : '0';
  }
  if (c.p === 'L') {
    const [x, log] = cache(m, c.keys.map((k, i) => [k, c.values[i]]));
    x.load(c.known);
    const removed = new Set(log.removed);
    return c.keys.map(k => removed.has(k) ? '0' : x.withSaved(k, {}).models?.length ? '1' : '2').join(',');
  }
  if (c.p === 'F') {
    const [x, log] = cache(m, c.keys.map(k => [k, VALID]));
    x.load(parts(c.keys));
    if (log.removed.length) throw new Error('F load removed a row');
    x.forgetAccount(c.account);
    return log.removed.map(k => c.keys.indexOf(k)).join(',');
  }
  if (c.p === 'Q') {
    if (JSON.stringify(c.before) !== c.before_text || JSON.stringify(c.after) !== c.after_text) throw new Error('Q host text');
    const [x, log] = cache(m, [['e', { models: c.before, checkedAt: '' }]]);
    x.load([]);
    if (!x.withSaved('e', {}).models?.length) throw new Error('Q before row not loaded');
    x.remember('e', c.after);
    return log.saved.length ? '0' : '1';
  }
  if (c.p === 'A') {
    const [x, log] = cache(m, c.showing.map(k => [k, VALID]));
    x.load(parts(c.showing));
    if (log.removed.length) throw new Error('A load removed a row');
    for (const k of c.showing) if (!x.withSaved(k, {}).models?.length) throw new Error('A row not shown');
    const models = c.models === null ? undefined : Array.from({ length: c.models }, () => VALID.models[0]);
    const r = x.aiSource(c.engine, models);
    if (r.savedAccounts && !r.savedAccounts.length) throw new Error('A empty savedAccounts kept');
    return SOURCE[r.modelsSource] + '|' + ((r.savedAccounts ?? []).map(a => 'x' + hex(a)).join(',') || '_');
  }
  throw new Error('bad case ' + c.p);
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
process.stdout.write(cases.map(c => mods.map(m => run(m, c)).join('\t')).join('\n') + '\n');
