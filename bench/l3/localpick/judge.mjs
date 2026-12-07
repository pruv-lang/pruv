import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const pin = JSON.parse(readFileSync(new URL('./lair-lines.json', import.meta.url), 'utf8'));
function load(path) {
  const lines = readFileSync(join(process.argv[2], path), 'utf8').split(/\r?\n/);
  for (const [n, expected] of Object.entries(pin.files[path])) {
    assert.equal(lines[n - 1], expected, `${pin.commit} ${path}:${n}`);
  }
  return (lo, hi = lo) => lines.slice(lo - 1, hi).join('\n');
}

const picker = load('src/renderer/model-picker-local.ts');
const contracts = load('src/shared/contracts.ts');
const source = [
  contracts(463), picker(28, 36), picker(39, 43), picker(112, 118),
  picker(120, 126), picker(128, 133), picker(140, 146), picker(148, 150),
].join('\n').replace(/^export /gm, '');
const app = {};
const scans = new Map();
const facts = {};
const FakeURL = class {
  constructor() {
    if (!facts.parsed) throw new TypeError('Invalid URL');
    this.hostname = 'remote.example';
    this.host = 'remote.example:1234';
  }
};
const factory = stripTypeScriptTypes(`(function (app, scans, facts, URL) {
  let picked = null;
  function thisComputer() { return facts.loopback; }
  function productOf() { return facts.product; }
  function productName(product) { return product ?? 'unknown'; }
  function setPicked(value) { picked = value; }
  ${source}
  return { setPicked, ENGINE_IDS, localRows, isLocalAccount, statusOf, serverName,
    selectedRow, idResolver, modelNames };
})`);
const lair = new Function(`return ${factory};`)()(app, scans, facts, FakeURL);
const engines = lair.ENGINE_IDS;
const products = [undefined, 'Ollama', 'LmStudio', 'LlamaCpp', 'Vllm', 'Jan', 'Sglang',
  'KoboldCpp', 'TgWebui', 'Lemonade'];
const statuses = ['checking', 'failed', 'on', 'off'];
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const optional = text => text === undefined ? '~' : hex(text);
const bit = (mask, i) => Boolean(mask & (1 << i));
function add(op, args, expected) {
  console.log(JSON.stringify({ op, input: [op, ...args].join(' '), expected: String(expected) }));
}
let seed = 0x34305c99;
function pick(n) {
  seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
  return (seed >>> 8) % n;
}
function provider(mask) {
  return { kind: bit(mask, 0) ? 'local' : 'remote', baseUrl: bit(mask, 1) ? 'fixture' : '' };
}
function snapshot(accounts) {
  const lists = {};
  for (const { engine, ...account } of accounts) {
    (lists[engines[engine]] ??= { accounts: [] }).accounts.push(account);
  }
  app.snapshot = { engines: lists };
}
function localRows(entries) {
  snapshot(entries.map(([engine, mask], index) => ({ engine, index, provider: provider(mask) })));
  add('local_rows', [entries.length, ...entries.flat()],
    lair.localRows().map(row => `${engines.indexOf(row.engine)}:${row.account.index}`).join(','));
}
localRows([9, 0, 1, 2, 3, 4, 5, 6, 7, 8, 0, 9].map(engine => [engine, 3]));
for (let n = 0; n <= 12; n++) for (let trial = 0; trial < 20; trial++) {
  localRows(Array.from({ length: n }, () => [pick(engines.length), pick(4)]));
}

function state(engine) {
  if (!scans.has(engine)) scans.set(engine, {
    asked: new Set(), pending: new Set(), failed: new Set(), err: new Set(), on: new Map(),
  });
  return scans.get(engine);
}
const row = { engine: engines[0], baseUrl: 'fixture' };
for (let mask = 0; mask < 64; mask++) {
  scans.clear();
  if (bit(mask, 0)) {
    const s = state(row.engine);
    for (const [i, key] of ['asked', 'pending', 'failed', 'err'].entries()) {
      if (bit(mask, i + 1)) s[key].add(row.baseUrl);
    }
    if (bit(mask, 5)) s.on.set(row.baseUrl, []);
  }
  add('row_status', [mask], statuses.indexOf(lair.statusOf(row)));
}

for (let mask = 0; mask < 4; mask++) for (let code = 0; code < products.length; code++) {
  Object.assign(facts, { parsed: bit(mask, 0), loopback: bit(mask, 1), product: products[code] });
  const { name, host } = lair.serverName('fixture');
  assert.equal(host, facts.parsed ? 'remote.example:1234' : 'fixture');
  add('server_name', [mask, code],
    name === 'unknown' ? 'Unknown' : name === 'remote.example' ? 'Host' : `Known(${name})`);
}

function selected(entries, [pe, pid], [oe, oid]) {
  scans.clear();
  const rows = entries.map(([engine, id, status], index) => {
    const r = { engine: engines[engine], account: { id }, baseUrl: String(index) };
    const s = state(r.engine);
    if (status !== 0) s.asked.add(r.baseUrl);
    if (status === 1) s.failed.add(r.baseUrl);
    if (status === 2) s.on.set(r.baseUrl, []);
    return r;
  });
  lair.setPicked(pid === undefined ? null : { engine: engines[pe], id: pid });
  const chosen = lair.selectedRow(rows, engines[oe], oid);
  add('selected_row', [entries.length, ...entries.flatMap(([e, id, s]) => [e, hex(id), s]),
    pe, optional(pid), oe, optional(oid)], rows.indexOf(chosen));
}
const rows = [[0, 'same', 3], [1, 'other', 3], [1, 'same', 3], [2, '', 2]];
for (const picked of [[1], [1, 'same'], [1, 'stale'], [2, '']]) {
  for (const own of [[1], [1, 'same'], [1, 'stale'], [2, '']]) selected(rows, picked, own);
}
selected(rows.map(([e, id]) => [e, id, 3]), [0], [1]);
selected([[0, 'a', 2], [1, 'b', 2]], [0], [1]);
for (let n = 0; n <= 8; n++) for (let trial = 0; trial < 24; trial++) {
  const entries = Array.from({ length: n }, () => [pick(engines.length), `계정 ${pick(4)}`, pick(4)]);
  const key = () => {
    const target = entries[pick(entries.length || 1)];
    switch (pick(3)) {
      case 0: return [pick(engines.length)];
      case 1: return [pick(engines.length), 'stale'];
      default: return target ?? [0, 'stale'];
    }
  };
  selected(entries, key(), key());
}

function resolve(items, name) {
  const models = items.map(([label, id]) => ({ label, id }));
  add('resolve_id', [items.length, ...items.flat().map(hex), hex(name)],
    optional(lair.idResolver({ account: { models } })(name)));
}
const items = [['label', 'id'], ['label', 'second'], ['id', 'third'], ['empty', ''], ['', '빈 이름']];
for (const name of ['label', 'id', 'second', 'third', '', 'empty', '빈 이름', 'missing']) {
  resolve(items, name);
  resolve([], name);
}

for (const [status, name] of statuses.entries()) for (let n = 0; n <= 5; n++) {
  const models = ['', '모델 A', '🦀', '모델 A', 'end'].slice(0, n);
  scans.clear();
  state(row.engine).on.set(row.baseUrl, models);
  add('model_names', [status, n, ...models.map(hex)], lair.modelNames(row, name).map(hex).join(','));
}
for (let mask = 0; mask < 16; mask++) {
  snapshot([
    { engine: 0, id: bit(mask, 1) ? 'id' : 'other', provider: provider(mask >> 2) },
    { engine: 1, id: 'id', provider: provider(3) },
  ]);
  add('is_local_account', [mask], Number(lair.isLocalAccount(engines[0], bit(mask, 0) ? 'id' : undefined)));
}
