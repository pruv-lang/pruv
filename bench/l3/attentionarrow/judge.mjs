import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const source = readFileSync(process.argv[2], 'utf8');
const declaration = /^export function wireAttention\(\) \{[\s\S]*?^\}/m.exec(source);
assert.ok(declaration, 'missing pinned wireAttention declaration');
// Erase the export and the sole TypeScript annotation in the pinned declaration.
const js = declaration[0].replace(/^export /, '').replace('querySelectorAll<HTMLElement>', 'querySelectorAll');

function load(handler) {
  return new Function(
    'el', 'HTMLElement', 'document', 'window', 'onKeysChange', 'renderAttention',
    'onSettingsClose', 'onRemoteScreenClosed',
    handler + '\nwireAttention();',
  );
}

function invoke(register, line) {
  const [key, bitsText, activeKind, countText, index] = line.split(' ');
  const bits = Number(bitsText);
  const trace = [];
  const keydown = new Map();

  class HTMLElement {
    constructor(identity, open = false) {
      this.identity = identity;
      this.classList = { contains: token => open && token === 'attention-open' };
    }
    addEventListener(type, listener) {
      if (type === 'keydown') {
        keydown.set(this.identity, listener);
      }
    }
    focus() {
      trace.push(`focus:${this.identity}`);
    }
  }
  const rows = Array.from({ length: Number(countText) }, (_, i) => new HTMLElement(`row-${i}`, true));
  const body = new HTMLElement('attention-body');
  const plain = new HTMLElement('non-row');
  const detached = new HTMLElement('detached', true);
  body.contains = element => element === body || element === plain || rows.includes(element);
  body.querySelectorAll = selector => {
    assert.equal(selector, '.attention-open');
    trace.push('query');
    return rows;
  };
  const active = { body, row: rows[Number(index)], plain, detached, alien: {} }[activeKind];
  assert.ok(active, `invalid fixture active element: ${line}`);
  const elements = new Map([
    [body.identity, body],
    ...['attention-btn', 'attention-mark-all', 'attention-panel'].map(id => [id, new HTMLElement(id)]),
  ]);
  const el = id => {
    if (id === body.identity) trace.push('body');
    assert.ok(elements.has(id), `unexpected observed element: ${id}`);
    return elements.get(id);
  };
  const noop = () => {};
  const doc = {
    get activeElement() {
      trace.push('active');
      return active;
    },
    addEventListener: noop,
  };
  register(el, HTMLElement, doc, { addEventListener: noop }, () => noop, noop, noop, noop);
  assert.equal(keydown.size, 1);
  keydown.get('attention-panel')({
    key: { down: 'ArrowDown', up: 'ArrowUp', other: 'Enter' }[key],
    altKey: Boolean(bits & 1),
    ctrlKey: Boolean(bits & 2),
    metaKey: Boolean(bits & 4),
    shiftKey: Boolean(bits & 8),
    preventDefault() { trace.push('prevent'); },
  });
  return trace.join(' ');
}

function replaceOnce(original, replacement) {
  assert.equal(js.split(original).length, 2, `mutation marker: ${original}`);
  return load(js.replace(original, replacement));
}

const fixtures = JSON.parse(readFileSync(0, 'utf8'));
const original = load(js);
const traces = fixtures.map(({ input }) => invoke(original, input));
for (const [i, { label, expected }] of fixtures.entries()) {
  if (expected !== undefined) assert.equal(traces[i], expected, label);
}
const mutants = {
  'direction reversal': replaceOnce("event.key === 'ArrowDown' ? 1 : -1", "event.key === 'ArrowDown' ? -1 : 1"),
  'endpoint wraparound': replaceOnce('Math.max(0, Math.min(rows.length - 1, at + step))',
                                     '(at + step + rows.length) % rows.length'),
  'skipped same-row focus': replaceOnce('rows[next].focus();', 'if (next !== at) rows[next].focus();'),
  'omitted alt modifier': replaceOnce('event.altKey || ', ''),
  'omitted ctrl modifier': replaceOnce('event.ctrlKey || ', ''),
  'omitted meta modifier': replaceOnce('event.metaKey || ', ''),
  'omitted shift modifier': replaceOnce(' || event.shiftKey', ''),
};
const killed = Object.entries(mutants).map(([name, mutant]) => {
  const witness = fixtures.findIndex(({ input, expected }, i) =>
    expected !== undefined && invoke(mutant, input) !== traces[i]);
  assert.notEqual(witness, -1, `surviving mutant: ${name}`);
  return [name, fixtures[witness].label];
});
process.stdout.write(JSON.stringify({ traces, killed }));
