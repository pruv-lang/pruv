import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';

const source = readFileSync(process.argv[2]);
const seed = Number(process.argv[3]);
assert.equal(createHash('sha256').update(source).digest('hex'),
  '8baeac8fefab3dd94bcc1a3435ca151e9cf43d691a3a4d5b08fe0e45a44ff019');
const text = source.toString();
const limit = text.match(/^const ANCHOR_MISS_LIMIT = \d+;/m)?.[0];
const region = text.match(/^function watch\([\s\S]*?^function apply\(\): void \{[\s\S]*?^\}/m)?.[0];
assert.ok(limit && region, 'missing pinned anchor region');
// Erase only the TypeScript annotations of the extracted declarations.
const original = limit + '\n' + region.replaceAll('): void {', ') {')
  .replace('field: DictationField | null', 'field')
  .replace('let mode: Mode', 'let mode')
  .replace('let anchor: DictationField | null', 'let anchor');

function change(code, old, replacement) {
  assert.equal(code.split(old).length, 2, old);
  return code.replace(old, replacement);
}

const edgeExpression = "rect.right - scrollbar - 4 - (micClass.contains('is-multiline') && micClass.contains('is-resizable') ? 16 : 0)";
const alignment = 'Math.abs(elements.mic.getBoundingClientRect().right - expectedRight) <= 2';
const port = change(change(original, edgeExpression,
  "expectedRightOf(rect.right, scrollbar, micClass.contains('is-multiline') && micClass.contains('is-resizable'))"),
  alignment, 'aligned(elements.mic.getBoundingClientRect().right, expectedRight)');

const replay = process.argv[4] === 'replay' ? JSON.parse(readFileSync(0, 'utf8')) : null;
const cells = [];
function lookup(entry, ...inputs) {
  const key = [entry, ...inputs].join(' ');
  assert.ok(Object.hasOwn(replay, key), `missing replay scalar: ${key}`);
  return replay[key];
}
function decoded(token) {
  return token === 'nan' ? NaN : number(BigInt('0x' + token));
}
const word = new DataView(new ArrayBuffer(8));
function bits(x) {
  word.setFloat64(0, x);
  return word.getBigUint64(0);
}
function number(raw) {
  word.setBigUint64(0, raw);
  return word.getFloat64(0);
}
function scalar(x) {
  return Number.isNaN(x) ? 'nan' : bits(x).toString(16);
}
function expectedRightOf(right, scrollbar, resizable) {
  if (replay) return decoded(lookup('expected_right', bits(right).toString(16), bits(scrollbar).toString(16), Number(resizable)));
  const value = right - scrollbar - 4 - (resizable ? 16 : 0);
  cells.push(['expected_right', bits(right).toString(16), bits(scrollbar).toString(16),
    Number(resizable), scalar(value)]);
  return value;
}
function aligned(actual, expected) {
  if (replay) return lookup('aligned', bits(actual).toString(16), bits(expected).toString(16)) === '1';
  const value = Math.abs(actual - expected) <= 2;
  cells.push(['aligned', bits(actual).toString(16), bits(expected).toString(16), Number(value)]);
  return value;
}

function execute(code, fixture) {
  const frames = [];
  let events = [];
  let current;
  let frameId = 0;
  let applying = false;
  let scheduled = null;
  let resizeObserver = null;
  const record = (event, ...args) => events.push([event, ...args]);
  function classList(owner) {
    const classes = new Set();
    return {
      contains(name) { record('class read', owner, name); return classes.has(name); },
      add(...names) { record('class add', owner, ...names); names.forEach((n) => classes.add(n)); },
      remove(...names) { record('class remove', owner, ...names); names.forEach((n) => classes.delete(n)); },
      toggle(name, force) {
        record('class toggle', owner, name, force);
        if (force) classes.add(name);
        else classes.delete(name);
      },
      has: (name) => classes.has(name),
      set(name, active) {
        if (active) classes.add(name);
        else classes.delete(name);
      },
    };
  }
  function style(owner) {
    const values = new Map();
    return {
      left: '', top: '', visibility: '', width: '', height: '',
      getPropertyValue(name) { return values.get(name) ?? ''; },
      setProperty(name, value) { record('style set', owner, name, value); values.set(name, value); },
      removeProperty(name) { record('style remove', owner, name); values.delete(name); },
    };
  }
  function fieldRect() {
    const right = current.right ?? 120;
    const top = current.top ?? 10;
    return { left: right - 120, top, right, bottom: top + 48, width: 120, height: 48 };
  }
  class Input {}
  class TextArea {}
  function field(id, Type) {
    return Object.assign(new Type(), {
      id,
      classList: classList(id),
      style: style(id),
      getBoundingClientRect() { record('rect', id); return fieldRect(); },
    });
  }
  const anchors = { a: field('a', TextArea), b: field('b', TextArea), single: field('single', Input) };
  for (const anchor of Object.values(anchors)) {
    Object.defineProperties(anchor, {
      offsetWidth: { get() { record('offsetWidth', anchor.id); return 120; } },
      clientWidth: { get() { record('clientWidth', anchor.id); return 120 - (current.scrollbar ?? 0); } },
    });
  }

  const layer = { append(element) { record('append'); element.parentElement = layer; } };
  const mic = {
    hidden: true, classList: classList('mic'), style: style('mic'), parentElement: null,
    get offsetWidth() { record('offsetWidth', 'mic'); return 24; },
    get offsetHeight() { record('offsetHeight', 'mic'); return 20; },
    getBoundingClientRect() {
      record('rect', 'mic');
      return { right: current.actual ?? 116, top: current.micTop ?? 24 };
    },
  };
  const ui = { mic, pill: { hidden: true } };
  const deps = { fieldState: () => null, available: () => true, busy: () => null };
  const viewport = {
    get clientWidth() { record('viewport', 'width'); return 800; },
    get clientHeight() { record('viewport', 'height'); return 600; },
  };
  const globals = {
    ui, deps, anchors, expectedRightOf, aligned, HTMLInputElement: Input, HTMLTextAreaElement: TextArea,
    document: { documentElement: viewport },
    window: {
      addEventListener(name) { record('watch window', name); },
      removeEventListener(name) { record('unwatch window', name); },
    },
    ResizeObserver: class {
      constructor(callback) { resizeObserver = callback; }
      observe(anchor) { record('observe resize', anchor.id); }
      disconnect() { record('disconnect resize'); resizeObserver = null; }
    },
    IntersectionObserver: class {
      observe(anchor) { record('observe visibility', anchor.id); }
      disconnect() { record('disconnect visibility'); }
    },
    requestAnimationFrame(callback) {
      assert.equal(scheduled, null, 'overlapping frames');
      record('schedule', applying ? 'drift' : 'observer');
      scheduled = callback;
      return ++frameId;
    },
    roomResizableForFrame: () => Boolean(current.roomResizable),
    enabledForFrame: () => current.enabled ?? true,
    layerOf: () => layer,
    stillUsable: () => true,
    markRecording: () => {},
    build: () => ui,
  };
  const setup = `
    let focused, watched = null, observer = null, visibility = null, fieldVisible = null;
    let watching = false, anchorable = true, anchoredLast = null, anchorFailedFor = null;
    let frame = 0, anchorMissFrames = 0, elements = ui, roomResizable = false;
    const PROMPT_ID = 'prompt', coarse = { matches: false }, press = null;
    const anywhereSettings = () => ({ enabled: enabledForFrame(), button: true });
    const markRoom = () => { roomResizable = roomResizableForFrame(); };
  `;
  const control = vm.runInNewContext(setup + code + `
    ;({
      apply,
      focus(id) { focused = anchors[id]; },
      status() { return [anchorMissFrames, anchorFailedFor?.id ?? null, anchoredLast?.id ?? null]; },
    })
  `, globals);
  for (const sample of fixture) {
    current = sample;
    events = [];
    control.focus(current.anchor ?? 'a');
    if (current.hidden) mic.hidden = true;
    if ('multiline' in current) mic.classList.set('is-multiline', current.multiline);
    if ('resizable' in current) mic.classList.set('is-resizable', current.resizable);
    if (current.observer) resizeObserver();
    const callback = scheduled ?? control.apply;
    scheduled = null;
    applying = true;
    callback();
    applying = false;
    const [misses, failed, anchored] = control.status();
    frames.push({
      events, misses, failed, anchored, anchoredClass: mic.classList.has('is-anchored'),
      position: [mic.style.left, mic.style.top, mic.style.visibility],
    });
  }
  return frames;
}
const miss = { actual: 120 };
const repeat = (n) => Array.from({ length: n }, () => miss);
const low = number(bits(2) - 1n);
const high = number(bits(2) + 1n);
const classes = [false, true].flatMap((multiline) => [false, true].map((resizable) => ({
  multiline, resizable, scrollbar: 9, actual: multiline && resizable ? 91 : 107,
})));
const fixtures = new Map([
  ['eleventh', [{}, ...repeat(11), miss]],
  ['exact positive reset', [{}, ...repeat(10), { actual: 118 }, ...repeat(10)]],
  ['exact negative reset', [{}, ...repeat(10), { actual: 114 }, ...repeat(10)]],
  ['ineligible reset', [{}, ...repeat(10), { hidden: true }, ...repeat(10)]],
  ['adjacent', [{}, ...[low, 2, high, -low, -2, -high].map((actual) => ({ right: 4, actual }))]],
  ['classes', [{}, ...classes]],
  ['moved anchor', [{}, ...repeat(10), { anchor: 'b' }, { anchor: 'b', ...miss }]],
  ['vertical only and observer', [{}, { top: 70, micTop: 280, observer: true }]],
  ['single line', [{ anchor: 'single' }, { anchor: 'single', scrollbar: 12 }]],
]);

const witnesses = new Map();
for (const [name, fixture] of fixtures) {
  const expected = execute(original, fixture);
  assert.deepEqual(execute(port, fixture), expected, name);
  witnesses.set(name, expected);
}
const drift = (frame) => frame.events.some(([kind, reason]) => kind === 'schedule' && reason === 'drift');
const sustained = witnesses.get('eleventh');
assert.ok(sustained.slice(1, 11).every((frame, index) => frame.misses === index + 1 && drift(frame)));
assert.equal(sustained[11].misses, 11);
assert.equal(sustained[11].failed, 'a');
assert.equal(sustained[11].anchoredClass, false);
assert.deepEqual(sustained[11].position, ['92px', '34px', '']);
assert.equal(drift(sustained[11]), false);
assert.equal(sustained[12].misses, 0);
for (const name of ['exact positive reset', 'exact negative reset', 'ineligible reset']) {
  const trace = witnesses.get(name);
  assert.equal(trace[11].misses, 0, name);
  assert.equal(trace[11].failed, null, name);
  assert.equal(trace.at(-1).misses, 10, name);
}
assert.deepEqual(witnesses.get('adjacent').slice(1).map((step) => step.misses), [0, 0, 1, 0, 0, 1]);
for (const [index, frame] of witnesses.get('classes').slice(1).entries()) {
  const reads = frame.events.filter(([kind]) => ['rect', 'offsetWidth', 'clientWidth', 'viewport', 'class read'].includes(kind));
  assert.deepEqual(reads.slice(0, classes[index].multiline ? 9 : 8), [
    ['rect', 'a'], ['offsetWidth', 'a'], ['clientWidth', 'a'], ['viewport', 'width'], ['viewport', 'height'],
    ['class read', 'mic', 'is-anchored'], ['class read', 'mic', 'is-multiline'],
    ...(classes[index].multiline ? [['class read', 'mic', 'is-resizable']] : []), ['rect', 'mic'],
  ]);
  assert.equal(frame.misses, 0);
}
assert.equal(witnesses.get('moved anchor')[11].misses, 0);
assert.equal(witnesses.get('moved anchor')[11].anchored, 'b');
const vertical = witnesses.get('vertical only and observer')[1];
assert.equal(vertical.misses, 0);
assert.deepEqual(vertical.events.filter(([type]) => type === 'schedule'), [['schedule', 'observer']]);
const single = witnesses.get('single line')[1];
assert.equal(single.misses, 0);
assert.ok(!single.events.some(([type, owner]) => owner === 'single' && ['offsetWidth', 'clientWidth'].includes(type)));

if (replay) process.exit(0);
const hostCells = cells.length;
const mutants = [
  ['strict tolerance', 'exact positive reset', change(original, alignment, alignment.replace('<=', '<'))],
  ['early fallback', 'eleventh', change(original, '++anchorMissFrames >', '++anchorMissFrames >=')],
  ['unconditional deduction', 'classes', change(original, edgeExpression, 'rect.right - scrollbar - 4 - 16')],
  ['no alignment reset', 'exact negative reset', change(original, `if (${alignment}) anchorMissFrames = 0;`,
    `if (${alignment}) {}`)],
];
for (const [name, witness, code] of mutants) {
  assert.notDeepEqual(execute(code, fixtures.get(witness)), witnesses.get(witness), name);
  console.error(`killed: ${name} (${witness})`);
}

for (const value of [-0, 0, -Number.MIN_VALUE, Number.MAX_VALUE, -Number.MAX_VALUE,
  2 ** 57, Infinity, -Infinity, NaN]) {
  expectedRightOf(value, 0, false);
  expectedRightOf(value, value, true);
  expectedRightOf(value, 2, true);
  aligned(value, value);
  aligned(value, 0);
  aligned(0, value);
}
// At this precision 8 rounds away before the -4; combining deductions changes the result.
const largeRight = 2 ** 57;
const ordered = expectedRightOf(largeRight, 8, true);
assert.equal(ordered, largeRight - 16);
assert.notEqual(ordered, largeRight - (8 + 4 + 16));

let state = seed >>> 0;
function next() {
  state = (Math.imul(1664525, state) + 1013904223) >>> 0;
  return state;
}
function raw() {
  return (BigInt(next()) << 32n) | BigInt(next());
}
for (let i = 0; i < 20000; i++) {
  const right = i % 3 === 0 ? number(raw()) : next() / 2 ** 32 * 3840;
  const scrollbar = i % 3 === 0 ? number(raw()) : next() / 2 ** 32 * 40;
  const expected = expectedRightOf(right, scrollbar, (next() & 0x100) !== 0);
  const actual = i % 3 === 0 ? number(raw()) : expected + (next() / 2 ** 32 - 0.5) * 8;
  aligned(actual, expected);
}
const frameCount = [...fixtures.values()].reduce((sum, sequence) => sum + sequence.length, 0);
console.error(`host: ${fixtures.size} sequences, ${frameCount} ordered frame traces, 4/4 mutants killed; seed ${seed}`);
process.stdout.write(String(hostCells) + '\n' + cells.map((row) => row.join(' ')).join('\n') + '\n');
