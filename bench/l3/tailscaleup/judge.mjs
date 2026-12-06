import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync, writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {join} from 'node:path';

const [source, wirePath, seed, randomCount] = process.argv.slice(2);
const file = 'remote/tailscale-up.ts';
const pins = {
  "23": [
    "fef30ce8ae995dbdd74ca8c7ff1eb20d5f3f744ade5242ff8e4732bcecb8e8f5",
    "3f0b09cec7af310e4d2b26bf03af438995120cab5d04f7197abb9182222cddd9",
    "2b6c3eba0b3a3f9abea01c91aca40b2bd5517810531f00de8cfa4d8fd677ecec",
    "13d4bfd704e3fdfc859776b9834f500f2ea3bcec4b0ad0be04622f8b15c987c8",
    "2a10bb909f41dc2435b1362c69e70f5cc91187f59ca1f204d6531695b1f738ad"
  ],
  "32": [
    "7988bbea0928d14f41c8a83a584bebb28b31000179c8ffadfc444b0e2cb391cf",
    "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
    "2a694912dc70db1602cf70e474ad8d310666d1fe15686f25f7c74836beb18b88",
    "9d5aaadb3d7bed80d3f80e2ddc075904447386f506cee2c541570e5e75158025",
    "07c0948b035a2bc5100ec864754f0db35f90e397afc2c1744db00e8b5167434c",
    "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
    "a288a155e91d2c2404add1d5409bde5a08a7977194fa864e68ff24605f3b8639"
  ],
  "63": [
    "24cb4ea3b0c76f54041a3d6039cd6c3febfb2dee15bb802c07ca6ba21a189496",
    "a5c54e570f8bd627a3452027dd4c993e0e58340a4afda6b4dc79864ecbabf71b",
    "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2"
  ],
  "67": [
    "9bf7731bb9a32d3f750516e844b7ea74973af124135d252601a3805aaa6fba1d"
  ],
  "76": [
    "b3af934090680b1c20baca58e11bf452b6d1037b5ae6d35fe6e344619fb6b8c2"
  ],
  "149": [
    "c2586ae36260e9c6d739bcf60c9e836a643be6e81af630a40c56d42ac77a5b9d",
    "b4bc12b3ae703b0d41bc34125e14db23d0e00a99bbb0dbc7ca6aa8abe9f3f2fc",
    "ae00ffa410b9b711ad81425b4aab3e30ab3f547176cda8993e680fbe9f61c3f8",
    "df8c6027974ca288096489fc48f85d2d9976bc186866ea89b5fcaed91c182d6a",
    "ffea74acbe82dc4cbbe799ee8690b2de97cac72031c4bda1d4b5a92ba94f2e56",
    "24d91e52cb5d06f59327b350ba86f98370b262dcf18f4315b7efbbdb031519cd",
    "2ce4c61a4e2acd48b1320588e09829268da7ed366371316cf66156e4e20e152e",
    "f2e5afa522d0e71e6f73ef9147fe967d9bd2a19812191427747c3262ee22730d",
    "76109d1cb4643a1c436347018442e1ada95b6fb9ec0e67d9f9ef9c2006586ab9",
    "bc281eadf57a4ae2b2227928e461048441ab70d10bd04d409ca0896e1d4978f5",
    "9388c3821b32eca26d706d293dda132128ba073c1cb28e7e0287ace831ea6ae1",
    "75ebfc932a1b53e89d9c28ad22135ecf010659610cf640cd6391f2dd6dfe7591",
    "e45873ba61c54d35e99d98033aa353650dd82f1f72555ddfc687607cabe0bcc3",
    "5bee43087138f4cd3f830f7631fa2e59053d78fdbe74c40766402e283df9cb58",
    "4f2668cbd6ada57981a4a518b72d489c3cc7c57df325074c22b62ee999b501af",
    "5b4726ff678110bfeabc87da6c787130ced55eb4695dc125dd68daf7c660ff7d",
    "5c0254acd0251619029b7742ce33ed692f1099571cf182117eb4e87b71bcf031",
    "942ab1ab4cd93c1f6d03f14bf4e04f3e80a87a9c9f649f13703bc493d8aa81f7",
    "051ea19fcfaca62f667bc498c1ef34332afbc5a2f101aa601e654bd379634d69",
    "1312d222b4f5b7bf60d64da08a4626f0cc6ca4f389ef776cb87cc05e7b50927d",
    "9384c1b7f10e963eda6d056c3239aa3d8f706e957c71690b3b9348af473c9cba",
    "10603c5df60fc9ff9995f1e951ed78e1f16297bbc81cfb2c32dc4361a10311f1",
    "48dbe69f2bdb1b29e29894307a1e11d23ff94b67f7219326d9a95bf42948b2a3",
    "80c31e8900c4496a959b3764fecb6c1bc22c65d9fb5deb1e09e90c5800897382",
    "737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20",
    "02b51c6733cc693dafcffff34c0ae37b71f7584032d47e9f796a9b05ea979c05",
    "7c4aa46d4c45d85a30a3d50618a0cefe23c4f64015e28dd3079c2e5625f114ad",
    "23fdfedd0154e5b92d8a8f043a562ab8a80b724bae24ad9d38073a0284a87255",
    "f854d99db5ca5410411d3efad4ceaf4429519cb2b1df792fe6ff5f890d90d4cd",
    "9d063cab242d75cd25ef1063d3561eb14693e0a7b574610819b642f45bb2e942",
    "737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20",
    "19caebc489bac3c094a1b916fd8ad68b7a368cbe89a902ffd450066b26e9acc4",
    "ae4c90bf52760e72140bafb6164d8e970e60b4c44b20bd08b3c7c5a03d23559a",
    "f348549fa321760855ff7f7772d522476f107df60716df89c121a90cf6955750",
    "5d4d35431b6fff06e70cc39d38ae2697e6a1096726b7391f56d46f6ad885d2ec",
    "621fee24b626fa0bd6dbcfc7a39596f0d1444f7e3d831fa4c911323aad9839ea",
    "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2"
  ]
};

const lines = readFileSync(join(source, 'src', file), 'utf8').split('\n');
const pinned = Object.entries(pins).map(([start, hashes]) => hashes.map((hash, offset) => {
  const number = Number(start) + offset;
  const line = lines[number - 1];
  assert.notEqual(line, undefined, file + ':' + number);
  assert.equal(createHash('sha256').update(line).digest('hex'), hash, file + ':' + number);
  return line;
}).join('\n')).join('\n');

// Host fakes: the tailscale CLI, the tray app, the child process and the texts are scripted per scenario.
const process_ = {platform: 'linux'};
const sc = {};
const t = (key, params) => key.split('.').pop() + (params ? '|' + params.reason : '');
const hasRetry = () => sc.launched && !sc.run1.login && sc.run1.timedOut && !sc.closingRun1;
const host = {
  tailscaleBinary: () => (sc.missing ? null : '/bin/tailscale'),
  backendState: async () => {
    sc.stateCalls++;
    if (sc.stateCalls === 2 && hasRetry() && sc.closingRetry) api.setClosing(true);
    return sc.states[sc.stateCalls - 1] ?? null;
  },
  launchTrayApp: async () => sc.launched,
  stopChild: async () => {},
  runUp: () => {
    sc.runCalls++;
    if (sc.runCalls === 1 && sc.closingRun1) api.setClosing(true);
    const run = sc.runCalls === 1 ? sc.run1 : sc.run2;
    return {done: Promise.resolve({out: run.out, err: run.err, code: run.code, loginUrl: run.login ? 'L' : null, timedOut: run.timedOut}),
      entry: {child: {exitCode: 0, signalCode: null}, exited: Promise.resolve()}};
  },
};
const api = new Function('process', 'tailscaleBinary', 'backendState', 'launchTrayApp', 'stopChild', 'runUp', 't', 'readTailscaleJson', 'spawn',
  stripTypeScriptTypes(pinned.replace(/^\s*\/\*\*.*$/gm, '')
    .replace(/^function hasExited/m, 'function hasExited')) + '\nreturn {work, reason, deniedHint, setClosing(v) { closing = v; }};')(
  process_, () => host.tailscaleBinary(), () => host.backendState(), () => host.launchTrayApp(), () => host.stopChild(),
  (...args) => host.runUp(...args), t);
const quiet = {out: '', err: '', code: 1, login: false, timedOut: false};
async function run(overrides) {
  Object.assign(sc, {missing: false, win32: false, launched: false, closing0: false, closingRun1: false, closingRetry: false,
    states: [null, null, null], run1: {...quiet}, run2: {...quiet}, runCalls: 0, stateCalls: 0}, overrides);
  process_.platform = sc.win32 ? 'win32' : 'linux';
  api.setClosing(sc.closing0);
  const result = await api.work();
  api.setClosing(false);
  return result;
}
const hex = text => 'x' + Buffer.from(text, 'utf8').toString('hex');
// KD-2: the host counts UTF-16 units; a slice that cuts a surrogate pair keeps whole code points.
const whole = text => /[\ud800-\udbff]$/.test(text) ? text.slice(0, -1) : text;

let state = (Number(seed) >>> 0) || 1;
const rnd = n => { state ^= state << 13; state >>>= 0; state ^= state >>> 17; state ^= state << 5; state >>>= 0; return state % n; };
const pick = list => list[rnd(list.length)];
const rows = [];
const counts = {};
const push = (tag, ...fields) => { counts[tag] = (counts[tag] ?? 0) + 1; rows.push([tag, ...fields].join(' ')); };

const WORDS = ['abc', 'http://a.b', 'https://x.y/z?q=1&r=2', 'HTTPS://UP.example/Path', 'HtTp://c', 'http://', 'https://', 'http:/x', 'ftp://a', 'httpss://q',
  'xhttp://z', 'é', '한글', '😀', 'ok', 'tailscale', '[url]', 'Access denied', 'permission denied', 'x'.repeat(30)];
const SPACES = [' ', '  ', '\n', '\t', '\r\n', '\x0b', '\x0c', ' \n '];
const PHRASES = ['requires mentioning all non-default flags', 'Requires  Mentioning\tall\nnon-default   FLAGS', 'requires mentioning all non-default', 'requires mentioningall non-default flags',
  'requires mentioning all non default flags', 'Access denied', 'ACCESS DENIED', 'access  denied', 'Permission Denied', 'permission denied', 'profiles access denied',
  'checkprefs ACCESS denied', 'denied', 'Access', 'permission-denied'];
function text(limit) {
  let out = pick(['', '', ' ', '\n']);
  const target = rnd(limit);
  while (out.length < target) out += pick(WORDS) + pick(SPACES.concat(['', '']));
  return out;
}
function phrased() {
  const phrase = pick(PHRASES);
  const parts = [text(60), pick(SPACES), phrase, pick(SPACES), text(40)];
  const joined = parts.join('');
  if (rnd(3) === 0) { const cut = rnd(joined.length + 1); return [joined.slice(0, cut), joined.slice(cut)]; }
  return rnd(2) ? [joined, text(30)] : [text(30), joined];
}

// R: reason(text).
const reasonCase = value => push('R', hex(value), hex(whole(api.reason(value))));
const edge = ['', ' ', 'a', '  http://a  ', 'http://', 'http:// x', 'https://x', 'https:// x', 'HTTPS://A b http://c', 'a'.repeat(199) + 'b', 'a'.repeat(200), 'a'.repeat(201),
  'a'.repeat(199) + ' b', 'a'.repeat(199) + '😀', 'a'.repeat(198) + '😀', 'a'.repeat(198) + '😀b', '😀'.repeat(101), '한'.repeat(201), '\n\t' + 'a'.repeat(205) + '\n',
  'http://a'.repeat(30), 'see https://login.tailscale.com/a/abc123 now', 'x http://a.b/c, y', 'é'.repeat(199) + 'http://q'];
edge.forEach(reasonCase);
for (let i = 0; i < Number(randomCount); i++) reasonCase(text(rnd(4) === 0 ? 900 : 260));

// F: reason(err || out), pinning that a whitespace-only err still wins over out.
const failCase = (err, out) => push('F', hex(err), hex(out), hex(whole(api.reason(err || out))));
[['', ''], [' \n', 'boom'], ['', 'boom'], ['err', 'out'], ['http://x', 'out'], ['', 'http://x'], ['\t', ''], ['  http://q  ', 'z']].forEach(([a, b]) => failCase(a, b));
for (let i = 0; i < Number(randomCount); i++) failCase(rnd(3) === 0 ? '' : text(120), rnd(3) === 0 ? '' : text(300));

// X: the two text tests on err + "\n" + out, seen through the work() ladder (no login, state unknown, no timeout).
async function classOf(err, out) {
  const result = await run({run1: {...quiet, err, out}});
  return result.result === 'needs-app' ? 1 : result.result === 'denied' ? 2 : (assert.equal(result.result, 'error'), 0);
}
const textCase = async (err, out) => push('X', hex(err), hex(out), await classOf(err, out));
for (const [a, b] of [['', ''], ['requires', 'mentioning all non-default flags'], ['requires mentioning all non-default', 'flags'], ['Access', 'denied'], ['Access denied', ''],
  ['', 'permission denied'], ['denied', 'Access'], ['Access\ndenied', ''], ['requires mentioning all non-default flags Access denied', '']]) await textCase(a, b);
for (let i = 0; i < Number(randomCount); i++) {
  if (rnd(3) === 0) { const [a, b] = phrased(); await textCase(a, b); } else await textCase(text(150), text(400));
}

// H: deniedHint per platform.
for (const win32 of [false, true]) { process_.platform = win32 ? 'win32' : 'linux'; push('H', win32 ? 1 : 0, api.deniedHint() === null ? 0 : (assert.equal(api.deniedHint(), 'sudo tailscale up'), 1)); }

// T: the retry rule, seen as "a second runUp happened".
for (const launched of [false, true]) for (const login of [false, true]) for (const timedOut of [false, true]) for (const closing of [false, true]) {
  await run({win32: true, launched, closingRun1: closing, states: [null, null, null], run1: {...quiet, login, timedOut}});
  push('T', launched ? 1 : 0, login ? 1 : 0, timedOut ? 1 : 0, closing ? 1 : 0, sc.runCalls === 2 ? 1 : 0);
}

// P: missing binary, state Running, closing before the first child.
for (const missing of [false, true]) for (const running of [false, true]) for (const closing of [false, true]) {
  const result = await run({missing, closing0: closing, states: [running ? 'Running' : null, null, null]});
  const code = result.result === 'missing' ? 1 : result.result === 'running' ? 2 : result.detail === 'failed|closing' ? 3 : (assert.equal(sc.runCalls, 1), 0);
  push('P', missing ? 1 : 0, running ? 1 : 0, closing ? 1 : 0, code);
}

// Q: after the retry check: state Running, closing, else run again.
for (const running of [false, true]) for (const closing of [false, true]) {
  const result = await run({win32: true, launched: true, closingRetry: closing, states: [null, running ? 'Running' : null, null], run1: {...quiet, timedOut: true}});
  const code = result.result === 'running' ? 1 : result.detail === 'failed|closing' ? 2 : (assert.equal(sc.runCalls, 2), 0);
  push('Q', running ? 1 : 0, closing ? 1 : 0, code);
}

// V: the final ladder. Text class 0 none / 1 needs-app / 2 denied, state 0 other / 1 Running / 2 NeedsMachineAuth.
const CLASS_TEXT = ['plain failure', 'requires mentioning all non-default flags', 'Access denied'];
for (const login of [false, true]) for (const klass of [0, 1, 2]) for (const stateCode of [0, 1, 2]) for (const timedOut of [false, true]) {
  const result = await run({states: [null, [null, 'Running', 'NeedsMachineAuth'][stateCode], null], run1: {...quiet, login, timedOut, err: CLASS_TEXT[klass]}});
  const code = result.result === 'login' ? 0 : result.result === 'needs-app' ? 1 : result.result === 'denied' ? 2 : result.result === 'running' ? 3
    : result.result === 'machine-auth' ? 4 : result.detail === 'timeout' ? 5 : (assert.match(result.detail, /^failed\|/), 6);
  push('V', login ? 1 : 0, klass, stateCode, timedOut ? 1 : 0, code);
}
writeFileSync(wirePath, rows.join('\n') + '\n');
console.log(rows.length + ' rows: ' + Object.entries(counts).map(([k, v]) => k + ' ' + v).join(', '));
