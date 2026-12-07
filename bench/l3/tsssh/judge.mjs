import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const [copy, seed, random] = process.argv.slice(2);

function pinned(file, hash) {
  const path = join(copy, 'src/renderer', file);
  const data = readFileSync(path);
  assert.equal(createHash('sha256').update(data).digest('hex'), hash, path);
  const lines = data.toString('utf8').split('\n');
  return (first, last = first) => {
    const piece = lines.slice(first - 1, last);
    assert.equal(piece.length, last - first + 1);
    return piece.join('\n');
  };
}

const ts = pinned('remote-tailscale-steps.ts',
  '4eb32838727997e4adaab20d10a2cfb22a693d153b761c16632c188fe61b2f4b');
const ssh = pinned('remote-ssh-connect.ts',
  '7e27fe799dae01121d03b96cb44aaca6a5bbce2700b6c5b7245cfddcf7338791');

// Strip only the module export markers and TS types; all decision lines come from checked cuts.
const source = [
  'let wait, failure, lastState, link, password, manual, phase, manualOpen, supported;',
  'const sshSupported = () => supported;',
  ts(91, 93), ts(96, 98), ts(104), ts(118, 125), ts(128, 131), ts(219, 227),
  ssh(17, 37), ssh(70),
  'function linkOk(value: string) {',
  ssh(77, 81),
  'return true; }',
  ssh(90), ssh(93), ssh(347, 357),
  '({ isTsHumanPhase, isTsNetAddress, kindOfPhase, settledBy, reopenLabelOf, sshCodeText, linkOk,',
  '  key(w) { wait = w; return tsWaitKey(); },',
  '  reach(code) { failure = code == null ? null : { code }; return unreachable(); },',
  '  line(state) { lastState = state; return sshStateLine(); },',
  '  wanted(l, open, support, h, u) {',
  '    link = l; manualOpen = open; supported = support; manual = { host: h, user: u };',
  '    return sshWanted(); },',
  '  dirty(l, p, h, u, c, ph) {',
  '    link = l; password = p; manual = { host: h, user: u, code: c }; phase = ph;',
  '    return sshDirty(); },',
  '  capture(value) { supported = true; return linkOk(value); },',
  '  captureUnsupported(value) { supported = false; return linkOk(value); } })',
].join('\n').replace(/^export /gm, '');

const api = runInNewContext(stripTypeScriptTypes(source), {
  URL, URLSearchParams, t: (key, args) => args === undefined ? key : { key, args },
});

const phases = ['missing', 'stopped', 'needs-login', 'needs-machine-auth',
  'needs-approval', 'conflict', 'denied', 'ready', 'on', 'error'];
const kinds = ['approval', 'login', 'machine-auth', 'app', 'missing'];
const owners = ['serve', 'wizard', 'connect', 'again'];
const goals = ['approval', 'running'];
const formPhases = ['idle', 'password', 'hostkey'];
const linkStates = ['ready', 'starting', 'retrying', 'closed', 'failed'];
const codes = [
  'auth', 'hostkey', 'refused', 'timeout', 'forward', 'negotiate', 'no-port', 'forbidden-remote-port',
  'invalid', 'unavailable', 'cancelled', 'key-install-failed', 'missing-ssh', 'busy',
  null, '', 'register:', 'register:auth', 'register:😀', 'register:register:', 'register',
  'registerX', ' register:auth', 'REGISTER:auth', 'AUTH', 'auth ', 'hostkey-scan', 'exited', 'other',
];
const reopenCodes = new Map([
  ['remote.tsHuman.approval.reopen', 'ApprovalReopen'],
  ['remote.tsHuman.approval.open', 'ApprovalOpen'],
  ['remote.tsHuman.login.reopen', 'LoginReopen'],
  ['remote.tsHuman.login.open', 'LoginOpen'],
  ['remote.tsServe.openAdmin', 'OpenAdmin'],
  ['remote.tsServe.download', 'Download'],
  ['', 'Nothing'],
]);

const hex = text => 's' + Buffer.from(text).toString('hex');
const opt = text => text == null ? '-' : hex(text);
const bit = Number;
const tag = text => text ?? '-';
const errTag = key => key.slice('remote.ssh.err.'.length);
const cases = [];
function add(op, fields, expected, perf = false) {
  cases.push({ op, input: [op, ...fields].join(' '), expected: String(expected), perf });
}

function host(address) {
  let name = '';
  try { name = new URL(address).hostname; } catch {}
  add('is_ts_net', [hex(name)], bit(api.isTsNetAddress(address)));
}
function wait(w, perf = false) {
  add('wait_key', w ? [w.job, w.owner, w.kind, bit(w.expired), bit(w.opened)] : ['-'],
    hex(api.key(w)), perf);
}
function err(code, perf = false) {
  add('ssh_err', [opt(code)], errTag(api.sshCodeText(code)), perf);
  add('unreachable', [opt(code)], bit(api.reach(code)));
}
function capture(value, perf = false) {
  add('ssh_link_ok', [hex(value)], bit(api.capture(value)), perf);
}
function wanted(l, open, support, h, u) {
  add('ssh_wanted', [hex(l), bit(open), bit(support), hex(h), hex(u)],
    bit(api.wanted(l, open, support, h, u)));
}
function dirty(l, p, h, u, c, phase) {
  add('ssh_dirty', [hex(l), hex(p), hex(h), hex(u), hex(c), phase], bit(api.dirty(l, p, h, u, c, phase)));
}

for (const phase of [null, ...phases]) {
  add('is_ts_human', [tag(phase)], bit(api.isTsHumanPhase(phase)));
}
for (const phase of phases) {
  add('kind_of_phase', [phase], tag(api.kindOfPhase(phase)));
  for (const goal of goals) {
    for (const httpsAllowed of [undefined, false, true]) {
      add('settled_by', [goal, phase, httpsAllowed === undefined ? '-' : bit(httpsAllowed)],
        bit(api.settledBy({ goal }, { phase, httpsAllowed })), true);
    }
  }
}
for (const kind of kinds) {
  for (const opened of [false, true]) {
    const expected = reopenCodes.get(api.reopenLabelOf(kind, opened));
    assert.notEqual(expected, undefined);
    add('reopen_of', [kind, bit(opened)], expected);
  }
}
for (const address of [
  '', 'not a URL', 'https://a.ts.net:443/path', 'https://a.TS.NET', 'https://ts.net',
  'https://a.ts.net.', 'https://a.ts.net.evil', 'https://ats.net', 'https://a-ts.net',
  'https://a.ts.ne', 'https://.ts.net', 'lair://a.Ts.NeT/', 'lair://한글.TS.NET',
  'https://한글.ts.net', 'https://a。ｔｓ。ｎｅｔ', 'lair://a.ｔｓ.net', 'lair://a.tſ.net',
  'file:///foo.ts.net', 'https://a.ts.net@evil', 'https://%61.ts.net',
]) host(address);

wait(null, true);
for (const job of [0, 1, 9, 10, 99, 100, -1, Number.MAX_SAFE_INTEGER, Number.MIN_SAFE_INTEGER]) {
  for (const owner of owners) for (const kind of kinds) {
    for (const expired of [false, true]) for (const opened of [false, true]) {
      wait({ job, owner, kind, expired, opened }, job === 1);
    }
  }
}

for (const code of codes) {
  err(code, true);
  for (const state of [null, ...linkStates, 'other']) {
    const line = api.line(state === null ? null : { state, code });
    const expected = typeof line === 'string' ? line.slice('remote.ssh.state.'.length)
      : line ? 'failed ' + errTag(line.args.reason) : '-';
    if (line && typeof line !== 'string') assert.equal(line.key, 'remote.ssh.state.failed');
    add('ssh_line', [tag(state), opt(code)], expected);
  }
}

const prefix = 'lair://pair?';
assert.equal(api.captureUnsupported(prefix + 's=x'), false); // host capability guard
for (const value of ['', 'lair://pair', 'lair://pairs?s=x', 'lair://pair/s?x', 'http://pair?s=x',
  'lair://paır?s=x', 'lair://paiR?s=x', 'LAIR://PAIR?s=x', 'x' + prefix + 's', prefix]) {
  capture(value, true);
}
for (const suffix of [
  's', 's=', 's=x', 'S=x', '%73=x', '%53=x', '%2573=x', 's%00=x', 's+=x', '+s=x', 's =x',
  'x=s', 'x=%26s=', 'x=s&%73', 'x=s&&s=&s=x', 'x==s', 'x=&s', '&&', '=s', '%7=x', '%FF=x',
  '?s', '??s', '?%73=x', '?S', 's#tag', 's=x#tag', 'x=#tag&s', 's;foo', 's=😀', '💻=x&s',
  's\x00', 's\x00=x', '%73%FF=x',
]) capture(prefix + suffix, true);

const spaces = [' ', '\t', '\n', '\v', '\f', '\r', '\u00a0', '\u1680',
  ...Array.from({ length: 11 }, (_, n) => String.fromCodePoint(0x2000 + n)),
  '\u2028', '\u2029', '\u202f', '\u205f', '\u3000', '\ufeff'];
const nonSpaces = ['\u0085', '\u180e', '\u200b', '😀', '\0'];
for (const space of [...spaces, ...nonSpaces, '\ufeff \u3000']) {
  capture(space + prefix + 's');
  capture(prefix + 's' + space);
  capture(space + prefix + '%73' + space);
  wanted('', true, true, space, '');
  wanted('', true, true, '', space);
}
for (const length of [32, 64, 128, 256, 512, 1023, 1024]) {
  for (const end of ['&s', '&x']) {
    const value = prefix + 'a=' + 'x'.repeat(length - prefix.length - 2 - end.length) + end;
    assert.equal(Buffer.byteLength(value), length);
    capture(value, true);
  }
}
for (const l of ['', ' ']) for (const open of [false, true]) for (const supported of [false, true]) {
  for (const h of ['', ' ', 'host']) for (const u of ['', '\ufeff', 'user']) {
    wanted(l, open, supported, h, u);
  }
}
for (let mask = 0; mask < 32; mask++) for (const phase of formPhases) {
  dirty(...Array.from({ length: 5 }, (_, i) => mask & (1 << i) ? ' ' : ''), phase);
}

let rng = Number(seed) >>> 0;
function pick(n) {
  rng = (Math.imul(rng, 1664525) + 1013904223) >>> 0;
  return (rng >>> 8) % n;
}
const item = values => values[pick(values.length)];
const fragments = [...spaces, ...nonSpaces, 'a', 's', 'S', '&', '?', '=', '%73', '#', '%', '%00', '한글'];
const noise = () => Array.from({ length: pick(31) }, () => item(fragments)).join('');
for (let i = 0; i < Number(random); i++) {
  capture(item(['', ' ', '\ufeff']) + item([prefix, 'LAIR://PAIR?', 'lair://pair/', 'https://a?']) +
    noise() + item(['', '&s', '&%73=', '&S', '=?s']));
  err(item([...codes, noise(), 'register:' + noise()]));
  host(item(['https://', 'lair://', 'file:///']) + item(['name', '', '직접', 'Ａ']) +
    item(['.ts.net', '.Ts.NET', '.ts.net.', '.ts.ne', '.ts.net@a', '.tſ.net']) + item(['', '/x', ':443']));
  wait({ job: pick(1000000) - 500000, owner: item(owners), kind: item(kinds),
    expired: !!pick(2), opened: !!pick(2) });
  wanted(item(['', noise()]), !!pick(2), !!pick(2), noise(), noise());
  dirty(...Array.from({ length: 5 }, () => item(['', '', noise()])), item(formPhases));
}

console.log(JSON.stringify(cases));
