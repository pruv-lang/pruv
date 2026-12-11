import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { setImmediate as settled } from 'node:timers/promises';

const [copy, executable, seedText, countText] = process.argv.slice(2);
const revision = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c';
const path = 'src/renderer/engine-import.ts';
const digest = 'd3df03cfe6c65a134ce488d2f9ece20ac6af1e671388a827d2ee94098b779f32';
const sha256 = value => createHash('sha256').update(value).digest('hex');
const bytes = copy ? readFileSync(join(copy, path)) : execFileSync('git', [
  '-C', process.env.LAIR_REPO ?? join(homedir(), 'Projects/lair'), 'show', revision + ':' + path,
]);
assert.equal(sha256(bytes), digest);
const source = bytes.toString().split('\n');
const code = stripTypeScriptTypes(source.slice(14, 353).join('\n')).replace('export function', 'function');
const expression = source[316].trim().match(/^const next = (.*);$/)[1];
assert.ok(code.includes(expression));
const scalar = new Function('event', 'items', 'at', 'return ' + expression);
const nativePolicy = 'at < 0 ? 0 : event.key === "ArrowDown" ? down(at, items.length) : up(at)';
const candidate = code.replace(expression, nativePolicy);
assert.notEqual(candidate, code);

function compile(program) {
  const names = [
    'document', 'Element', 'HTMLElement', 'MutationObserver', 'node', 'window',
    'openFrame', 'app', 'paneSession', 'newPaneNoFolder', 'paneDest',
    'ENGINE_IMPORT_ENGINES', 'ENGINE_LABELS', 'convoText', 'inputOpen',
    'closeContextMenuIn', 'messageOf', 'down', 'up',
  ];
  return new Function(...names, program + '\nreturn openEngineImport;');
}

function dialog(fixture, program, down, up) {
  const document = {};
  let nextId = 0;
  class Element {
    constructor(tag, classes = '', text = '') {
      this.tag = tag;
      this.id = nextId++;
      this.children = [];
      this.dataset = {};
      this.textContent = text;
      this.classes = new Set(classes.split(' ').filter(Boolean));
      this.attributes = new Map();
      this.listeners = new Map();
      this.classList = {
        contains: name => this.classes.has(name),
        toggle: (name, value) => value ? this.classes.add(name) : this.classes.delete(name),
      };
    }
    append(...kids) {
      for (const kid of kids) kid.parent = this;
      this.children.push(...kids);
    }
    prepend(kid) {
      kid.parent = this;
      this.children.unshift(kid);
    }
    replaceChildren(...kids) {
      for (const kid of this.children) {
        if (kid.includes(document.activeElement)) document.body.focus();
        kid.parent = undefined;
      }
      this.children.length = 0;
      this.append(...kids);
    }
    includes(element) {
      return this === element || this.children.some(kid => kid.includes(element));
    }
    setAttribute(name, value) { this.attributes.set(name, value); }
    closest(selector) {
      const field = { '[data-eimp-row]': 'eimpRow', '[data-eimp-source]': 'eimpSource',
        '[data-eimp-engine]': 'eimpEngine' }[selector];
      assert.ok(field, selector);
      return Object.hasOwn(this.dataset, field) ? this : this.parent?.closest(selector);
    }
    focus() { document.activeElement = this; }
    addEventListener(type, listener) {
      assert.ok(!this.listeners.has(type));
      this.listeners.set(type, listener);
    }
    dispatch(type, props = {}) {
      const event = {
        ...props, target: this, defaultPrevented: false,
        preventDefault() { this.defaultPrevented = true; },
      };
      for (let target = this; target; target = target.parent) target.listeners.get(type)?.(event);
      return event.defaultPrevented;
    }
  }
  const node = (...args) => new Element(...args);
  document.body = node('body');
  const opener = node('button');
  const buttons = node('div');
  const content = node('div');
  document.body.append(opener, buttons, content);
  opener.focus();
  const requests = [];
  const window = { lair: { async request(request) {
    requests.push(request);
    switch (request.kind) {
      case 'engine-import-sources':
        return { sources: ['first', 'second'].map(source => ({ engine: 'codex', source })) };
      case 'engine-import-list':
        return { items: request.source === 'first' ? fixture.items : fixture.reloaded ?? fixture.items };
      default:
        throw Error('unexpected request: ' + request.kind);
    }
  } } };
  const app = { snapshot: { engines: { codex: { state: 'ready' } }, projects: [] } };
  class MutationObserver { observe() {} }
  const open = program(document, Element, Element, MutationObserver, node, window,
    () => ({ buttons, content, closed: () => false }), app, () => null, () => false,
    () => ({ path: '/synthetic' }), ['codex'], { codex: 'Codex' }, key => key,
    () => true, () => {}, error => error.message, down, up);
  open({}, opener);
  return { document, opener, content, buttons, requests };
}

async function trace(fixture, program, down, up) {
  const { document, opener, content, buttons, requests } = dialog(fixture, program, down, up);
  await settled();
  const [choosers, , list] = content.children;
  const openButton = buttons.children[0];
  const rows = () => list.children.filter(row => Object.hasOwn(row.dataset, 'eimpRow'));
  const snapshot = defaultPrevented => ({
    defaultPrevented,
    focus: [document.activeElement.id, document.activeElement.dataset.thread ?? null],
    rows: rows().map(row => [row.dataset.thread, row.classList.contains('is-selected'),
      row.attributes.get('aria-selected')]),
    open: [openButton.disabled, openButton.textContent],
  });
  const states = [snapshot(false)];
  for (const action of fixture.actions) {
    if (action === 'reload') {
      const tabs = choosers.children[1].children;
      const tab = tabs.find(item => item.dataset.eimpSource === 'second');
      states.push(snapshot(tab.dispatch('click')));
      await settled();
      states.push(snapshot(false));
    } else if (typeof action === 'number') {
      const row = rows()[action];
      row.focus();
      states.push(snapshot(row.children[0].dispatch('click')));
    } else {
      const [key, isComposing] = Array.isArray(action) ? action : [action, false];
      const target = list.includes(document.activeElement) ? document.activeElement : list;
      states.push(snapshot(target.dispatch('keydown', { key, isComposing })));
    }
  }
  assert.ok(requests.every(request => request.kind !== 'engine-import-open'), fixture.name);
  assert.equal(requests.filter(request => request.kind === 'engine-import-list').length,
    fixture.actions.includes('reload') ? 2 : 1);
  return { openerId: opener.id, states, requests };
}

const Down = 'ArrowDown';
const Up = 'ArrowUp';
const items = (count, bound = []) => Array.from({ length: count }, (_, i) => ({
  thread: 't' + i, title: 'Thread ' + i, ...(bound.includes(i) ? { boundSessionId: 'bound' } : {}),
}));
const fixed = [
  { name: 'empty', items: items(0), actions: [Up, Down] },
  { name: 'single', items: items(1), actions: [Down, Down, Up, Up] },
  { name: 'initial-up', items: items(3), actions: [Up] },
  { name: 'initial-down', items: items(3), actions: [Down, Down, Down, Down, Up, Up, Up] },
  { name: 'click-and-bound-filter', items: items(5, [0, 2]), actions: [1, Up, Down, Down] },
  { name: 'reload-clears-selection', items: items(3), reloaded: items(4, [0]), actions: [2, 'reload', Up] },
  { name: 'composing-and-unrelated', items: items(3), actions: [[Down, true], 'Escape', 1, [Up, true], 'Tab', Down] },
  { name: 'all-bound', items: items(3, [0, 1, 2]), actions: [Up, Down] },
];
const pinned = compile(code);
const expectations = [
  [null, null, null],
  [null, 't0', 't0', 't0', 't0'],
  [null, 't0'],
  [null, 't0', 't1', 't2', 't2', 't1', 't0', 't0'],
  [null, 't3', 't1', 't3', 't4'],
  [null, 't2', null, null, 't1'],
  [null, null, null, 't1', 't1', 't1', 't2'],
  [null, null, null],
];
for (const [i, fixture] of fixed.entries()) {
  const { states, openerId } = await trace(fixture, pinned);
  for (const [j, state] of states.entries()) {
    const selected = expectations[i][j];
    assert.deepEqual(state.rows.filter(row => row[1]).map(row => row[0]), selected ? [selected] : [], fixture.name);
    for (const [thread, , aria] of state.rows) assert.equal(aria, String(thread === selected), fixture.name);
    assert.deepEqual(state.open, [!selected, 'convo.import.open'], fixture.name);
    if (state.defaultPrevented) assert.equal(state.focus[1], selected, fixture.name);
  }
  assert.ok(states[0].focus[0] === openerId);
  for (const [j, action] of fixture.actions.entries()) {
    const state = states[j + 1 + (fixture.actions.indexOf('reload') >= 0 && j > fixture.actions.indexOf('reload') ? 1 : 0)];
    const arrow = action === Up || action === Down;
    assert.equal(state.defaultPrevented, arrow && state.rows.length > 0, fixture.name);
    if ((i === 0 || i === 7) || (i === 6 && (j === 0 || j === 1))) {
      assert.deepEqual(state.focus, states[0].focus, fixture.name);
    }
  }
}
for (const [name, fixture, changed] of [
  ['wrap', fixed[3], 'at < 0 ? 0 : event.key === "ArrowDown" ? (at + 1) % items.length : (at + items.length - 1) % items.length'],
  ['down-two', fixed[3], 'at < 0 ? 0 : event.key === "ArrowDown" ? Math.min(at + 2, items.length - 1) : up(at)'],
  ['initial-up-last', fixed[2], 'at < 0 && event.key === "ArrowUp" ? items.length - 1 : (' + nativePolicy + ')'],
]) {
  const mutated = compile(code.replace(expression, changed));
  assert.notDeepEqual(await trace(fixture, mutated, (index, count) => Math.min(index + 1, count - 1),
    index => Math.max(0, index - 1)), await trace(fixture, pinned), name);
  console.error(`killed ${name} in ${fixture.name}`);
}

let seed = Number(seedText);
const count = Number(countText);
assert.ok(Number.isInteger(seed) && seed > 0 && seed <= 0xffffffff);
assert.ok(Number.isInteger(count) && count >= 20_000);
function next() {
  seed ^= seed << 13;
  seed ^= seed >>> 17;
  seed ^= seed << 5;
  return seed >>> 0;
}
const fixtures = [...fixed];
for (let n = 0; n < count; n += 10) {
  const size = next() % 17;
  const bound = Array.from({ length: size }, (_, i) => i).filter(() => next() % 4 === 0);
  const visible = size - bound.length;
  const actions = Array.from({ length: Math.min(10, count - n) }, () => {
    const choices = [Down, Up, Down, Up, [Down, true], 'Escape'];
    if (visible > 0) choices.push(next() % visible);
    return choices[next() % choices.length];
  });
  fixtures.push({ name: 'seeded-' + n, items: items(size, bound), actions });
}

const rows = new Map();
function expectedScalar(key, index, length) {
  const row = key === Down ? `down ${index} ${length}` : `up ${index}`;
  if (!rows.has(row)) rows.set(row, String(scalar({ key }, { length }, index)));
  return Number(rows.get(row));
}
const prepared = compile(candidate);
const expected = [];
for (const fixture of fixtures) {
  const result = await trace(fixture, pinned);
  assert.deepEqual(await trace(fixture, prepared, (index, length) => expectedScalar(Down, index, length),
    index => expectedScalar(Up, index)), result, fixture.name);
  expected.push(result);
}
for (const length of [1, 2, 3, Number.MAX_SAFE_INTEGER]) {
  for (const index of new Set([0, Math.max(0, length - 2), length - 1])) {
    expectedScalar(Down, index, length);
    expectedScalar(Up, index);
  }
}
// Large list positions are counts only. The DOM fixtures above stay small.
const virtualRows = [];
for (let i = 0; i < count; i++) {
  const length = 1 + (next() % (1 << 21)) * 2 ** 32 + next() % (2 ** 32 - 1);
  const index = [0, length - 1, Math.max(0, length - 2), next() % length][i % 4];
  for (const key of [Down, Up]) {
    const row = key === Down ? `down ${index} ${length}` : `up ${index}`;
    virtualRows.push([row, String(scalar({ key }, { length }, index))]);
  }
}
const inputs = [...rows, ...virtualRows];
const payload = inputs.map(([row]) => row).join('\n') + '\n';
console.error(`oracle ${digest}; fixtures ${sha256(JSON.stringify([payload, inputs, expected]))}; seed ${seedText}`);
console.error(`${fixtures.length} dialog traces including ${count} seeded actions; ${inputs.length} scalar cases`);

if (executable) {
  for (const lane of ['hand', 'port']) {
    const actual = execFileSync(executable, [lane], { input: payload, encoding: 'utf8', maxBuffer: 8 << 20 })
      .trimEnd().split('\n');
    assert.equal(actual.length, inputs.length, lane);
    const outputs = new Map();
    for (const [i, value] of actual.entries()) {
      const [row, wanted] = inputs[i];
      assert.equal(value, wanted, `${lane}, scalar row ${i}`);
      outputs.set(row, Number(value));
    }
    const lookup = row => {
      assert.ok(outputs.has(row), row);
      return outputs.get(row);
    };
    for (const [i, fixture] of fixtures.entries()) {
      const result = await trace(fixture, prepared, (index, length) => lookup(`down ${index} ${length}`),
        index => lookup(`up ${index}`));
      assert.deepEqual(result, expected[i], fixture.name);
    }
    console.error(`${lane}: ${inputs.length} scalar results and ${fixtures.length} dialog traces, zero differences`);
  }
}
process.stdout.write(payload);
