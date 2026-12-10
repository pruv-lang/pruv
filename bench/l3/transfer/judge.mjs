// LMAP-J / LMAP-AAE output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>|<spec>` line per case on stdout.
// settings-compare.ts and window-registry.ts run as written (Node strips the types) on fake dependencies: no Electron,
// no IO. run.py's lair copy swaps settings-compare.ts's one value import (sameValue from backend/settings-compare/keys,
// used only when both snapshots have rows; the fakes return none) for a stub. The spec column runs a copy of the
// registry with the KD-1 fix (README.md); it equals the TS column everywhere else.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';
import { EventEmitter } from 'node:events';

const [lair, casesPath] = process.argv.slice(2);
const { createSettingsCompareCoordinator } = await import(pathToFileURL(join(lair, 'src/desktop/transfer/settings-compare.ts')).href);
const { createWindowRegistry } = await import(pathToFileURL(join(lair, 'src/desktop/targets/window-registry.ts')).href);
const { createWindowRegistry: createSpecRegistry } = await import(pathToFileURL(join(lair, 'spec/window-registry.ts')).href);

const CODE = { 'peer-offline': 1, 'peer-outdated': 2, denied: 3, failed: 4 };
const SERR = ['peer-offline', 'peer-outdated', 'denied', 'failed'];

// One computer 'h'. `c.present` false means no connection; hostFeatures null means the field is absent.
function coordinator(c, callError) {
  const state = { phase: c.phase };
  if (c.features !== null) state.hostFeatures = c.features;
  if (c.permission !== null) state.permission = c.permission;
  if (c.participant) state.participant = { owner: 'someone' };
  return createSettingsCompareCoordinator({
    computers: () => [{ targetId: 'local', name: 'this' }, { targetId: 'h', name: 'peer' }],
    connection: id => (id === 'h' && c.present ? { state } : null),
    route: {
      resolve: () => (c.local ? { local: true } : { local: false, hostId: 'h', name: 'peer' }),
      call: async () => { if (callError !== undefined) throw callError; return { rows: [], engines: [] }; },
    },
    local: async () => ({ rows: [], engines: [] }),
  });
}

async function settings(c) {
  const co = coordinator(c);
  const r = await co.compare('h');
  const t = r.ok ? 0 : CODE[r.error];
  const usable = co.usable('h') ? 1 : 0;
  const p = co.peers();
  if (p.length !== 1) throw new Error('peers');
  const listing = !p[0].online ? 0 : p[0].supported ? 2 : 1;
  return String(t * 100 + usable * 10 + listing);
}

// errorResult through compare(): a connected, full peer whose remote read rejects with this value.
async function errorMap(c) {
  let value = null;
  if (!c.isNull) {
    value = {};
    if (c.app !== null) value.appActionCode = c.app;
    if (c.serr >= 0) value.settingsError = SERR[c.serr];
  }
  const co = coordinator({ local: false, present: true, phase: 'connected', features: ['settings-compare'], permission: 'full', participant: false }, value);
  const r = await co.compare('h');
  if (r.ok) throw new Error('expected an error');
  return r.error;
}

class Win extends EventEmitter { constructor() { super(); this.dead = false; } isDestroyed() { return this.dead; } }

function registry(create, events) {
  const reg = create({ pageUrl: 'lair://page' });
  const wins = new Map(), contents = new Map(), ctxs = new Map();
  const win = id => { if (!wins.has(id)) wins.set(id, new Win()); return wins.get(id); };
  const cont = id => { if (!contents.has(id)) contents.set(id, { id, dead: false, isDestroyed() { return this.dead; } }); return contents.get(id); };
  // Page contexts by page id as add handed them out; an id never handed out (or for another contents) is a fresh object.
  const ctx = (pageId, contentsId) => {
    const known = ctxs.get(pageId);
    return known && known.contentsId === contentsId ? known : { pageId, contentsId, targetId: 'x' };
  };
  // One reply per event: a<page> for add, t/f for activate and isLive, the page id or n for lastFocused, - otherwise.
  const out = [];
  for (const e of events) {
    let v = '-';
    if (e.op === 0) {
      const c = reg.add(win(e.a), cont(e.b), e.s, e.c === 1 ? { staged: true } : undefined);
      ctxs.set(c.pageId, c); v = `a${c.pageId}`;
    } else if (e.op === 1) reg.remove(e.b);
    else if (e.op === 2) win(e.a).emit('focus');
    else if (e.op === 3) v = reg.activate(ctx(e.a, e.b), e.c >= 0 ? ctx(e.c, e.d) : undefined) ? 't' : 'f';
    else if (e.op === 4) cont(e.b).dead = true;
    else if (e.op === 5) win(e.a).dead = true;
    else if (e.op === 6) { const p = reg.lastFocused(e.c === 1 ? e.s : undefined); v = p ? String(p.ctx.pageId) : 'n'; }
    else if (e.op === 7) v = reg.isLive(ctx(e.a, e.b)) ? 't' : 'f';
    else throw new Error(`bad op ${e.op}`);
    out.push(v);
  }
  return out.join(' ');
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const lines = [];
for (const c of cases) {
  if (c.p === 'S') { const v = await settings(c); lines.push(`${v}|${v}`); }
  else if (c.p === 'E') { const v = await errorMap(c); lines.push(`${v}|${v}`); }
  else lines.push(`${registry(createWindowRegistry, c.events)}|${registry(createSpecRegistry, c.events)}`);
}
process.stdout.write(lines.join('\n') + '\n');
