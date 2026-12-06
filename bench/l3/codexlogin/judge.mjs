import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync, writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {join} from 'node:path';

const [sourceCopy, wirePath, seed, randomCount] = process.argv.slice(2);
const path = join(sourceCopy, 'src/backend/codex-login.ts');
const lines = readFileSync(path, 'utf8').split('\n');
const pins = [
  [30, [
    '091e500a32416e61981e658d45f4ccdf2c999f667ab62aaa5c7d7955a98a1f2a',
    '1e7eb8f8441149deced159efec36ad808ff1576b999c0c81baf0495b9b05637c',
  ]],
  [34, [
    '8f5aedb2fdbe5da77f16fa2ed6d943bbefd336f11c66d536ba1aa1f003fe2c76',
    '9927619f023c85dd124498bb5983ce4af72192e7bf4ddad6f546187adc19030c',
    'd82a677b70627bfaa0603a0a0cafceb7117e56a6b0087a08411e9aa61e28a558',
    'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
    'fe659e8693251403ee4616a1520638c66f0f1612025eb9b3fe180e6f30b555c2',
    'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
    '73abd594578db9cc2a9cd2b06ac9c8e48ad62fd6b3ed44e1ade629df9df62208',
    'afe017654d06a88f3c25705bbe97e3af353299df094a20c9fbcce9ce63f313f7',
    'ce4b605164e0fe1bb30684a9fdb9ac53365fed8f493b1b8939985cb625460f98',
    'd1dfda42a0f7ed0d979756d0433321bbef7225ad56b582c5a7eb3422dceaf95e',
    'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
  ]],
  [47, [
    '1e669555fdf98814ced279417e4e372b01104e63abcab006cf54d7324a435904',
    'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
    'e3da8075b52531746151eb6db893c6116b5edfa167510806acc6257c95ec714a',
    '62855c931f1abc73baadccc595123b1cbbe5615a38d130058a95313e0e62b8e4',
    '58222e3c0e408611a957b436a7d834bc3c010f3c703043b13a26a66080872303',
    '40fe050e41d96d00803a4e9bb32cf9c8f8d669b7bad3602a6cae6cb21a8fbce5',
    'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
    'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
    'cea3845770be99167e9452f470d1e33c110d7065bc7283fdaf2819b4023e5173',
    'aaf6b18e836b38e72817c8867b44ae32be41c007a01f1100c1cc7676438ef348',
    'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
  ]],
  [59, [
    'f1e4dc9ace52dac15417c88614770769ce52cfea32923e472af5b8a69e6c53b2',
    'b9ca77f1eddd2617787a5a9e2bc475d256c089fcc547a930d5d8dc726d9afbb6',
    'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
  ]],
  [239, [
    '0aee542008e2dd63b09243378c68ad06c28648f86f5024681d4929af81a0b715',
    '373088414f85ee54780191055ca3fca837def883c08aa093d7dcd0ef00ce0dbd',
    '58bccde4e563564275fdbc3dd47af228a95edc4df1408fb0fdac64780b0ac91a',
    'dee2eec166b125fb453df575cfb4f12fd302f7262b1d99b5c2a798248c611c19',
    '89a53a6cf150add59f0ffb36fa7e37be5594e7cc23be1dd5085827bd59ab826a',
    '737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20',
    '0980214499f22036a97ab04dbcf37a2fab5c35b52ce6a53e406fba0dabad05be',
    '464e71defb563f26c92cfb59e17843d79a5fc2a6c83761c903cfd16ec529264b',
    '6154486903994ab3597ab42a9e6117ba3867384be528f13a6f0d109a6f985b2b',
    'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
    'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
    'f78ffb1e563649127eb419d53837148c711f5d9a1aef42e69b2c0ce3a2eabbed',
    '1b5f5c59d8231b4f57fe56a0feeeedea848f7f5cc61d1bce99e0371b56d3992b',
    '1d9707c87ea9b76252b792ba51ea5df30f94e5d630e817ae857a529787473bec',
    'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
  ]],
  [260, [
    '347b9f8bf32024f95db9d2a6bcd71b7b90e24333d8f7008a9ca598f4f1687510',
    'd90a8cba58ee254d6ba457a0636295bae38cde7699eca411720b4161e109427a',
    'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
  ]],
  [306, [
    'ce1f8ca567d621f128d54549a3e09b0e902a47ce9ff27677d0cd7c6b43c3c00c',
    '2b1b741dddf62cfab14a2ff71f18b920193f06e396561026548228a186b3a12e',
    'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
    'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
    '2d1b69e083401ad22589bf34f82ef828446bc36bbb4ea98bd9180a9e9d13c5f2',
    'b5a16c9dfcb41055dc5741c584ac344ad4a3c4236170276b2d64bb42224cc58c',
    '6f37113717e9a32a0709b50f59edfa0884a6b1f0f1ab8fa5c060282f9912a427',
    'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
    'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
    'db6889482c3f192119e5e2f52af2a364e0532d8a08bbc4eeeed7e0cf9451e30b',
    '51507ac61b791cce81731849fd2728f66ef9ad838adf7b4814412ad15af9e894',
    'b1b9b076e5454fc77fff86057c3fd4fc934ce6d0529b46add22d251164dc3a33',
    'a83680cd4a7d6ab58333d3ef2bbaa5f719b887220a3178ec5fc3344c9be0b280',
    'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
  ]],
];
const source = pins.flatMap(([start, hashes]) => hashes.map((hash, offset) => {
  const line = lines[start + offset - 1];
  assert.notEqual(line, undefined);
  assert.equal(createHash('sha256').update(line).digest('hex'), hash, path + ':' + (start + offset));
  return line;
})).join('\n');

const host = {blocked: '', wire: undefined};
const marker = 'Codex 계정 프로세스 정리를 확인하지 못했어. 앱을 다시 시작한 뒤 다시 해 줘.';
const api = new Function('host', 'CODEX_CLEANUP_UNKNOWN_MESSAGE', stripTypeScriptTypes(source) + '\n' + String.raw`
  const codexAccountCleanupBlocked = () => host.blocked;
  const codexAccountCleanupBlockedWire = () => host.wire;
  const codexManagedStoreBlocked = value => value;
  const wire = key => ({key});
  class WireError extends Error {
    constructor(i18n, message) { super(message); this.i18n = i18n; }
  }
  const wireReason = error => ({reason: error.i18n.key, reasonEn: error.i18n.key});
  const CODEX_MANAGED_STORE_MESSAGE = 'managed';
  const CODEX_UNSUPPORTED_LOGIN_MESSAGE = 'unsupported';
  return {scrub, redact, policyError, beginAttempt, attemptCurrent, loginAttempts,
    loggedIn, isAccountCleanupError, prioritizeAccountError, serverNote,
    serverNoteWire, serverNoteReasons, throwIfLoginProbeCancelled};
`);
const oracle = api(host, marker);


const rows = [];
const counts = {};
function row(tag, ...fields) {
  counts[tag] = (counts[tag] ?? 0) + 1;
  rows.push([tag, ...fields].join(' '));
}
const hex = text => 'x' + Buffer.from(text).toString('hex');
const url = 'https://auth.openai.com/';
let splitSurrogate = 0;
function strings(text, code) {
  row('S', hex(text), hex(code ?? ''), hex(oracle.scrub(text, code)));
  let expected = oracle.redact(text, code);
  if (/[\uD800-\uDBFF]$/.test(expected)) {
    assert.match(oracle.scrub(text, code).slice(300, 301), /^[\uDC00-\uDFFF]$/);
    splitSurrogate++;
    expected = expected.slice(0, -1);
  }
  row('R', hex(text), hex(code ?? ''), hex(expected));
}

for (const [text, code] of [
  ['', 'X'], ['plain', undefined], ['unchanged', ''], ['prefixCODEsuffix', 'CODE'],
  ['CODECODE', 'CODE'], ['aaaaa', 'aa'], ['codeCODE', 'CODE'], ['😀😀', '😀'],
  ['CODE' + url + 'path', 'CODE'], [url + 'CODE tail', 'CODE'],
  ['USER_CODE=ABC_9- UsEr_CoDe=x user_code= user_code=é user_code=xé', ''],
  ['user_code=ABC', 'ABC'], ['user_code=ABC', '=ABC'],
  ['HTTPS://AUTH.OPENAI.COM/PaTh https://Auth.OpenAI.com/x', ''],
  [url, ''], [url + ' ' + url + 'y', ''], ['http://auth.openai.com/path', ''],
  [url + '😀\0한', ''], ['CODE USER_CODE=x ' + url + 'path ', 'CODE'],
  [('prefixCODEsuffix CODECODE USER_CODE=A9_ ' + url + 'path 한😀\n').repeat(256), 'CODE'],
]) strings(text, code);

for (const cp of [9, 10, 11, 12, 13, 32, 0x85, 0xa0, 0x1680, 0x180e,
  ...Array.from({length: 11}, (_, i) => 0x2000 + i), 0x200b,
  0x2028, 0x2029, 0x202f, 0x205f, 0x3000, 0xfeff]) {
  const separator = String.fromCodePoint(cp);
  strings(url + 'path' + separator + 'tail ' + url + separator + 'empty', '');
}
for (const length of [297, 298, 299, 300, 301]) {
  for (const fill of ['a', 'é', '한']) {
    strings(fill.repeat(length) + '😀Z', '');
  }
  strings('a'.repeat(length) + 'CODE_CODE ' + url + 'path', 'CODE');
}
strings('😀'.repeat(149) + 'a😀Z', '');
strings('😀'.repeat(150) + 'é', '');
assert.ok(splitSurrogate >= 4);
strings('a'.repeat(1024 * 1024), '');

for (const managed of [false, true]) {
  for (const [tag, allowed] of [undefined, false, true].entries()) {
    const error = oracle.policyError({managedStore: managed, chatgptLoginAllowed: allowed});
    const code = [undefined, 'wireEngine.detail.codexManagedStore',
      'wireEngine.detail.codexUnsupportedLogin'].indexOf(error?.i18n?.key);
    assert.notEqual(code, -1);
    row('P', +managed, tag, code);
  }
}
for (const [tag, account] of [undefined, null, {kind: 'chatgpt'}, {kind: 'apiKey'}].entries()) {
  row('L', Math.min(tag, 2), +oracle.loggedIn({account}));
}

const id = 'fixture';
const max = Number.MAX_SAFE_INTEGER;
for (const previous of [0, 1, 7, max - 1]) {
  oracle.loginAttempts.clear();
  if (previous) oracle.loginAttempts.set(id, previous);
  row('B', previous, oracle.beginAttempt(id));
}
for (const previous of [0, 1, 7, max - 1, max]) {
  oracle.loginAttempts.clear();
  if (previous) oracle.loginAttempts.set(id, previous);
  for (const attempt of [1, 7, max - 1, max]) {
    row('A', previous, attempt, +oracle.attemptCurrent(id, attempt));
  }
}
for (const current of [false, true]) {
  oracle.loginAttempts.clear();
  if (current) oracle.loginAttempts.set(id, 1);
  for (const signal of [undefined, {aborted: false}, {aborted: true}]) {
    let cancelled = false;
    try {
      oracle.throwIfLoginProbeCancelled(signal, id, 1);
    } catch (error) {
      assert.equal(error.name, 'AbortError');
      cancelled = true;
    }
    row('X', +Boolean(signal?.aborted), +current, +cancelled);
  }
}

for (const blocked of [false, true]) {
  host.blocked = blocked ? 'blocked fixture' : '';
  for (const [message, needle] of [
    ['', marker], [marker, marker], ['prefix ' + marker + ' suffix', marker],
    [marker.slice(1), marker], ['AbC', 'abc'], ['한😀', '😀'],
    ['', ''], ['nonempty', ''],
  ]) {
    const cleanupOracle = needle === marker ? oracle : api(host, needle);
    const actual = cleanupOracle.isAccountCleanupError(new Error(message), id);
    assert.equal(actual || !blocked, true);
    row('C', +blocked, hex(message), hex(needle), blocked ? 2 : +actual);
  }
  for (const hasWire of [false, true]) {
    host.wire = hasWire ? {key: 'fixture.blocked'} : undefined;
    for (const message of ['ordinary error', marker]) {
      const original = new Error(message);
      const result = oracle.prioritizeAccountError(original, id);
      if (result !== original) assert.equal(result.message, host.blocked);
      if (result.i18n) assert.equal(result.i18n, host.wire);
      row('Q', +blocked, +hasWire, result === original ? 0 : result.i18n ? 2 : 1);
    }
  }
}

const noteKeys = ['serverConfirmed', 'serverFailed', 'serverUnknown']
  .map(suffix => 'wireEngine.logout.' + suffix);
const notes = ['서버 로그아웃은 확인됐어.', '서버 로그아웃은 실패했어.', '서버 로그아웃은 확인하지 못했어.'];
for (const [tag, state] of ['confirmed', 'failed', 'unknown'].entries()) {
  const selected = noteKeys.indexOf(oracle.serverNoteWire(state).key);
  assert.equal(oracle.serverNote(state), notes[selected]);
  assert.deepEqual(oracle.serverNoteReasons(state),
    {reason: noteKeys[selected], reasonEn: noteKeys[selected]});
  row('N', tag, selected);
}

let state = Number(seed) >>> 0;
function random(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
const tokens = ['CODE', 'C', '한', '😀', ' ', '\n', '\ufeff', 'user_code=x_7',
  'USER_CODE=', 'a-', url, 'HTTPS://AUTH.OPENAI.COM/x', 'é', '***', '\0'];
for (let i = 0; i < Number(randomCount); i++) {
  const code = ['', 'CODE', '한', '😀', '*', 'user_', 'https'][random(7)];
  const text = Array.from({length: random(64)}, () => tokens[random(tokens.length)]).join('');
  strings(text, code);
}

writeFileSync(wirePath, rows.join('\n') + '\n');
console.log(Object.entries(counts).map(([tag, n]) => tag + '=' + n).join(' '),
  'KD=' + splitSurrogate, 'seed=' + seed);
