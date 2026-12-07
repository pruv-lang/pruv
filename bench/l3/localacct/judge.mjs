import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const pin = JSON.parse(readFileSync(new URL('./lair-lines.json', import.meta.url), 'utf8'));
function load(path) {
  const lines = readFileSync(join(process.argv[2], path), 'utf8').split(/\r?\n/);
  for (const [n, text] of Object.entries(pin.files[path])) {
    assert.equal(lines[n - 1], text, `${pin.commit} ${path}:${n}`);
  }
  return (lo, hi = lo) => lines.slice(lo - 1, hi).join('\n');
}

const acct = load('src/renderer/accounts-local.ts');
const ports = load('src/shared/local-model-ports.ts');
const scan = load('src/backend/requests/local-model-scan.ts');
// Keep renderer state and translations outside the extracted functions.
const source = [
  ports(6, 8), ports(11), ports(14), acct(25), acct(32, 36), acct(40, 49),
  acct(51, 55), acct(58, 61), acct(163, 172), acct(175, 181), acct(232, 236), acct(285, 290),
  `function scanBatch(urls, state, LOCAL_SCAN_MAX_URLS) { ${acct(239)} return batch; }`,
  `function pickedModels(server, form) { ${acct(169)} return models; }`,
  `function productFromParts(URL, item) { ${scan(39, 43)} return withProduct(item).product; }`,
  'return { LOCAL_PORT_PRODUCTS, LOCAL_SCAN_MAX_URLS, productOf, serverNames, parseNames,',
  '  toggleModelText, localChoice, localDefaultName, localAccountUrls, rowStatus,',
  '  scanBatch, pickedModels, productFromParts };',
].join('\n');

const forms = new Map();
const rowScans = new Map();
const factory = stripTypeScriptTypes(`(function (forms, formServer, rowScans, productName, t) {
${source.replace(/^export /gm, '')}
})`);
const make = new Function(`return ${factory};`)();
const lair = make(forms, form => form.server, rowScans, product => product ?? 'unknown',
  key => key === 'engines.acct.link.local' ? 'This computer model' : key);
const products = [undefined, 'ollama', 'lmstudio', 'llamacpp', 'vllm', 'jan', 'sglang',
  'koboldcpp', 'tgwebui', 'lemonade'];
const variants = ['-', 'Ollama', 'LmStudio', 'LlamaCpp', 'Vllm', 'Jan', 'Sglang',
  'KoboldCpp', 'TgWebui', 'Lemonade'];
function code(product) {
  assert(products.includes(product));
  return products.indexOf(product);
}
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const vec = values => [values.length, ...values.map(hex)];
const resultVec = values => values.map(hex).join(',');
function add(op, args, expected) {
  console.log(JSON.stringify({ op, input: [op, ...args].join(' '), expected: String(expected) }));
}
let seed = 0x64a4ac03;
function pick(n) {
  seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
  return (seed >>> 8) % n;
}

add('scan_max_urls', [], lair.LOCAL_SCAN_MAX_URLS);
const hosts = ['localhost', 'LOCALHOST', '127.0.0.1', '[::1]', 'example.com', '127.0.0.2'];
const portTexts = [...lair.LOCAL_PORT_PRODUCTS.map(([p]) => String(p)), '0', '01', '65535', '99999', '', '08000'];
for (const h of hosts) for (const p of portTexts) {
  const raw = `http://${h}${p ? ':' + p : ''}/v1`;
  let url;
  try { url = new URL(raw); } catch { /* Invalid URL has no host facts. */ }
  add('product_kind', [hex(url?.hostname ?? ''), hex(url?.port ?? '')], variants[code(lair.productOf(raw))]);
}
for (const hostname of [...hosts, '::1', '', 'localhostt', '[::2]', '１２７.0.0.1']) {
  for (const pathname of ['/', '', '/v1', '//', '/ ', 'a']) {
    for (const port of [...portTexts, '011434', '01234', '11434 ', '1e3', '+1234', '1234x', '１２３４']) {
      const FakeURL = class { constructor() { Object.assign(this, { hostname, pathname, port }); } };
      add('product_of', [hex(hostname), hex(pathname), hex(port)],
        code(lair.productFromParts(FakeURL, { url: 'fixture', models: [] })));
    }
  }
}

function suffixes(keys) {
  const names = lair.serverNames(keys.map(k => ({ product: products[k] })));
  const expected = names.map((name, i) => {
    const base = products[keys[i]] ?? 'unknown';
    return name === base ? '0:0' : `1:${name.slice(base.length + 1)}`;
  });
  add('name_suffixes', [keys.length, ...keys], expected);
}
for (let k = 0; k < products.length; k++) {
  suffixes([k]);
  suffixes([k, (k + 1) % products.length, k, k]);
}
for (let n = 0; n <= 12; n++) for (let i = 0; i < 20; i++) {
  suffixes(Array.from({ length: n }, () => pick(products.length)));
}

const names = ['', 'a', 'b', 'Model', 'model', 'a\rb', '한', '😀', 'model 2'];
function textCases(text) {
  add('parse_names', [hex(text)], resultVec(lair.parseNames(text)));
  for (const on of [false, true]) {
    const name = names[pick(names.length)];
    add('toggle_model_text', [hex(text), hex(name), Number(on)], hex(lair.toggleModelText(text, name, on)));
  }
}
for (const text of ['', 'a\na\nb', 'a\r\nb\r\na', 'a\rb', ' \ta\r\n\t\n b  ', '\t\r\n', '한\n😀']) textCases(text);
for (let n = 0; n <= 200; n++) {
  textCases(Array.from({ length: n }, () => ` \t${names[pick(names.length)]}${pick(2) ? '\r' : ''}\n`).join(''));
}

const bits = (mask, width) => Array.from({ length: width }, (_, i) => Boolean(mask & (1 << i)));
const modelLists = [[], ['a'], ['b'], ['b', 'a', 'b'], ['한', 'a'], ['']];
const pickedLists = [[], ['a'], ['b', 'a'], ['c'], ['한', '한'], ['']];
for (const models of modelLists) for (const picked of pickedLists) {
  const selected = new Set(picked);
  add('picked_models', [...vec(models), ...vec(picked)], resultVec(lair.pickedModels({ models }, { picked: selected })));
  for (let mask = 0; mask < 16; mask++) {
    const [ready, hasServer, manual, typedSame] = bits(mask, 4);
    const server = hasServer ? { baseUrl: 'fixture', product: 'ollama', models } : undefined;
    if (!ready && mask % 3 === 0) forms.delete('fixture');
    else forms.set('fixture', {
      phase: ready || mask % 3 === 1 ? 'ready' : 'loading',
      pick: !ready && mask % 3 === 1 ? '' : manual ? '__manual' : 'fixture',
      manual: { typed: typedSame ? 'fixture' : 'other' }, server, picked: selected,
    });
    const choice = lair.localChoice('fixture', ' fixture\t');
    const error = choice.error?.split('.').at(-1);
    add('local_choice', [mask, ...vec(models), ...vec(picked)], error ? error[0].toUpperCase() + error.slice(1) : '-');
  }
}

for (const [product, base] of [['Ollama', 'Ollama'], ['LM Studio', 'LM Studio'], [undefined, 'This computer model']]) {
  const candidate = n => n === 1 ? base : `${base} ${n}`;
  const run = n => Array.from({ length: n }, (_, i) => candidate(i + 1));
  const sets = [[], [base.toUpperCase()], [candidate(2), candidate(3)],
    [base, candidate(3)], [base, base + '_2'], [base, base + ' 02']];
  for (let n = 0; n <= 64; n++) {
    const gap = pick(n || 1);
    sets.push(run(n), run(n).filter((_, i) => i !== gap));
  }
  for (const taken of sets) {
    const lowered = taken.map(name => name.toLowerCase());
    const name = lair.localDefaultName(product, new Set(lowered));
    add('default_name_index', [hex(base), ...vec(lowered)], name === base ? 1 : Number(name.slice(base.length + 1)));
  }
}

const urls = Array.from({ length: 40 }, (_, i) => `http://localhost:${2000 + i}`);
for (let n = 0; n <= 200; n++) {
  const rows = Array.from({ length: n }, () => ({ local: pick(2), url: pick(5) ? urls[pick(urls.length)] : '' }));
  add('account_urls', [n, ...rows.flatMap(({ local, url }) => [local, hex(url)])],
    resultVec(lair.localAccountUrls(rows.map(({ local, url }, i) => ({
      provider: local ? { kind: 'local', baseUrl: url } : i % 2 ? { kind: 'remote', baseUrl: url } : undefined,
    })))));
}
for (let max = 0; max <= 20; max++) for (let n = 0; n <= 40; n++) {
  const input = n % 2 ? Array.from({ length: n }, () => urls[pick(urls.length)]) : urls.slice(0, n);
  const asked = urls.filter(() => pick(4) === 0);
  add('scan_batch', [max, ...vec(input), ...vec(asked)], resultVec(lair.scanBatch(input, { asked: new Set(asked) }, max)));
}
for (let mask = 0; mask < 64; mask++) {
  const [hasState, pending, asked, failed, err, on] = bits(mask, 6);
  const set = flag => new Set(flag ? ['fixture'] : []);
  if (!hasState) rowScans.delete('fixture');
  else rowScans.set('fixture', { pending: set(pending), asked: set(asked), failed: set(failed), err: set(err), on: set(on) });
  const state = lair.rowStatus('fixture', 'fixture') ?? 'unknown';
  add('row_status', [mask], state[0].toUpperCase() + state.slice(1));
}
