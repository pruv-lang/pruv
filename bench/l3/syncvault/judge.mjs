import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync, writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {join} from 'node:path';

const [source, wirePath, seed, randomCount] = process.argv.slice(2);
const pins = {
  "backend/sync-crypto.ts": {
    "10": [
      "87923f75ee50db0cf6dde6754f76cf273bf61ff0da4140bf3c5eff0975fee09d",
      "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
      "a3e31774b87fdef7ce13b0982377d067a838cfcfa84023053536170275f79a95"
    ],
    "17": [
      "89c5d102ded9bcaff5ed6d4eb179d10482d85d467fb39ba64910453692e913c3",
      "887eb4a3fd76afee94a73408c887831d711b53dd082ebcfe6fd4b86bd9d6ae9f",
      "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2",
      "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
      "72900d561d6f6a4000fe4214d481477b352d0e25c85fa427f9d1470af37fb7b5",
      "d684c9ea0498e0c4284ba63c77bd7b112bf8cfe5a4c2f1e9ebf96c7b154018d0"
    ],
    "25": [
      "d343dd331469394dd5aee076cf8fdd3db19e2dbb103ea3cfe4036c316408f331",
      "95146814f9fa4f77a07dfe1e0c82761495229e490e7dba303ad3ee7dbbcd5d56",
      "d95dd00eed94921b88526a85c4458f43b4bd181fed04897bb369d257d256cba9",
      "a31dfbdcf66a46ebc7eb78ca164264f0d006cd6e762b644bf9b8d3aa63245de8",
      "4239a51c4cf93c711de598610c11ef411d1c3efe279483fe00c1d74ec7462b29",
      "2044da7e90246a0d5677cdd4553b1f77144f41322284149079c65611fe649419",
      "1649a969d77bc6ba2f0293e129ca32cfee8b860111a40c6de9a8324d1484afcd",
      "737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20",
      "2402dfe682ef4df2cf166aaae85f2c5136a376263d6332aeb74dd28d8ac6a2b1",
      "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2"
    ],
    "41": [
      "43f6d7a92f3cd82e5e77b42b7291c5b55e8bdb56d4a174a940153299850ffd0f",
      "caf5ddd2759352d2b9184f3d564c4b2724f54502850a8fdee49fc7101d0c70bc"
    ],
    "77": [
      "f5014610c7294898a21db0bbc2bcdf94a56fe913260f80255616d8f02e9eaa26"
    ],
    "119": [
      "637a92fa4af89d0663dfe1c6668939a5551c2b7e79a610b91b9fa84a2de24a4c"
    ],
    "122": [
      "8135c1668938a8b0f4bd3277fa78aa9cc310e2b51f3286466aab63d5d466cf03"
    ],
    "134": [
      "623c813ce3e873a37a87652792161611a5c66d74fb2b898ddea0dad2e047376f",
      "0fb88c3622b7874e0330cde37c53536a33c298afbe417f74918a00723653e503",
      "a00c8691705a7b4dd089b7d5cd20a123fc6b79ebe4ac852b415b26ccbabe9d7f",
      "b81f9323cba443d8580e3279c534a7ecc53005c104d5a4d195769f7cb99488e0",
      "82c917ca62df1f90b7966ccad96c79694afb53fb8d23d84cdfde9d4d738ce9b0",
      "965fa9c3240ac6d273b34c58296eed53c99a9a28ce9fc4337ab43c7ec0a73c91",
      "0c331c13091556bd40b5c57a8e66bb28539b214a2b899d7283c9e42a9716b672",
      "3dbe83726c4ac9682e08d2f5f61b7117188961ed554506704553f244e7ddd5b6",
      "66cbc475507268281537fd9efb54de3e1dde622c8821125dcecbe05a6e28e197",
      "a38a842656bcc898665464ecc567a4e407551163afdb6fb170f98f002e9286ce",
      "006f30682f996688a393ce6789771155c10f82df8199be6b2e59e3b86427ead2",
      "2e039ad122bb4edb274ef5086c6983a1b75124e5587843dce4ec2aa9a401fb79",
      "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2"
    ]
  },
  "shared/sync-contract.ts": {
    "10": [
      "a3a8e0b418cd089470fe05ce1a2e3ca741700900268c195cf84f1df74bea3123"
    ],
    "17": [
      "065045819cd78af5d165c3cce420fd38bc65f0579e6202c5ac51ac5000cc98c4"
    ]
  }
};

function pinned(file) {
  const lines = readFileSync(join(source, 'src', file), 'utf8').split('\n');
  return Object.entries(pins[file]).flatMap(([start, hashes]) => hashes.map((hash, offset) => {
    const number = Number(start) + offset;
    const line = lines[number - 1];
    assert.notEqual(line, undefined, file + ':' + number);
    assert.equal(createHash('sha256').update(line).digest('hex'), hash, file + ':' + number);
    return line;
  })).join('\n').replace(/^export /gm, '');
}

const backend = pinned('backend/sync-crypto.ts');
const reasonDeclaration = backend.match(/readonly reason: ([^)]*)/)[1];
const reasons = [...reasonDeclaration.matchAll(/'([^']+)'/g)].map(match => match[1]);
const reasonCode = reason => -(reasons.indexOf(reason) + 1);
// Desugar the hash-checked constructor's parameter property for strip-only Node.
const runnableBackend = backend.replace('readonly reason:', 'reason:')
  .replace('super(message);', 'super(message); this.reason = reason;');

const {checkKdf, scryptMaxmem, vaultAad, fileAad, itemFileName, openFile, SyncCryptoError,
  SYNC_SCRYPT, SYNC_MAX_ITEM_BYTES, SCRYPT_MAXMEM_CAP} = new Function(
  'nameOf', 'createDecipheriv', 'gunzipSync',
  stripTypeScriptTypes(pinned('shared/sync-contract.ts') + '\n' + runnableBackend) +
  '\nreturn {checkKdf, scryptMaxmem, vaultAad, fileAad, itemFileName, openFile, SyncCryptoError,' +
  ' SYNC_SCRYPT, SYNC_MAX_ITEM_BYTES, SCRYPT_MAXMEM_CAP};'
)((_keys, text) => text, fakeDecipher, fakeGunzip);

const rows = [];
const counts = {K: 0, M: 0, V: 0, A: 0, I: 0, L: 0, R: 0};
function row(tag, ...fields) {
  counts[tag]++;
  rows.push([tag, ...fields].join(' '));
}

const hex = text => 'x' + Buffer.from(text).toString('hex');
function verdict(call) {
  try { return call(); }
  catch (error) {
    assert(error instanceof SyncCryptoError);
    const code = reasonCode(error.reason);
    assert.notEqual(code, 0);
    return code;
  }
}

const {r, p, N, minLogN, maxLogN, maxmem} = SYNC_SCRYPT;
const minN = 2 ** minLogN;
const maxN = 2 ** maxLogN;
const valid = {N, r, p, salt: 'a'.repeat(16)};
const integer = x => Number.isSafeInteger(x) ? x : 0;
function kdf(value) {
  const actual = verdict(() => {
    const {N, r, p, salt} = checkKdf(value);
    assert.deepEqual({N, r, p, salt}, {N: value.N, r: value.r, p: value.p, salt: value.salt});
    return 0;
  });
  const {N, r, p, salt} = value ?? {};
  row('K', +(value !== null && typeof value === 'object'), +Number.isInteger(N), integer(N),
    integer(r), integer(p), +(typeof salt === 'string'), typeof salt === 'string' ? salt.length : 0, actual);
}

const memory = (N, r) => row('M', N, r, scryptMaxmem({N, r}));
const vault = id => row('V', hex(id), hex(vaultAad(id)));
const aad = (vault, kind, file) => row('A', hex(vault), hex(kind), hex(file), hex(fileAad(vault, kind, file)));
const item = (kind, id) => row('I', hex(kind), hex(id), hex(itemFileName(null, kind, id)));

// Fake byte ranges let the host test large lengths without allocation.
let host;
function fakeDecipher(_algorithm, _key, nonce) {
  host.steps.push('decipher');
  assert.deepEqual(nonce, [0, 12]);
  return {
    setAAD() { host.steps.push('aad'); },
    setAuthTag(tag) {
      host.steps.push('tag');
      assert.deepEqual(tag, [host.length - 16, host.length]);
    },
    update(body) {
      host.steps.push('body');
      assert.deepEqual(body, [12, host.length - 16]);
      return Buffer.alloc(0);
    },
    final() {
      host.steps.push('auth');
      if (host.event === 1) throw new Error('injected authentication failure');
      return Buffer.alloc(0);
    },
  };
}

function fakeGunzip(_zipped, {maxOutputLength}) {
  host.steps.push('gunzip');
  assert.equal(maxOutputLength, host.limit);
  if (host.event === 2 || host.outputLength > maxOutputLength) throw new Error('injected gunzip failure');
  return host.length - 28;
}

function layout(length, event, outputLength = 0, maxBytes) {
  const limit = maxBytes ?? SYNC_MAX_ITEM_BYTES;
  host = {length, event, outputLength, limit, steps: []};
  const bytes = {length, subarray: (start, end = length) => [start, end]};
  const expected = verdict(() => openFile({}, '', 'item', '', bytes, maxBytes));
  const steps = length < 28 ? [] : ['decipher', 'aad', 'tag', 'body', 'auth'];
  if (length >= 28 && event !== 1) steps.push('gunzip');
  assert.deepEqual(host.steps, steps);
  const projected = event === 0 && outputLength > limit ? 2 : event;
  row('L', length, projected, expected);
}

for (const reason of [...reasons, '', 'FORMAT', 'size\0', 'format ', '한']) {
  const error = new SyncCryptoError('', reason);
  row('R', hex(reason), reasonCode(error.reason));
}

for (const value of [null, undefined, false, 0, '', 'text', [], {},
  Object.assign([], valid), Object.create(valid)]) kdf(value);

// Full truth table for the projected checks on an object.
for (let mask = 0; mask < 128; mask++) {
  let n = (mask & 2 ? 2 * maxN : N) + (mask & 4 ? 1 : 0);
  if (mask & 1) n = String(n);
  kdf({N: n, r: mask & 8 ? '8' : r, p: mask & 16 ? '1' : p,
    salt: mask & 32 ? {length: 16} : 'a'.repeat(mask & 64 ? 15 : 16)});
}
for (const n of [undefined, null, NaN, Infinity, -1, 0, minN - 1, minN, minN + 1, minN + 0.5,
  2 * minN, N, maxN - 1, maxN, maxN + 1, 2 ** 30, 2 ** 31, 2 ** 32, 2 ** 54]) kdf({...valid, N: n});
for (const delta of [-1, 0, 1]) {
  kdf({...valid, r: r + delta});
  kdf({...valid, p: p + delta});
}
for (const units of [0, 15, 16, 17, 255, 256, 257]) {
  for (const char of ['a', 'é', '한']) kdf({...valid, salt: char.repeat(units)});
  kdf({...valid, salt: '😀'.repeat(Math.floor(units / 2)) + 'a'.repeat(units % 2)});
}
for (const width of [1, r]) {
  for (const k of [0, 1, minN, N, maxN, 2 ** 30]) memory(k, width);
  for (const boundary of [maxmem, SCRYPT_MAXMEM_CAP]) {
    for (const delta of [-1, 0, 1]) memory(boundary / (256 * width) + delta, width);
  }
}
for (const length of [0, 11, 12, 13, 15, 16, 17, 26, 27, 28, 29, 30, 2 ** 32, Number.MAX_SAFE_INTEGER]) {
  for (const event of [0, 1, 2]) layout(length, event);
}
for (const limit of [1, 4096, SYNC_MAX_ITEM_BYTES]) {
  for (const delta of [-1, 0, 1]) {
    layout(29, 0, limit + delta, limit === SYNC_MAX_ITEM_BYTES ? undefined : limit);
  }
}
for (const value of ['', 'x', '한', '|:\0\n', 'e\u0301', '😀']) {
  vault(value);
  aad(value, 'manifest', 'end');
  aad('start', value, 'end');
  aad('start', 'blob', value);
  item(value, '');
  item('', value);
}

// One ordered trace interleaves all builders with accepted and rejected calls.
for (let i = 0; i < 64; i++) {
  const left = (i + '|한').repeat(512);
  const right = ('😀:' + i).repeat(700);
  vault(left);
  aad(left, 'item', right);
  item(right, left);
  kdf({...valid, salt: '😀'.repeat(i % 2 === 0 ? 128 : 129)});
  layout(27 + i % 3, Math.floor(i / 3) % 3);
  aad(right, 'blob', left);
}

let state = Number(seed) >>> 0;
function random(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
for (let i = 0; i < Number(randomCount); i++) {
  kdf({...valid, N: (2 ** (minLogN + random(maxLogN - minLogN + 1))) + random(3) - 1,
    salt: ['a', '한', '😀'][random(3)].repeat(random(270))});
  memory(random(4_000_000), 1 + random(r));
  layout(random(65536), random(3));
}

writeFileSync(wirePath, rows.join('\n') + '\n');
console.log(Object.entries(counts).map(([tag, count]) => tag + '=' + count).join(' '),
  'total=' + rows.length, 'seed=' + seed);
