import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { setImmediate } from 'node:timers/promises';

const [blob, ...lanes] = process.argv.slice(2);
const original = readFileSync(blob, 'utf8');
const target = 'Math.min(shown, matched.length)';
const changed = (before, after) => {
  assert.equal(original.split(before).length, 2, before);
  return original.replace(before, after);
};

function compile(source) {
  const body = source.replace(/^import .*;\r?$/gm, '').replace(/^export /gm, '');
  return new Function('node', 't', 'closeContextMenuIn', 'browserImportAvailable',
    'setTimeout', 'clearTimeout', 'displayed', stripTypeScriptTypes(body) + '\nreturn createLoginsPane;');
}

const oracle = compile(original);
const adapted = compile(changed(target, 'displayed(shown, matched.length)'));
const mutants = {
  cursor: compile(changed(target, 'shown')),
  unfiltered: compile(changed(target, 'Math.min(shown, data.items.length)')),
  early: compile(changed('if (shown >= matched.length) more.remove();',
    'if (shown + PAGE >= matched.length) more.remove();')),
};

const NO_CHILDREN = Object.freeze([]);
class Element {
  children = NO_CHILDREN;
  parent = null;
  dataset = {};
  events = undefined;
  value = '';
  hidden = false;

  constructor(doc, classes, text) {
    this.ownerDocument = doc;
    this.classes = classes;
    this.textContent = text;
  }

  setAttribute() {}

  addEventListener(event, callback) {
    (this.events ??= {})[event] = callback;
  }

  dispatch(event) {
    this.events?.[event]?.({ target: this });
  }

  append(...children) {
    if (this.children === NO_CHILDREN) this.children = [];
    for (const child of children) {
      child.remove();
      child.parent = this;
      this.children.push(child);
    }
  }

  detach() {
    this.parent = null;
    if (this.contains(this.ownerDocument.activeElement)) this.ownerDocument.activeElement = null;
  }

  remove() {
    if (!this.parent) return;
    const parent = this.parent;
    parent.children.splice(parent.children.indexOf(this), 1);
    this.detach();
  }

  replaceChildren(...children) {
    for (const old of this.children) old.detach();
    this.children = NO_CHILDREN;
    this.append(...children);
  }

  hasClass(name) {
    return this.classes.split(' ').includes(name);
  }

  contains(element) {
    for (let current = element; current; current = current.parent) if (current === this) return true;
    return false;
  }

  closest(selector) {
    for (let current = this; current; current = current.parent) {
      if (current.hasClass(selector.slice(1))) return current;
    }
    return null;
  }

  querySelector(selector) {
    const name = selector.slice(1);
    for (const child of this.children) {
      const found = child.hasClass(name) ? child : child.querySelector(selector);
      if (found) return found;
    }
    return null;
  }

  querySelectorAll(selector) {
    const name = selector.slice(1);
    const nodes = [];
    function visit(node) {
      for (const child of node.children) {
        if (child.hasClass(name)) nodes.push(child);
        visit(child);
      }
    }
    visit(this);
    return nodes;
  }

  focus() {
    if (this.ownerDocument.root.contains(this)) this.ownerDocument.activeElement = this;
  }
}

const templates = new Map();
const larger = 913;
function fixture(size) {
  if (!templates.has(size)) {
    templates.set(size, {
      state: 'ready', backend: 'fixture', never: [],
      items: Array.from({ length: size }, (_, index) => {
        // Interleave matching and nonmatching items instead of testing only prefix filters.
        const i = index % 2 === 0 ? index / 2 : size - (index + 1) / 2;
        return {
          id: `row-${i}`, origin: `https://vault-${i}.invalid`,
          username: [i < 300 ? 'group-300' : '', i < 301 ? 'group-301' : '',
            i < 601 ? 'group-601' : ''].join(' '),
          lastUsedAt: null, password: true, code: false,
        };
      }),
    });
  }
  return templates.get(size);
}

async function replay(factory, test, displayed) {
  const events = [];
  const doc = { activeElement: null };
  const fallback = new Element(doc, 'fallback', 'Fallback');
  const node = (_tag, classes = '', text = '') => new Element(doc, classes, text);
  const timers = new Map();
  let time = 0;
  let nextTimer = 0;
  let size = test.size;
  let loads = 0;
  const t = (key, args) => {
    if (key === 'browser.import.shown') {
      events.push(args);
      return `Shown ${args.shown} of ${args.total}`;
    }
    return key;
  };
  const pane = factory(node, t, () => {}, () => false, (callback, delay) => {
    const token = ++nextTimer;
    timers.set(token, { callback, at: time + delay });
    return token;
  }, token => timers.delete(token), displayed)({
    source: () => ({ list: async () => { loads++; return fixture(size); } }),
    fallbackFocus: () => fallback,
  });
  doc.root = node('main');
  doc.root.append(pane.el, fallback);
  const search = pane.el.querySelector('.browser-history-search');
  const searchBar = pane.el.querySelector('.browser-history-bar');
  const body = pane.el.querySelector('.browser-vault-body');

  const snapshots = [];
  let appends = 0;
  let rowsAppended = 0;
  for (const action of [{ op: 'load' }, ...test.actions]) {
    let label;
    if (action.op === 'load') {
      size = action.size ?? size;
      pane.load();
      // The synthetic vault settles synchronously through then/catch/finally microtasks.
      await setImmediate();
    } else if (action.op === 'click') {
      const more = pane.el.querySelector('.browser-import-more');
      if (more) {
        [label] = more.children;
        const list = pane.el.querySelector('.browser-vault-list');
        const previous = list.children.length;
        more.children[1].focus();
        more.children[1].dispatch('click');
        assert.equal(pane.el.querySelector('.browser-vault-list'), list, 'incremental append replaced list');
        appends++;
        rowsAppended += list.children.length - previous;
      }
    } else if (action.op === 'type') {
      search.value = action.query;
      search.dispatch('input');
    } else if (action.op === 'tick') {
      const target = time + action.ms;
      for (const [id, timer] of timers) {
        if (timer.at > target) continue;
        timers.delete(id);
        time = timer.at;
        timer.callback();
      }
      time = target;
    } else if (action.op === 'reset') {
      pane.reset();
    } else {
      throw new Error(`unknown fixture action: ${action.op}`);
    }
    const more = body.querySelector('.browser-import-more');
    const list = body.querySelector('.browser-vault-list');
    snapshots.push({
      rows: list?.children.map(row => row.dataset.id) ?? [],
      translations: events.splice(0),
      visibleLabel: more?.children[0].textContent ?? null,
      clickLabel: label?.textContent ?? null,
      detachedClickLabel: Boolean(label && !pane.el.contains(label)),
      button: Boolean(more?.children[1]),
      focused: doc.activeElement?.dataset.id ?? (doc.activeElement === fallback ? 'fallback' : null),
      empty: body.querySelector('.browser-library-empty')?.textContent ?? null,
      search: searchBar.hidden ? null : search.value,
      loads,
    });
  }
  pane.dispose();
  return { snapshots, appends, rowsAppended };
}

const click = { op: 'click' };
const reset = { op: 'reset' };
const type = query => ({ op: 'type', query });
const tick = ms => ({ op: 'tick', ms });
const load = size => ({ op: 'load', size });
const fixed = [299, 300, 301, 599, 600, 601, 901].map(size => ({
  name: `initial-${size}`, size, actions: [click, click, click],
  matches: size,
}));
for (const [query, matches] of [['missing', 0], ['group-300', 300],
  ['group-301', 301], ['group-601', 601]]) {
  // Include whitespace and case so the judge uses the real normalization and debounce path.
  fixed.push({
    name: `filtered-${matches}`, size: larger,
    actions: [click, type(` ${query.toUpperCase()} `), tick(149), tick(1), click, click, reset, load(larger)],
    matches, filtered: true,
  });
}
fixed.push({
  name: 'reset-cancels-debounce', size: larger,
  actions: [click, type('missing'), tick(149), reset, load(601), tick(1), click, click],
});
fixed.push({
  name: 'reload-keeps-cursor', size: 901, actions: [click, load(601), click, click],
});

const seed = 0xa4f0d042;
let random = seed;
function draw(modulus) {
  random ^= random << 13;
  random ^= random >>> 17;
  random ^= random << 5;
  return (random >>> 0) % modulus;
}

const sizes = [301, 302, 333, 413, 598, 599, 600, 601, 602, 710, 897, 901, larger];
const queries = ['missing', 'group-300', 'group-301', 'group-601', 'Row', ''];
function generated(index) {
  const size = sizes[draw(sizes.length)];
  const actions = [click];
  switch (draw(4)) {
    case 0: actions.push(...Array.from({ length: draw(3) }, () => click)); break;
    case 1: actions.push(type(queries[draw(queries.length)]), tick(150), click); break;
    case 2: actions.push(load(sizes[draw(sizes.length)]), click); break;
    case 3: actions.push(type('missing'), reset, load(sizes[draw(sizes.length)]), tick(150), click); break;
  }
  return { name: `seed-${index}`, size, actions };
}

function adapter(invoke) {
  const targetMax = 2n ** 64n - 1n;
  return (shown, matched) => {
    if (![shown, matched].every(value => Number.isSafeInteger(value) && value >= 0 && !Object.is(value, -0)
        && BigInt(value) <= targetMax)) {
      return Math.min(shown, matched);
    }
    return invoke(shown, matched);
  };
}
for (const inputs of [[Number.MAX_SAFE_INTEGER + 1, 300], [4.5, 5], [-0, 0], [-1, 3], [NaN, 300]]) {
  assert.ok(Object.is(adapter(() => assert.fail('invalid native count'))(...inputs), Math.min(...inputs)));
}

const killed = new Map();
for (const test of fixed) {
  const expected = await replay(oracle, test);
  if (test.matches !== undefined) {
    const batch = test.filtered ? expected.snapshots.slice(4, 7) : expected.snapshots;
    const rows = fixture(test.size).items
      .filter(item => !test.filtered || Number(item.id.slice(4)) < test.matches).map(item => item.id);
    assert.deepEqual(batch.at(-1).rows, rows, test.name);
    for (const view of batch) {
      const count = view.translations.at(-1);
      if (count) {
        assert.deepEqual(count, { shown: view.rows.length, total: test.matches }, test.name);
        assert.equal(view.clickLabel ?? view.visibleLabel, `Shown ${count.shown} of ${count.total}`);
      }
      if (view.clickLabel) {
        assert.equal(view.focused, view.rows[Math.floor((view.rows.length - 1) / 300) * 300]);
        assert.equal(view.detachedClickLabel, view.rows.length === test.matches);
      }
    }
    if (test.filtered) {
      assert.equal(expected.snapshots[3].rows.length, 600, 'filter fired before debounce');
      assert.equal(expected.snapshots.at(-2).rows.length, 0, 'reset left rows');
      assert.equal(expected.snapshots.at(-1).rows.length, 300, 'reload kept the old cursor');
    }
  }
  if (test.name === 'reset-cancels-debounce') {
    assert.deepEqual(expected.snapshots.map(view => view.rows.length), [300, 600, 600, 600, 0, 300, 300, 600, 601]);
  }
  if (test.name === 'reload-keeps-cursor') {
    assert.deepEqual(expected.snapshots.map(view => view.rows.length), [300, 600, 600, 601, 601]);
  }
  for (const [name, mutant] of Object.entries(mutants)) {
    if (!killed.has(name) && JSON.stringify(await replay(mutant, test)) !== JSON.stringify(expected)) {
      killed.set(name, test.name);
    }
  }
}
assert.equal(killed.size, Object.keys(mutants).length);
console.log(`JS mutations: ${JSON.stringify(Object.fromEntries(killed))}`);

const randomCount = Number(process.env.LMAP_RANDOM ?? 20_000);
const cases = [...fixed, ...Array.from({ length: randomCount }, (_, i) => generated(i))];
let appends = 0;
let rows = 0;
let calls = 0;
for (let start = 0; start < cases.length; start += 250) {
  const batch = cases.slice(start, start + 250);
  const pairs = [];
  const expected = [];
  for (const test of batch) {
    const original = await replay(oracle, test);
    appends += original.appends;
    rows += original.rowsAppended;
    expected.push(original);
    const observed = await replay(adapted, test, adapter((shown, matched) => {
      pairs.push([shown, matched]);
      return Math.min(shown, matched);
    }));
    assert.deepEqual(observed, original, test.name);
  }
  calls += pairs.length;
  const input = pairs.map(pair => pair.join(' ')).join('\n') + '\n';
  for (const lane of lanes) {
    const { status, stdout, stderr, error } = spawnSync(lane, { input, encoding: 'utf8' });
    if (status !== 0) throw new Error(`${lane}: ${error ?? stderr}`);
    const values = stdout.trim().split('\n').map(Number);
    assert.equal(values.length, pairs.length, lane);
    let i = 0;
    for (const [index, test] of batch.entries()) {
      const observed = await replay(adapted, test, adapter((shown, matched) => {
        assert.deepEqual([shown, matched], pairs[i], `${lane}: ${test.name}, invocation ${i}`);
        const result = values[i++];
        assert.equal(result, Math.min(shown, matched), `${lane}: ${test.name}, count ${i}`);
        return result;
      }));
      assert.deepEqual(observed, expected[index], `${lane}: ${test.name}`);
    }
    assert.equal(i, pairs.length, lane);
  }
}
console.log(`seed 0x${seed.toString(16)}: ${fixed.length} fixed + ${randomCount} seeded full traces per lane; `
  + `${lanes.length} native lanes, ${calls} native count calls, ${appends} DOM append events, ${rows} rows appended per lane`);
