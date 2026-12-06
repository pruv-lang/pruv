import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const spans = [[95, 109], [115, 115], [122, 127], [130, 152], [158, 163],
  [166, 166], [173, 219], [225, 235]];
const [lair, cases] = process.argv.slice(2);
const source = readFileSync(join(lair, 'src/renderer/modals.ts'), 'utf8').split(/\r?\n/);
const excerpt = readFileSync(new URL('./lair-lines.ts', import.meta.url), 'utf8');
const lines = excerpt.split('\n');
let line = 0;
for (const [first, last] of spans) {
  for (let n = first; n <= last; n++) {
    assert.equal(lines[line++], source[n - 1], `modals.ts:${n}`);
  }
}
assert.deepEqual(lines.slice(line), ['']);
const js = stripTypeScriptTypes(excerpt).replace(/^export /gm, '');
const createModal = new Function('setInert', 'MutationObserver', 'Event', `
  ${js}
  return {stack, marked, focusables, topIn, blockBehind, isTopModal, openModal,
    focusWhenReady, onReturn: fn => { focusReturn = fn; }};
`);

class Element {
  nodeType = 1;
  tagName = 'BUTTON';
  style = {};
  children = [];
  attributes = new Set();
  listeners = new Map();
  isConnected = true;
  refuses = 0;
  hidden = false;
  constructor(doc, id) { this.ownerDocument = doc; this.id = id; }
  querySelectorAll() { return this.children; }
  querySelector() { return null; }
  closest() { return this.hidden ? this : null; }
  getClientRects() { return [1]; }
  hasAttribute(name) { return this.attributes.has(name); }
  contains(element) { return this === element || this.children.some(child => child.contains(element)); }
  addEventListener(key, fn) { this.listeners.set(key, fn); }
  removeEventListener(key, fn) {
    assert.equal(this.listeners.get(key), fn);
    this.ownerDocument.effects.push(['remove', this]);
    this.listeners.delete(key);
  }
  focus() {
    this.ownerDocument.effects.push(['focus', this]);
    if (this.refuses > 0) this.refuses--;
    else this.ownerDocument.activeElement = this;
  }
}

function document() {
  const doc = {
    effects: [], frames: [], querySelectorAll: () => [],
    defaultView: { dispatchEvent() {}, requestAnimationFrame: callback => doc.frames.push(callback) },
  };
  doc.body = new Element(doc, -1);
  doc.activeElement = doc.body;
  return doc;
}

function judge([op, ...args]) {
  const doc = document();
  const other = document();
  const inert = [];
  const m = createModal((element, reason, value) => {
    assert.equal(reason, 'modal');
    inert.push([element, value]);
  }, class { observe() {} disconnect() {} }, Event);
  const el = id => new Element(doc, id);
  const entry = (owner, id) => {
    const overlay = new Element(owner, id);
    return {overlay, root: overlay, previous: null};
  };
  switch (op) {
    case 'radio_keep': {
      const [groups, checked] = args;
      const root = el(-1);
      const forms = [el(-2), el(-3)];
      root.children = groups.map((g, i) => Object.assign(el(i), {
        tagName: g < 0 ? 'BUTTON' : 'INPUT',
        type: 'radio', name: String(Math.floor(g / 3)), checked: !!checked[i],
        form: forms[g % 3] ?? null,
      }));
      return m.focusables(root).map(item => item.id);
    }
    case 'top_in': {
      args[0].forEach((belongs, id) => m.stack.push(entry(belongs ? doc : other, id)));
      return m.topIn(doc)?.overlay.id ?? -1;
    }
    case 'want_children': {
      const [children, free, top] = args;
      const current = entry(doc, top);
      m.stack.push(current);
      doc.body.children = children.map((id, i) => {
        const element = id === top ? current.overlay : el(id);
        if (free[i]) element.attributes.add('data-lair-overlay-free');
        return element;
      });
      m.blockBehind();
      return inert.filter(([, value]) => value).map(([element]) => element.id);
    }
    case 'block_unmark':
    case 'block_mark': {
      const [want, marked] = args;
      const elements = new Map([...new Set([...want, ...marked])].map(id => [id, el(id)]));
      m.stack.push(entry(doc, null));
      doc.body.children = marked.map(id => elements.get(id));
      m.blockBehind();
      inert.length = 0;
      doc.body.children = want.map(id => elements.get(id));
      m.blockBehind();
      return inert.filter(([, value]) => value === (op === 'block_mark')).map(([element]) => element.id);
    }
    case 'is_top_modal': {
      const [top, has, body, contains] = args;
      const current = entry(doc, 0);
      m.stack.push(current);
      if (!top) m.stack.push(entry(doc, 1));
      doc.activeElement = has ? (body ? doc.body : el(2)) : null;
      if (contains && doc.activeElement && doc.activeElement !== doc.body) {
        current.overlay.children.push(doc.activeElement);
      }
      return +m.isTopModal(current.overlay);
    }
    case 'tab_wrap': {
      const [shift, active, count] = args;
      const root = el(-1);
      root.children = Array.from({length: count}, (_, i) => el(i));
      m.openModal(root, root, null);
      doc.activeElement = root.children[active] ?? doc.body;
      let prevented = false;
      root.listeners.get('keydown')({key: 'Tab', shiftKey: !!shift, preventDefault() { prevented = true; }});
      return prevented ? doc.activeElement.id : -1;
    }
    case 'release_focus': {
      const [released, wasTop, hasBelow, hasPrevious, belowContains, belowCount] = args;
      const previous = hasPrevious ? el(-1) : null;
      const below = el(-2);
      below.children = Array.from({length: belowCount}, (_, i) => el(i));
      if (previous && belowContains) {
        previous.hidden = true;
        below.children.push(previous);
      }
      if (hasBelow) m.openModal(below, below, null);
      doc.activeElement = previous;
      const current = el(-3);
      const close = m.openModal(current, current, null);
      if (!wasTop) {
        const above = el(-4);
        m.openModal(above, above, null);
      }
      m.onReturn(() => { doc.effects.push(['ready']); return null; });
      if (released) close();
      doc.effects.length = 0;
      close();
      const [cleanup, focus, ...rest] = doc.effects;
      assert.equal(rest.length, 0);
      if (!cleanup) return 0;
      assert.deepEqual(cleanup, ['remove', current]);
      if (!focus) return 1;
      if (focus[0] === 'ready') return 4;
      assert.equal(focus[0], 'focus');
      if (focus[1] === previous) return 2;
      assert.equal(focus[1], below.children[0]);
      return 3;
    }
    case 'focus_tries':
    case 'focus_wait':
    case 'frame_retry': {
      const target = el(0);
      if (op === 'focus_wait') {
        target.refuses = args[0] ? 0 : 1;
        m.focusWhenReady(target, args[1]);
        return +Boolean(doc.frames.length);
      }
      target.refuses = Infinity;
      if (op === 'focus_tries') {
        m.focusWhenReady(target);
        while (doc.frames.length) doc.frames.shift()();
        return doc.effects.length - 1;
      }
      const [has, body, tries] = args;
      m.focusWhenReady(target, tries);
      doc.activeElement = has ? (body ? doc.body : el(1)) : null;
      doc.effects.length = 0;
      doc.frames.shift()();
      if (!doc.effects.length) return -1;
      while (doc.frames.length) doc.frames.shift()();
      return doc.effects.length - 1;
    }
    default: throw new Error(`Unknown case: ${op}`);
  }
}

for (const test of JSON.parse(readFileSync(cases, 'utf8'))) {
  console.log(JSON.stringify(judge(test)));
}
