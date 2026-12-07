import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { parseArgs } from 'node:util';

const {values, positionals: [source, packet]} = parseArgs({
  allowPositionals: true,
  options: {seed: {type: 'string', default: '1'}, random: {type: 'string'}, 'print-cuts': {type: 'boolean'}},
});
const path = 'src/desktop/browser/address.ts';
const address = source === '-' ? readFileSync(0, 'utf8') : source ? readFileSync(join(source, path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || join(homedir(), 'Projects/lair'),
    'show', '6fc47362c:' + path], {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe']});
const lines = address.split('\n');
const cut = (first, last) => lines.slice(first - 1, last).join('\n');
const pieces = [cut(6, 12), cut(59, 75), cut(81, 88)];
if (values['print-cuts']) {
  console.log(JSON.stringify(pieces));
  process.exit(0);
}

class BrowserInputError extends Error {
  constructor(code, params) {
    super(code);
    this.code = code;
    this.params = params;
  }
}
let current, insideCalls;
const fileAddressOf = () => current.is_file ? 'file:///input' : null;
function fileInside(address, folder) {
  const first = insideCalls++ === 0;
  if (address !== 'file:///input' || folder !== (first ? '/project' : current.outputFolder) ||
      (!first && (!folder || insideCalls !== 2))) throw new Error('Unexpected fileInside call');
  return (first ? current.inside : current.out_inside) ?? null;
}
const load = body => new Function('return ' + stripTypeScriptTypes(
  '(function (BrowserInputError, fileAddressOf, fileInside) {\n' +
  body.replace(/^export /gm, '') + '\n})'))()(BrowserInputError, fileAddressOf, fileInside);
const lair = load(pieces.join('\n') + '\nreturn {isLocalUrl, normalizeAddress, openAddress};');
const localHost = load('return (host) => {\n' + cut(9, 11) + '\n};');
const plan = load('return (input) => {\n' + cut(60, 65)
  .replace('throw refuse()', "return 'Refuse'")
  // The port assignment ends on its own line.
  .replace(/full = [^\n]+;\n  else/, "return 'LocalPort';\n  else")
  + "\nreturn 'NoScheme';\n}\nreturn 'AsIs';\n};");
const accepts = load('return (url) => {\n' +
  cut(71, 71).replace('throw refuse();', 'return false;') + '\nreturn true;\n};');
const serialize = load('return (url) => {\n' + cut(72, 74) + '\n};');
const slice = load('return (input) => {\n' + cut(60, 61) + '\nreturn refuse().params.address;\n};');
const high = /[\uD800-\uDBFF]$/;
function refuseText(input) {
  const text = slice(input);
  return high.test(text) ? text.slice(0, -1) : text;
}

function facts(full) {
  let url;
  try { url = new URL(full); } catch { return null; }
  const {protocol, hostname} = url;
  const keep = url.toString();
  const final = serialize(url);
  return {protocol, hostname, keep, replacement: hostname === url.hostname ? null : url.hostname, final};
}

function observe(fn) {
  try { return fn(); } catch (error) {
    if (!(error instanceof BrowserInputError)) throw error;
    return error.code === 'localGuest' ? 'E:localGuest' : 'E:' + error.code + ':' + error.params.address;
  }
}

const spaces = ['\t', '\n', '\v', '\f', '\r', ' ', '\xa0', '\u1680',
  ...Array.from({length: 11}, (_, i) => String.fromCharCode(0x2000 + i)),
  '\u2028', '\u2029', '\u202f', '\u205f', '\u3000', '\ufeff'];
const otherSpaces = ['\u200b', '\u180e', '\x85', '\u2060', '\u200c', '\u2027', '\u202a', '\u205e', '、', '\u1681'];
const hosts = ['', '.', '[', ']', '[]', 'localhost', 'LOCALHOST', '.localhost', 'a.localhost', 'localhost.',
  'localhost..', '[::1]', '[::1].', '[::1.]', '::1', '127.0.0.1', '127.1.2.3', '127.0.0.1.',
  '127.0.0.1234', '127.a.0.1', '1270.0.0.1', '127.0.0.', '127.0.0.1.2', '128.0.0.1', '[127.0.0.1]'];
const texts = ['', ' ', ...Array.from({length: 7}, (_, i) => '1'.repeat(i + 1)), '0', '9', '00080', '65536',
  '１１', 'a:80', 'a:80/x', 'a:80?', 'a:80#', 'a:x', 'a:', 'a+b.c-d:e', 'abc+def:e', 'abc.def:e',
  'abc-def:e', 'abc0:e', 'A:x', 'Z:x', 'z:x', 'http;foo', 'ftp://x', 'javascript:alert(1)', '1a:2',
  'localhost:3000', 'LOCALHOST:3000/a', 'http://0.0.0.0:80', '[::]:80', '0.0.0.0', '[::]', '::1',
  '[::1]:3000', 'http://[::]/x', 'http://127.1', '127.1', 'localhost.', 'a.localhost', 'https://example.org/a b',
  'https://user:pass@0.0.0.0:8080/x', 'http://例え.jp/', 'a:80x', 'a:９', 'a\u202f:80', ':80', 'a/:80',
  'x'.repeat(2048), 'x'.repeat(2049), 'x'.repeat(2046) + '😀', 'x'.repeat(2047) + '😀',
  '🀀'.repeat(1024), '🀀'.repeat(1024) + 'x',
  ...spaces.flatMap(s => [s, s + '80', '80' + s, s + '80' + s, 'a' + s + ':80']),
  ...otherSpaces.map(s => s + '80' + s)];
const refusals = ['', '😀', '🀀', 'x'.repeat(199), 'x'.repeat(200), 'x'.repeat(201), 'x'.repeat(199) + '😀',
  'x'.repeat(198) + '😀x', '😀'.repeat(101), '🀀'.repeat(101), ...spaces.map(s => s + 'a' + s)];
const item = (k, s) => ({k, s});

function boundaries() {
  const cases = [...hosts.map(s => item('host', s)), ...refusals.map(s => item('refuse', s)),
    ...texts.flatMap(s => [item('plan', s), item('normalize', s)]),
    item('normalize', 'ftp:' + 'x'.repeat(195) + '😀'),
    ...['http://127.1', 'http://[::1]', 'http://LOCALHOST.', 'https://example.org', 'invalid']
      .map(s => item('local', s))];
  for (const is_file of [false, true]) {
    for (const guest of [false, true]) {
      for (const inside of [null, '', 'file:///project/한글']) {
        for (const out_inside of [null, 'file:///output/😀']) {
          for (const outputFolder of [undefined, '', '/output']) {
            cases.push({k: 'open', s: is_file ? '  /' + 'x'.repeat(198) + '😀  ' : 'localhost:80',
              is_file, guest, inside, out_inside, outputFolder});
          }
        }
      }
    }
  }
  return cases;
}

function randomCases(seed, count) {
  let state = seed >>> 0;
  const next = n => {
    state = (Math.imul(1664525, state) + 1013904223) >>> 0;
    return Math.floor(state / 2 ** 32 * n);
  };
  const pick = pool => pool[next(pool.length)];
  const alphabet = [...'aAzZ09+.-:/?#[]%\\', '😀', '🀀', '한', '９', '\0', ...spaces, ...otherSpaces];
  return Array.from({length: count}, () => {
    const k = pick(['host', 'refuse', 'plan', 'normalize', 'open']);
    // Direct host inputs model hostnames. Control characters and whitespace cannot appear here.
    const chars = Array.from(pick(k === 'host' ? hosts : k === 'refuse' ? refusals : texts));
    const at = next(chars.length + 1);
    chars.splice(at, next(2), pick(k === 'host' ? [...'ab012789.[]:'] : alphabet));
    const s = chars.join('');
    return {k, s, is_file: !!next(2), guest: !!next(2),
      inside: pick([null, '', 'file:///project/a']), out_inside: pick([null, '', 'file:///output/b']),
      outputFolder: pick([undefined, '', '/output'])};
  });
}

const hex = text => 'x' + Buffer.from(text).toString('hex');
const opt = text => text == null ? '-' : hex(text);
const factFields = f => f ? [hex(f.protocol), hex(f.hostname), hex(f.keep), opt(f.replacement), opt(f.final)] : ['-'];
const seed = Number(values.seed);
const count = Number(values.random ?? 0);
if (!Number.isSafeInteger(seed) || !Number.isSafeInteger(count) || count < 0) throw new Error('Invalid seed or random count');
const cases = packet ? JSON.parse(readFileSync(packet, 'utf8')) : source || values.random !== undefined
  ? boundaries().concat(randomCases(seed, count))
  : [item('normalize', ' 8080 '), item('normalize', 'http://[::]'), item('normalize', 'ftp://example.org'),
     item('local', 'http://127.1'), {k: 'open', s: '/outside', is_file: true, guest: false},
     {k: 'open', s: '/input', is_file: true, outputFolder: '/output', out_inside: 'file:///output/input'},
     item('refuse', 'x'.repeat(199) + '😀')];

for (const row of cases) {
  current = row;
  insideCalls = 0;
  const {k, s, is_file, guest, inside, out_inside, outputFolder} = row;
  if (!s.isWellFormed()) throw new Error('Case input must be valid UTF-8');
  const trimmed = s.trim();
  let spec, real;
  const fields = [k, hex(s)];
  if (k === 'host' || k === 'local') {
    const host = k === 'host' ? s.toLowerCase() : facts(s)?.hostname.toLowerCase();
    fields[0] = 'host';
    fields[1] = opt(host);
    spec = host != null && localHost(host) ? 'T' : 'F';
    real = k === 'local' ? (lair.isLocalUrl(s) ? 'T' : 'F') : spec;
  } else if (k === 'plan') {
    spec = real = plan(s);
  } else if (k === 'refuse') {
    spec = refuseText(s);
    real = slice(s);
  } else {
    const candidates = ['http://localhost:' + trimmed, trimmed, 'http://' + trimmed, 'https://' + trimmed].map(facts);
    const out = outputFolder ? out_inside : null;
    fields.push(hex(trimmed));
    if (k === 'open') fields.push(is_file ? '1' : '0', guest ? '1' : '0', opt(inside), opt(out));
    else if (k !== 'normalize') throw new Error('Unknown case kind ' + k);
    fields.push(...candidates.flatMap(factFields));
    const normalize = () => {
      const p = plan(s);
      const local = candidates[2] && localHost(candidates[2].hostname.toLowerCase());
      const index = {LocalPort: 0, AsIs: 1, NoScheme: local ? 2 : 3}[p];
      const parsed = candidates[index];
      return parsed && accepts(parsed) ? parsed.final : 'E:badAddress:' + refuseText(s);
    };
    spec = k === 'open' && is_file ? guest ? 'E:localGuest' :
      (inside ?? out ?? 'E:localOutside:' + refuseText(s)) : normalize();
    real = observe(() => k === 'open' ? lair.openAddress(s, '/project', !!guest, outputFolder) : lair.normalizeAddress(s));
  }
  let kd = '-';
  if (spec !== real) {
    const truncated = k === 'refuse' || real.startsWith('E:badAddress:') || real.startsWith('E:localOutside:');
    if (!truncated || !high.test(slice(s)) || real !== spec + trimmed[199] ||
        !/[\uDC00-\uDFFF]/.test(trimmed[200] ?? '')) {
      throw new Error('Unexplained difference: ' + JSON.stringify({row, spec, real}));
    }
    kd = 'KD-1';
  }
  console.log([JSON.stringify(spec), JSON.stringify(real), [kd, ...fields].join(' ')].join('\t'));
}
