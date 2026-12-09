import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { isAbsolute, join, relative, sep } from 'node:path';

// Runs the exact Lair lines (checkpoints.ts 29, 31, 48-53, 1211-1212, 1223-1224 and 1242-1328, assembled and sha256-checked
// by run.py) over a mock host world and prints, per case, `answer<TAB>wire`: the answer of the Lair lines and the harness
// line of the same case. The wire line carries the host facts the port takes (lstat / relative / join / the delegation
// store), read here from the same world through the same node:path functions, so a fact mistake shows up as a difference.
// releasedCheckpointAttempt / referencedCheckpoints (ported in bench/l3/ckptkeep) are answered by the world.
const [source, data] = process.argv.slice(2);
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const texts = list => [list.length, ...list.map(hex)].join(' ');

const PLACES = '/data/places';
const world = { fs: {} };
function lstatOf(path) {
  const kind = world.fs[path] ?? 'ENOENT';
  if (kind === 'ENOENT' || kind === 'EACCES') throw Object.assign(new Error(kind), { code: kind });
  return { isDirectory: () => kind === 'dir', isSymbolicLink: () => kind === 'link' };
}
Object.assign(globalThis, {
  isAbsolute, join, relative, sep,
  lstat: async path => lstatOf(path),
  placesRoot: dataDir => dataDir + '/places',
  releasedCheckpointAttempt: (item, attempt) => attempt.released,
  referencedCheckpoints: item => item.refs,
  RELEASED_HOLD_MS: 0,
  CHECKPOINT_KEEP_REQUESTS: 100,
});
const api = await import('data:text/javascript;base64,' + Buffer.from(stripTypeScriptTypes(readFileSync(source, 'utf8'), { mode: 'strip' })).toString('base64'));

function storeOf(c) {
  const index = c.index.map(e => ({ ...e, ref: 'r' }));
  const store = {
    listCheckpointIndex: key => key === undefined ? index : index.filter(e => e.key === key),
    readCheckpointDelegation: (sessionId, task) => c.deleg[`${sessionId}|${task}`],
  };
  if (c.recent) store.recentCheckpointRequests = sessionId => c.recent[sessionId] ?? undefined;
  return { index, store };
}

// The host facts of one key, read the way the Lair loop reads them.
function factOf(key, owners, live) {
  const rel = relative(PLACES, key);
  const outside = rel === '..' || rel.startsWith(`..${sep}`) || isAbsolute(rel);
  let gone = false;
  try { lstatOf(key); } catch (error) { gone = error.code === 'ENOENT'; }
  const parts = rel.split(sep);
  const joinedSame = key === join(PLACES, ...parts);
  let missing = false;
  for (const dir of [PLACES, join(PLACES, parts[0]), key]) {
    try {
      const info = lstatOf(dir);
      missing = false;
      if (!info.isDirectory() || info.isSymbolicLink()) break;
    } catch (error) {
      missing = error.code === 'ENOENT';
      if (!missing) break;
    }
  }
  let released = true;
  const retained = [];
  for (const sessionId of owners) {
    if (!live.has(sessionId)) continue;
    const item = world.deleg[`${sessionId}|${parts[0]}`];
    const attempt = item?.write?.attempts.find(candidate => candidate.id === parts[1]);
    if (!item || !attempt || item.write.root === key || !attempt.released) { released = false; break; }
    retained.push(...item.refs);
  }
  return [hex(key), +outside, +gone, hex(rel), +joinedSame, +missing, +released, texts(retained)].join(' ');
}

async function doomed(c) {
  world.fs = c.fs;
  world.deleg = c.deleg;
  const { index, store } = storeOf(c);
  const live = new Set(c.live);
  const instance = new api.Store(store, '/data', () => c.protect);
  const keys = c.keys ? new Set(c.keys) : undefined;
  const got = await instance.doomedEntries(live, c.mode, keys, c.cutoff);
  const rows = keys ? [...keys].flatMap(key => store.listCheckpointIndex(key)) : index;
  const position = new Map(rows.map((row, i) => [row, i]));
  const answer = got.length ? got.map(e => position.get(e)).join(',') : '-';
  const owners = new Map();
  for (const e of rows) owners.set(e.key, (owners.get(e.key) ?? new Set()).add(e.sessionId));
  const at = text => { const t = Date.parse(text); return Number.isNaN(t) ? '~' : String(t); };
  const recent = Object.entries(c.recent ?? {}).filter(([, list]) => list);
  const wire = ['D', ['age', 'size', 'unreachable'].indexOf(c.mode), c.cutoff, rows.length,
    ...rows.map(e => [hex(e.id), hex(e.key), hex(e.sessionId), hex(e.turnId), at(e.at)].join(' ')),
    owners.size, ...[...owners].map(([key, set]) => factOf(key, set, live)),
    texts(c.live), texts(c.protect), recent.length, ...recent.map(([s, list]) => `${hex(s)} ${texts(list)}`)].join(' ');
  return [answer, wire];
}

async function run(c) {
  switch (c.op) {
    case 'D': return doomed(c);
    case 'X': return [String(+api.isDefaultExcluded(c.path)), `X ${hex(c.path)}`];
    case 'O': {
      const old = c.ats.map((_, i) => ({ id: `e${i}` }));
      const atOf = new Map(c.ats.map((at, i) => [`e${i}`, at]));
      const position = new Map(old.map((e, i) => [e, i]));
      const order = api.oldestFirst(old, atOf).map(e => position.get(e));
      return [order.join(',') || '-', `O ${c.ats.length} ${c.ats.join(' ')}`.trim()];
    }
    case 'R': {
      const atOf = new Map();
      const byRepo = new Map(c.groups.map((ats, g) => [`repo${g}`, { latest: 0, entries: ats.map((at, i) => {
        atOf.set(`g${g}e${i}`, at);
        return { id: `g${g}e${i}` };
      }) }]));
      const order = api.repoOrder(byRepo, atOf).map(repo => Number(repo.slice(4)));
      return [order.join(',') || '-', ['R', c.groups.length, ...c.groups.map(ats => [ats.length, ...ats].join(' '))].join(' ')];
    }
    case 'C': return [String(api.roundCount(new Array(c.old), c.total)), `C ${c.old} ${c.total} ${c.target}`];
    default: throw new Error('op ' + c.op);
  }
}

const cases = JSON.parse(readFileSync(data, 'utf8'));
const lines = [];
for (const c of cases) lines.push((await run(c)).join('\t'));
console.log(lines.join('\n'));
