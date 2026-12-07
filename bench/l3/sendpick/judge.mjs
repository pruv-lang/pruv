import assert from 'node:assert/strict';
import { execFileSync } from "node:child_process";
import { homedir } from "node:os";
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [seed = '90', count = '3000', option, source] = process.argv.slice(2);
assert(option === undefined || (option === '--lair-copy' && source), 'expected --lair-copy DIR');
const sourcePath = 'src/renderer/send-to-computer.ts';
const sourceText = source
  ? readFileSync(resolve(source, sourcePath), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO ?? resolve(homedir(), 'Projects/lair'),
    'show', '512ea1d47:' + sourcePath], {encoding: 'utf8'});
const lines = sourceText.split('\n');
const pinned = new Map();
for (const [start, end, fingerprint] of [
  [
    38,
    40,
    "a0eb0137193a447a 910c0ac9a0b3e64a e87c38c1ab17a422"
  ],
  [
    43,
    55,
    "2023616805174a47 02c53094c0bf365c b2adb4704e8e576f 59e75de60b9f6a4a 757d8863080dfb23 99304342dacb2bf1 ba9801d22e0a4c85 df71f64eacccea3c e3b0c44298fc1c14 4083da5a38533bad deea6b983004c311 6a96c34093235e13 d10b36aa74a59bcf"
  ],
  [
    57,
    57,
    "2ffd79525a6d3946"
  ],
  [
    63,
    65,
    "142a3adbe6ff608c 35fd95aaeee3a54a 685a9ed141636418"
  ],
  [
    78,
    85,
    "d9b0b23880dc518e 7a56a12df8ce306f d10b36aa74a59bcf e3b0c44298fc1c14 dd78b8f754b40c17 e8cc3fd815eb952a 3614d5d8f3a9d3b5 d10b36aa74a59bcf"
  ],
  [
    87,
    123,
    "a9f3b79efd547995 e3b0c44298fc1c14 90f69ab9cb0fe69e 2c327ab52b9decaa f754d4db570a68b0 f1bc9de066118ec0 737db166c79ae98e d1dfda42a0f7ed0d d10b36aa74a59bcf e3b0c44298fc1c14 d5bceae18b08d03c 42a5f827046fda5f ca1391ddbdd014e2 ec70c3be5fa6fe43 71a19f8e28449930 55f9d003ee4c7f16 88e3759d92e1d1bf 6ede0c5c28854444 5a22172c3ee58eef ec25e275a6716bb7 d0e31a46488b9b2d a724d41e1d32943d b5a16555ed116d5f 737db166c79ae98e 6cf1443569885f63 445b0eceada1e6d4 79fc4e3917225d50 deaa4caa903f519b 574e457ead017e34 737db166c79ae98e 80a6fbf61dfd457f 1a6b7224b6d5d4dd 35710340564bc844 d796ae63a5144b48 3a7814a13d08e573 f51f77a5de064ff7 d10b36aa74a59bcf"
  ],
  [
    174,
    201,
    "5899e407098f27be 7300853a5a2a411b d8bd97cced4095ec 2f331f311d6e8fae cbcef779e3fdb94c d159588e35367bdf 8fb0614a2f9e8305 5c0254acd0251619 e779230130e65aca 85c6942cf38ff10c cda2b11b5e99539e 41cac41ded668e22 f1405f21128c7c51 b38c7341bdb0f377 e0e5008e83f96cd2 28d86778615f6af4 23feea39d765800e 776a9ec28365323b 589782a9ee4c30ac 2fae0f9ba1d28592 09155e114ef364a7 e4d04f1c43c8326b 15d9df5d792c62c2 d32cd85a8d1a5f49 dbb38f1303230098 7ae68ed59f0c2dcf c656e9210c4509ff 8918205c87aec718"
  ],
  [
    202,
    217,
    "45c7f3bc085d825e 1adf37b8dde8604d 6d4384a8bded7311 d94aa811cbaa3ff6 275a923163c40021 0a5f50abf8b4fb5a 404b1a5a35a1d812 5e4ab36f6027ca2b d34337185b6c1bfb 4dc19b662b34d38a 27de830ae340bc89 9988917210034eef 7efb38224d4f1a93 79c85fb73f8d2413 886c0dec3919e903 8918205c87aec718"
  ],
  [
    238,
    238,
    "2a8559f7cab149f3"
  ],
  [
    269,
    269,
    "fcbc98575aee15c5"
  ],
  [
    276,
    276,
    "6c5324b28051eb9c"
  ],
  [
    282,
    284,
    "37b3a6de7669ed5c db8c0e5b997d5bf3 2f76282b5012de9f"
  ]
]) {
  const hashes = fingerprint.split(' ');
  assert.equal(hashes.length, end - start + 1);
  pinned.set(start, hashes.map((hash, i) => {
    const line = lines[start + i - 1];
    assert.equal(createHash('sha256').update(line).digest('hex').slice(0, 16), hash,
      'Lair 512ea1d47 line ' + (start + i));
    return line;
  }).join('\n'));
}
const moduleText = [
  pinned.get(38), pinned.get(43), pinned.get(57), pinned.get(63),
  pinned.get(78), pinned.get(87),
  "let window;",
  "const t = (key, args) => key.split('.').pop() + (args?.kept !== undefined ? ':' + args.kept : '');",
  "const asyncReplyDisplay = prompt => prompt;",
  "const node = (_, cls, textContent) => ({cls, textContent, dataset: {}, addEventListener() {}});",
  "const container = () => ({items: [], removeAttribute() {}, setAttribute() {}, replaceChildren(...items) { this.items = items; }});",
  "const keepFocus = (_, paint) => paint();",
  "const pickListRow = row => row;",
  "const pickRadioRow = row => row;",
  "export { ALL_TURNS_MAX, LAST_TURN_STEPS, sendErrorCode, lastReplied };",
  "export const hostsOf = (hosts, wired) => { wire = wired ? {computers: () => hosts} : null; return [receivable(), sendToComputerAvailable()]; };",
  "export async function all(turns) { window = {lair: {sessionState: async () => ({session: {id:'source', turns}})}}; return contentText('source', 'all'); }",
  "export function views({sessionId, computer, picked, rows, listState, busy, closed, newConversation, sending, unconfirmed, reason, hosts}) {",
  "  wire = {computers: () => hosts};",
  "  const active = {newConversation}; const list = container(); const pills = container(); const send = {}; const listError = '';",
  pinned.get(174), pinned.get(202),
  "  sendingTargets.clear(); unconfirmedTargets.clear();",
  "  if (sending) sendingTargets.add(targetKey()); if (unconfirmed) unconfirmedTargets.add(targetKey());",
  "  paintSend(); paintPills(); paintList();",
  "  const key = targetKey(), sentKey = key, initialLock = locked(key);",
  "  const sendSnapshot = {...send}, listSnapshot = list.items, pillSnapshot = pills.items; const paintRadios = () => {}; const blocked = (() => {", pinned.get(269), "    return true; })() !== true;",
  "  const stale = (() => {", pinned.get(276), "    return true; })() !== true;",
  "  sendingTargets.clear(); unconfirmedTargets.clear();",
  pinned.get(282),
  "  if (listState === 'ready') {", pinned.get(238), "  }",
  "  return {key, initialLock, blocked, stale, lockOnError: unconfirmedTargets.has(sentKey), picked, send: sendSnapshot, list: listSnapshot, pills: pillSnapshot};",
  "}",
].join('\n');
const oracle = await import('data:text/javascript;base64,' + Buffer.from(stripTypeScriptTypes(moduleText)).toString('base64'));

const hex = s => Buffer.from(s).toString('hex');
const opt = s => s == null ? '-' : hex(s);
const bit = v => Number(v);
const codes = new Map([
  ['computer-not-found', 'NotFound'], ['computer-disconnected', 'Disconnected'],
  ['computer-version-mismatch', 'VersionMismatch'], ['remote-denied', 'RemoteDenied'],
  ['unconfirmed', 'Unconfirmed'], [null, '-'],
]);
let rng = Number(seed) >>> 0;
function random(size) {
  rng = (Math.imul(rng, 1664525) + 1013904223) >>> 0;
  return Math.floor(rng / 2 ** 32 * size);
}
const pick = xs => xs[random(xs.length)];
function row(label, fields, expected) {
  console.log(JSON.stringify({label, input: fields.join('\t'), expected: String(expected), kd: false}));
}

const statuses = ['running', 'completed', 'failed', 'cancelled'];
const spaces = Array.from('\t\n\v\f\r \u00a0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200a\u2028\u2029\u202f\u205f\u3000\ufeff');
const nonspaces = ['\u0085', '\u180e', '\u200b', '\u0000', '가🚀'];
const replies = [null, '', ...spaces, ...nonspaces, '  answer  ', '\ufeff 답\u3000', ' 隙 \n 끝 '];
// Explicit ECMAScript trim set guards both the blank and the preserved characters.
for (const s of spaces) assert.equal(s.trim(), '');
for (const s of nonspaces) assert.equal(s.trim(), s);

async function turnCase(turns, label) {
  const fields = turns.flatMap(turn => [turn.status, opt(turn.reply), hex(turn.prompt)]);
  let all;
  try { all = await oracle.all(turns); }
  catch (err) { assert.equal(err.message, 'noReply'); }
  row(label, ['turns', ...fields], [turns.indexOf(oracle.lastReplied(turns)), opt(all)].join(','));
}
const makeTurns = n => Array.from({length: n}, () => ({
  status: pick(statuses), reply: pick(replies), prompt: pick(['  문의 ', '\ufeff', ' a\nb ', '']),
}));
function hostCase(n, wired, current) {
  const hosts = Array.from({length:n}, (_, i) => ({hostId: 'id' + i, hostName: '호스트 ' + i, current: current(i)}));
  const [received, available] = oracle.hostsOf(hosts, wired);
  row('hosts-' + n, ['hosts', bit(wired), ...hosts.flatMap(h => [hex(h.hostId), hex(h.hostName), bit(h.current)])],
    [bit(available), ...received.flatMap(h => [hex(h.hostId), hex(h.hostName), bit(h.current)])].join(','));
}
function errorCase(reason) {
  const code = typeof reason === 'object' && typeof reason?.code === 'string' ? reason.code : null;
  const view = oracle.views({...viewFacts(0), reason});
  row('error', ['error', opt(code)], [codes.get(oracle.sendErrorCode(reason)), bit(view.lockOnError)].join(','));
}
function viewFacts(mask) {
  const busy = !!(mask & 1), sending = !!(mask & 2), unconfirmed = !!(mask & 4);
  const newConversation = !!(mask & 8), closed = !!(mask & 16);
  const picked = [null, '', 's:1', 'missing'][(mask >> 5) & 3];
  const listState = ['ready', 'loading', 'failed'][(mask >> 7) % 3];
  const rows = mask & 512 ? [] : ['', 's:1'];
  const hosts = Array.from({length: mask % 9}, (_, i) => ({hostId:'h' + i, hostName:'Host ' + i, current:false}));
  return {sessionId:'방\na', computer:hosts[0] ?? {hostId:'fallback', hostName:'Fallback'},
    picked, rows:rows.map(id => ({id, title:id})), listState, busy, closed, newConversation, sending, unconfirmed, hosts};
}
function viewCase(f) {
  const v = oracle.views(f);
  const notes = v.list.filter(x => x.cls === 'stc-note').map(x => x.textContent);
  const kind = ({loading:'Loading', listFailed:'Failed', empty:'Empty'})[notes[0]] ?? 'Rows';
  const newRow = v.list.find(x => x.key === 'new');
  // Row selection is sampled before the successful refresh clears stale picks.
  const rowFlags = v.list.filter(x => x.key === 'new' || x.key?.startsWith('s:'))
    .map(x => [x.key === 'new' ? '-' : hex(x.key.slice(2)), bit(x.selected)].join(':'));
  row('view', ['view', hex(f.sessionId), hex(f.computer.hostId), opt(f.picked),
    f.listState, bit(f.busy), bit(f.closed), bit(f.newConversation), bit(f.sending), bit(f.unconfirmed),
    f.hosts.length, ...f.rows.map(r => hex(r.id))], [
    hex(v.key), bit(v.initialLock), bit(v.send.disabled), bit(v.blocked), bit(v.stale),
    v.pills[0].cls === 'stc-computer-name' ? 'Name' : 'Radios',
    kind, opt(v.picked), bit(newRow !== undefined), ...rowFlags,
  ].join(','));
}

row('steps', ['steps'], oracle.LAST_TURN_STEPS.join(','));
for (const code of [...codes.keys(), '', 'unknown', '__proto__', 'constructor', 123, false]) errorCase({code});
for (const reason of [null, undefined, 'unconfirmed', {}]) errorCase(reason);
for (let n = 0; n <= 8; n++) {
  hostCase(n, false, () => false);
  hostCase(n, true, () => true);
  hostCase(n, true, i => i % 2 === 0);
}
for (let mask = 0; mask < 1024; mask++) viewCase(viewFacts(mask));
for (let n = 0; n <= oracle.ALL_TURNS_MAX + 2; n++) await turnCase(makeTurns(n), 'turns-' + n);
for (const reply of replies) {
  await turnCase([{status:'completed', reply, prompt:reply ?? ''}], 'trim');
  await turnCase([{status:'completed', reply:'keep', prompt:''}, {status:'completed', reply, prompt:''}], 'last');
}
for (const n of [200, 201, 202]) {
  const turns = Array.from({length:n}, (_, i) => ({status:'completed', reply:i < n - 200 ? 'discard' : ' keep ', prompt:'q'}));
  await turnCase(turns, 'cut-' + n);
  await turnCase(turns.map((t,i) => ({...t, reply:i < n - 200 ? 'discard' : null})), 'cut-empty-' + n);
}
for (const size of [4096, 65537]) {
  await turnCase([{status:"completed", prompt:" prompt ", reply:"\ufeff" + "x".repeat(size) + "\u3000"}], "long-reply");
}
for (let i = 0; i < Number(count); i++) {
  switch (random(4)) {
    case 0: await turnCase(makeTurns(random(oracle.ALL_TURNS_MAX + 3)), 'random-turns'); break;
    case 1: hostCase(random(9), !!random(2), () => !!random(2)); break;
    case 2: errorCase({code: pick([...codes.keys(), ...replies])}); break;
    case 3: viewCase(viewFacts(random(1024))); break;
  }
}
