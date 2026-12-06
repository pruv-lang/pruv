// node judge.mjs <prepared Lair dir> <cases.json> [harness cases.txt]
// One <ts>\t<spec> result per case. The optional sidecar carries host observations to Rust.
import { readFileSync, writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join, posix, win32 } from 'node:path';

const [lair, casesPath, harnessPath] = process.argv.slice(2);
const load = name => import(pathToFileURL(join(lair, name)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');
const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const hex = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const bit = b => b ? 1 : 0;
const list = xs => xs.join(',') || '_';
const asciiTrim = s => s.replace(/^[\t\n\v\f\r ]+|[\t\n\v\f\r ]+$/g, '');
const fields = [];

function fixture(c) {
  const platform = c.platform ?? 2;
  const path = platform === 0 ? win32 : posix;
  const home = c.home ?? (platform === 0 ? 'C:\\users\\me' : '/home/me');
  const defaultRoot = path.join(home, '.kiro');
  const envRoot = c.envRoot ?? (platform === 0 ? 'D:\\kiro' : '/custom');
  const kiroPath = root => path.join(root, 'sessions', 'cli');
  const agyPath = path.join(home, '.gemini', 'antigravity-cli', 'conversations');
  const cachePath = path.join(home, '.gemini', 'antigravity-cli', 'cache', 'last_conversations.json');
  const records = new Map([
    [kiroPath(defaultRoot), c.kiro ?? []],
    [kiroPath(envRoot), c.custom ?? []],
    [agyPath, c.agy ?? []],
  ]);
  const stats = new Map();
  for (const [dir, rows] of records) {
    for (const [name, file, size] of rows) {
      if (file !== null) stats.set(path.join(dir, name), { file, size });
    }
  }
  const cache = c.cache ?? {};
  if (cache.file !== undefined) stats.set(cachePath, { file: cache.file, size: cache.size });
  const dirs = new Map(c.dirs ?? []);
  for (const [key, [dir, link]] of dirs) stats.set(key, { dir, link });
  const broad = new Set(c.broad ?? []);
  const signal = { throwIfAborted() {} };
  const env = c.env === undefined ? {} : { KIRO_HOME: c.env };
  return { path, platform, home, defaultRoot, kiroPath, agyPath, cachePath, records, stats, cache, broad, signal, env };
}

async function one(module, f) {
  Object.assign(module.hooks, f);
  const { engines, folders } = await module.scanGuides(f.env, f.home, f.signal);
  return [engines.join(','), folders.map(hex).join(',')].join('|');
}

function harnessLine(f) {
  const trimmed = asciiTrim(f.env.KIRO_HOME ?? '');
  let keys = [];
  let object = false;
  try {
    const parsed = JSON.parse(f.cache.text);
    object = parsed !== null && typeof parsed === 'object' && !Array.isArray(parsed);
    if (object) keys = Object.keys(parsed);
  } catch {}
  const recordRows = dir => list((f.records.get(dir) ?? []).map(([name]) => {
    const info = f.stats.get(f.path.join(dir, name));
    return [hex(name), bit(info?.file), info?.size ?? 0].join(':');
  }));
  const cache = f.stats.get(f.cachePath);
  return [
    f.platform, hex(f.home), bit(f.env.KIRO_HOME !== undefined), Buffer.byteLength(trimmed),
    recordRows(f.kiroPath(f.defaultRoot)), recordRows(f.kiroPath(trimmed)), recordRows(f.agyPath),
    bit(cache?.file), cache?.size ?? 0, bit(object),
    list(keys.map(key => {
      const info = f.stats.get(key);
      return [hex(key), bit(info?.dir), bit(info?.link)].join(':');
    })),
  ].join(' ');
}

for (const c of cases) {
  const f = fixture(c);
  process.stdout.write(await one(ts, f) + '\t' + await one(spec, f) + '\n');
  if (harnessPath) fields.push(harnessLine(f));
}
if (harnessPath) writeFileSync(harnessPath, fields.join('\n') + (fields.length ? '\n' : ''));
