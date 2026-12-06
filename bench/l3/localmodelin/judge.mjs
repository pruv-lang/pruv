// LMAP-MX output judge. Usage: node judge.mjs <lair copy dir | ''> <seed> <random rounds>
// Runs the exact Lair lines of src/backend/requests/local-model-scan.ts, local-model-connect.ts and src/shared/local-model-ports.ts
// at 417befa1 (LMAP-O form: key lines are asserted, then the types are stripped) with fake deps and prints the fixtures as JSON:
// {label, input, expected}. Strings are hex ('-' for empty). Kinds: K constant, U dedupe urls, R product, F probe class,
// N default name, M sample text, Z scan sample.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [copy, seed, rounds] = process.argv.slice(2);
const commit = '417befa1';
const load = path => (copy ? readFileSync(join(copy, path), 'utf8') : execFileSync(
  'git', ['-C', join(homedir(), 'Projects/lair'), 'show', `${commit}:${path}`], { encoding: 'utf8' })).split(/\r?\n/);
const scan = load('src/backend/requests/local-model-scan.ts');
const conn = load('src/backend/requests/local-model-connect.ts');
const ports = load('src/shared/local-model-ports.ts');
const eq = (lines, n, text) => assert.equal(lines[n - 1], text, `line ${n}`);
eq(scan, 25, "const listed = (items: Probe[]): { url: string; models: string[] }[] => items.flatMap(item => item.models ? [{ url: item.url, models: item.models }] : []);");
eq(scan, 39, '  const withProduct = (item: { url: string; models: string[] }) => {');
eq(scan, 40, '    const url = new URL(item.url);');
eq(scan, 41, "    const product = LOCAL_LOOPBACK_HOSTS.includes(url.hostname.toLowerCase()) && url.pathname === '/' ? LOCAL_PORT_PRODUCTS.find(([port]) => String(port) === url.port)?.[1] : undefined;");
eq(scan, 48, '  const urls: string[] = [];');
eq(scan, 50, '  const normalize = request.exact ? normalizeProviderUrl : normalizeLocalUrl;');
eq(scan, 51, '  for (const raw of request.baseUrls) {');
eq(scan, 52, '    const parsed = normalize(raw);');
eq(scan, 53, "    if ('error' in parsed || urls.includes(parsed.url)) continue;");
eq(scan, 54, '    urls.push(parsed.url);');
eq(scan, 55, '    if (urls.length >= LOCAL_SCAN_MAX_URLS) break;');
eq(scan, 56, '  }');
eq(scan, 58, "  const failed = found.filter(item => !item.models && !item.down).map(item => item.url);");
eq(conn, 14, 'const SAMPLE_MODELS = 5;');
eq(conn, 16, 'const NAME_HOST_MAX = 28;');
eq(conn, 95, "  if (!listed.includes(model)) throw new WireError(wire('wireEngine.localConnect.modelMissing', { model, sample: listed.slice(0, SAMPLE_MODELS).join(', ') }));");
eq(conn, 109, "  const sample = reached.map(item => `${new URL(item.url).host}: ${item.models.slice(0, SAMPLE_MODELS).join(', ')}`).join(' / ');");
eq(conn, 114, 'function defaultName(baseUrl: string, accounts: readonly EngineAccount[]): string {');
eq(conn, 123, '}');
eq(ports, 11, 'export const LOCAL_SCAN_MAX_URLS = 16;');
eq(ports, 6, 'export const LOCAL_PORT_PRODUCTS: ReadonlyArray<readonly [port: number, product: LocalProduct | undefined]> = [');
eq(ports, 14, "export const LOCAL_LOOPBACK_HOSTS: readonly string[] = ['localhost', '127.0.0.1', '[::1]', '::1'];");
assert.equal(ports[7], '];');
assert.match(conn[116], /const base = `Local · \$\{\[\.\.\.host\]\.slice\(0, NAME_HOST_MAX\)\.join\(''\)\}`;/);
assert.equal(conn[117], '  const taken = new Set(accounts.map(account => account.name.toLowerCase()));');
assert.equal(conn[119], '    const name = n === 1 ? base : `${base} ${n}`;');
assert.equal(conn[120], '    if (!taken.has(name.toLowerCase())) return name;');

const slice = (lines, a, b) => lines.slice(a - 1, b).join('\n');
const MAX_URLS = Number(/= (\d+);/.exec(ports[10])[1]);
const SAMPLE = Number(/= (\d+);/.exec(conn[13])[1]);
const NAME_MAX = Number(/= (\d+);/.exec(conn[15])[1]);
const TABLE = Function(`return [${ports[6]}]`)();
const LOOPBACK = Function(`return ${/= (\[.*\]);/.exec(ports[13])[1]}`)();
const CODES = ['ollama', 'lmstudio', 'llamacpp', 'vllm', 'jan', 'sglang', 'koboldcpp', 'tgwebui', 'lemonade'];
assert.deepEqual(TABLE.filter(([, p]) => p).map(([, p]) => p).sort(), [...CODES].sort());

const src = 'export function make(URL, normalizeLocalUrl, normalizeProviderUrl, LOCAL_SCAN_MAX_URLS, SAMPLE_MODELS, NAME_HOST_MAX, LOCAL_LOOPBACK_HOSTS, LOCAL_PORT_PRODUCTS, lower) {\n'
  + stripTypeScriptTypes(`function dedupe(request: any): string[] {\n${scan[47]}\n${slice(scan, 50, 56)}\nreturn urls;\n}\n`) + '\n'
  + stripTypeScriptTypes(`${scan[24]}\n`) + '\n'
  + stripTypeScriptTypes(`const probeClass = (found: any[]) => ({ listed: listed(found).map(i => i.url), failed: ${/= (found\.filter.*);$/.exec(scan[57])[1]} });\n`) + '\n'
  + stripTypeScriptTypes(`${slice(scan, 39, 43)}\nconst product = (item: any) => withProduct(item).product;\n`) + '\n'
  + stripTypeScriptTypes(slice(conn, 114, 123).replace('account.name.toLowerCase()', 'lower(account.name)').replace('!taken.has(name.toLowerCase())', '!taken.has(lower(name))')) + '\n'
  + 'return { dedupe, probeClass, product, defaultName, sample: (listed, max) => listed.slice(0, max).join(\', \'), '
  + 'scanSample: (reached, max) => reached.map(item => `${new URL(item.url).host}: ${item.models.slice(0, max).join(\', \')}`).join(\' / \') };\n}\n';
const mod = await import('data:text/javascript,' + encodeURIComponent(src));
const fakeUrl = parts => class { constructor(u) { Object.assign(this, parts ? parts : { host: u }); } };
const norm = raw => (raw.startsWith('0') ? { error: 'x' } : { url: raw.slice(1) });
const full = mod.make(fakeUrl(), norm, norm, MAX_URLS, SAMPLE, NAME_MAX, LOOPBACK, TABLE, s => s.toLowerCase());
const asciiLower = s => s.replace(/[A-Z]/g, c => c.toLowerCase());
const ascii = mod.make(fakeUrl(), norm, norm, MAX_URLS, SAMPLE, NAME_MAX, LOOPBACK, TABLE, asciiLower);

const hex = s => Buffer.from(s, 'utf8').toString('hex') || '-';
const b = v => (v ? 1 : 0);
const fixtures = [];
const add = (label, input, expected) => fixtures.push({ label, input, expected: String(expected) });
let kd = 0;

add('scan_max_urls', 'K 0', MAX_URLS);
add('sample_models', 'K 1', SAMPLE);
add('name_host_max', 'K 2', NAME_MAX);

// dedupe: one `<flag><url>` line per candidate
function dedupeCase(label, lines, max) {
  const m = mod.make(fakeUrl(), norm, norm, max, SAMPLE, NAME_MAX, LOOPBACK, TABLE, asciiLower);
  const got = m.dedupe({ baseUrls: lines, exact: false });
  assert.deepEqual(got, full.dedupe && mod.make(fakeUrl(), norm, norm, max, SAMPLE, NAME_MAX, LOOPBACK, TABLE, asciiLower).dedupe({ baseUrls: lines, exact: true }));
  add(label, `U ${hex(lines.join('\n'))} ${max}`, hex(got.join('\n')));
}
const U = ['http://localhost:11434', 'http://localhost:1234', 'http://a.example/v1', 'http://b.example', 'http://한국.example', 'http://c', 'http://localhost:11434/'];
dedupeCase('dedupe one', ['1' + U[0]], 16);
dedupeCase('dedupe error', ['0' + U[0]], 16);
dedupeCase('dedupe dup', ['1' + U[0], '1' + U[0]], 16);
dedupeCase('dedupe near', ['1' + U[0], '1' + U[6], '1' + U[0]], 16);
dedupeCase('dedupe err mid', ['1' + U[0], '0' + U[1], '1' + U[1], '1' + U[0]], 16);
dedupeCase('dedupe unicode', U.map(u => '1' + u), 16);
for (const max of [1, 2, 3, 5]) dedupeCase(`dedupe cap ${max}`, U.map(u => '1' + u), max);
dedupeCase('dedupe cap dup', ['1' + U[0], '1' + U[0], '1' + U[1], '1' + U[2]], 2);
dedupeCase('dedupe cap err', ['0' + U[0], '1' + U[1], '0' + U[2], '1' + U[3]], 1);
dedupeCase('dedupe prefix', ['1http://a', '1http://ab', '1http://a', '1http://abc', '1http://ab'], 16);
dedupeCase('dedupe flag only', ['1x', '0', '1y'], 16);
{
  const many = Array.from({ length: 40 }, (_, i) => `1http://localhost:${2000 + i}`);
  for (const max of [16, 17, 39, 40, 41]) dedupeCase(`dedupe many ${max}`, many, max);
  dedupeCase('dedupe many repeat', [...many.slice(0, 15), ...many.slice(0, 15), '0x', ...many.slice(0, 16)], 16);
}

// product: lines 40-41 with a fake URL carrying hostname / pathname / port
function productCase(label, host, path, port) {
  const m = mod.make(fakeUrl({ hostname: host, pathname: path, port }), norm, norm, MAX_URLS, SAMPLE, NAME_MAX, LOOPBACK, TABLE, asciiLower);
  const p = m.product({ url: 'http://x', models: [] });
  add(label, `R ${hex(host)} ${hex(path)} ${hex(port)}`, p === undefined ? 0 : CODES.indexOf(p) + 1);
}
const HOSTS = ['localhost', 'LOCALHOST', 'Localhost', '127.0.0.1', '[::1]', '::1', '', 'localhos', 'localhostt', '127.0.0.2', 'example.com', '[::2]', ':::1', 'LocalHost', '１２７.0.0.1'];
const PATHS = ['/', '', '/v1', '//', '/ ', 'a'];
const PORTS = [...TABLE.map(([p]) => String(p)), '', '0', '80', '011434', '01234', '01337', '05000', '08000', '09931', '11434 ', '1e3', '+1234', '-1234', '123456', '99999', '1233', '1235', '8081', '08080', '１２３４', 'abc', '1234x', '00', '5002', '30001'];
for (const h of HOSTS) productCase(`product host ${h}`, h, '/', '11434');
for (const p of PATHS) productCase(`product path ${p}`, 'localhost', p, '1234');
for (const port of PORTS) productCase(`product port ${port}`, 'localhost', '/', port);
for (const h of ['127.0.0.1', '[::1]', 'LOCALHOST']) for (const port of PORTS) productCase(`product ${h} ${port}`, h, '/', port);

// probe class: listed / failed
for (const [hasModels, down] of [[0, 0], [0, 1], [1, 0], [1, 1]]) {
  const item = { url: 'u', ...(hasModels ? { models: [] } : {}), ...(down ? { down: true } : {}) };
  const r = full.probeClass([item]);
  const code = r.listed.length ? 1 : r.failed.length ? 2 : 0;
  add(`probe ${hasModels}${down}`, `F ${hasModels} ${down}`, code);
}
{
  const r = full.probeClass([{ url: 'a', models: ['m'] }, { url: 'b' }, { url: 'c', down: true }, { url: 'd', models: [] }]);
  assert.deepEqual(r, { listed: ['a', 'd'], failed: ['b'] });
}

// default name: real defaultName; accounts are lowercased by the host; the port folds only the ASCII candidate (KD for a
// non-ASCII host character whose full lowercase differs: the TS result differs, the judged expectation is the ASCII fold)
function nameCase(label, host, names) {
  const accounts = names.map(name => ({ name }));
  const lowered = accounts.map(a => ({ name: a.name.toLowerCase() }));
  const takenText = lowered.map(a => a.name).join('\n');
  const a = ascii.defaultName(host, lowered);
  const f = full.defaultName(host, accounts);
  assert.equal(full.defaultName(host, lowered), f);
  if (a !== f) kd++;
  add(`${label}${a !== f ? ' kd' : ''}`, `N ${hex(host)} ${hex(takenText)}`, hex(a));
}
const base = h => `Local · ${[...h].slice(0, 28).join('')}`;
const HS = ['localhost:11434', '127.0.0.1:8080', '[::1]:1234', 'x', 'a'.repeat(27), 'a'.repeat(28), 'a'.repeat(29), 'a'.repeat(40), 'é'.repeat(30), '한'.repeat(29), '😀'.repeat(30),
  '😀'.repeat(28), 'ab😀'.repeat(12), 'LocalHost:11434', 'xn--abc.example:80'];
for (const h of HS) {
  const bn = base(h);
  nameCase(`name free ${h.length}`, h, []);
  nameCase(`name one ${h.length}`, h, [bn]);
  nameCase(`name upper ${h.length}`, h, [bn.toUpperCase()]);
  nameCase(`name two ${h.length}`, h, [bn, `${bn} 2`]);
  nameCase(`name gap ${h.length}`, h, [bn, `${bn} 3`]);
  nameCase(`name second ${h.length}`, h, [`${bn} 2`]);
  nameCase(`name other ${h.length}`, h, ['Local · other', 'x', '']);
  nameCase(`name case ${h.length}`, h, [`LOCAL · ${[...h].slice(0, 28).join('')}`, bn.toLowerCase()]);
  nameCase(`name run ${h.length}`, h, [bn, ...Array.from({ length: 11 }, (_, i) => `${bn} ${i + 2}`)]);
  nameCase(`name run gap ${h.length}`, h, [bn, ...Array.from({ length: 11 }, (_, i) => `${bn} ${i + 2}`).filter((_, i) => i !== 8)]);
  nameCase(`name near ${h.length}`, h, [`${bn} 1`, `${bn} 20`, `${bn}  2`, `${bn} 02`, `${bn}2`, `${bn} `]);
}
nameCase('name empty host', '', []);
nameCase('name empty host taken', '', ['Local · ']);
nameCase('name long run', 'localhost:11434', [base('localhost:11434'), ...Array.from({ length: 120 }, (_, i) => `Local · localhost:11434 ${i + 2}`)]);
nameCase('name kd upper', 'É', ['local · é']);
nameCase('name kd upper2', 'ÉCOLE', ['Local · école']);
nameCase('name kd kelvin', 'k', ['Local · K']);
nameCase('name kd sigma', 'Σ', ['local · σ']);

// sample text and scan sample
const MODELS = [[], ['a'], ['a', 'b'], ['a', 'b', 'c', 'd', 'e'], ['a', 'b', 'c', 'd', 'e', 'f'], ['llama3:8b', 'qwen2.5-coder:7b', 'gemma 2', '한국어', '😀', 'x', 'y'], ['é', 'ß'],
  Array.from({ length: 12 }, (_, i) => `model-${i}`)];
for (const [i, models] of MODELS.entries()) for (const max of [0, 1, 2, 5, 6, 100]) {
  add(`sample ${i} ${max}`, `M ${hex(models.join('\n'))} ${max}`, hex(full.sample(models, max)));
}
for (const [i, models] of MODELS.entries()) for (const [j, other] of MODELS.entries()) for (const max of [0, 1, 5]) {
  const servers = [{ url: 'localhost:11434', models }, { url: '127.0.0.1:8080', models: other }];
  add(`scan ${i} ${j} ${max}`, `Z ${hex(servers.map(s => s.url + s.models.map(m => `\t${m}`).join('')).join('\n'))} ${max}`, hex(full.scanSample(servers, max)));
}
for (const max of [0, 1, 5]) {
  const one = [{ url: 'h:1', models: ['a', 'b'] }];
  add(`scan one ${max}`, `Z ${hex('h:1\ta\tb')} ${max}`, hex(full.scanSample(one, max)));
  add(`scan none ${max}`, `Z - ${max}`, '-');
  const three = [{ url: 'h:1', models: [] }, { url: 'é:2', models: ['x', 'y', 'z', 'w', 'v', 'u'] }, { url: 'h:3', models: ['한'] }];
  add(`scan three ${max}`, `Z ${hex(three.map(s => s.url + s.models.map(m => `\t${m}`).join('')).join('\n'))} ${max}`, hex(full.scanSample(three, max)));
}

let state = Number(seed) >>> 0;
function pick(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
const POOL = ['a', 'b', 'x', 'é', '한', '😀', ' ', '1', '2', ':', '.', 'A', 'É'];
const rword = n => Array.from({ length: 1 + pick(n) }, () => POOL[pick(POOL.length)]).join('');
for (let r = 0; r < Number(rounds); r++) {
  const urls = Array.from({ length: pick(30) }, () => `${pick(4) === 0 ? '0' : '1'}http://${['a', 'b', 'c', 'ab', 'é', '😀'][pick(6)]}${pick(6)}`);
  dedupeCase(`random dedupe ${r}`, urls, 1 + pick(20));
  const h = pick(2) ? rword(35) : HS[pick(HS.length)];
  const names = Array.from({ length: pick(14) }, () => (pick(2) ? `${base(h)}${pick(3) ? ` ${1 + pick(12)}` : ''}` : rword(12)))
    .map(n => (pick(4) === 0 ? n.toUpperCase() : n));
  nameCase(`random name ${r}`, h, names);
  const models = Array.from({ length: pick(9) }, () => rword(8));
  add(`random sample ${r}`, `M ${hex(models.join('\n'))} ${pick(8)}`, 0);
  const sf = fixtures[fixtures.length - 1];
  sf.expected = hex(full.sample(models, Number(sf.input.split(' ')[2])));
  const servers = Array.from({ length: 1 + pick(4) }, () => ({ url: rword(8), models: Array.from({ length: pick(7) }, () => rword(6)) }));
  const smax = pick(7);
  add(`random scan ${r}`, `Z ${hex(servers.map(s => s.url + s.models.map(m => `\t${m}`).join('')).join('\n'))} ${smax}`, hex(full.scanSample(servers, smax)));
  productCase(`random product ${r}`, ['localhost', 'LOCALHOST', '127.0.0.1', 'x'][pick(4)], ['/', '/v', ''][pick(3)], String(TABLE[pick(TABLE.length)][0] + (pick(5) === 0 ? 1 : 0)));
}
process.stderr.write(`kd rows: ${kd}\n`);
process.stdout.write(JSON.stringify(fixtures));
