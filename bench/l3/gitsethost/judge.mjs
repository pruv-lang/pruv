import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const [pinPath, copy, seed = '1', random = '500'] = process.argv.slice(2);
const pin = JSON.parse(readFileSync(pinPath, 'utf8'));
const path = 'src/renderer/git-settings-view.ts';
const actual = readFileSync(join(copy, path), 'utf8').split(/\r?\n/);
for (const [range, lines] of Object.entries(pin[path])) {
  const [first, last] = range.split(':').map(Number);
  assert.equal(lines.length, last - first + 1);
  lines.forEach((line, i) => assert.equal(actual[first + i - 1], line, path + ':' + (first + i)));
}
const source = (first, last) => actual.slice(first - 1, last).join('\n');
const oracle = runInNewContext(stripTypeScriptTypes(`
(() => {
  const gitText = key => key.split('.').at(-1);
  let facts;
  const participantMode = () => facts.participant;
  const focusedPane = () => ({ showingNew: facts.showingNew, terminal: facts.hasTerminal });
  const paneFolder = () => facts.paneHasFolder;
  const app = { get tree() { return facts.hasTree; },
    get display() { return { narrow: facts.narrow }; },
    get panes() { return { length: facts.paneCount }; } };
  let MAX_LEAVES;
  ${source(178, 189)}
  ${source(443, 452)}
  ${source(455, 456)}
  ${source(459, 465)}
  ${source(623, 628)}
  ${source(699, 708)}
  function command(h, c) {
    ${source(633, 636)}
      return command;
    }
    return null;
  }
  return { helperText, serviceName, loginCommand, webUrl, fingerprintUrl, sshPageUrl, command,
    openable(f) {
      facts = f;
      MAX_LEAVES = f.maxLeaves;
      return terminalOpenable(f.hasFolder ? '/folder' : undefined);
    } };
})()`, { mode: 'strip' }));

const services = ['github', 'github-enterprise', 'gitlab', 'bitbucket', 'azure', 'other'];
const helpers = ['osxkeychain', 'manager', 'libsecret', 'wincred', 'store', 'cache', 'none', 'other'];
const serviceNames = ['github', 'githubEnterprise', ...services.slice(2)];
const hex = value => value == null ? '-' : 's' + Buffer.from(value, 'utf8').toString('hex');
const cases = [];
function add(op, args, expected, perf = false) {
  cases.push({ op, input: [op, ...args].join('\t'), expected: String(expected), perf });
}
function urls(host, service, perf = false) {
  const h = { host, service };
  add('login_command', [hex(host)], hex(oracle.loginCommand(host)), perf);
  add('web_url', [hex(host)], hex(oracle.webUrl(host)), perf);
  add('ssh_page_url', [service, hex(host)], hex(oracle.sshPageUrl(h)), perf);
}
function command(host, user, port, result = 'hostkey', perf = false) {
  const ssh = user === undefined && port === undefined ? undefined : { user: user ?? "", port };
  const integerPort = Number.isInteger(port) ? port : '-';
  add('host_key_command', [Number(result === 'hostkey'), hex(host), hex(user), integerPort],
    hex(oracle.command({ host }, { result, ssh })), perf);
}
function classify(op, value, perf = false) {
  const expected = op === 'service_of'
    ? services[serviceNames.indexOf(oracle.serviceName(value))]
    : oracle.helperText(value);
  add(op, [hex(value)], expected, perf);
}
const flags = ['participant', 'hasFolder', 'paneHasFolder', 'showingNew', 'hasTerminal', 'hasTree', 'narrow'];
function terminal(mask, paneCount, maxLeaves, perf = false) {
  const bits = flags.map((_, i) => (mask >>> i) & 1);
  const facts = Object.fromEntries(flags.map((key, i) => [key, !!bits[i]]));
  Object.assign(facts, { paneCount, maxLeaves });
  add('terminal_openable', [...bits, paneCount, maxLeaves], Number(oracle.openable(facts)), perf);
}
const hosts = ['', 'a_b', 'a:b', 'ssh.dev.azure.com', 'SSH.dev.azure.com', 'aZ09.-', 'é', 'x\n', 'x\t', 'x\0'];
const ports = [undefined, -1, 0, 1, 22, 65535, 65536, 1.5, NaN, Infinity];
for (const service of services) {
  classify('service_of', service);
  add('fingerprint_url', [service], hex(oracle.fingerprintUrl({ service })));
  for (const host of hosts) urls(host, service);
}
for (const helper of helpers) classify('helper_of', helper);
for (const value of ['', 'unknown', 'GITHUB', 'Manager', '🧪']) {
  classify('service_of', value);
  classify('helper_of', value);
}
for (const host of hosts) {
  for (const port of ports) command(host, 'deploy', port);
  command(host, 'deploy', 22, 'hostkey-changed');
}
for (const user of [undefined, '', 'a'.repeat(64), 'a'.repeat(65), '한글', 'é', '🧪']) {
  command('example.org', user, undefined);
}
for (let byte = 0; byte <= 127; byte++) {
  const char = String.fromCharCode(byte);
  command('example.org', 'a' + char + 'z', 22);
  urls('a' + char + 'z', 'github');
}
for (let mask = 0; mask < 128; mask++) {
  for (const max of [0, 1, 8, 0xffffffff]) {
    for (const count of new Set([Math.max(0, max - 1), max, Math.min(0xffffffff, max + 1)])) {
      terminal(mask, count, max);
    }
  }
}

let rng = Number(seed) >>> 0;
function rand(limit) {
  rng = (Math.imul(rng, 1664525) + 1013904223) >>> 0;
  return (rng >>> 8) % limit;
}
const pick = values => values[rand(values.length)];
const alphabet = 'aZ09.-';
const makeText = length => Array.from({ length }, () => pick(alphabet)).join('');
for (let i = 0; i < Number(random); i++) {
  const host = rand(4) ? makeText(rand(261)) : pick(hosts);
  const user = rand(3) ? makeText(rand(70)) : pick([undefined, '_', 'x@y', 'é']);
  urls(host, pick(services));
  command(host, user, rand(2) ? rand(65537) : pick(ports), pick(['hostkey', 'hostkey', 'other']));
  classify('service_of', pick([...services, makeText(12)]));
  classify('helper_of', pick([...helpers, makeText(12)]));
  terminal(rand(128), rand(33), rand(33));
}

for (let length = 0; length <= 260; length++) {
  const host = 'a'.repeat(length);
  urls(host, services[length % 5], true);
  command(host, 'deploy', ports[length % 7], 'hostkey', true);
}
for (const service of services) classify('service_of', service, true);
for (const helper of helpers) classify('helper_of', helper, true);
for (const mask of [0, 1, 10, 34, 98]) terminal(mask, 2, 4, true);
console.log(JSON.stringify(cases));
