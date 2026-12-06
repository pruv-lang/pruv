import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync, writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {join, posix} from 'node:path';

const [source, wirePath, seed = '2026', randomCount = '2000'] = process.argv.slice(2);
// Lair 417befa1. Each hash pins one original source line.
const sections = {
  "src/desktop/lair-command-door.ts": [
    [
      34,
      [
        "e62ffa0b5f506c4eb1deaefb3e9ee0ffb38f386c74eb320f7be03341cced3488"
      ]
    ],
    [
      111,
      [
        "6eb9c62ebaea2ae06090491a870307ac17cf5200239914a18e06e018d4bea8ea",
        "457c623135d33be1f323b35d276e9df13426b23e372f207f7407fd9ef1ecc10d",
        "2369f787893af709c29229865408700ddcf6aa5eb1276c9de8095c8bb31b0990",
        "28ace83f5cbb3e20b7d2cc5f69d05e43b2a80d78bf97afe72e8071171aeea5fb",
        "4b3769600979cf4cbe35d08a3bfd7e5f504f2e1182777c199575977318429f24",
        "52a6ff78d5b7a902958d9cc743251d72e18136450ffac475f67923b3fae27192",
        "592ce6e51e5c2d61ed3470a6478924373aa73230debe6e118ccc4133869afb1f",
        "34bf8e0c47240b9a355ee8efea42a1ce613dc37d752987211690cb0be7fc4dcb",
        "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2"
      ]
    ],
    [
      155,
      [
        "1bebc7ae975cf4995f1e8138d114d6c5bc66537a7d85b83b5f4ca3d166f1903a",
        "04b01cb6752fc2e871b6b08b1556cdf9f4a58a6b4eab20540c32456fe6b1e83a",
        "6e74cb3990d610195b1d33f070c36c2d90dce15196b9c5d9e62c2fbff432d408",
        "54f1c87963a0a9555e8ab63a89258b82f82d1b3ff2a5c14e1f019be788d85c83",
        "aa679b5e57ca34c34f75b2f81b3416e88508844542b2136dfdd7141c4ef8cbd6",
        "8d64a30d9de151b649006a1d9871037ac5649ab6162ea5d7fd77c54fed07b155",
        "e0d258a3c044a4b10a45438c2ef1fec642af7ed6d679235cf62990ad77ecddf5",
        "e2702fe59d100e18883d61a2161f83a1de81fec3b115c434b24d8d54f2f9dd20",
        "1e2c0001951de329a47741aa0d6e30bf85b0da236ca85833f5817c72af779ea9",
        "533a9f1155720e5ec0eeca021f8c261af4cac8d334f12b856f2c8f3941a2c611",
        "129eb65ee19ecc276c60ee7831aabe7cda30fca1bb362e78de499db69c594843",
        "8d64a30d9de151b649006a1d9871037ac5649ab6162ea5d7fd77c54fed07b155",
        "d10804db82c2797e8b0d9ea8d3bd9a0f763dc262f87c19e1aa38b66378a875ae",
        "b4986b1fa1bad1b34e95eeb1665d8cdc636d88b51e9b22518fcabe0b26678926",
        "533a9f1155720e5ec0eeca021f8c261af4cac8d334f12b856f2c8f3941a2c611",
        "079ac6b8d68f1016568dc3e33caa9878c7e0b2850a036a09362dffc1c4cc1e3c",
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        "ce82eba8b4c0e21d4163f03d6b93ec0695060830c87b3ad5ca1c4862470a00ce",
        "bd1d18e9397d003a42fea49b9442c31ea07c4323bfdb251fb3d2eda46a5389ae",
        "d310a32084e6e7d78fff921942a57bf560610b350b0f9cdfd457d2e4304135b5"
      ]
    ],
    [
      221,
      [
        "11facfdb0511e3cb7f0aa1021127c2062a2ec4822fcea6fd8082254e5dab846f",
        "5eff46d6f5bd6f2e9036761ed85658abf14c7729a70ebbe480b8c6cc34d6ee06",
        "d0c49f14c089d0cb2a0dd859df41ee7c589807028531d025f285ab8ff9146a10",
        "5adfa5c42cf1a15dcd069bb77298a4d7446dac7edc0e742dc90e9b13630e895e",
        "1a976fbd0365823e5e0efeef3a4188f7156360bef47e86b7b139f66f660d08c9",
        "d03688435ad0c6f44267461b4c9dd385b95c19d14fd9ee8cecf100e43ddf4999",
        "69812bd293ab599613a4ce5b22cc7e1d2ac7d4f827faa5529025f8bddd60d664",
        "202014d69d8514a7f54c10df64a5c5b8dc31906037c50f97bb2f8ee78b12b20b",
        "3e0efe5d9915b333a8d2e84d65a0e6e72bc7045345c037be6cf6757022290004",
        "41bd943ab31846cc8006ee08817ba6db60a208f6a40b26b359d40292651619c9",
        "457ed2508d5f6aa788fddc53bb2df085b5e33b8fd96effa4484af2ee407db58e",
        "f4b790997ce49302c56a825b2a03fe385bee0d1ec00a9741fc1bf26583d571f8",
        "043eb18569f1297bf3ee990d0c5fc7cdbf0d0314fc2e0541413c179a08d26320",
        "1e7a22cdfb4a10adb763eab6cfebfb9ad904f62f38e13612e735154b5c257cf4",
        "8ec662eecde90978c5c458f77ec318f0cee6088864afc8c34b539168a725fed8",
        "f13e37fa72f4cf43f8fa17c1dfb222ef2073984336b07c3a7c9a60f7d72c4efd",
        "d31bbb62191dff9dba0ba565e5d23e8f23f0cf52e91b8d57c0e884724a1c97c3",
        "3d5d0fed4cc336d3366476666c3c524bf8136f45088dda7dd036b49dedfae8d3",
        "9b18a631ebc1f34bc6ab6684571560ab5a9c96e66853e6a911bc840f1f40eeeb",
        "4a3b992d41d1d0bfffc96e874ce6c1e4a32ed3c7dc642f63f527accce6bd9946",
        "eccf4bc501cea7f0cdd69aea9adeb2adeca21fd47555e4456875f7408d8c8849",
        "abae6c65b18717c2cf2c6b166b619d4d644d356a19f3d1454d5a4856437b9c4e",
        "28d86778615f6af47bb1bc4f40face756749768e5111f114cfa234a5060c25af",
        "737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20",
        "8f1f0fc5206e60231d3f9a9265a7b12256c7c5326e312e257a8601e528b02a43",
        "18dda3e9b5e3028468799127d199b79347fb98268cdf2309a7daf2887d724a88",
        "c9b831943f40bdab7b13a9a467253a2f1c7d27cccf2622a2a4eec333390840a8",
        "cb889c45ba264c1ec25fa0c404ea750dc39951146d15bd6507733af21a556801",
        "1c96f01424dfbc3bb8c8ebea6c366adaa5b23235743ca84d67bcaa8ca15a59db",
        "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2"
      ]
    ],
    [
      266,
      [
        "5f9adc12a0410564edc97d7efeadcca53365886b2ba612c282ba3a69e2ca93dc",
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        "a0357588961ecb8580ab72d51b8779e9f880ecf88206efc928418f8d9b5d8fde",
        "23e913ec5dc75c8008746225765c8a1d45bcc9e3a7ccf6427fd3ca677bbd8c97",
        "bdb66c26cb3fbc7130d3663af04c2f940cb9294e30ed44485b9233603604db5e",
        "5e6768ea4d1a888ae7e17f10b5d7c9d85b60b2c30ebee2af0bf7fa4cb9203494",
        "41cb4f3fef3f42144f488a0613ec69230f173edc4e03c51291196a9cf0e04b98",
        "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2",
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        "09a2b7b9e17edc9a52d8184ae242268c2b56af12b19ac5f47b678049302f24a6",
        "86dd983fe6d21d861fe036d3bd84452720bd172e406f8596925e9613d547c0d2",
        "335f61b0846a0353fc0f59037028195b90581bc48c63506d94dd510b81296d54",
        "98ad24945f4aa25f068d25ed24b0209b6acc633ee69721a652838e74dafa1e4c",
        "503ff05035041dc433cdbfe1fe288f423826f0889c2e9bad18f73db3cfafafbd",
        "186fc9b61452b47c47aa7800454d38c8f8190812240f95a5ab88dd645b1739ab",
        "737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20",
        "c99e7abc7f733a68c91f1da560a6ebe202092bf30ee75ba856f9dbe415b8135d",
        "0a9f70aef3ab5f9deb61ce3b95c9df5e5bc7bec0e1c1b8d6d8694c44b25279a8",
        "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2",
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        "4f0fc0f5893254a271551b0ed9e277ccdaf5e761933dd6be4db16dd136836ab0",
        "e9d5321df59cc33f5c3c544e7d17439b93ced79e618369522307e41202e26d97",
        "72b90a398bf45800e627c26682d388cbc6b65d898e4ac038f78c2e0e347fddfe",
        "b23fede1bc3a33f8010a98776134d54447410982de173164d3cf157cb99d2df2",
        "9e4ed1b6f8ead85e07c617b3d6f98970c977a4d8c36ae7f402d6edf23b149687",
        "92c2dc7f20eb32cba84285eecb2cfc8f8f95ab223a7c55d06f5a5878403c879c",
        "106ebd9d0ddfa71e1b96224b855ac04379c30bc31af9f4f2e8e8bec6b2d45ad1",
        "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2"
      ]
    ]
  ],
  "src/logic/lair-link.ts": [
    [
      39,
      [
        "a14df319edabb7b129eb680cd72d48d4c6aba7ca16f2db01a8f791ac36e06427",
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        "1f20bc9d395acb78b0eae31ec77d84430a831cd442f5e9032ac348538b9d04a6",
        "03a0474eb96d618bda4b6fc2123077b5f7a55c19f17209cee2fd700b25d2c789",
        "b99e7feed2ef97349c640e2d4f86bc24153e0221d7c4f420bc8e0238ac9fa139",
        "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2"
      ]
    ]
  ]
};
const selected = Object.entries(sections).map(([path, cuts]) => {
  const lines = readFileSync(join(source, path), 'utf8').split(/\r?\n/);
  return cuts.map(([first, hashes]) => hashes.map((hash, i) => {
    const line = lines[first + i - 1];
    assert.equal(createHash('sha256').update(line).digest('hex'), hash, path + ':' + (first + i));
    return line;
  }).join('\n')).join('\n');
}).join('\n');

// src/shared/cli-door.ts:29 at the same commit.
const CLI_SESSION_ID_PATTERN = /^[A-Za-z0-9._-]{1,128}$/;
class Refusal extends Error {}
class DoorDeclined extends Error {}
const makeApi = platform => Function('CLI_SESSION_ID_PATTERN', 'process', 'join', 'tmpdir', 'linuxRuntimeDirectory',
  'assertPrivateDirectory', 'Refusal', 'DoorDeclined', 'parseLairLink', 'ENGINE_IDS',
  stripTypeScriptTypes(selected).replace(/^export /gm, '') + '\nreturn {judgeAclReport, ACL_MODIFY_MASK, ACL_UNSAFE_MASK,' +
  ' ACL_REASON, optionalText, sessionIdOf, lineOf, chooseSocketPath};')(
  CLI_SESSION_ID_PATTERN, {platform}, posix.join,
  () => outside, () => outside, () => {}, Refusal, DoorDeclined,
  () => linkOk ? {ok: true, action: {kind: 'open-session', sessionId: 'host-id'}} : {ok: false}, []);

let outside = '/out';
let linkOk = false;
const api = makeApi('darwin');
const linux = makeApi('linux');

const counts = {};
const rows = [];
const hex = value => Buffer.from(value).toString('hex') || '-';
function add(kind, fields, expected) {
  counts[kind] = (counts[kind] ?? 0) + 1;
  rows.push([kind, ...fields, expected].join(' '));
}
const verdicts = ['ok', 'unsafe', 'unknown', 'reparse'];
assert.deepEqual(api.ACL_REASON,
  {ok: null, unsafe: 'acl-unsafe', unknown: 'acl-unknown', reparse: 'reparse', failed: 'acl-failed'});
function acl(value, mask) {
  const code = verdicts.indexOf(api.judgeAclReport(value, mask));
  assert.ok(code >= 0);
  add('acl', [hex(value), mask], code);
}
function optional(value, max) {
  let code;
  try {
    const result = api.optionalText(value, max);
    if (result !== undefined) assert.equal(result, value);
    code = result === undefined ? 0 : 1;
  } catch (error) {
    if (!(error instanceof Refusal) || error.message !== 'bad-request') throw error;
    code = 2;
  }
  add('optional', [value == null ? 0 : typeof value === 'string' ? 1 : 2,
    typeof value === 'string' ? value.length : 0, max], code);
}
function session(value, open) {
  linkOk = !!open;
  let accepted = false;
  try {
    assert.equal(api.sessionIdOf(value), value.startsWith('lair://') ? 'host-id' : value);
    accepted = true;
  } catch (error) {
    if (!(error instanceof Refusal) || error.message !== 'bad-request') throw error;
  }
  const isText = typeof value === 'string';
  const raw = isText ? value : '';
  add('session', [Number(isText), hex(raw), open], Number(accepted));
  if (isText && !raw.startsWith('lair://')) add('plain', [hex(raw)], Number(accepted));
}
function line(text, id, field) {
  const row = api.lineOf({id, [field]: text, updatedAt: 42});
  const isText = typeof id === 'string';
  add('line_id', [Number(isText), hex(isText ? id : '')], Number(row !== null));
  const result = api.lineOf({id: 'valid', [field]: text, updatedAt: 42});
  assert.equal(result.updatedAt, '42');
  assert.equal(result.id, 'valid');
  add('line', [hex(text)], hex(result[field]));
}
function socket(os, inside, base, name) {
  outside = base;
  const a = posix.join(inside, name);
  const b = posix.join(base, name);
  let code;
  try {
    const result = (os === 'darwin' ? api : linux).chooseSocketPath(inside, name);
    assert.ok(result === a || result === b);
    code = result === a ? 0 : 1;
  } catch (error) {
    if (!(error instanceof DoorDeclined) || error.message !== 'socket-path') throw error;
    code = 2;
  }
  add('socket', [Buffer.byteLength(a), Buffer.byteLength(b), os === 'darwin' ? 103 : 107], code);
}

const user = 'S-1-5-21';
const other = 'S-1-5-99';
const prelude = 'USER ' + user + '\nOWNER ' + user + '\n';
const masks = [api.ACL_MODIFY_MASK, api.ACL_UNSAFE_MASK, 0, 0x80000000, 4294967296, -1];
const rights = ['0', '1', '2', '12abc', '-1', '+2', 'abc', '-', '0x20', '4294967296',
  '4294967298', '-4294967294', '2147483648', '-2147483648', '9007199254740991', '\t+2', ''];
for (const mask of masks) {
  for (const value of rights) acl(prelude + 'ACE ' + other + ' Allow ' + value + ' 0\nEND', mask);
  for (const suffix of ['', '\nEND', '\nEND\nREPARSE extra']) {
    acl(prelude + 'ACE ' + other + ' Allow 2 0\nACE ? Allow bad 0' + suffix, mask);
    acl('OWNER ' + user + '\nACE ' + other + ' Allow 2 0' + suffix, mask);
  }
  acl(prelude + 'ACE S-1-3-0 Allow 2 1 ignored\r\nEND', mask);
  acl(prelude + 'END', mask);
  acl('', mask);
}

for (const value of [null, undefined, 1, false, {}, '', ' ', 'é', '😀', 'x'.repeat(501)]) {
  for (const max of [0, 1, 2, 500, 501]) optional(value, max);
}
for (const value of [null, 1, '', 'A', 'a-._0', 'a b', 'A\n', 'A\r', '한', 'a'.repeat(128),
  'a'.repeat(129), 'lair://', 'lair://open/session', 'LAIR://open/session']) {
  for (const ok of [0, 1]) session(value, ok);
}
const fields = ['title', 'folder', 'engine', 'model', 'status'];
for (const field of fields) {
  for (const length of [0, 1, 498, 499, 500, 501, 502]) {
    line('x'.repeat(length) + '\u0000' + '\u202e' + 'é', field, field);
    line('😀'.repeat(length), '', field);
  }
}
for (const os of ['darwin', 'linux']) {
  const limit = os === 'darwin' ? 103 : 107;
  for (const a of [-1, 0, 1]) for (const b of [-1, 0, 1]) {
    socket(os, '/i' + 'x'.repeat(limit - 4 + a), '/o' + 'x'.repeat(limit - 4 + b), 's');
  }
}

// Node-only assertions for the documented domain differences.
assert.equal(api.judgeAclReport('\u00a0' + prelude + 'ACE ? Deny\nEND', -1), 'ok');
assert.equal(api.judgeAclReport(prelude + 'ACE ' + other + ' Allow 9007199254740993 0\nEND', 1), 'ok');
assert.equal(api.lineOf({id: 'x', title: 'a'.repeat(499) + '😀'}).title.charCodeAt(499), 0xd83d);
assert.equal(api.lineOf({id: 'x', title: '\ud800'}).title.charCodeAt(0), 0xd800);
assert.equal(api.lineOf({id: []}), null);
assert.equal(api.lineOf({id: 'x', title: 42, updatedAt: false}).title, '');
assert.equal(api.lineOf({id: 'x', updatedAt: '\u202e'}).updatedAt, '\u202e');

let state = BigInt.asUintN(32, BigInt(seed));
function rng(limit) {
  state = (1664525n * state + 1013904223n) & 0xffffffffn;
  return Number(state >> 8n) % limit;
}
const pick = array => array[rng(array.length)];
const sids = [user, other, 'S-1-3-0', 'S-1-5-18', 'S-1-5-32-544', 'S-1-5', 'S-1-٥-1', '?', ''];
const atoms = ['a', 'Z', '3', '-', '.', '_', 'é', '😀', ' ', '\t', '\n', '\0', '\u009f', '\u2067'];
for (let i = 0; i < Number(randomCount); i++) {
  const sep = pick(['\r\n', '\n']);
  const report = ['USER ' + pick(sids), 'OWNER ' + pick(sids)];
  for (let j = rng(9); j > 0; j--) {
    const ace = ['ACE', pick(sids), pick(['Allow', 'Allow', 'Deny', '', 'allow']),
      pick(rights), pick(['1', '0', '1 extra', ''])];
    report.push(pick([' ', '', '\t']) + ace.join(pick([' ', ' ', '  '])) + pick(['', '\t']));
  }
  if (rng(4)) report.push('END');
  if (!rng(8)) report.splice(rng(report.length), 0, 'REPARSE');
  if (!rng(8)) report.splice(rng(report.length), 0, 'USER ' + pick(sids));
  acl(report.join(sep), pick(masks));

  const mixed = Array.from({length: rng(18)}, () => pick(atoms)).join('');
  optional(pick([null, false, 123, '', mixed, mixed.repeat(40)]), rng(600));
  const id = pick([mixed, 'a'.repeat(rng(134)), 'a-._0', '0']);
  session(id, rng(2));
  session(pick(['lair://' + id, null, 42]), rng(2));
  // End with ASCII or BMP text so a UTF-16 cut cannot split a surrogate pair.
  const title = mixed + pick(['x', 'é', '한']).repeat(rng(525));
  line(title, pick(['', null, mixed]), pick(fields));
  const os = pick(['darwin', 'linux']);
  socket(os, '/i' + 'é'.repeat(rng(60)), '/o' + 'x'.repeat(rng(120)), 's');
}

writeFileSync(wirePath, rows.join('\n') + '\n');
console.log('Node ' + rows.length + ' cases (seed ' + seed + ', random ' + randomCount + ') ' +
  JSON.stringify(counts) + '; 7 Node-only assertions');
