import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const [source, output, lane] = process.argv.slice(2);
const read = (name) => readFileSync(join(source, name), 'utf8');
const mail = read('reply-mail.ts');
const extras = read('reply-extras.ts');
const lines = mail.split('\n');
const originalUpdate = lines.slice(71, 73).join('\n');
assert.equal(mail.split(originalUpdate).length, 2);
const addition = lines[72].match(/^\s*size \+= (.+);$/)[1];
const baseline = new Function('size', 'text', `return size + (${addition})`);
const observe = lines[180];
assert.equal(mail.split(observe).length, 2);
const patched = (from, end, next) => [
  `    const end = spanEnd(size, ${end});`,
  `    if (child.nodeType === 1) spans.push({ el: child as Element, from: ${from}, until: end });`,
  `    size = ${next};`,
].join('\n');
const port = patched('size', 'text.length', 'end');
const asScript = (ts) => stripTypeScriptTypes(ts
  .replace(/^(?:import |export type \{).*;\r?$/gm, '').replace(/^export /gm, ''));

class Text {
  nodeType = 3;
  constructor(text) { this.nodeValue = text; }
  get textContent() { return this.nodeValue; }
}

class Element {
  nodeType = 1;
  childNodes = [];
  attributes = new Map();
  dataset = {};
  listeners = new Map();
  className = '';
  classList = {
    contains: (name) => this.className.split(/\s+/).includes(name),
    add: (name) => { this.className += ' ' + name; },
  };

  constructor(tag, ...children) {
    this.tagName = tag.toUpperCase();
    this.append(...children);
  }

  append(...children) {
    for (const entry of children) {
      const child = typeof entry === 'string' ? new Text(entry) : entry;
      child.parent = this;
      this.childNodes.push(child);
    }
  }

  get textContent() { return this.childNodes.map((child) => child.textContent).join(''); }
  set textContent(text) { this.childNodes = []; this.append(text); }
  hasAttribute(name) { return this.attributes.has(name); }
  getAttribute(name) { return this.attributes.get(name) ?? null; }
  addEventListener(event, listener) { this.listeners.set(event, listener); }

  querySelectorAll(selector) {
    const selectors = selector.split(',').map((part) => part.trim());
    const matches = (child, part) => {
      if (part.startsWith('[')) return child.hasAttribute(part.slice(1, -1));
      if (part.startsWith('.')) return child.classList.contains(part.slice(1));
      return child.tagName.toLowerCase() === part;
    };
    return this.childNodes.flatMap((child) => child.nodeType === 1
      ? [...(selectors.some((part) => matches(child, part)) ? [child] : []), ...child.querySelectorAll(selector)]
      : []);
  }

  querySelector(selector) { return this.querySelectorAll(selector)[0] ?? null; }

  before(element) {
    element.parent = this.parent;
    this.parent.childNodes.splice(this.parent.childNodes.indexOf(this), 0, element);
  }

  remove() {
    this.parent.childNodes.splice(this.parent.childNodes.indexOf(this), 1);
    this.parent = undefined;
  }
}

const element = (tag, ...children) => new Element(tag, ...children);
const subject = '회의 e\u0301 📨';
const recipient = 'person@example.test';
const bodyText = '안녕하세요 🐢\n보고 e\u0301 드립니다.';

function fixture(kind) {
  const prefix = new Text('Preface 😀\n');
  const ignored = element('button', 'Ignore: 🥳');
  const empty = element('span');
  const header = element('p', `To: ${recipient}`, element('br'), `Subject: ${subject}   `);
  const content = element('p', '  ', element('br'), 'Body:', element('br'), '안녕하세요 🐢',
    element('br'), element('em', '보고 e\u0301 드립니다.'), '  ');
  const suffix = element('h2', 'Afterward 😀');
  const tail = new Text('Tail e\u0301');
  const nodes = [prefix, ignored, empty, header, content, suffix, tail];
  const fragments = [
    prefix.nodeValue, '', '', `\nTo: ${recipient}\nSubject: ${subject}   \n`,
    `\n  \nBody:\n${bodyText}  \n`, '\n\u0001\n\nAfterward 😀\n\u0001\n', tail.nodeValue,
  ];
  if (kind === 'mixed') {
    const mixed = element('p', 'Unrelated preface', element('br'), ...header.childNodes);
    nodes[3] = mixed;
    fragments[3] = '\nUnrelated preface' + fragments[3];
  }
  if (kind === 'link') {
    const link = element('a', '보고 e\u0301 드립니다.');
    link.attributes.set('href', 'https://example.test/details');
    content.childNodes[6] = element('em', link);
  }
  return { root: element('div', ...nodes), nodes, fragments };
}

const pairKey = (start, units) => `${start} ${units}`;
const pairs = new Map();
const guard = (start, units, native, maximum = Number.MAX_SAFE_INTEGER) => (
  Number.isSafeInteger(start) && start >= 0 && Number.isSafeInteger(units) && units >= 0
    && start <= maximum && units <= maximum - start ? native(start, units) : start + units
);
const refused = () => assert.fail('out-of-range pair crossed the host boundary');
for (const [start, units, maximum] of [
  [Number.MAX_SAFE_INTEGER, 2, undefined], [Number.MAX_SAFE_INTEGER + 1, 3, undefined],
  [4294967295, 1, 4294967295], [2.5, 1, undefined], [-1, 0, undefined],
]) assert.equal(guard(start, units, refused, maximum), baseline(start, { length: units }));

function checkHost(update, native) {
  const copied = [];
  const mailActions = new WeakMap();
  let parsed;
  let count = 0;
  const context = {
    document: { createElement: element },
    window: { lair: { remote: { mode: 'remote' }, appInfo: { version: 'desktop' } } },
    t: (key) => key,
    toast: () => assert.fail('unexpected toast'),
    mailActions,
    copyReplyText: (value) => copied.push(value),
    REPLY_IMAGE_LIMIT: 10,
    TextEncoder,
    replyFiles: () => null,
    producedPaths: () => [],
    replySources: () => null,
    observe: (value) => { parsed = value; },
    spanEnd: (start, units) => { count++; return guard(start, units, native); },
  };
  const body = mail.replace(originalUpdate, update).replace(observe, observe + '\n  observe(parsed);');
  const app = runInNewContext(asScript(body) + '\n' + asScript(extras) + '\nreplyExtras;', context);

  for (const kind of ['plain', 'mixed', 'link']) {
    const { root, nodes, fragments } = fixture(kind);
    count = 0;
    parsed = undefined;
    copied.length = 0;
    assert.equal(app({ id: 'session' }, { id: 'turn' }, root, {}), null);
    if (update !== originalUpdate) assert.equal(count, nodes.length, 'one sum for every top-level child');
    assert.equal(parsed.full, fragments.join(''), `${kind}: flattened text`);
    const indices = nodes.map((node, i) => node.nodeType === 1 ? i : null).filter((i) => i !== null);
    assert.equal(parsed.spans.length, indices.length);
    for (const [i, index] of indices.entries()) {
      const span = parsed.spans[i];
      assert.equal(span.el, nodes[index], 'span identity');
      assert.equal(span.from, fragments.slice(0, index).join('').length, 'start in UTF-16');
      assert.equal(span.until, fragments.slice(0, index + 1).join('').length, 'end in UTF-16');
    }
    assert.equal(parsed.mail.subject, subject);
    assert.equal(parsed.mail.body, bodyText);
    if (kind !== 'plain') {
      assert.equal(root.childNodes.length, nodes.length);
      nodes.forEach((node, i) => assert.equal(root.childNodes[i], node, 'refusal preserves order and identity'));
      continue;
    }
    const card = root.childNodes[3];
    const expected = [nodes[0], nodes[1], nodes[2], card, nodes[5], nodes[6]];
    assert.equal(root.childNodes.length, expected.length);
    expected.forEach((node, i) => assert.equal(root.childNodes[i], node, 'replacement preserves neighbors'));
    assert.equal(card.dataset.role, 'reply-mail');
    assert(card.classList.contains('rx-mail-full'));
    assert.equal(card.childNodes[0].childNodes[1].textContent, recipient);
    assert.equal(card.childNodes[1].childNodes[1].textContent, subject);
    assert.equal(card.childNodes[2].textContent, bodyText);
    mailActions.get(card).copyBody();
    mailActions.get(card).copySubject();
    card.childNodes[3].childNodes[0].listeners.get('click')();
    assert.deepEqual(copied, [bodyText, subject, bodyText]);
    assert.equal(nodes[3].parent, undefined);
    assert.equal(nodes[4].parent, undefined);
  }
}

const fixed = [[0, 0], [0, 2], [2, 0], [4294967295, 1], [2 ** 52, 2 ** 52 - 1],
  [Number.MAX_SAFE_INTEGER, 0], [0, Number.MAX_SAFE_INTEGER], [Number.MAX_SAFE_INTEGER - 1, 1]];
let seed = 0x9b442f13;
function random() {
  seed ^= seed << 13;
  seed ^= seed >>> 17;
  seed ^= seed << 5;
  return seed >>> 0;
}
const wide = () => (random() & 0x1fffff) * 2 ** 32 + random();
const mixed = Array.from({ length: 20000 }, (_, i) => {
  const start = i % 2 === 0 ? random() % 4096 : wide();
  const available = Number.MAX_SAFE_INTEGER - start;
  return [start, (i % 3 === 0 ? random() % 8192 : wide()) % (available + 1)];
});

if (!lane) {
  checkHost(originalUpdate, refused);
  checkHost(port, (start, units) => {
    const value = baseline(start, { length: units });
    pairs.set(pairKey(start, units), value);
    return value;
  });
  for (const [label, update] of [
    ['UTF-8 bytes', patched('size', 'new TextEncoder().encode(text).length', 'end')],
    ['skip text advance', patched('size', 'text.length', 'child.nodeType === 1 ? end : size')],
    ['updated start', patched('end', 'text.length', 'end')],
  ]) {
    // Every mutant runs the complete fixture. Only comparison failures count as kills.
    assert.throws(() => checkHost(update, (start, units) => baseline(start, { length: units })),
      { code: 'ERR_ASSERTION' }, label);
    console.log(`KILL ${label}`);
  }
  const input = [...fixed, ...mixed].map(([start, units]) => pairKey(start, units));
  const expected = [...fixed, ...mixed].map(([start, units]) => baseline(start, { length: units }));
  writeFileSync(join(output, 'input.txt'), [...input, ...pairs.keys()].join('\n') + '\n');
  writeFileSync(join(output, 'mixed.txt'), input.slice(fixed.length).join('\n') + '\n');
  writeFileSync(join(output, 'expected.txt'), [...expected, ...pairs.values()].join('\n') + '\n');
  console.log(`PASS oracle: seed 0x9b442f13, ${fixed.length} fixed + ${mixed.length} seeded + ${pairs.size} host pairs, 3 DOM fixtures`);
} else {
  const keys = readFileSync(join(output, 'input.txt'), 'utf8').trimEnd().split('\n');
  const values = readFileSync(lane, 'utf8').trimEnd().split('\n');
  keys.forEach((key, i) => pairs.set(key, Number(values[i])));
  checkHost(port, (start, units) => {
    assert(pairs.has(pairKey(start, units)), 'host pair missing from lane output');
    return pairs.get(pairKey(start, units));
  });
  console.log('PASS lane DOM fixtures and copy actions');
}
