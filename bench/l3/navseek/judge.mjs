import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [, , directory, fixture] = process.argv;
const source = readFileSync(join(directory, 'src/renderer/session-history.ts'), 'utf8');
const clock = { value: 0, now() { return this.value; } };
const nav = new Function('performance', stripTypeScriptTypes(source).replace(/^export /gm, '') + `
return {
  LIMIT, DUPLICATE_MS, recordNav, navIds, playable, viable, backTarget, forwardTarget,
  requestNav, seekTo, setNavProbe, setSeekDriver, navCursor,
  state(list, start, at, active = false) {
    entries.splice(0, entries.length, ...list);
    base = start; cursor = at; replaying = active;
    memoKey = '';
  },
  last(dir, origin, at) { lastDir = dir; lastOrigin = origin; lastAt = at; },
  updated(marker) { return lastAt !== marker; },
  lastIs(dir, origin) { return lastDir === dir && lastOrigin === origin; },
  snapshot() { return { base, cursor, version, length: entries.length }; }
};
`)(clock);

const bit = Number;
function duplicate(lastDir, lastOrigin, lastAt, dir, origin, now) {
  const dirs = { '-1': null, 0: 'back', 1: 'forward' };
  const origins = { '-1': null, 0: 'dom', 1: 'command' };
  nav.state([], 0, 0);
  nav.setSeekDriver(() => {});
  nav.last(dirs[lastDir], origins[lastOrigin], lastAt);
  clock.value = now;
  nav.requestNav(dirs[dir], origins[origin]);
  if (now !== lastAt) return !nav.updated(lastAt);
  // At identical times, only a changed direction or origin is observable.
  return (lastDir !== dir || lastOrigin !== origin) &&
    nav.lastIs(dirs[lastDir], origins[lastOrigin]);
}

function run([op, ...args]) {
  if (op === 'limits') return [nav.LIMIT, nav.DUPLICATE_MS];
  if (op === 'duplicate') return [bit(duplicate(...args))];
  if (op === 'integer_clock') {
    const fractional = duplicate(0, 0, 0.9, 0, 1, 150.1);
    const integer = duplicate(0, 0, 0, 0, 1, 150);
    if (!fractional || integer) throw new Error('KD-1 spec fixture did not distinguish the clocks');
    return [bit(integer)];
  }
  if (op === 'record') {
    const [from, to, replaying, n, base, cursor] = args;
    nav.setNavProbe(null);
    nav.state(Array.from({ length: n }, (_, index) => ({ from: String(index) })),
              base, cursor, replaying);
    const before = nav.snapshot();
    nav.recordNav('record', from, to);
    const after = nav.snapshot();
    const skip = before.version === after.version;
    const shift = after.base !== before.base;
    // One new entry was appended, with one old entry removed on shift.
    const keep = after.length - bit(!skip) + bit(shift);
    return [bit(skip), keep, bit(shift), after.base, after.cursor];
  }
  if (op !== 'world') throw new Error(`unknown operation ${op}`);
  const [base, cursor, target, entries, set, panes, dead, elsewhere, closeOnApply] = args;
  const log = [];
  const closing = new Map(closeOnApply);
  let focus = '-';
  const occupancy = new Map(panes.map(([pane, , session]) => [pane, session]));
  const chats = new Map(panes.map(([pane, chat]) => [pane, Boolean(chat)]));
  nav.state(entries, base, cursor);
  nav.setNavProbe({
    paneExists: pane => occupancy.has(pane),
    isChatPane: pane => chats.get(pane),
    sessionLive: session => !dead.includes(session),
    currentSet: () => set,
    shownInOtherPane: (session, pane) => elsewhere.includes(session) ||
      [...occupancy].some(([other, shown]) => other !== pane && shown === session),
    apply(pane, session) {
      occupancy.set(pane, session);
      if (closing.has(pane)) occupancy.delete(closing.get(pane));
      log.push(pane + ":" + session);
    },
    focus(pane) { focus = pane; },
  });
  const flags = entries.flatMap(entry => [entry.from, entry.to].flatMap(session => [
    bit(nav.playable(entry, session, set)), bit(nav.viable(entry, session, set)),
  ]));
  const sessions = entries.flatMap(entry => [entry.from, entry.to]);
  const ids = [...nav.navIds()].map(session => sessions.indexOf(session));
  const back = nav.backTarget() ?? -1;
  const forward = nav.forwardTarget() ?? -1;
  const applied = nav.seekTo(target);
  const finalCursor = nav.navCursor();

  // Give each position unique session labels and block every candidate.
  // The probe then observes every candidate, in reverse order within its pane.
  const labels = new Map();
  const labeled = entries.map((entry, index) => {
    const from = `from${index}`;
    const to = `to${index}`;
    labels.set(from, [index, entry.from]);
    labels.set(to, [index, entry.to]);
    return { ...entry, from, to };
  });
  const candidates = [];
  const existing = new Set(panes.map(([pane]) => pane));
  nav.state(labeled, base, cursor);
  nav.setNavProbe({
    paneExists: pane => existing.has(pane),
    isChatPane: pane => chats.get(pane),
    sessionLive: label => !dead.includes(labels.get(label)[1]),
    currentSet: () => set,
    shownInOtherPane(label) { candidates.push(labels.get(label)[0]); return true; },
    apply() { throw new Error('all candidates should be blocked'); },
    focus() { throw new Error('no pane should receive focus'); },
  });
  nav.seekTo(target);
  return [back, forward, ids.length, ...ids, ...flags, candidates.length, ...candidates,
          applied, finalCursor, focus, ...log];
}

for (const fixtureCase of JSON.parse(readFileSync(fixture, 'utf8'))) {
  console.log(run(fixtureCase).join(' '));
}
