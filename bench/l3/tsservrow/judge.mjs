import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { resolve } from 'node:path';

const [seedArg = '92', randomArg = '2000', option, copy] = process.argv.slice(2);
assert(option === undefined || (option === '--lair-copy' && copy));
const path = 'src/renderer/remote-tailscale-serve.ts';
const source = copy ? readFileSync(resolve(copy, path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO ?? resolve(homedir(), 'Projects/lair'),
    'show', '512ea1d47:' + path], { encoding: 'utf8' });
const lines = source.split('\n');

function pinned(start, hashes) {
  return hashes.trim().split(/\s+/).map((expected, i) => {
    const line = lines[start + i - 1];
    assert.equal(createHash('sha256').update(line).digest('hex').slice(0, 16), expected,
      'Lair line ' + (start + i));
    return line;
  }).join('\n');
}

const fake = [
  `
let state, deps, reading, confirming, flowing, flags, calls, generation;
const TS_SERVE_ROW_ID = 'row-remote-ts-serve';
const t = key => key.split('.').at(-1);
const toast = () => {};
const tsWaiting = () => flags.waiting;
const tsHumanBox = () => flags.box ? ['HumanBox', false, 'Free'] : null;
const tsUpHint = () => flags.upHint;
const tsWaitInfo = () => flags.waitPresent ? {
  expired: flags.expired, reopenLabel: flags.canReopen ? 'reopen' : '',
} : null;
const tsGeneration = () => generation;
const stopTsWait = () => {};
const reread = async () => { if (!flags.sameGeneration) generation++; };
const confirmDialog = async () => { calls.push('confirm'); return flags.confirmOK; };
const node = (_, cls) => Object.assign([cls === 'rs-command' ? 'CommandBox' : '', false, 'Free'], { append() {} });
const cancelTsWait = () => {};
const reopenTsPage = () => {};
const openTsPage = async () => false;
const waitTsHuman = async () => ({end: 'stopped'});
`,
  // Exact pinned source ranges, including the asynchronous guards and their call sites.
  pinned(72, `d99f55839cc0e0a9`),
  pinned(75, `0aabf48eae76f060`),
  pinned(78, `67d71204b184f581`),
  pinned(81, `2944be11c6bae11b`),
  pinned(107, `af15ea125e048860 460bc70dd88e72e3 ace3e1ec12734881 2b6073284d0c8210 cab2a3aa94ddd8a1
    2e637d92449538e6 9b5483d60d3eb204 d10b36aa74a59bcf e3b0c44298fc1c14 cf9dfe4dd6347fa2
    47c09283f3d2901d 05e34842c237c6fa 0d0b046f2595e63d daa7ad5f0c321482 7e7af2c25aae1f88
    7eef8f276bafbc3c 13b84ce69a20d2aa 9a8f95f8dac15503 5d642f28a5cdc0e7 00e6ecedd08ba452
    c7122a494090a27d 382858057d9bfedd 5a199c7597580823 f85226ee4adec26f 737db166c79ae98e
    0477b1e2ed89f6d9 fa5ae62c91979cb4 ace3e1ec12734881 8d1f20a95dfdf899 dc4a81882de7d7c0
    0e6672a2e5879965 91a9a78a075bfc77 947f5f2e2b12bc4d 3dfbcddddcf81071 b3d7205f96c31b9d
    4dda5ec92886dc9c c8546430d2223555 0e817510068b01f7 367329ea811a1060 a0e2f7546f425b20
    e2ed29e7076b02e5 684fccd2ad69b1ab 86639edb165c1f21 f61f5bbc379fd349 28d86778615f6af4
    c56c761bcd0a139b b2250cfbdd23f883 d10b36aa74a59bcf e3b0c44298fc1c14 d0c8b11b9de42a0f
    dba960bfbbc44a93 47c09283f3d2901d 05e34842c237c6fa eda0e31bed13dcdc e19d037584aa7d2e
    6e7bfe052351a434 983e3fa270fbe6a3 ace3e1ec12734881 b25b70eac748415b 69819ee26db4037d
    a73246ddf77ad0af 2b2e831d1e57666e eb04c877924ab524 db432eb75d251711 b14f4d55f621e930
    737db166c79ae98e caac0844d89864f8 d10b36aa74a59bcf`),
  pinned(191, `919ec6c229cc7127 f37e827f351c908f 7e7af2c25aae1f88 9e9edafdbaccfa14 493b8cc122626d41
    963d82ef2c03b7ab 1b0bef6ed94faf5e d10b36aa74a59bcf`),
  pinned(200, `5c0b37cc24a16838 fb373338dd32e4f2 d10b36aa74a59bcf e3b0c44298fc1c14 03cca426be746092
    bd775185e5e48bf8 dc1315ef0b89f07d 29ebdd5a4590800e d10b36aa74a59bcf`),
  pinned(211, `b277956f43723a24 a183e49a81cfa7ed b70d7b9394672d86 6fa9a33f715a6cec 69389c2fd9c47ec5
    a41af49c7c91ab17 737db166c79ae98e d10b36aa74a59bcf`),
  pinned(220, `20685473b320c5d8 318c31548c3f2212 841939c1b3c2a147 1f0db33cf3a13524 1df240a148eab3f9
    a3d79e0432c7f10e 44372894b4d27a70 4b0e00e35c0359cd a183e49a81cfa7ed 802cefdbdbe654d8
    2ea9bb858bc7c032 554332214cbe07d9 77ff6c2a7228723c df3240ffc6b6f2e6 54ed6f7e16ad6984
    2fe41ff4226c134f 77ff6c2a7228723c cdee8af18f35dda9 322d12a6056d405d f39d14cc29564150
    77ff6c2a7228723c ceb9a38508070f8d 3b4fac1eefe20cfb a0d9a068aa26593e 77ff6c2a7228723c
    43010fbd9a3f66e4 57457f9539eb3bd7 c5d9516a68b37eaa 77ff6c2a7228723c 63b72ac37563cff6
    1fbaf130db40466b fce932aac175939f bbb1b906e1e62424 2a7b1fb76d348552 77ff6c2a7228723c
    702db6e686ec492b b3766c319e0cd32a 627be4880cf78d10 6ba802f56279de43 4cef2f7d25cc3330
    f61f5bbc379fd349 77ff6c2a7228723c dcdffe6f74c96747 fecea10826a2ebdb be61cc17fabb8b51
    6d516fbdca6f452c 41246a550eb1757a f61f5bbc379fd349 77ff6c2a7228723c c6b689cb14408184
    cf6c03d8095841ac 08edc85669280cff 77ff6c2a7228723c cae3066ef8fadd33 a2e484faad78cef0
    77ff6c2a7228723c 737db166c79ae98e 574f89d9aa9995ef 45ea182bd2ef350c 383ea1d65f650b1f
    fc51fe7129a55b57 752de8dc1dd7b345 d10b36aa74a59bcf`),
  pinned(285, `cc4aa99873cb0876 63a19b02e18ab4bb 93086cc2133ae3f3 592a4d1c766bf800 422bda4f47a614dd
    bc141c9feeeccc1c d10b36aa74a59bcf`),
  pinned(294, `c6a0317e48c2fb90 05e34842c237c6fa ef30aa92f1c2bbfe c0f1d4ac74493109 3834425349ea7523
    a66ef1dd6cf27f9f 7e36eaee74a83c01 e5af50e96936dddd ee1c83b9dbb3ae39 493882ae745a652d
    038935e43a80d867 9ebdb1fe97c8a5bd 8236989efb799444 62c75e8794372f3a 6df73c0759c7ec32
    7ff6c514120cf06b c7d38790522ca634 911e458ad32f43a4 5356cd1f15d39524 0a443b4f1cd556ad
    5fab0b43682ea7cd 60ded09b50af3dc7 588025c20a1e660d 4b864e5c80e261ee a70446b76aa89d7b
    2a44168318e224e1 577a35d5b5de7ee4 0f7136430077fe8f 28d86778615f6af4 3c1a96233d414011
    deabc7c1b0e76f30 737db166c79ae98e 0c0284b169587018 31d8858a1a33237f d10b36aa74a59bcf`),
  `
export async function evaluate(value, input) {
  state = value;
  flags = input;
  reading = flags.reading;
  flowing = flags.flowing;
  confirming = flags.confirming;
  generation = 0;
  calls = [];
  const ui = {
    locked: () => flags.locked,
    busy: () => flags.busy,
    run: async action => { calls.push(action); return null; },
    rerender() {},
    descText: text => [descKind(text), false, 'Free'],
    button: (label, action, {disabled = false, role}) =>
      [buttonKind(label), disabled, disabled ? (role === 'ts-serve-reread' ? 'Waiting' : 'Held') : 'Free'],
    cvRow: (id, title, desc, ...side) => ({desc, side}),
  };
  deps = flags.hasDeps ? ui : null;
  const groups = menuGroups();
  await openFlow('serve', {}, false);
  const open = calls.includes('confirm') ? 'Allowed' : 'Blocked';
  calls = [];
  // The open probe goes through the actual confirmation path, including its state reset.
  confirming = flags.confirming;
  flags.confirmOK = true;
  await turnOff();
  const action = calls.find(call => typeof call === 'object');
  const off = !action ? 'Blocked' : action.force ? 'Force' : 'Allowed';
  calls = [];
  await resumeHuman();
  confirming = flags.confirming;
  const row = tsServeRow(ui);
  return {phase: tsServePhase(), address: tsServeAddress(), on: tsServeIsOn(),
    suggested: tsSuggestedPort(), open, off, resume: calls[0] ?? null,
    copy: value ? copyTarget(value) : null, row, groups};
}
function startHuman(phase) { calls.push(phase); }
function descKind(text) {
  if (text.startsWith('error\\n')) return 'ErrorDetail';
  if (text.startsWith('detail:')) return 'Detail';
  return text[0].toUpperCase() + text.slice(1);
}
const buttonNames = {
  startTailscale: 'Start', openAdmin: 'Admin', openApproval: 'Approval',
  copyCommand: 'Copy', openOnPort: 'OpenOnPort',
};
function buttonKind(label) { return buttonNames[label] ?? label[0].toUpperCase() + label.slice(1); }
export function menuItems(groups) {
  return (groups?.[0] ?? []).map(({label, disabled}) => [
    buttonKind(label), !!disabled, disabled === 'screenLockedPerm' ? 'Locked' : disabled ? 'Waiting' : 'Free',
  ]);
}
`,
].join('\n');
const oracle = await import('data:text/javascript;base64,' +
  Buffer.from(stripTypeScriptTypes(fake + '\nexport { portAddress };')).toString('base64'));

const phases = ['missing', 'stopped', 'needs-login', 'needs-machine-auth', 'ready', 'on',
  'conflict', 'needs-approval', 'denied', 'error'];
const phaseNames = ["Missing","Stopped","NeedsLogin","NeedsMachineAuth","Ready","On","Conflict","NeedsApproval","Denied","Error"];
const phaseName = phase => phase == null ? '-' : phaseNames[phases.indexOf(phase)];
const hex = s => Buffer.from(s).toString('hex');
const optText = s => s == null ? '-' : hex(s);
const opt = value => value == null ? '-' : typeof value === 'boolean' ? Number(value) : value;
const itemText = items => items.map(([kind, disabled, why]) => [kind, Number(disabled), why].join(':')).join(',');
let rng = Number(seedArg) >>> 0;
function random(n) {
  rng = (Math.imul(rng, 1664525) + 1013904223) >>> 0;
  return Math.floor(rng * n / 2 ** 32);
}
const pick = values => values[random(values.length)];
const ports = [undefined, -1, 0, 1, 443, 65535, 65536];
const texts = [null, '', '내용 🐾'];
function row(label, fields, expected, kd = false) {
  console.log(JSON.stringify({ label, input: fields.join('\t'), expected, kd }));
}

async function uiCase(label, phase, mask, extras) {
  const flags = Object.fromEntries(['locked', 'flowing', 'busy', 'waiting', 'box', 'hasHint', 'reading']
    .map((flag, bit) => [flag, !!(mask & (1 << bit))]));
  Object.assign(flags, extras);
  flags.confirmOK = false;
  const value = {
    phase, servePort: flags.servePort, owned: flags.owned, suggestedPort: flags.suggestedPort,
    httpsAllowed: flags.httpsAllowed, address: flags.address, command: flags.command,
    offCommand: flags.offCommand, existingProxy: flags.existingProxy, approvalUrl: flags.approvalUrl,
    hint: flags.hasHint ? flags.hint : null, detail: flags.detail,
  };
  const ts = await oracle.evaluate(flags.hasState ? value : null, flags);
  const copyKind = ts.copy === null ? 'Nothing'
    : phase === 'on' ? 'OffCommand' : phase === 'denied' && value.hint !== null ? 'Hint' : 'Command';
  const desc = ts.row.desc;
  const rowKind = flags.hasState ? 'Known' : desc[0][0];
  row(label, ['ui', phaseName(phase), mask, ...['hasState', 'hasDeps', 'confirming', 'sameGeneration',
    'waitPresent', 'expired', 'canReopen'].map(k => Number(flags[k])), optText(flags.upHint),
    opt(value.servePort), opt(value.owned), opt(value.suggestedPort), opt(value.httpsAllowed),
    optText(value.address), hex(value.command), hex(value.offCommand), optText(value.existingProxy),
    optText(value.approvalUrl), optText(value.hint), optText(value.detail)],
  [phaseName(ts.phase), optText(ts.address), Number(ts.on), opt(ts.suggested), ts.open, ts.off,
    phaseName(ts.resume), copyKind + ':' + hex(ts.copy ?? ''), rowKind,
    itemText(flags.hasState ? [...desc, ...ts.row.side.slice(0, -1)] : []),
    itemText(ts.row.side.slice(-1)), itemText(oracle.menuItems(ts.groups))].join(';'));
}

const baseline = {
  hasState: true, hasDeps: true, confirming: false, sameGeneration: true,
  waitPresent: false, expired: false, canReopen: false,
  servePort: 0, owned: false, suggestedPort: 0, httpsAllowed: true,
  address: 'https://machine.ts.net', command: 'on', offCommand: 'off', existingProxy: null,
  approvalUrl: 'https://example.net', hint: 'hint', detail: 'detail: detail', upHint: 'sudo tailscale up',
};
for (const phase of phases) {
  for (let mask = 0; mask < 128; mask++) {
    await uiCase('grid:' + phase + ':' + mask, phase, mask, baseline);
  }
  for (const empty of [null, '']) {
    await uiCase('empty:' + phase, phase, 32, {...baseline, address: empty, hint: empty,
      approvalUrl: empty, detail: empty, command: '', offCommand: '', suggestedPort: undefined});
  }
}
for (let mask = 0; mask < 8; mask++) {
  await uiCase('wait:' + mask, 'on', 9, {...baseline,
    waitPresent: !!(mask & 1), expired: !!(mask & 2), canReopen: !!(mask & 4)});
}
for (const reading of [0, 64]) {
  await uiCase('no-state:' + reading, 'on', reading, {...baseline, hasState: false});
}
await uiCase('no-deps', 'missing', 0, {...baseline, hasDeps: false});
await uiCase('confirming', 'ready', 0, {...baseline, confirming: true});
await uiCase('stale-resume', 'needs-machine-auth', 0, {...baseline, sameGeneration: false});
for (let i = 0; i < Number(randomArg); i++) {
  const flag = () => Boolean(random(2));
  await uiCase('random:' + i, pick(phases), random(128), {
    hasState: flag(), hasDeps: flag(), confirming: flag(), sameGeneration: flag(),
    waitPresent: flag(), expired: flag(), canReopen: flag(),
    servePort: pick(ports), owned: pick([undefined, false, true]), suggestedPort: pick(ports),
    httpsAllowed: pick([undefined, false, true]), address: pick(texts), command: pick(texts) ?? '',
    offCommand: pick(texts) ?? '', existingProxy: pick(texts), approvalUrl: pick(texts),
    hint: pick(texts), detail: pick([null, '', 'detail: détail 🐾']), upHint: pick(texts),
  });
}

function portCase(base, port) {
  const raw = base ?? '';
  let parsed;
  try { parsed = new URL(raw); } catch {}
  const original = parsed?.origin ?? raw;
  const defaultPort = parsed && { 'ftp:':21, 'http:':80, 'https:':443, 'ws:':80, 'wss:':443 }[parsed.protocol];
  const stem = defaultPort === undefined ? '' : parsed.protocol + '//' + parsed.hostname;
  const ts = oracle.portAddress({address: base}, port);
  // Host-boundary spec. If parsing fails, preserve the original bytes. For
  // parsed origins use their scheme's default port and the unsigned 16-bit range.
  const spec = defaultPort === undefined || port < 0 || port > 65535 ? original
    : port === defaultPort ? stem : stem + ':' + port;
  assert.equal(ts, spec, JSON.stringify({base, port}));
  row('port:' + port, ['port', hex(original), hex(stem), Number(!!parsed), opt(defaultPort), port], hex(spec));
}
const origins = [null, '', 'not a URL', 'https://EXAMPLE.net:9999/a?b=1', 'https://[::1]:123',
  'https://user:pw@bücher.example/a', 'http://example.net:90', 'ftp://host', 'ws://host',
  'wss://host', 'file:///x', 'blob:https://example.net:44/id', 'mailto:a@example.net'];
for (const origin of origins) {
  for (const port of [-65536, -1, 0, 1, 21, 80, 443, 65535, 65536]) portCase(origin, port);
}
for (let length = 0; length <= 256; length++) portCase(
  length < 9 ? 'x'.repeat(length) : 'https://' + 'x'.repeat(length - 8), pick(ports.slice(1)));
for (let i = 0; i < Number(randomArg); i++) portCase(pick(origins), random(80000) - 3000);
