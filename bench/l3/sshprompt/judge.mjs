import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync, writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {join} from 'node:path';

// Judge for bench/l3/sshprompt. Lair lines are copied from src/desktop/remote-routes/ssh-first-login.ts (d0be5789),
// asserted by SHA-256 line by line, and executed against fakes for node-pty, timers, Date and the callees the host passes.
const [source, wirePath, seed, randomCount] = process.argv.slice(2);
const f = 'src/desktop/remote-routes/ssh-first-login.ts';
function excerpt(path, start, hashes) {
  const lines = readFileSync(join(source, path), 'utf8').split('\n');
  return hashes.map((hash, i) => {
    const line = lines[start + i - 1];
    assert.notEqual(line, undefined, path + ':' + (start + i));
    assert.equal(createHash('sha256').update(line).digest('hex'), hash, path + ':' + (start + i));
    return line;
  }).join('\n');
}

const code = [
  excerpt(f, 45, [
    'c70d1d8827a696099cc9c8da7a9f527536bc8c026b25a9820b8b7d9f05d3c3ea',
    '9c7518bcf5e2f3c4e976a45e559cd6bb529eadb679303fab52643c914d3833a3',
  ]),
  'function promptTest(s: string): boolean { return PROMPT.test(s); }',
  'const MARKER_TEXT: string = MARKER;',
  'function makeStep(params: any, pty: any) {',
  excerpt(f, 101, [
    '89a223599758525c07f4e184f746fe9e4af456f961362b4602b9720a67075895',
    '207bd92e27228833e62b94bdb81de6ff89a3b59401bafdcb5a55c9a6f6bdcaee',
    'd2585cac0d79e168909a7830de415c6e4a8cc92df4704003e2f076af847e7130',
    'ad23a17526934863a8a1ff96feab056f79f478ee4d39a218fd3a4d2f786ef0d0',
    '0c758cd3fca631a07fa21f9bc661a9dc696a67f7f0926d7319f55cbd321882fb',
    '2892c2e4d103ba9ed09ed54e0dcce56f97ae693ef4986f576a12744ee9cdfa0f',
    'f4be1166612456f767e3ff9c99ad24bb25ef98af31a3b017d33bffd8f4eda8f3',
    '96a8e312c48e2720961f1e6c7a06a84ded5c2bed8e982dbbff29771ff1c2abba',
    'ca9bbb7eb010dcd7ee3ce3b0df6271aa6fba6e7dfc3d2ccafbced44e780a4018',
    '1bd34959158ab9955b703c33a7dcd5555b5205be16a590b3cf67530ae2e29db1',
    '8b7cf8576f267baf3775818a7a2ec1e40bcd2609195d62d9da3ec5a6cd79e7a8',
    'e15476c2f9a477941e61ef8517c8cb9ab5994d23388767c554d7fb365654ac6f',
    '98baad7321d96024a0eb124d9a2e93b6ae8a29838fe093472ffb93e479c1695a',
    'd7e4086a67fe12926eb5300cecbb0ad9808e2dbe94b3aa620bbf394a70c3cb8e',
    '28d86778615f6af47bb1bc4f40face756749768e5111f114cfa234a5060c25af',
    '97032cc99aaf044fe0ebef1ec3c14ce98efc4a7dcf17acecbeb4a8749d68ab5d',
    'fb3130823b9ca304223da4b36531fa1ca0c02e4edd8bbe3ff908ca4e54dba558',
    '0d4da5e8979596f39743b158904d1a8bb51dd94be369a1b5ea019297895f8f56',
    '8d69ed69fcef649e2e1858a9f02324cb3e46aa98cce9ac0141c495e39eb803bd',
    'c5af0014d71a33eff4126648d86a00f932463265c7c1abf461ea8c8fb58b9898',
    'a3ee46381d94f438f52f4b45966acba43b77cfdcbf817e66941ce1007ca47a4b',
    'dd67a64e89e4e5be3b1c18f32b29316d190c2b9b246c8389d67cd9f447bde50f',
    'a256df6d99ef110b40c181e400a577a8b4b29c39e03d939b8fc4f1487dd41388',
    'f61f5bbc379fd349ffd484746f91dcd132c4bb0b0a919ca7ec94604bf9ca2435',
    '28d86778615f6af47bb1bc4f40face756749768e5111f114cfa234a5060c25af',
    '8918205c87aec718d8ed26668abe0962b53a36e38887e5434ec02d59639e3ec1',
  ]),
  '  return { get tail() { return tail; }, set tail(v: string) { tail = v; }, get prompt() { return prompt; }, set prompt(v: string) { prompt = v; },',
  '    set passwordSent(v: boolean) { passwordSent = v; }, set markerSeen(v: boolean) { markerSeen = v; }, get markerSeen() { return markerSeen; },',
  '    get authFailed() { return authFailed; } };',
  '}',
  'function failureOf(authFailed: boolean, classifySshFailure: any, tail: string) {',
  '  return ({',
  excerpt(f, 142, [
    '2d9684222b4baf85fd028ca1c9cef88765d3216d0d0292fea40b021fe18bab1d',
  ]),
  '  }).failure();',
  '}',
  'function enc(WINDOWS_REMOTE_SCRIPT: string) {',
  excerpt(f, 74, [
    '81f7246a4786e8e382bc2a88f7fc13934a420a9c51bd075d363a04ff10e99cf9',
    'c4f071af2bd85205b1f4db5a0d802cdf58696c8ebd745b2f879254923c81c8b4',
    '76ce765dd3fd4e64bd3b8ac0f179ad041e7510a9d376abad1011b02f1df8659b',
    'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
  ]),
  '  return windowsRemoteCommand();',
  '}',
  'function passCheck(input: any) {',
  excerpt(f, 173, [
    '39e58b08799eda6b0a015028c0f312687cf6f8a27856fc564577babaac71b015',
  ]),
  "  return 'ok';",
  '}',
  'function keyCheck(closed: boolean, publicKeyLine: any, parseAuthorizedKeyLines: any) {',
  excerpt(f, 216, [
    'add56d4f7d420d91b4e2774e015ad6b0f5083840a1ca81c48f9f51ee4acb4626',
    'ca56f8c0b451a7afc7cf00dc15842d38c789cf8416e9acbeaf571cc485a49a9b',
  ]),
  "  return 'ok';",
  '}',
  'function keyWrite(publicKeyLine: string) {',
  "  let written = '';",
  excerpt(f, 222, [
    '575eca857b1008956a90e7c36bb42f833040b3ff1c72243dd5cfc064580563dc',
    '2c31855b6d64fb6061fa8af960ec343e4353c35ccda9b7d1a07e2df6ac6ee718',
    'f8b46e6135dd1037274bcf4c900d3ad5063c1c1ffe7f1da159f4297d81f24a5c',
  ]),
  '  handle = { write(d: string) { written = d; } } as any;',
  '  send();',
  '  return written;',
  '}',
  'async function poll(aborted: boolean, exited: boolean, connected: boolean, now: number, deadline: number): Promise<string> {',
  "  const tunnel: any = { exited: () => exited, failure: () => 'EXITED' };",
  '  const canConnectLocal = async (..._a: any[]) => connected;',
  '  const Date: any = { now: () => now };',
  "  const pause = async (..._a: any[]) => { throw new Error('PAUSE'); };",
  '  const input: any = { localPort: 1 };',
  '  const POLL_MS = 1;',
  '  const wake: any = null;',
  excerpt(f, 187, [
    '8d62fecb912d3bd822cec24c29ad8bbe56e80840025870a97fff4ecda30bd86f',
    'e2dfac5cf8147ae4d3d2c356cb473538bf6d9cb5ae2c376b8025f055f9e715c0',
  ]),
  '  try {',
  excerpt(f, 190, [
    'a621586af95236e25eddcb48f430ca955048fe102ac0ae8035d09bceeb416f1d',
    '7bdb6fe6378df84d527bf0725a98840e2faf5fc98669b32a4fa06fcd39fbc795',
    '02852d408a226d412e01ffc664466ef7a94fc8d8aa204cc052abf66a4e7e927e',
    '5b8629d9a5f996268226474c1e35e0b824d6a0bc1a3fa906d15054e690ef63b1',
    '9475298a16d988515fe5b3e00f6306a67ae05a06f53bad181d459b7cc14efd94',
    '44285b27b0d08c7ed496c9e60ca05e81b0d7d10791d7759ed2e8fee809d31613',
    '28d86778615f6af47bb1bc4f40face756749768e5111f114cfa234a5060c25af',
  ]),
  "  } catch (error: any) { if (error.message === 'PAUSE') return 'continue'; throw error; }",
  "  return opened ? 'opened' : failure;",
  '}',
  'async function ladder(startedIn: any, closed: boolean, limit: number): Promise<string> {',
  '  const running = new Set<any>();',
  '  const handle: any = startedIn;',
  excerpt(f, 229, [
    'ded250ca7b04307ac5a6a3db410f7d35d9070e968314769f91f104f73222903d',
    '520a6507302b1116e51d98d87a12c7016dc279fc70a13f4a05787840adf6fb48',
    '1aed06fa033b36610f23ecc3d057bf1bd1491092af8b95abd11d83474dbba6d2',
    '564c06f1b1ea47275d9b5ce2f5e0aaa92e042a742f043f59f6d5531928013552',
    '6fee31756ae71178b4a5c5e82697e8a57c42cb2447a9950f1ede3474a1581ce7',
    '4027805015c598af838e325d255f65de0d81129e0c5d3ee212ce5c7e99283835',
    '4fdbb859e13f05a537c0b9166ed2f7e32e39fe397d3f420e40ee03b27a4a035b',
    '617ead98d94c1cb217cf655d7ed2e0802fa104e13e445d4fb5211832b98f2b88',
    '4c76972e711537067e6f55de9b71f4ef49e24fb42cd0b042970b6eb1e0541c77',
    'ea3ed861594308e9fbc6821f3f8cdc9c0baa8a3e2f8ac08e6af81be0142810ce',
    '7b823d140977c7d7c4833e045aeb36dbc68e532ff0371074b55a44a64fd01043',
    '14bd64a3912a73ba2a0faa65c396c214b5508c4f1aa207e1bc6be4867bd81a90',
    'b46a99a4bd3b42192bc14421aa194d8c8347c7086859b09af2b269242f71b0ca',
    'd081ef8096d2008c0c8e33723409a7027d62b00a7ee7d897989c363bd9053869',
    '0efc160afb773b1a5d6df9978b9412b627b024780e3f61d987f570869de3f42b',
    'f61f5bbc379fd349ffd484746f91dcd132c4bb0b0a919ca7ec94604bf9ca2435',
  ]),
  '}',
].join('\n');
const oracle = new Function(stripTypeScriptTypes(code) +
  '\nreturn {promptTest, makeStep, failureOf, enc, passCheck, keyCheck, keyWrite, poll, ladder, MARKER};')();
const MARKER = oracle.MARKER;
assert.equal(MARKER, 'LAIR-READY-7f3a');

const rows = [];
const counts = {pty_tail: 0, pty_prompt: 0, pty_action: 0, pty_marker: 0, pty_failure: 0, prompt_ends: 0,
  encoded_command: 0, password_ok: 0, key_line_ok: 0, key_write: 0, poll_verdict: 0, install_outcome: 0};
let kd = 0, leaks = 0;
const hex = s => 'x' + Buffer.from(s).toString('hex');
function row(group, tag, ...fields) {
  counts[group]++;
  rows.push([tag, ...fields].join(' '));
}
// KD-2: a slice that splits a surrogate pair leaves a lone low surrogate; the port drops the whole partial scalar.
function project(s) {
  const projected = s.replace(/[\uD800-\uDFFF]/gu, '');
  if (projected !== s) kd++;
  return projected;
}
const b = v => +v;

function runStep(chunk, password, tail, prompt, sent, seen) {
  let handler;
  const writes = [];
  let killed = 0, markers = 0;
  const pty = {onData(fn) { handler = fn; return {dispose() {}}; }, write(d) { writes.push(d); }, kill() { killed++; }};
  const step = oracle.makeStep({password, onMarker() { markers++; }}, pty);
  step.tail = tail;
  step.prompt = prompt;
  step.passwordSent = sent;
  step.markerSeen = seen;
  handler(chunk);
  const action = writes.length ? 1 : step.authFailed ? 2 : 0;
  if (action === 1) assert.deepEqual(writes, [password + '\r']);
  assert.equal(killed, action === 2 ? 1 : 0);
  assert.equal(markers, !seen && step.markerSeen ? 1 : 0);
  return {tail: step.tail, prompt: step.prompt, action, seen: step.markerSeen};
}
function stepCase(chunk, password, tail = '', prompt = '', sent = false, seen = false) {
  const r = runStep(chunk, password, tail, prompt, sent, seen);
  row('pty_tail', 'T', hex(chunk), hex(password), hex(tail), hex(project(r.tail)));
  row('pty_prompt', 'P', hex(chunk), hex(password), hex(prompt), hex(project(r.prompt)));
  row('pty_action', 'A', hex(chunk), hex(password), hex(prompt), b(sent), r.action);
  row('pty_marker', 'M', hex(chunk), hex(password), hex(tail), b(seen), b(r.seen));
  return r;
}
function promptCase(text) {
  row('prompt_ends', 'D', hex(text), b(oracle.promptTest(text)));
}
const failureNames = ['', 'auth', 'hostkey', 'refused', 'timeout', 'forward', 'negotiate', 'other'];
function failureCase(auth, code) {
  const out = oracle.failureOf(auth, () => failureNames[code], 'tail');
  row('pty_failure', 'F', b(auth), code, failureNames.indexOf(out));
}
function encCase(script) {
  const out = oracle.enc(script);
  assert.equal(out.startsWith('powershell -NoProfile -NonInteractive -EncodedCommand '), true);
  assert.equal(Buffer.from(out.slice(54), 'base64').toString('utf16le'), script);
  row('encoded_command', 'E', hex(script), hex(out));
}
function passCase(text) {
  row('password_ok', 'W', hex(text), b(oracle.passCheck({password: text}) === 'ok'));
}
function keyCase(text, count) {
  const result = oracle.keyCheck(false, text, () => new Array(count));
  row('key_line_ok', 'K', hex(text), count, b(result === 'ok'));
}
function writeCase(line) {
  row('key_write', 'Y', hex(line), hex(oracle.keyWrite(line)));
}
const pollCodes = {continue: 0, cancelled: 1, EXITED: 2, opened: 3, timeout: 4};
const pending = [];
function pollCase(a, e, c, now, deadline) {
  pending.push(oracle.poll(a, e, c, now, deadline).then(result => {
    assert.notEqual(pollCodes[result], undefined, result);
    return ['poll_verdict', 'V', b(a), b(e), b(c), now, deadline, pollCodes[result]];
  }));
}
const outcomeCodes = {done: 0, auth: 1, hostkey: 2, refused: 3, timeout: 4, forward: 5, other: 6, cancelled: 7};
function ladderCase(closed, timed, auth, exit, marker, failure) {
  const started = {
    exit: timed ? new Promise(() => {}) : Promise.resolve(exit),
    kill() {}, authFailed: () => auth, markerSeen: () => marker, failure: () => failureNames[failure],
  };
  pending.push(oracle.ladder(started, closed, timed ? 0 : 600000).then(result => {
    assert.notEqual(outcomeCodes[result], undefined, result);
    return ['install_outcome', 'I', b(closed), b(timed), b(auth), exit, b(marker), failure, outcomeCodes[result]];
  }));
}

// ---- fixed cases
const spaces = [9, 10, 11, 12, 13, 32, 0xa0, 0x1680, ...Array.from({length: 11}, (_, i) => 0x2000 + i),
  0x2028, 0x2029, 0x202f, 0x205f, 0x3000, 0xfeff, 0x85, 0x180e, 0x200b].map(n => String.fromCodePoint(n));
for (const ws of spaces) {
  promptCase('Password:' + ws);
  promptCase('user@host\'s password:' + ws + ws);
  promptCase('password:' + ws + 'x');
  promptCase(ws + 'PASSWORD:' + ws);
  stepCase('Password:' + ws, 'hunter2');
}
for (const text of ['', 'p', 'password', 'password:', 'Password:', 'PASSWORD: ', 'passWORD:\t\r\n', 'Password for x',
  'password for', 'PASSWORD FOR', 'enter Password For me', 'passwor', 'pass word:', 'passwordx:', 'password :', 'password;',
  'password：', 'pasſword:', 'PASSWORDK:', 'a password: b', 'password:password:', 'password:\npassword: ',
  'Password forx', 'xPassword for', 'password:\u0000', 'password:  ', 'password:  ', 'password: x',
  'x'.repeat(300) + 'password:', 'password for' + 'x'.repeat(300), '한'.repeat(100) + 'Password:  ', '😀Password:😀']) {
  promptCase(text);
}
const pw = 'hunter2';
// split across chunks (the prompt buffer joins them), repeated asks, and a password echoed back
stepCase('Passw', pw);
stepCase('ord: ', pw, '', 'Passw');
stepCase('ord:', pw, '', 'Passw');
stepCase('ord:  \t', pw, 'Passw', 'Passw');
stepCase('Password: ', pw, '', '', true);
stepCase('Password: ', pw, '', '', false);
stepCase('Password for ' + pw + '@x', pw);
stepCase('echo ' + pw + ' ' + pw + pw + ' done', pw);
stepCase('hun', pw, '', '');
stepCase('ter2', pw, 'hun', 'hun');              // accident: a password split across chunks is not removed
stepCase('hunhunter2ter2', pw);                   // removal recombines the outer halves
stepCase('aaa', 'aa');                            // non-overlapping left to right
stepCase('aaaa', 'aa');
stepCase('aXbXXc', 'X');
stepCase('abc', 'abc');
stepCase('abc', 'abcd');
stepCase('', pw);
stepCase('x', '');
stepCase('Password: ', '');                       // empty password is the host rule: no removal
stepCase(MARKER + '\n', pw);
stepCase('LAIR-READY', pw);
stepCase('-7f3a\n', pw, 'LAIR-READY');
stepCase('-7f3a', pw, 'x', '', false, false);
stepCase('LAIR-READ' + pw + 'Y-7f3a', pw);       // removal joins the marker
stepCase('LAIR-READY-7f3a', pw, '', '', false, true);
stepCase('nothing', pw, '', '', false, true);
stepCase('LAIR-READY-7F3A', pw);
stepCase('한😀' + pw + 'é', '😀' + pw);
stepCase('한😀한', '한');
stepCase('😀😀', '😀');
// caps: 2048 tail units and 256 prompt units, with two-unit and one-unit characters on the boundary
for (const char of ['a', '한', '😀']) {
  const unit = char === '😀' ? 2 : 1;
  for (const cap of [2048, 256]) {
    for (const extra of [-2, -1, 0, 1, 2, 3]) {
      const count = Math.ceil(cap / unit) + extra;
      if (count < 0) continue;
      const base = char.repeat(count);
      for (const side of ['', 'x']) {
        stepCase(side + char.repeat(Math.max(0, count - 3)), pw, base, base);
        stepCase(char, pw, base + side, base + side);
        stepCase(base + side, pw, '', '');
        stepCase('Password:', pw, base, base);
        stepCase('\n', pw, base, 'x'.repeat(250));
      }
    }
  }
}
for (const n of [254, 255, 256, 257, 258]) {
  stepCase('', pw, '', 'Password:'.padStart(n, 'x'));
  stepCase(':', pw, '', 'Password'.padStart(n, 'x'));
  stepCase('Password:'.padEnd(n, ' '), pw);
  stepCase('Password: ', pw, '', 'x'.repeat(n - 10) + 'Password:');
}
stepCase('x'.repeat(5000), pw, 'LAIR-READY-7f3a', 'password:');
stepCase('x'.repeat(2040) + MARKER, pw);
stepCase(MARKER + 'x'.repeat(2040), pw);
stepCase(MARKER + 'x'.repeat(2048), pw);
stepCase('x'.repeat(2048 - MARKER.length) + MARKER, pw);
stepCase('Password:', 'Password:');              // the password is the prompt text itself

for (const auth of [false, true]) for (const code of [1, 2, 3, 4, 5, 6, 7]) failureCase(auth, code);

const scripts = ['', 'a', 'ab', 'abc', 'abcd', '$x = 1', '\n', 'é', '한', '😀', 'a😀', '😀a😀', '한한한', 'ab😀cd',
  "$ErrorActionPreference = 'Stop'\n[Console]::Out.WriteLine('LAIR-READY-7f3a')", 'x'.repeat(1000), '한'.repeat(1001),
  '😀'.repeat(333), 'abc'.repeat(333) + 'd', '\u0000\u0001', '￿', '퟿', '', '\u{10000}', '\u{10ffff}',
  '\u{1f600}'.repeat(5) + 'z'];
for (const script of scripts) encCase(script);
for (let n = 0; n < 12; n++) encCase('x'.repeat(n));
for (let n = 0; n < 7; n++) encCase('한'.repeat(n) + '😀');

for (const text of ['hunter2', 'p', '', 'a b', 'pa\rss', 'pa\nss', 'pa\0ss', '\r', '\n', '\0', '한😀', ' ', 'a\tb', 'a b',
  'x'.repeat(1000), 'x'.repeat(10) + '\n', '\rx']) passCase(text);
for (const text of ['ssh-ed25519 AAAA key', '', 'a', 'a\rb', 'a\nb', '\n', '\r', 'a\r\n', 'ssh-rsa AAAA 한😀', 'a b', ' ', 'x'.repeat(2000)]) {
  for (const count of [0, 1, 2, 3, 100]) keyCase(text, count);
}
for (const line of ['', 'a', 'ssh-ed25519 AAAA key', '한😀', 'x'.repeat(2000), ' ', ' ']) writeCase(line);

for (const a of [false, true]) for (const e of [false, true]) for (const c of [false, true]) {
  for (const [now, deadline] of [[0, 1], [1, 1], [2, 1], [-1, 0], [0, 0], [30000, 30000], [29999, 30000], [30001, 30000],
    [1700000000000, 1700000030000], [1700000030000, 1700000030000], [1700000030001, 1700000030000]]) pollCase(a, e, c, now, deadline);
}
for (const closed of [false, true]) for (const timed of [false, true]) for (const auth of [false, true])
  for (const marker of [false, true]) for (const exit of [0, 1, 255, -1]) for (const failure of [0, 1, 2, 3, 4, 5, 6, 7])
    ladderCase(closed, timed, auth, exit, marker, failure);

// ---- random
let state = Number(seed) >>> 0;
function random(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
const pick = xs => xs[random(xs.length)];
const filler = ['a', 'b', 'é', '한', '😀', ' ', '\t', '\r\n', '\n', ':', '$ ', 'user@host: ', ' ', '　', ' ',
  'Password:', 'PASSWORD: ', 'password for ', 'Password for x', 'LAIR-READY-7f3a', 'LAIR-', 'READY-7f3a', 'welcome\r\n'];
const passwords = ['hunter2', 'p', 'a', 'pa ss', 'ab', '한😀', 'aa', ':', 'Password', 'x1y2', 'é', '😀', 'LAIR'];
const noise = n => Array.from({length: random(n)}, () => pick(filler)).join('');
const bulk = (char, around, spread) => char.repeat(Math.max(0, around + random(spread) - (spread >> 1)));
for (let i = 0; i < Number(randomCount); i++) {
  const password = random(12) === 0 ? '' : pick(passwords);
  let chunk = noise(12);
  if (password && random(2)) chunk = Array.from({length: random(5)}, () => pick(filler) + (random(2) ? password : '')).join('');
  let tail = random(3) ? '' : noise(20);
  let prompt = random(3) ? '' : noise(10);
  if (random(8) === 0) tail = bulk(pick(['a', '한', '😀']), 1024, 40);
  if (random(8) === 0) prompt = bulk(pick(['a', '한', '😀']), 128, 20);
  if (random(10) === 0) chunk += bulk(pick(['a', '한', '😀']), 128, 40);
  stepCase(chunk, password, tail, prompt, !!random(2), !!random(5));
  promptCase(noise(14) + (random(2) ? pick(['Password:', 'password:', 'PASSWORD:', 'Password for ']) + noise(3) : ''));
  if (i % 8 === 0) encCase(noise(40) + (random(3) ? '' : bulk('x', 100, 10)));
  if (i % 4 === 0) {
    // a clean interleave: the result never holds the password (the property the host relies on)
    const clean = ['a', 'b', ' ', 'z'];
    const part = () => Array.from({length: random(8)}, () => pick(clean)).join('');
    const word = pick(['hunter2', 'q9q9', '😀한']);
    let text = part();
    for (let k = random(4); k >= 0; k--) text += word + part();
    const r = stepCase(text, word);
    if (r.tail.includes(word) || r.prompt.includes(word)) leaks++;
    assert.equal(r.tail.includes(word), false);
    assert.equal(r.prompt.includes(word), false);
  }
  if (i % 16 === 0) passCase(noise(5));
  if (i % 16 === 0) keyCase(noise(5), random(3));
}
Promise.all(pending).then(list => {
  for (const [group, ...fields] of list) row(group, ...fields);
  writeFileSync(wirePath, rows.join('\n') + '\n');
  console.log(Object.entries(counts).map(([key, n]) => key + '=' + n).join(' '), 'KD projections=' + kd, 'password leaks=' + leaks, 'seed=' + seed);
});
