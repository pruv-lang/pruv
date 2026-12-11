import assert from 'node:assert/strict';
import { EventEmitter } from 'node:events';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [, , sourceDir, out, lanePath] = process.argv;
const source = readFileSync(join(sourceDir, 'stage.ts'), 'utf8');
const width = 'Math.max(now.width, width)';
const height = 'Math.max(now.height, height)';
const floorWidth = 'Math.max(1, content.width)';
const floorHeight = 'Math.max(1, content.height)';
const resizeGuard = 'if (now.width < width || now.height < height) ';
for (const expression of [width, height, floorWidth, floorHeight, resizeGuard]) {
  assert.equal(source.split(expression).length, 2, expression);
}

const scalar = new Function('now', 'width', `return ${width};`);
const isolated = source.replace(/^import .*;\n/gm, '').replace(/^export /gm, '');
function bind(body) {
  return new Function('BaseWindow', 'app', 'process', 'Date', 'setTimeout', 'clearTimeout', 'extent',
    stripTypeScriptTypes(body) + '\nreturn onStage;');
}

const original = bind(isolated);
const patched = bind([width, height, floorWidth, floorHeight].reduce(
  (body, expression) => body.replace(expression, expression.replace('Math.max', 'extent')), isolated));
const fixtures = [
  { name: 'both zero', dimensions: [[0, 0]], start: [1, 1], resizes: [] },
  { name: 'zero width', dimensions: [[0, 25]], start: [1, 25], resizes: [] },
  { name: 'zero height', dimensions: [[25, 0]], start: [25, 1], resizes: [] },
  { name: 'equal', dimensions: [[80, 60], [80, 60]], start: [80, 60], resizes: [] },
  { name: 'both smaller', dimensions: [[80, 60], [70, 50]], start: [80, 60], resizes: [] },
  { name: 'width only', dimensions: [[80, 60], [110, 25]], start: [80, 60], resizes: [[110, 60]] },
  { name: 'height only', dimensions: [[80, 60], [35, 90]], start: [80, 60], resizes: [[80, 90]] },
  { name: 'both grow; third fits', dimensions: [[80, 60], [110, 90], [95, 85]],
    start: [80, 60], resizes: [[110, 90]] },
  { name: 'fractional fallback', dimensions: [[50.25, 75], [100.5, 40.75]],
    start: [50.25, 75], resizes: [[100.5, 75]] },
  { name: 'already borrowed', dimensions: [[80, 60]], reuse: true, start: [80, 60], resizes: [] },
  { name: 'visible host', dimensions: [[80, 60]], visible: true, start: null, resizes: [] },
];

function deferred() {
  let resolve;
  const promise = new Promise(done => { resolve = done; });
  return { promise, resolve };
}

async function drive(makeStage, fixture, native) {
  const events = [];
  const windows = [];
  const timers = new Map();
  const leases = [];
  let now = 0;
  let timerId = 0;

  class ContentView {
    children = [];
    constructor(id) { this.id = id; }
    addChildView(view, index = this.children.length) {
      if (view.parent) view.parent.removeChildView(view);
      this.children.splice(index, 0, view);
      view.parent = this;
      view.bounds = { x: 0, y: 0, width: 0, height: 0 };
      events.push(['attach', this.id, view.id, index]);
    }
    removeChildView(view) {
      const index = this.children.indexOf(view);
      assert.notEqual(index, -1);
      this.children.splice(index, 1);
      view.parent = null;
      events.push(['detach', this.id, view.id, index]);
    }
  }

  class FakeWindow extends EventEmitter {
    static getAllWindows() { return windows; }
    constructor(options, id = 'stage', visible = true) {
      super();
      this.id = id;
      this.visible = visible;
      this.size = { width: options.width, height: options.height };
      this.contentView = new ContentView(id);
      this.destroyed = false;
      windows.push(this);
      if (id === 'stage') events.push(['construct', options]);
    }
    isDestroyed() { return this.destroyed; }
    isMinimized() { return !this.visible; }
    isVisible() { return this.visible; }
    getContentBounds() {
      events.push(['get-size', this.id, this.size]);
      return this.size;
    }
    setContentSize(width, height) {
      this.size = { width, height };
      events.push(['resize', width, height]);
    }
    setOpacity(value) { events.push(['opacity', value]); }
    setIgnoreMouseEvents(value) { events.push(['ignore-mouse', value]); }
    showInactive() { events.push(['show-inactive']); }
    destroy() {
      assert.equal(this.contentView.children.length, 0);
      this.destroyed = true;
      events.push(['destroy']);
    }
  }

  const hosts = fixture.dimensions.map(([width, height], i) => {
    const id = 'view-' + i;
    const host = new FakeWindow({ width, height }, 'host-' + i, fixture.visible === true);
    const bounds = { x: 9 + i, y: 11 + i, width: 12 + i, height: 14 + i };
    const view = {
      id, parent: host.contentView, bounds,
      webContents: { isDestroyed: () => false },
      getBounds() { return this.bounds; },
      setBounds(value) { this.bounds = value; events.push(['view-bounds', id, value]); },
    };
    host.contentView.children.push({ id: 'before-' + i }, view, { id: 'after-' + i });
    return { host, view, bounds };
  });

  const onStage = makeStage(FakeWindow, { isHidden: () => false },
    { platform: 'linux', env: { XDG_SESSION_TYPE: 'x11' } }, { now: () => now },
    (callback, delay) => {
      const id = ++timerId;
      timers.set(id, { callback, at: now + delay });
      events.push(['timer-set', id, delay]);
      return { id, unref: () => events.push(['unref', id]) };
    },
    timer => { events.push(['timer-clear', timer.id, timers.delete(timer.id)]); },
    (current, required) => {
      const exact = value => Number.isSafeInteger(value) && !Object.is(value, -0);
      return exact(current) && exact(required) ? native(current, required) : Math.max(current, required);
    },
  );

  function acquire(subject) {
    const done = deferred();
    const id = leases.length;
    const promise = onStage(subject.view, () => false, () => new Error('unexpected hidden host'), () => {
      events.push(['work', id, subject.view.parent.id, subject.view.getBounds()]);
      return done.promise;
    });
    leases.push({ promise, resolve: () => done.resolve({ lease: id, view: subject.view.id }) });
  }
  for (const subject of hosts) acquire(subject);
  if (fixture.reuse) acquire(hosts[0]);

  const results = [];
  for (const lease of leases.toReversed()) {
    now += 10;
    lease.resolve();
    results.push(await lease.promise);
  }
  for (let steps = 0; timers.size; steps++) {
    assert.ok(steps < leases.length, 'idle schedule exceeded the lease count');
    const [id, timer] = [...timers].sort(([, a], [, b]) => a.at - b.at)[0];
    timers.delete(id);
    now = timer.at;
    events.push(['timer-fire', id, now]);
    timer.callback();
  }
  const returned = hosts.map(({ host, view }) => ({
    childOrder: host.contentView.children.map(child => child.id),
    bounds: view.bounds,
    parent: view.parent.id,
    listeners: [host.listenerCount('restore'), host.listenerCount('show')],
  }));
  const stage = windows.find(win => win.id === 'stage');
  return { events, results, returned, stageDestroyed: stage?.isDestroyed() ?? null };
}

const fixed = [
  [0, 0], [1, 0], [0, 1], [80, 80], [80, 50], [50, 80], [-20, -10],
  [Number.MIN_SAFE_INTEGER, Number.MAX_SAFE_INTEGER],
  [Number.MAX_SAFE_INTEGER, Number.MIN_SAFE_INTEGER],
];
const mixedCount = 20_000;
const snapshots = [];
const hostRows = [];
function resizeCalls(snapshot) {
  return snapshot.events.filter(([kind]) => kind === 'resize').map(event => event.slice(1));
}

for (const fixture of fixtures) {
  const snapshot = await drive(original, fixture);
  const constructor = snapshot.events.find(([kind]) => kind === 'construct');
  assert.deepEqual(constructor ? [constructor[1].width, constructor[1].height] : null, fixture.start, fixture.name);
  assert.deepEqual(resizeCalls(snapshot), fixture.resizes, fixture.name);
  assert.equal(snapshot.stageDestroyed, fixture.visible ? null : true, fixture.name);
  const leaseCount = fixture.dimensions.length + Number(fixture.reuse === true);
  assert.deepEqual(snapshot.results, Array.from({ length: leaseCount }, (_, i) => {
    const lease = leaseCount - i - 1;
    return { lease, view: 'view-' + (lease < fixture.dimensions.length ? lease : 0) };
  }));
  const expectedBounds = (_, i) => ({ x: i + 9, y: i + 11, width: i + 12, height: i + 14 });
  assert.deepEqual(snapshot.returned, fixture.dimensions.map((_, i) => ({
    childOrder: ['before-' + i, 'view-' + i, 'after-' + i],
    bounds: expectedBounds(null, i), parent: 'host-' + i, listeners: [0, 0],
  })), fixture.name);
  assert.deepEqual(snapshot.events.filter(([kind]) => kind === 'work').map(event => event.slice(2)),
    [...fixture.dimensions.map((_, i) => [fixture.visible ? 'host-' + i : 'stage', expectedBounds(null, i)]),
      ...(fixture.reuse ? [['stage', expectedBounds(null, 0)]] : [])], fixture.name);
  snapshots.push(snapshot);
  if (!lanePath) {
    assert.deepEqual(await drive(patched, fixture, (current, required) => {
      const result = scalar({ width: current }, required);
      hostRows.push([current, required, result]);
      return result;
    }), snapshot, fixture.name);
  }
}

if (lanePath) {
  const lane = readFileSync(lanePath, 'utf8').trimEnd().split('\n').map(Number);
  let index = fixed.length + mixedCount;
  for (const [i, fixture] of fixtures.entries()) {
    assert.deepEqual(await drive(patched, fixture, () => {
      assert.ok(index < lane.length, 'native host results exhausted');
      return lane[index++];
    }), snapshots[i], fixture.name);
  }
  assert.equal(index, lane.length);
  console.log(`PASS ${lanePath}: ${fixtures.length} complete host scenarios`);
} else {
  const mutants = [
    ['unconditional resize', isolated.replace(resizeGuard, ''), 3, resizeCalls],
    ['shrinking the other axis', isolated.replace(height, 'height'), 5, resizeCalls],
    ['initial zero height', isolated.replace(floorHeight, 'content.height'), 0,
      snapshot => snapshot.events.find(([kind]) => kind === 'construct')[1].height],
  ];
  for (const [name, mutant, i, observe] of mutants) {
    assert.notEqual(mutant, isolated, name);
    assert.notDeepEqual(observe(await drive(bind(mutant), fixtures[i])), observe(snapshots[i]), name);
  }
  let seed = 0xabcae321;
  function next() {
    seed ^= seed << 13;
    seed ^= seed >>> 17;
    seed ^= seed << 5;
    return seed >>> 0;
  }
  function signedSafe() {
    const magnitude = (next() & 0x1fffff) * 2 ** 32 + next();
    return next() % 2 ? magnitude : -magnitude;
  }
  const mixed = Array.from({ length: mixedCount }, (_, i) => {
    const current = signedSafe();
    return [current, i % 8 === 0 ? current : signedSafe()];
  });
  const cases = [...fixed, ...mixed].map(([current, required]) =>
    [current, required, scalar({ width: current }, required)]).concat(hostRows);
  const write = (name, values) => writeFileSync(join(out, name), values.join('\n') + '\n');
  write('input.txt', cases.map(([current, required]) => `${current} ${required}`));
  write('expected.txt', cases.map(([, , result]) => result));
  write('mixed.txt', mixed.map(pair => pair.join(' ')));
  const count = kind => snapshots.reduce((total, { events }) =>
    total + events.filter(event => event[0] === kind).length, 0);
  console.log(`PASS ${fixtures.length} fixed host scenarios, 3/3 mutants killed; ` +
    `window constructions ${count('construct')}, resizes ${count('resize')}, ` +
    `work calls ${count('work')}, destructions ${count('destroy')}`);
  console.log('SEED 0xabcae321; 20000 mixed scalar pairs');
}
