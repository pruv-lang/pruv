import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const [pinPath, copy, seed, random] = process.argv.slice(2);
const pin = JSON.parse(readFileSync(pinPath, 'utf8'));
for (const [file, ranges] of Object.entries(pin)) {
  const actual = readFileSync(join(copy, file), 'utf8').split(/\r?\n/);
  for (const [range, lines] of Object.entries(ranges)) {
    const [first, last] = range.split(':').map(Number);
    assert.equal(lines.length, last - first + 1);
    assert.deepEqual(actual.slice(first - 1, last), lines, file + ':' + range);
  }
}
const wizard = 'src/renderer/remote-wizard.ts';
const cut = (file, range) => pin[file][range].join('\n').replace(/^export /gm, '');
const body = [
  cut('src/remote/ssh-route.ts', '36:37'),
  cut('src/remote/shared.ts', '1146:1160'),
  ...['83:86', '119:121', '124:127', '130:132', '162:163', '188:200', '331:334',
    '341:357', '363:370'].map(range => cut(wizard, range)),
].join('\n');
const oracleSource = stripTypeScriptTypes(
  '(() => {\n' +
  'let path, sshStatus, address, classify, useKnown;\n' +
  'const t = key => key, block = () => false;\n' +
  'const tunnelOfAddress = value => classify(value);\n' +
  'const tsServeAddress = () => address, cloudflareAddress = () => address;\n' +
  body + '\n' +
  'function stepsOf(done, blocked, running) {\n' + cut(wizard, '383:392') + '\n}\nreturn steps;\n}\n' +
  'return { autoPairNeeded, sshOn, sshReady, sshFirewallPassed, blockedNetworks, sshRouteSaved, ' +
  'linkReady, tailscaleReason, wizardLink, stepsOf, channelOrigin,\n' +
  'ssh(status) { sshStatus = status; },\n' +
  'rewrite(link, route, known, classifier) { classify = classifier; return wizardLink(link, route, known); },\n' +
  'usable(value, route, raw) { path = route; address = raw; return linkUsable(value); },\n' +
  // Expose the same cut with its address callee injected, to exercise form values outside the origin grammar.
  'usableKnown(value, route, known) { path = route; useKnown = known; return direct(value); }\n' +
  '};\n' +
  'function direct(value) { const wizardAddress = () => useKnown;\n' +
  cut(wizard, '363:370') + '\nreturn linkUsable(value);\n}\n})()\n'
);
const oracle = runInNewContext(oracleSource, { URLSearchParams });
// WHATWG form decoding begins by UTF-8 encoding the entire input. Node can
// truncate a literal non-ASCII code unit when mixed with a malformed escape.
const specOracle = runInNewContext(oracleSource, {
  URLSearchParams: class extends URLSearchParams {
    constructor(query) { super(query.replace(/[^\x00-\x7f]/gu, encodeURIComponent)); }
  },
});

const cases = [];
const hex = s => 's' + Buffer.from(s).toString('hex');
const opt = s => s == null ? '-' : hex(s);
const flag = b => Number(Boolean(b));
const list = (xs, encode) => [xs.length, ...xs.flatMap(encode)];
function add(op, args, expected, perf = false, kd = undefined) {
  cases.push({ op, input: [op, ...args].join(' '), expected: expected.join(' '), perf, kd });
}
function pair(state, blocked, locked, pairing, ended, usable, perf = false) {
  const value = { state, blocked, controlLocked: locked, pairing: pairing ? { ended } : null };
  add('auto_pair_needed', [state, flag(blocked), flag(locked), flag(pairing), flag(ended), usable],
    [flag(oracle.autoPairNeeded(value, usable))], perf);
}
function ssh(status) {
  oracle.ssh(status);
  add('ssh', status ? [status.state, flag(status.listening), status.firewall ?? '-'] : ['-'],
    [flag(oracle.sshOn()), flag(oracle.sshReady()), flag(oracle.sshFirewallPassed())]);
}
function networks(profiles, perf = false) {
  oracle.ssh({ blockedProfiles: profiles });
  const kinds = oracle.blockedNetworks().split(', ').map(key => key.split('.').at(-1));
  add('blocked_networks', list(profiles ?? [], p => [hex(p)]), list(kinds, kind => [kind]), perf);
}
function steps(rows, blocked, running, perf = false) {
  const states = oracle.stepsOf(rows.map(([id, done]) => [id, '', done]), blocked ? { step: blocked } : null, running);
  add('steps_of', [blocked ?? '-', flag(running), ...list(rows, ([id, done]) => [id, flag(done)])],
    list(states, row => [row.id, row.state]), perf);
}

const routes = ['tailscale', 'ssh', 'cloudflare'];
const phases = ['missing', 'stopped', 'needs-login', 'conflict', 'needs-machine-auth', 'needs-approval',
  'denied', 'ready', 'on', 'error', null];
const ids = ['server', 'door', 'link', 'ts-on', 'ts-open', 'cf-bin', 'cf-login', 'cf-create',
  'cf-token', 'cf-door', 'cf-run', 'cf-check'];
const classify = value => value.includes('.ts.') || value.startsWith('T') ? 'tailscale'
  : value.includes('.cf.') || value.startsWith('C') ? 'cloudflare' : null;
const decode = raw => {
  try { return decodeURIComponent(raw); } catch { return null; }
};
function rewrite(link, route, known, perf = false) {
  const at = link.indexOf('?');
  const tunnels = at < 0 ? [] : link.slice(at + 1).split('&').filter(p => p.startsWith('u='))
    .map(p => decode(p.slice(2))).map(value => value === null ? '-' : classify(value) ?? '-');
  add('wizard_link', [hex(link), route, opt(known), ...list(tunnels, x => [x])],
    [hex(oracle.rewrite(link, route, known, classify))], perf);
}
function usable(link, route, known, pairing = true, ended = false, raw = false) {
  const value = { pairing: pairing ? { link, ended } : null };
  const evaluate = judge => raw ? judge.usable(value, route, known) : judge.usableKnown(value, route, known);
  const original = evaluate(oracle);
  const spec = evaluate(specOracle);
  add('link_usable', [hex(link), route, opt(known), flag(pairing), flag(ended), flag(raw)],
    [flag(spec)], false, original !== spec ? 'KD-2' : undefined);
}

for (const state of ['on', 'off', 'other'])
  for (const blocked of [false, true]) for (const locked of [false, true])
    for (const pairing of [false, true]) for (const ended of [false, true])
      for (const count of [-1, 0, 1, 2])
        pair(state, blocked, locked, pairing, ended, count, true);
ssh(null);
for (const state of ['on', 'off', 'missing', 'unknown'])
  for (const listening of [false, true]) for (const firewall of [null, 'ok', 'blocked', 'unknown'])
    ssh({ state, listening, firewall });
for (const profiles of [null, [], ['domain'], ['private'], ['public'], ['unknown'],
  ['private', 'domain', 'Private', 'private', '도메인', '', 'public'],
  Array.from({ length: 64 }, (_, i) => ['domain', 'private', 'x'][i % 3])])
  networks(profiles, true);
for (const enabled of [false, true]) for (const via of [...routes, null]) {
  add('ssh_route_saved', [flag(enabled), via ?? '-'],
    [flag(oracle.sshRouteSaved({ settings: { cloudflare: { enabled, via } } }))]);
}
for (const pairing of [false, true]) for (const ended of [false, true])
  add('link_ready', [flag(pairing), flag(ended)], [flag(oracle.linkReady({ pairing: pairing ? { ended } : null }))]);
for (const phase of phases)
  add('tailscale_reason', [phase ?? '-'], [oracle.tailscaleReason(phase).split('.').at(-1)]);

steps([], null, true);
steps([['link', false], ['link', false], ['link', true]], 'link', true);
steps([['link', false], ['link', false], ['link', true]], 'link', false);
for (let first = 0; first <= ids.length; first++)
  for (const blocked of [null, ...ids]) for (const running of [false, true])
    steps(ids.map((id, i) => [id, i < first || (i > first && i % 3 === 0)]), blocked, running, true);

const octets = [
  '', 'T', 'C', 'X', '+', '%2B', '%2b', 'a+b', 'a%20b', '%', '%0', '%G1', '%25', '%00',
  '한😀', '%ED%95%9C%F0%9F%98%80', '%C2%80', '%C0%AF', '%E0%80%80', '%E0%90%80', '%E0%A0%80',
  '%ED%A0%80', '%ED%9F%BF', '%E2%82', '%E2%82%41', '%E2%28%A1', '%F0%80%80%80',
  '%F0%90%80%80', '%F4%8F%BF%BF', '%F4%90%80%80', '%F5%80%80%80', '%FF', '%80',
  '%EF%BB%BF', '%E2é', '�', 'a=b', 'a#b',
];
const queries = [
  '', 'lair:opaque', 'lair:?', '?&', '?&&', '?s&sp&k&tp', '?k=a&sp=b&tp=c&s=d&k=e&%73=f',
  '?s&k&sp&tp&s0&Sp&TP&%6b&foo==&&', '한😀?&a&', '?%75=u&u&u=&U=no', '??%75=+&u=end',
  '???u=one', '??u=one&?u=no', '?c=1&u=X&u=C&u=T&u=%54&u=T&c=2&u=C&',
  '?u=%FF&u=T&u=C&u=%FF', '?u=first&u=last', '?x=u%3Dtrick&u=x#raw', '?&&s&&u=',
  ...octets.map(raw => '?pc=a&u=X&u=' + raw + '&u=T&u=' + raw + '&n=한글'),
];
for (const link of queries) {
  const value = link.split('&u=')[2] ?? '';
  const form = new URLSearchParams('u=' + value).get('u');
  const specForm = new URLSearchParams('u=' + value.replace(/[^\x00-\x7f]/gu, encodeURIComponent)).get('u');
  for (const route of routes) {
    for (const known of new Set([null, '', 'T', 'C', 'X', 'one', 'last', 'end', 'u', 'x#raw',
      'missing', ' ', 'a b', 'a+b', '+', form, specForm, decode(value)])) {
      rewrite(link, route, known);
      usable(link, route, known);
    }
    usable(link, route, null, false, false);
    usable(link, route, null, true, true);
  }
}
const origins = ['', 'https://a.test', 'HTTPS://A.TEST:0443/', 'https://a.test:65535',
  'https://a.test:65536', 'https://a.test:0', 'http://a.test', 'https://127.0.0.1',
  'https://a.test/foo', 'https://-a.test', 'https://a.123', 'https://a.test.',
  ' https://A.TEST/\t', 'https://' + 'a'.repeat(63) + '.test', 'https://' + 'a'.repeat(64) + '.test',
  '\u00a0https://a.test\u00a0', 'https://K.test', '\ufeffhttps://a.test', 'https://a。test'];
for (const address of origins) {
  const original = oracle.channelOrigin(address);
  const ascii = /^[\x00-\x7f]*$/.test(address);
  const spec = ascii ? original : null;
  add('channel_origin', [hex(address)], [opt(spec)], false, original !== spec ? 'KD-1' : undefined);
  if (ascii) {
    for (const route of routes)
      usable('?u=https%3A%2F%2Fa.test', route, address, true, false, true);
  }
}

// A deterministic grid spanning 0..4096 bytes and 0..64 addresses.
for (let n = 0; n <= 64; n++) {
  const body = Array.from({ length: n }, (_, i) =>
    'u=' + ['T%2B', 'C+%20', 'X%F0%9F%98%80', '%FF', 'https%3A%2F%2Fa.ts.test'][i % 5]).join('&');
  const bytes = n * 64;
  for (const route of ['tailscale', 'cloudflare']) {
    if (n === 0) {
      rewrite('', route, null, true);
    } else {
      const prefix = 'lair:?s=a&pc=' + body.length + '&' + body + '&n=';
      rewrite(prefix + 'x'.repeat(bytes - prefix.length), route, n % 2 ? 'T+' : 'C+ ', true);
    }
  }
}

let state = Number(seed) >>> 0;
const next = () => (state = (Math.imul(state, 1664525) + 1013904223) >>> 0);
const pick = xs => xs[Math.floor(next() / 2 ** 32 * xs.length)];
for (let i = 0; i < Number(random); i++) {
  const parts = Array.from({ length: next() % 32 }, () => pick(['u=', '%75=', 's=', 'k=', 'x=', 'u', '']) +
    (pick(octets) + pick(octets)));
  const link = pick(['lair:?', 'lair:??', '?', '😀?']) + parts.join('&');
  const addresses = new URLSearchParams(link.slice(link.indexOf('?') + 1)).getAll('u');
  const known = pick([null, ...addresses, ...octets]);
  const route = pick(routes);
  rewrite(link, route, known);
  usable(link, route, known);
  steps(Array.from({ length: next() % 13 }, () => [pick(ids), pick([true, false])]), pick([null, ...ids]), pick([true, false]));
}

process.stdout.write(JSON.stringify(cases));
