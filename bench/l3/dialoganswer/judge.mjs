import assert from 'node:assert/strict';
import { EventEmitter } from 'node:events';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const source = readFileSync(process.argv[2], 'utf8');
const ieee = new DataView(new ArrayBuffer(8));
function bits(value) {
  ieee.setFloat64(0, value);
  return ieee.getBigUint64(0).toString(16).padStart(16, '0');
}
const observation = value => `${+(typeof value === 'number')} ${bits(typeof value === 'number' ? value : 0)}`;
const result = value => value === undefined ? 'P'
  : value === null ? 'F' : `R,${bits(value.response)},${+value.checkboxChecked}`;
const startWire = start => start ? [start.buttons.length, bits(start.defaultId), bits(start.cancelId)].join(',') : '-';

function load(text) {
  return new Function('BrowserWindow', 'createIpcRegister', 'nativeTheme', 'screen', 'join',
    'windowIconPath', 'uiLanguage', 'testHidden', 't', '__dirname', 'setTimeout', 'clearTimeout', 'Promise',
    stripTypeScriptTypes(text.replace(/^export (?=function useMessageBoxTheme)/m, '')) + '\nreturn lairMessageBox;');
}
const pinned = load(source);

async function observe(factory, fixture, mutant = false) {
  const ipc = new Map();
  const attempts = [];
  let child, start, resolveLoad, rejectLoad, timer, settled;
  const loadDeferred = new Promise((resolve, reject) => { resolveLoad = resolve; rejectLoad = reject; });
  let destroys = 0;
  const parent = Object.assign(new EventEmitter(), {
    isDestroyed: () => false,
    isVisible: () => true,
    isMinimized: () => false,
    isEnabled: () => true,
    getBounds: () => ({ x: 0, y: 0, width: 800, height: 600 }),
  });
  class Window extends EventEmitter {
    constructor(options) {
      super();
      assert.equal(options.show, false);
      this.webContents = Object.assign(new EventEmitter(), {
        send(channel, payload) { assert.equal(channel, 'lair:dialog-start'); start = payload; },
        setWindowOpenHandler() {},
        focus() { assert.fail('test-hidden must not focus'); },
      });
      child = this;
    }
    isDestroyed() { return !!this.destroyed; }
    destroy() {
      assert(!this.destroyed);
      destroys++;
      this.destroyed = true;
      this.emit('closed');
    }
    setContentSize() {}
    setPosition() {}
    show() { assert.fail('test-hidden must not show'); }
    loadFile() { return loadDeferred; }
  }
  const register = () => ({ on(channel, callback, predicate) {
    assert(!ipc.has(channel));
    ipc.set(channel, (event, value) => {
      if (predicate(event)) callback(event, value);
    });
    return () => ipc.delete(channel);
  } });
  const display = { workArea: parent.getBounds() };
  const screen = { getDisplayMatching: () => display };
  const schedule = (callback, ms) => {
    assert.equal(ms, 4000);
    timer = { callback, active: true };
    return timer;
  };
  const clear = handle => { assert.equal(handle, timer); handle.active = false; };
  // Inspect resolve attempts in addition to the native promise's first resolution.
  function ObservedPromise(executor) {
    return new Promise((resolve, reject) => executor(value => {
      attempts.push(value);
      resolve(value);
    }, reject));
  }
  ObservedPromise.resolve = value => {
    attempts.push(value);
    return Promise.resolve(value);
  };
  const dialog = factory(Window, register, { shouldUseDarkColors: false }, screen,
    (...parts) => parts.join('/'), () => undefined, () => 'en', () => true, () => 'OK', '.',
    schedule, clear, ObservedPromise);
  const signal = new AbortController();
  if (fixture.before) signal.abort();
  const options = {
    message: 'Witness', defaultId: fixture.defaultId, cancelId: fixture.cancelId, signal: signal.signal,
  };
  if (fixture.buttons !== undefined) options.buttons = fixture.buttons;
  const promise = dialog(options, parent);
  promise.then(value => { settled = value; });
  if (!fixture.events.some(event => event.kind === 'reject')) resolveLoad();
  const drain = async () => { for (let i = 0; i < 5; i++) await Promise.resolve(); };
  await drain();
  if (!mutant) {
    assert.equal(!!child, !fixture.before);
    if (!fixture.before && !fixture.events.some(event => event.kind === 'reject')) {
      assert(start);
      assert.deepEqual(start.buttons, fixture.buttons?.length ? fixture.buttons : ['OK']);
    }
  }

  const wire = [
    fixture.buttons?.length ?? 0, +fixture.before, observation(fixture.defaultId), observation(fixture.cancelId),
  ];
  const trace = [startWire(start), result(settled)];
  for (const event of fixture.events) {
    const sender = event.foreign ? {} : child?.webContents;
    let host = true;
    switch (event.kind) {
      case 'answer':
        host = !event.foreign;
        ipc.get('lair:dialog-answer')?.({ sender }, event.value);
        break;
      case 'ready':
        ipc.get('lair:dialog-size')?.({ sender }, { width: 420, height: 160 });
        break;
      case 'window':
        if (child && !child.isDestroyed()) child.destroy();
        else child?.emit('closed');
        break;
      case 'parent':
        parent.emit('closed');
        break;
      case 'abort':
        signal.abort();
        break;
      case 'gone':
        child?.webContents.emit('render-process-gone');
        break;
      case 'loadfail':
        host = event.main;
        child?.webContents.emit('did-fail-load', null, -1, '', '', host);
        break;
      case 'reject':
        if (child) rejectLoad(new Error('scripted load failure'));
        break;
      case 'timeout':
        host = !!timer?.active;
        if (host) {
          timer.active = false;
          timer.callback();
        }
        break;
      default:
        assert.fail(event.kind);
    }
    await drain();
    wire.push(`${event.kind},${observation(event.value).replace(' ', ',')},${+host}`);
    trace.push(mutant && attempts.length > 1 ? 'duplicate-resolution' : result(settled));
  }
  if (!mutant) {
    assert(attempts.length <= 1);
    if (settled !== undefined) {
      assert.equal(ipc.size, 0);
      assert(!timer?.active);
      assert.equal(parent.listenerCount('closed'), 0);
      assert.equal(destroys, fixture.before ? 0 : 1);
    }
  }
  // The LLVM settlement lane consumes observed options when its choices entry is unavailable.
  const choices = start || mutant ? startWire(start)
    : (await observe(factory, { ...fixture, before: false, events: [] })).choices;
  return { wire: [choices, ...wire].join(' '), trace: trace.join(' '), choices };
}

const event = (kind, fields = {}) => ({ kind, ...fields });
const click = (value, foreign = false) => event('answer', { value, foreign });
const patterns = [
  { buttons: ['A', 'B'], ids: [0, 1] },
  { buttons: ['A', 'B'], defaultId: 1, ids: [1, 0] },
  { buttons: ['A', 'B'], cancelId: 0, ids: [0, 0] },
  { buttons: [], ids: [0, 0] },
];
const paths = [
  ['invalid-close', [click('0'), event('window')], ['P', 'C']],
  ['valid-close', [click(0), event('window')], [0, 0]],
  ['preabort', [click(0), event('gone')], ['C', 'C'], true],
  ['subframe-answer', [event('loadfail', { main: false }), click(0)], ['P', 0]],
  ['main-frame-close', [event('loadfail', { main: true }), event('window')], ['F', 'F']],
  ['timeout-abort', [event('timeout'), event('abort')], ['F', 'F']],
  ['duplicates', [click(0), click(1), event('gone'), event('timeout')], [0, 0, 0, 0]],
];
const fixed = patterns.flatMap((pattern, index) => paths.map(([label, events, expected, before = false]) => ({
  ...pattern, label: `choices-${index}-${label}`, events, expected, before,
})));
fixed.push(
  { label: 'missing-buttons-parent-close', ids: [0, 0], events: [event('parent')], expected: ['C'] },
  { label: 'abort-then-close', ...patterns[0], events: [event('abort'), event('window')], expected: ['C', 'C'] },
  { label: 'rejected-load', ...patterns[0], events: [event('reject'), event('window')], expected: ['F', 'F'] },
  { label: 'ready-disarms-timeout', ...patterns[0], events: [event('ready'), event('timeout'), event('parent')], expected: ['P', 'P', 'C'] },
  { label: 'non-numbers-and-non-integers', ...patterns[0],
    events: [click(0, true), click(NaN), click(Infinity), click(-Infinity), click(-0.5), click(0.5), click(-1), click(2), click(true), click({}), click(undefined), click(-0)],
    expected: ['P', 'P', 'P', 'P', 'P', 'P', 'P', 'P', 'P', 'P', 'P', -0] },
  { label: 'invalid-default-and-cancel', ...patterns[0], defaultId: '1', cancelId: Infinity,
    events: [event('window')], expected: ['C'] },
  { label: 'negative-zero-choices', ...patterns[0], defaultId: -0, cancelId: -0, ids: [-0, -0],
    events: [event('abort')], expected: ['C'] },
);

const baseline = [];
for (const fixture of fixed) {
  const [defaultId, cancelId] = fixture.ids;
  const answer = value => value === 'F' || value === 'P' ? value : result({
    response: value === 'C' ? cancelId : value, checkboxChecked: false,
  });
  const expected = [
    fixture.before || fixture.events.some(e => e.kind === 'reject')
      ? '-' : [fixture.buttons?.length || 1, bits(defaultId), bits(cancelId)].join(','),
    answer(fixture.before ? 'C' : 'P'),
    ...fixture.expected.map(answer),
  ].join(' ');
  const actual = await observe(pinned, fixture);
  assert.equal(actual.trace, expected, fixture.label);
  baseline.push(actual);
}

async function mutate(name, edit, replacement) {
  assert.equal(source.split(edit).length, 2, name);
  const factory = load(source.replace(edit, replacement));
  for (const [index, fixture] of fixed.entries()) {
    const actual = await observe(factory, fixture, true);
    if (actual.trace !== baseline[index].trace) {
      console.error(`JS mutant ${name}: killed by ${fixture.label}`);
      return;
    }
  }
  assert.fail(`surviving mutant ${name}`);
}

await mutate('escape-falls-back-to-default', '(buttons.length === 1 || defaultId !== 0 ? 0 : 1)', 'defaultId');
await mutate('coerce-numeric-strings',
  "typeof value === 'number' && Number.isInteger(value) && value >= 0 && value < count ? value : null",
  "(typeof value === 'number' || typeof value === 'string') && Number.isInteger(Number(value)) && Number(value) >= 0 && Number(value) < count ? Number(value) : null");
await mutate('settle-invalid-click', 'if (response !== null) finish({ response, checkboxChecked: false });',
  'finish({ response: response ?? cancelId, checkboxChecked: false });');
await mutate('null-is-cancellation', 'resolve(result);', 'resolve(result ?? cancelled);');
await mutate('last-event-wins', '      if (settled) return;\n', '');

let state = 235;
function next(max) {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return (state >>> 0) % max;
}
function candidate(count) {
  const choices = [undefined, '0', '1', false, {}, NaN, Infinity, -Infinity, -0, -1, count, 0.5,
    next(Math.max(1, count)), count - 1, 0, 1];
  return choices[next(choices.length)];
}
function seeded() {
  const count = next(8);
  const buttons = count || next(2) ? Array.from({ length: count }, (_, n) => String(n)) : undefined;
  const kinds = ['answer', 'answer', 'answer', 'answer', 'window', 'parent', 'abort', 'gone',
    'loadfail', 'loadfail', 'timeout', 'ready', 'reject'];
  const events = Array.from({ length: next(10) }, () => event(kinds[next(kinds.length)], {
    value: candidate(count), main: next(2) === 0, foreign: next(4) === 0,
  }));
  return { buttons, defaultId: candidate(count), cancelId: candidate(count), before: next(19) === 0, events };
}

const row = (label, { wire, trace }) => `${label}\t${wire}\t${trace}\n`;
process.stdout.write(fixed.map((fixture, i) => row(fixture.label, baseline[i])).join(''));
for (let start = 0; start < 20_000; start += 100) {
  let output = '';
  for (let n = start; n < start + 100; n++) output += row('seeded', await observe(pinned, seeded()));
  if (!process.stdout.write(output)) await new Promise(resolve => process.stdout.once('drain', resolve));
}
