// LMAP-UN judge: Lair src/backend/provider-accounts.ts and local-context.ts at b5bfc4fc3, exact line cuts, run as Lair.
// The url / local-url answers are also rebuilt from the host-supplied URL facts through the same cut lines (the "spec"
// lane), so a fact the port needs but the packet lacks shows up as an unexplained difference.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { parseArgs } from 'node:util';

const {values, positionals: [source]} = parseArgs({
  allowPositionals: true,
  options: {seed: {type: 'string', default: '1'}, random: {type: 'string'}, 'print-cuts': {type: 'boolean'}},
});
const PA = 'src/backend/provider-accounts.ts', LC = 'src/backend/local-context.ts', PIN = 'b5bfc4fc3';
const read = path => source
  ? readFileSync(join(source, path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || join(homedir(), 'Projects/lair'), 'show', `${PIN}:${path}`],
    {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe']});
const paLines = read(PA).split('\n'), lcLines = read(LC).split('\n');
const cut = (lines, first, last) => lines.slice(first - 1, last).join('\n');
const paCuts = [[12, 14], [18, 18], [22, 22], [28, 28], [35, 35], [59, 59], [62, 73], [80, 87], [90, 100], [103, 126],
  [132, 141], [144, 146], [153, 156], [159, 159], [162, 165], [507, 521], [552, 562], [565, 593], [596, 609],
  [612, 631], [636, 640]];
const pieces = [...paCuts.map(([a, b]) => [PA, cut(paLines, a, b)]), [LC, cut(lcLines, 8, 70)]];
if (values['print-cuts']) {
  console.log(JSON.stringify(pieces));
  process.exit(0);
}

const wire = (key, args) => ({key, args});
const linkContext = link => link.context;
const load = body => new Function('wire', 'createHash', 'linkContext', 'return ' + stripTypeScriptTypes(
  '(function () {\n' + body.replace(/^export /gm, '') + '\n})'))(wire, createHash, linkContext)();
const lc = cut(lcLines, 8, 70), pa = paCuts.map(([a, b]) => cut(paLines, a, b)).join('\n');
const lair = load(lc + '\n' + pa + `
return {normalizeProviderUrl, normalizeLocalUrl, normalizeProviderModels, buildProviderConfig, readProviderConfig,
  providerHost, providerKindText, providerModelIds, redactedKeyNamer, tomlString, claudeProviderEnv,
  codexProviderPrepare, grokProviderPrepare, providerModelsUrl, grokModelId};`);
// Spec lane: the same cut lines, run on the host's URL facts instead of `new URL`.
const specPre = load(cut(paLines, 12, 14) + '\n' + cut(paLines, 22, 22) + '\n' + cut(paLines, 35, 35)
  + '\nreturn (value) => {\n' + cut(paLines, 63, 66) + '\nreturn {raw};\n};');
const specOut = load(cut(paLines, 35, 35) + '\nreturn (url) => {\n' + cut(paLines, 69, 72) + '\n};');
const specShape = cut(paLines, 68, 68).match(/return (\{.*\});/)[1];
const shapeRefusal = load('return ' + specShape + ';');

const keyOf = r => 'E:' + r.errorI18n.key.replace('wireEngine.provider.', '') + (r.errorI18n.args?.name !== undefined ? ':' + r.errorI18n.args.name : '');
const urlAnswer = r => 'error' in r ? keyOf(r) : 'U:' + r.url;
const fakeUrl = f => f && ({protocol: f.protocol, username: f.user ? 'u' : '', password: f.pass ? 'p' : '', search: f.search ? '?q' : '',
  hash: f.hash ? '#h' : '', hostname: f.hostname, host: f.host, pathname: f.pathname});
function factsOf(text) {
  try {
    const u = new URL(text);
    return {protocol: u.protocol, user: !!u.username, pass: !!u.password, search: !!u.search, hash: !!u.hash,
      hostname: u.hostname, host: u.host, pathname: u.pathname};
  } catch { return null; }
}
function specUrl(value, f) {
  const pre = specPre(value);
  if ('error' in pre) return pre;
  if (!f) return shapeRefusal;
  return specOut(fakeUrl(f));
}
function specLocal(value, f1, f2, f3) {
  // normalizeLocalUrl lines 81-86 with `new URL` replaced by the facts.
  const first = specUrl(value, f1);
  if ('error' in first) return first;
  const path = f2.pathname.replace(/\/+$/, '');
  const next = `${f2.protocol}//${f2.host}${path.endsWith('/v1') ? path.slice(0, -3) : path}`;
  return {next, result: specUrl(next, f3)};
}

const hex = text => 'x' + Buffer.from(text).toString('hex');
const opt = text => text == null ? '-' : hex(text);
const factFields = f => f ? [hex(f.protocol), f.user ? '1' : '0', f.pass ? '1' : '0', f.search ? '1' : '0', f.hash ? '1' : '0',
  hex(f.hostname), hex(f.host), hex(f.pathname)] : ['-'];
const sep = '\u0001';
const envText = env => Object.entries(env).map(([k, v]) => k + '=' + v).join(sep);
const trimmedOf = s => typeof s === 'string' ? s.trim() : s;

const spaces = ['\t', '\n', ' ', '\xa0', ' ', ' ', '　', '﻿'];
const urls = ['http://localhost:11434', 'http://localhost:11434/', 'http://localhost:11434//', 'http://localhost:11434/v1',
  'http://localhost:11434/v1/', 'http://localhost:11434/v1/v1', 'http://localhost:11434/a//v1', 'http://localhost:11434/a/v1//',
  'https://api.example.com/v1', 'https://api.example.com', 'HTTPS://API.EXAMPLE.COM:443/Path', 'http://127.0.0.1:8080/x/',
  'http://[::1]:8080/v1', 'http://user:pw@example.com/', 'http://:pw@example.com/', 'http://user@example.com/',
  'https://example.com/?q=1', 'https://example.com/#h', 'https://example.com?', 'https://example.com#', 'ftp://example.com',
  'file:///etc/passwd', 'javascript:alert(1)', 'example.com', 'localhost:11434', '', ' ', 'http://', 'http:///x', 'https://',
  'http://exa mple.com', 'http://example.com/a b', 'http://example.com/\u0085', 'http://example.com/\u007f',
  'http://example.com/\u009f', 'http://example.com/ x', 'http://例え.jp/v1', 'http://example.com/한글/v1', 'http://xn--r8jz45g.jp',
  'http://0.0.0.0:80/', 'http://[::]:80', 'http://example.com:65536', 'http://example.com:80/', 'http://example.com:443/', 'https://example.com:443/',
  'http://a/v1', 'http://a/v', 'http://a/1', 'http://a/xv1', 'http://a/v1v1', 'http://a/V1', 'http://a//v1/',
  'http://' + 'a'.repeat(2030) + '.com', 'http://a.com/' + 'x'.repeat(2034), 'http://a.com/' + 'x'.repeat(2035),
  'http://a.com/' + 'x'.repeat(2033) + '😀', 'http://a.com/' + 'x'.repeat(2034) + '😀',
  ...spaces.flatMap(s => [s + 'http://a.com' + s, 'http://a' + s + '.com', 'http://a.com/' + s]),
  'http://a.com/\u0000', 'http://a.com/\u001f', 'http://a.com/ ', 'http://a.com/\u0080', 'http://a.com/Â'];
const models = ['a', 'A', '0', '9', 'z', '.a', '_a', '-a', 'a.b', 'a_b', 'a:b', 'a/b', 'a[b]', 'a-b', 'a b', 'a@b', 'a,b', 'a'.repeat(128),
  'a'.repeat(129), '', ' ', 'llama3.1:8b', 'qwen2.5-coder:7b-instruct-q4_K_M', 'gpt-4o', 'ñ', 'a한', 'a😀', '[a]', 'Aa', 'a/', 'a]', 'a\n',
  'a ', 'a`', 'a{', 'a|', 'a~', 'a '];
const keys = ['', 'k', 'sk-test', 'a b', 'ключ', '키', 'a"b', 'a\\b', 'x'.repeat(100)];
const modelPicks = ['', 'm', 'llama3', 'qwen2.5:7b', 'a b', 'gpt-4o'];
const contexts = [undefined, 0, 1, 255, 256, 2048, 4096, 8192, 16384, 32768, 44614, 44615, 44616, 44617, 49152, 65536, 100000, 131072,
  200000, 256000, 1000000, 2 ** 31, 2 ** 40, 2 ** 48];
const names = ['', 'a', 'b', 'k', 'k #2', 'k #3', 'k #4', 'k #1', 'x #2', 'x', ' #2', '#2', 'a #2 #2', 'a #2', '한', '한 #2', ' ', 'a '];
const toml = ['', 'a', '"', '\\', '\x00', '\x1f', '\x20', '\x7f', '\x80', '‧', ' ', ' ', '‪', '😀', '한글', 'a"b\\c\n\r\t\x08\x0b\x0c',
  'http://localhost:11434/v1', '\u{10ffff}', 'ÿ', '￿'];
const engines = ['claude', 'codex', 'grok', 'agy'];

function item(k, fields) { return {k, ...fields}; }
const linkRows = [];
for (const kind of ['api-key', 'custom', 'local']) {
  for (const key of [undefined, '', 'sk-test']) {
    for (const context of [undefined, 4096, 32768, 65536]) {
      for (const models of [[], ['llama3'], ['llama3', 'qwen2.5:7b']]) {
        linkRows.push({kind, key, context, models, base: kind === 'api-key' ? undefined : kind === 'local' ? 'http://localhost:11434' : 'https://api.example.com/v1',
          auth: kind === 'custom' ? 'x-api-key' : undefined, api: kind === 'custom' ? 'responses' : undefined, model: 'llama3',
          contextModel: undefined, name: 'My provider'});
      }
    }
  }
}

function boundaries() {
  const rows = [];
  for (const u of urls) rows.push(item('url', {s: u}), item('local', {s: u}));
  rows.push(item('url', {s: undefined}));
  for (const m of models) { rows.push(item('models', {list: [m]}), item('models', {list: ['ok', m]}), item('models', {list: [m, m]})); }
  rows.push(item('models', {list: []}), item('models', {list: Array.from({length: 32}, (_, i) => 'm' + i)}),
    item('models', {list: Array.from({length: 33}, (_, i) => 'm' + i)}), item('models', {list: ['a', 'b', 'a']}),
    item('models', {list: ['a', 7]}), item('models', {list: ['a', 'b', 'c', 'b']}), item('models', {bad: true}));
  const kinds = [undefined, 'bad', 'api-key', 'custom', 'local'], bases = [undefined, 'bad', 'http://localhost:11434/v1/', 'https://api.example.com/', 'ftp://x', 'x?y'];
  const auths = [undefined, 'bearer', 'x-api-key', 'other'], apis = [undefined, 'chat_completions', 'responses', 'messages', 'other'];
  const needs = [undefined, true, false, 'bad'], lists = [undefined, [], ['a'], ['a', 'a'], 'bad'];
  let n = 0;
  for (const engine of engines) {
    for (const kind of kinds) {
      for (const auth of auths) for (const api of apis) {
        rows.push(item('build', {engine, kind, baseUrl: bases[n % 6], auth, api, needsKey: needs[n % 4], list: lists[n++ % 5], rec: true}));
      }
      for (const baseUrl of bases) for (const needsKey of needs) for (const list of lists) {
        rows.push(item('build', {engine, kind, baseUrl, auth: auths[n % 4], api: apis[n++ % 5], needsKey, list, rec: true}));
      }
    }
    rows.push(item('build', {engine, rec: false}));
  }
  // Full matrix of the independent fields (the cyclic mix above does not reach every combination).
  for (const engine of engines) for (const kind of ['api-key', 'custom', 'local']) for (const needsKey of [undefined, true, false]) {
    for (const list of [undefined, [], ['a']]) for (const baseUrl of [undefined, 'bad', 'https://api.example.com/']) {
      for (const auth of [undefined, 'bearer', 'x-api-key']) for (const api of [undefined, 'chat_completions']) {
        rows.push(item('build', {engine, kind, baseUrl, auth, api, needsKey, list, rec: true}));
      }
    }
  }
  // url_out on facts a real parse of an address that passed url_pre never has (`?` and `#` are refused before the parse).
  for (const protocol of ['http:', 'https:', 'ftp:', 'file:', '']) for (let bits = 0; bits < 16; bits++) {
    for (const hostname of ['', 'h']) for (const pathname of ['', '/', '/a//', '/a/', '/ö/']) {
      rows.push(item('parts', {f: {protocol, user: !!(bits & 1), pass: !!(bits & 2), search: !!(bits & 4), hash: !!(bits & 8), hostname,
        host: hostname && hostname + ':80', pathname}}));
    }
  }
  for (const n of names) rows.push(item('names', {list: [n, n, n, n]}));
  rows.push(item('names', {list: names}), item('names', {list: ['k', 'k #2', 'k', 'k', 'k #2', 'k #3', 'k']}),
    item('names', {list: ['k #2', 'k', 'k', 'k #2']}), item('names', {list: []}), item('names', {list: ['a', 'a #2', 'a #3', 'a', 'a', 'a']}));
  for (const t of toml) rows.push(item('toml', {s: t}));
  for (const l of linkRows) {
    for (const engine of ['claude', 'codex', 'grok']) rows.push(item(engine, {link: l}));
    rows.push(item('murl', {claude: true, kind: l.kind, base: l.base}), item('murl', {claude: false, kind: l.kind, base: l.base}));
  }
  for (const context of contexts) {
    for (const kind of ['custom', 'local']) {
      const link = {kind, key: 'k', context, models: ['m1', 'm2', 'm3'], base: kind === 'local' ? 'http://localhost:11434' : 'https://x.example/api',
        auth: 'bearer', api: 'messages', model: 'm2', contextModel: undefined, name: 'n'};
      for (const engine of ['claude', 'codex', 'grok']) rows.push(item(engine, {link}));
      for (const contextModel of ['m2', 'zz', '']) {
        rows.push(item('grok', {link: {...link, contextModel}}));
      }
    }
  }
  for (const key of keys) for (const model of [undefined, ...modelPicks]) for (const kind of ['api-key', 'custom', 'local']) {
    for (const auth of [undefined, 'bearer', 'x-api-key']) {
      const link = {kind, key, context: kind === 'local' ? 4096 : undefined, models: ['a b'.slice(0, 1), 'qwen'], base: kind === 'api-key' ? undefined : 'https://h.example', auth, api: 'chat_completions', model, name: key + '"', contextModel: undefined};
      for (const engine of ['claude', 'codex', 'grok']) rows.push(item(engine, {link}));
    }
  }
  for (const kind of ['api-key', 'custom', 'local']) {
    for (const base of [undefined, '', 'http://h.example', 'http://h.example/v1']) {
      rows.push(item('host', {kind, base, models: ['x', 'y z']}));
      rows.push(item('ids', {kind, base, models: ['x', 'qwen2.5:7b'], grok: true}), item('ids', {kind, base, models: ['x', 'qwen2.5:7b'], grok: false}));
    }
  }
  return rows;
}

function randomCases(seed, count) {
  let state = seed >>> 0;
  const next = n => {
    state = (Math.imul(1664525, state) + 1013904223) >>> 0;
    return Math.floor(state / 2 ** 32 * n);
  };
  const pick = pool => pool[next(pool.length)];
  const alphabet = [...'aAzZ09+.-:/?#[]%\\@ "', '😀', '한', '\0', '\x7f', '\x9f', '\x80', ...spaces];
  const mutate = text => {
    const chars = Array.from(text);
    chars.splice(next(chars.length + 1), next(2), pick(alphabet));
    return chars.join('');
  };
  const link = () => {
    const kind = pick(['api-key', 'custom', 'local']);
    const count = next(4);
    return {kind, key: pick([undefined, ...keys]), context: pick(contexts), models: Array.from({length: count}, (_, i) => pick(['m', 'n', 'o']) + i),
      base: kind === 'api-key' ? undefined : pick(['http://localhost:11434', 'https://x.example/v1', 'http://h.example/a']),
      auth: pick([undefined, 'bearer', 'x-api-key']), api: pick([undefined, 'chat_completions', 'responses', 'messages']),
      model: pick([undefined, ...modelPicks]), contextModel: pick([undefined, 'm0', 'n1', '', 'zz']), name: mutate(pick(['n', 'My provider', '한']))};
  };
  return Array.from({length: count}, () => {
    const k = pick(['url', 'local', 'models', 'build', 'names', 'toml', 'claude', 'codex', 'grok', 'murl', 'host', 'ids']);
    if (k === 'url' || k === 'local') return item(k, {s: mutate(pick(urls))});
    if (k === 'models') return item(k, {list: Array.from({length: next(5)}, () => pick([...models, 'a', 'b', 'c']))});
    if (k === 'names') return item(k, {list: Array.from({length: next(8)}, () => pick(['k', 'k #2', 'k #3', 'x', 'k #4', mutate('k')]))});
    if (k === 'toml') return item(k, {s: mutate(pick(toml))});
    if (k === 'build') {
      return item(k, {engine: pick(engines), kind: pick([undefined, 'bad', 'api-key', 'custom', 'local']),
        baseUrl: pick([undefined, 'bad', ...urls.slice(0, 20)]), auth: pick([undefined, 'bearer', 'x-api-key', 'other']),
        api: pick([undefined, 'chat_completions', 'responses', 'messages', 'other']), needsKey: pick([undefined, true, false, 'bad']),
        list: pick([undefined, [], ['a'], ['a', 'b'], ['a', 'a'], 'bad', ['ñ']]), rec: next(10) > 0});
    }
    if (k === 'murl') { const l = link(); return item(k, {claude: !!next(2), kind: l.kind, base: l.base}); }
    if (k === 'host') { const l = link(); return item(k, {kind: l.kind, base: pick([undefined, '', ...urls.slice(0, 10)]), models: l.models}); }
    if (k === 'ids') { const l = link(); return item(k, {kind: l.kind, base: l.base, models: l.models, grok: !!next(2)}); }
    return item(k, {link: link()});
  });
}

const reqKey = value => ({error: '', errorI18n: wire('wireEngine.provider.addressRequired')});
function linkOf(l) {
  return {name: l.name, config: {kind: l.kind, baseUrl: l.base, models: [...l.models], auth: l.auth, api: l.api, needsKey: l.kind === 'api-key'},
    key: l.key, model: l.model, context: l.context, contextModel: l.contextModel};
}
function configOf(kind, base, models) { return {kind, baseUrl: base, models: [...models], needsKey: kind === 'api-key'}; }
function hostOf(config) {
  try { return new URL(config.baseUrl ?? 'http://localhost:11434').host; } catch { return null; }
}
const tokBool = v => v === undefined ? '-' : v === true ? 't' : v === false ? 'f' : 'bad';
const tokText = (v, good) => v === undefined ? '-' : good.includes(v) ? v : 'other';

const seed = Number(values.seed);
const count = Number(values.random ?? 0);
if (!Number.isSafeInteger(seed) || !Number.isSafeInteger(count) || count < 0) throw new Error('Invalid seed or random count');
const cases = source || values.random !== undefined ? boundaries().concat(randomCases(seed, count)) : [
  item('url', {s: ' http://localhost:11434/v1/ '}), item('local', {s: 'http://localhost:11434/v1/'}), item('models', {list: ['a', 'a']}),
  item('toml', {s: 'a"b'}), item('claude', {link: linkRows[40]}), item('grok', {link: linkRows[100]})];
const check = s => { if (typeof s === 'string' && !s.isWellFormed()) throw new Error('Case input must be valid UTF-8'); };

for (const row of cases) {
  const {k} = row;
  let spec, real, fields;
  if (k === 'url') {
    check(row.s);
    const f = typeof row.s === 'string' ? factsOf(trimmedOf(row.s)) : null;
    real = urlAnswer(lair.normalizeProviderUrl(row.s));
    spec = typeof row.s === 'string' ? urlAnswer(specUrl(row.s, f)) : 'E:addressRequired';
    fields = ['url', typeof row.s === 'string' ? hex(row.s) : '-', ...factFields(f)];
  } else if (k === 'local') {
    check(row.s);
    const t = trimmedOf(row.s), f1 = factsOf(t);
    real = urlAnswer(lair.normalizeLocalUrl(row.s));
    const first = specUrl(row.s, f1);
    let f2 = null, next = null, f3 = null;
    if ('error' in first) spec = urlAnswer(first);
    else {
      f2 = factsOf(first.url);
      const r = specLocal(row.s, f1, f2, null);
      next = r.next;
      f3 = factsOf(next.trim());
      spec = urlAnswer(specLocal(row.s, f1, f2, f3).result);
    }
    fields = ['local', hex(row.s), ...factFields(f1), ...(f2 ? factFields(f2) : ['-']), opt(next), ...factFields(f3)];
  } else if (k === 'parts') {
    real = spec = urlAnswer(specOut(fakeUrl(row.f)));
    fields = ['parts', ...factFields(row.f)];
  } else if (k === 'models') {
    if (row.bad) { real = spec = urlAnswer(lair.normalizeProviderModels('x')); fields = ['models', 'bad']; }
    else {
      const r = lair.normalizeProviderModels(row.list);
      real = spec = 'error' in r ? keyOf(r) : 'M:' + r.models.join(sep);
      fields = ['models', String(row.list.length), ...row.list.map(m => typeof m === 'string' ? hex(m) : '~')];
    }
    if (row.bad) real = spec = keyOf(lair.normalizeProviderModels('x'));
  } else if (k === 'build') {
    const engine = row.engine;
    const input = row.rec ? {} : null;
    if (row.rec) {
      if (row.kind !== undefined) input.kind = row.kind;
      if (row.baseUrl !== undefined) input.baseUrl = row.baseUrl === 'bad' ? 5 : row.baseUrl;
      if (row.auth !== undefined) input.auth = row.auth;
      if (row.api !== undefined) input.api = row.api;
      if (row.needsKey !== undefined) input.needsKey = row.needsKey === 'bad' ? 'yes' : row.needsKey;
      if (row.list !== undefined) input.models = row.list === 'bad' ? 'x' : row.list;
    }
    const answer = r => 'error' in r ? keyOf(r) : 'P:' + r.provider.kind + '|' + (r.provider.baseUrl ?? '-') + '|' + r.provider.needsKey + '|'
      + (r.provider.auth ?? '-') + '|' + (r.provider.api ?? '-') + '|' + r.provider.models.join(sep);
    const baseOk = typeof row.baseUrl === 'string' && row.baseUrl !== 'bad' ? row.baseUrl : undefined;
    const f = baseOk === undefined ? null : factsOf(trimmedOf(baseOk));
    real = spec = answer(lair.buildProviderConfig(engine, input));
    const rawRead = (() => {
      const r = lair.readProviderConfig(engine, input);
      return 'invalid' in r ? 'R:invalid' : r.provider ? 'R:' + answer({provider: r.provider}) : 'R:none';
    })();
    fields = ['build', engine, row.rec ? '1' : '0', row.kind === undefined ? '-' : ['api-key', 'custom', 'local'].includes(row.kind) ? row.kind : 'bad',
      row.list === undefined ? '-' : row.list === 'bad' ? 'bad' : String(row.list.length), ...(Array.isArray(row.list) ? row.list.map(m => typeof m === 'string' ? hex(m) : '~') : []),
      tokBool(row.needsKey), row.baseUrl === undefined ? '-' : baseOk === undefined ? 'bad' : 's', ...(baseOk === undefined ? [] : [hex(baseOk), ...factFields(f)]),
      tokText(row.auth, ['bearer', 'x-api-key']), tokText(row.api, ['chat_completions', 'responses', 'messages'])];
    // The read answer is the same packet with another kind tag.
    row.read = rawRead;
  } else if (k === 'names') {
    const namer = lair.redactedKeyNamer();
    real = spec = row.list.map(n => namer(n)).join(sep);
    fields = ['names', String(row.list.length), ...row.list.map(hex)];
  } else if (k === 'toml') {
    check(row.s);
    real = spec = lair.tomlString(row.s);
    fields = ['toml', hex(row.s)];
  } else if (k === 'claude' || k === 'codex' || k === 'grok') {
    const l = row.link;
    const link = linkOf(l);
    let facts = [];
    if (k === 'claude') real = envText(lair.claudeProviderEnv(link));
    else if (k === 'codex') {
      const r = lair.codexProviderPrepare(link);
      real = r.args.join(sep) + sep + sep + envText(r.env) + sep + sep + (r.apiKey ?? '-');
    } else {
      const r = lair.grokProviderPrepare(link);
      real = r.toml + sep + sep + r.session + sep + sep + envText(r.env);
    }
    spec = real;
    fields = [k, l.name === undefined ? '-' : hex(l.name), l.kind, opt(l.base), String(l.models.length), ...l.models.map(hex), tokText(l.auth, ['bearer', 'x-api-key']),
      tokText(l.api, ['chat_completions', 'responses', 'messages']), opt(l.key), opt(l.model), opt(l.contextModel),
      l.context === undefined ? '-' : String(l.context), ...(k === 'grok' ? l.models.map(m => hex(lair.grokModelId(m))) : [])];
  } else if (k === 'murl') {
    const config = configOf(row.kind, row.base, []);
    real = spec = lair.providerModelsUrl(row.claude ? 'claude' : 'codex', config) ?? '-';
    fields = ['murl', row.claude ? '1' : '0', row.kind, opt(row.base)];
  } else if (k === 'host') {
    const config = configOf(row.kind, row.base, row.models);
    real = spec = lair.providerHost(config) + sep + lair.providerKindText(config);
    fields = ['host', row.kind, opt(row.base), opt(hostOf(config))];
  } else if (k === 'ids') {
    const config = configOf(row.kind, row.base, row.models);
    real = spec = lair.providerModelIds(row.grok ? 'grok' : 'claude', config).join(sep);
    fields = ['ids', row.grok ? '1' : '0', row.kind, String(row.models.length), ...row.models.map(hex), ...row.models.map(m => hex(lair.grokModelId(m)))];
  } else throw new Error('Unknown case kind ' + k);
  if (spec !== real) throw new Error('Unexplained difference: ' + JSON.stringify({row, spec, real}));
  console.log([JSON.stringify(spec), JSON.stringify(real), ['-', ...fields].join(' ')].join('\t'));
  if (k === 'build') console.log([JSON.stringify(row.read), JSON.stringify(row.read), ['-', 'read', ...fields.slice(1)].join(' ')].join('\t'));
}
