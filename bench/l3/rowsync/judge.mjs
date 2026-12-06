import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [lair, casesPath, runner] = process.argv.slice(2);
const source = readFileSync(join(lair, 'src/renderer/panel-kit.ts'), 'utf8').split(/\r?\n/);
const excerpt = readFileSync(new URL('./lair-lines.ts', import.meta.url), 'utf8');
const lines = excerpt.split('\n');
let line = 0;
for (const [first, last] of [[251, 258], [261, 320]]) {
  for (let n = first; n <= last; n++) {
    assert.equal(lines[line++], source[n - 1], `panel-kit.ts:${n}`);
  }
}
assert.deepEqual(lines.slice(line), ['']);
const oracle = new Function('HTMLElement', 'document', 'CSS', 'contextMenuTarget',
  'closeContextMenuIn', stripTypeScriptTypes(excerpt).replace(/^export /gm, '') + '\nreturn syncRows;');
const CSS = { escape: s => s.replace(/[^a-zA-Z0-9_-]/gu, c => '\\' + c.codePointAt(0).toString(16) + ' ') };

class HTMLElement {
  children = [];
  parentElement = null;
  dataset = {};
  disabled = false;

  constructor(doc, id) { this.doc = doc; this.id = id; }
  get firstElementChild() { return this.children[0] ?? null; }
  get nextElementSibling() {
    const siblings = this.parentElement?.children;
    return siblings?.[siblings.indexOf(this) + 1] ?? null;
  }
  get isConnected() { return this.doc.body.contains(this); }
  contains(node) { return this === node || this.children.some(child => child.contains(node)); }

  closest(selector) {
    assert.equal(selector, '[data-act]');
    if (this.dataset.act !== undefined) return this;
    return this.parentElement?.closest(selector) ?? null;
  }

  querySelector(selector) {
    const match = /^\[data-act="([^"]*)"\](:not\(:disabled\))?$/.exec(selector);
    assert.ok(match, selector);
    const act = match[1].replace(/\\([0-9a-f]+) /g, (_, hex) => String.fromCodePoint(parseInt(hex, 16)));
    for (const child of this.children) {
      if (child.dataset.act === act && (!match[2] || !child.disabled)) return child;
      const found = child.querySelector(selector);
      if (found) return found;
    }
    return null;
  }

  unlink() {
    const parent = this.parentElement;
    if (!parent) return;
    if (this.contains(this.doc.activeElement)) this.doc.activeElement = this.doc.body;
    parent.children.splice(parent.children.indexOf(this), 1);
    this.parentElement = null;
  }

  place(node, ref) {
    assert.ok(ref === null || ref.parentElement === this);
    if (node === ref) return;
    node.unlink();
    this.children.splice(ref === null ? this.children.length : this.children.indexOf(ref), 0, node);
    node.parentElement = this;
  }

  remove() { this.doc.trace.push(['remove', this.id]); this.unlink(); }
  replaceWith(node) {
    this.doc.trace.push(['replace', this.id, node.id]);
    const parent = this.parentElement;
    if (parent) {
      const ref = this.nextElementSibling;
      this.unlink();
      parent.place(node, ref);
    }
  }
  append(node) { this.doc.trace.push(['append', node.id]); this.place(node, null); }
  insertBefore(node, ref) {
    this.doc.trace.push(['insert', node.id, ref?.id ?? -1]);
    this.place(node, ref);
  }
  focus(options) {
    assert.ok(options?.preventScroll);
    this.doc.trace.push(['focus', this.id]);
    if (this.isConnected && !this.disabled) this.doc.activeElement = this;
  }
}

function setup([old, wanted, activeRow, activeControl, menuRow, menuControl]) {
  const doc = { trace: [], built: [], closed: [] };
  const make = (id) => new HTMLElement(doc, id);
  doc.body = make('body');
  const host = make('host');
  doc.body.place(host, null);
  const row = ([key, sig, controls], id, synced) => {
    const node = make(id);
    if (synced && key !== null) node.dataset.syncKey = key;
    if (synced && sig !== null) node.dataset.syncSig = sig;
    controls.forEach(([act, disabled], k) => {
      const button = make(`${id}/${k}`);
      if (act !== null) button.dataset.act = act;
      button.disabled = disabled;
      node.place(button, null);
      button.place(make(`${id}/${k}/inner`), null);
    });
    return node;
  };
  const nodes = old.map((facts, id) => row(facts, id, true));
  for (const node of nodes) host.place(node, null);
  doc.activeElement = nodes[activeRow]?.children[activeControl]?.firstElementChild ?? nodes[activeRow] ?? doc.body;
  const menu = nodes[menuRow]?.children[menuControl] ?? nodes[menuRow] ?? null;
  const close = owner => {
    doc.closed.push(owner.id);
    doc.trace.push(['close', owner.id]);
    menu.focus({ preventScroll: true });
  };
  const items = wanted.map(([key, sig], j) => ({
    key, sig, build() {
      doc.built.push(j);
      doc.trace.push(['build', j]);
      return row(wanted[j], old.length + j, false);
    },
  }));
  return { doc, host, nodes, menu, close, items };
}

function ownerOf(host, node) {
  if (!node || node === host || !host.contains(node)) return null;
  while (node.parentElement !== host) node = node.parentElement;
  return node;
}

function interner(initial = []) {
  const ids = new Map(initial.map((value, i) => [value, i]));
  return value => {
    if (value == null) return -1;
    if (!ids.has(value)) ids.set(value, ids.size);
    return ids.get(value);
  };
}

function capture({doc, host}) {
  const active = doc.activeElement;
  const row = ownerOf(host, active);
  return { active, key: row?.dataset.syncKey, act: active.closest('[data-act]')?.dataset.act,
    index: row ? host.children.indexOf(row) : 0 };
}

function execute(requests) {
  const result = spawnSync(runner, ['cases'], {
    input: requests.map(words => words.join(' ') + '\n').join(''),
    encoding: 'utf8', maxBuffer: 32 * 1024 * 1024,
  });
  assert.equal(result.status, 0, result.error?.message ?? result.stderr);
  const answers = result.stdout.trimEnd().split('\n');
  assert.equal(answers.length, requests.length);
  return answers.map(line => line.split(' ').map(Number));
}

function state({ doc, host }) {
  return { rows: host.children.map(node => node.id), built: doc.built,
    active: doc.activeElement.id, closed: doc.closed, trace: doc.trace };
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const sessions = cases.map(values => {
  const [old, wanted] = values;
  const reference = setup(values);
  oracle(HTMLElement, reference.doc, CSS, () => reference.menu, reference.close)(reference.host, reference.items);
  const actual = setup(values);
  const menuOwner = ownerOf(actual.host, actual.menu);
  const key = interner(), sig = interner(), act = interner(['open']);
  const keys = wanted.map(r => key(r[0]));
  const sigs = wanted.map(r => sig(r[1]));
  const request = ['plan', old.length, wanted.length, key(menuOwner?.dataset.syncKey),
    sig(menuOwner?.dataset.syncSig), ...old.map(r => key(r[0])), ...old.map(r => sig(r[1])), ...keys, ...sigs];
  return { reference, actual, menuOwner, key, act, request };
});

const plans = execute(sessions.map(s => s.request));
const restores = sessions.map(({actual, menuOwner, key, act}, i) => {
  const {doc, host, nodes, items, close} = actual;
  const [menuClose, ...plan] = plans[i];
  assert.ok(menuClose === 0 || menuClose === 1);
  assert.equal(plan.length % 3, 0);
  if (menuOwner && menuClose) close(menuOwner);
  const focus = capture(actual);
  const n = nodes.length;
  for (let k = 0; k < plan.length; k += 3) {
    const [op, a, b] = plan.slice(k, k + 3);
    switch (op) {
      case 0: nodes[a].remove(); break;
      case 1: {
        const item = items[a];
        const node = item.build();
        node.dataset.syncKey = item.key;
        node.dataset.syncSig = item.sig;
        nodes[n + a] = node;
        break;
      }
      case 2: nodes[a].replaceWith(nodes[b]); break;
      case 3: host.append(nodes[a]); break;
      case 4: host.insertBefore(nodes[a], b === -1 ? null : nodes[b]); break;
      default: throw new Error(`Unknown operation ${op}`);
    }
  }
  const ends = [], acts = [], disabled = [];
  for (const row of host.children) {
    for (const control of row.children) {
      acts.push(act(control.dataset.act));
      disabled.push(Number(control.disabled));
    }
    ends.push(acts.length);
  }
  return ['restore', key(focus.key), Number(doc.activeElement === focus.active && focus.active.isConnected),
    focus.index, act(focus.act || undefined), host.children.length, acts.length,
    ...host.children.map(row => key(row.dataset.syncKey)), ...ends, ...acts, ...disabled];
});

const targets = execute(restores);
let differences = 0;
for (const [i, {actual, reference}] of sessions.entries()) {
  const [code, row] = targets[i];
  const wantedAct = restores[i][4];
  const focusRow = actual.host.children[row];
  let target;
  switch (code) {
    case 0: assert.equal(row, -1); break;
    case 1: assert.equal(row, -1); target = actual.host; break;
    case 2: target = focusRow?.children.find(c => !c.disabled && sessions[i].act(c.dataset.act) === wantedAct); break;
    case 3: target = focusRow?.children.find(c => c.dataset.act === 'open'); break;
    default: throw new Error(`Unknown focus code ${code}`);
  }
  if (code !== 0 && !target) {
    differences++;
    if (differences <= 3) console.error(`case ${i}: unavailable focus target ${code}, ${row}`);
    continue;
  }
  target?.focus({ preventScroll: true });
  try {
    assert.deepEqual(state(actual), state(reference));
  } catch {
    differences++;
    if (differences <= 3) console.error(JSON.stringify({case: i, input: cases[i],
      expected: state(reference), actual: state(actual)}));
  }
}
console.log(JSON.stringify({cases: cases.length, differences}));
