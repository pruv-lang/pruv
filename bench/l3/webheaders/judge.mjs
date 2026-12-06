import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync, writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {join} from 'node:path';

const [source, wirePath, seed = '2026', randomCount = '2000'] = process.argv.slice(2);
const path = 'src/remote/web-auth.ts';
const lines = readFileSync(join(source, path), 'utf8').split(/\r?\n/);

// Lair 417befa1, one SHA-256 per selected source line.
const sections = [
  [22, [
    'ae864297b48ac6102d8661b94ffe1c9a5cf7898f6bdc596c67643c6f213da338',
    '59696a2abdb21d932e61da30c93d8b8d011b7f432bdcf74a2da3974696be13f6',
  ]],
  [145, [
    'e877d0c06acb99d900468bf092f09edbf4d4b378a1c106c18c5102efa6dfaf53',
    'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
    'ff5891d0f2ecc99b4125ec2490f8cf484eab9051e41b41dd3292b0ab108dfbfe',
    'b5b24283786f8187a58b0b2d4dc66835b4f034ae374c293b39fe9045963d28a0',
    'e27c6899dcd112e5d4cfbe08d78c3d2b38bbe9edc4b494105f0d55a79716801d',
    'e507a68a7570b3fd2b9a71e1b54580b9bd9d160eb232b4a81d3808dc440c5cb5',
    '737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20',
    'edc4c7c1e8b987f77e826e7796c7dcfedd578fb30f964066cff1a50a160d49dc',
    'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
    'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
    '3a76afa4d14b59e158e2bcbc1912285c8b2f253fc064bdd8d529ed15bf78c0a4',
    '207d8e7a7fae46411d85a69da4d9ce7fd1e0601343ca9fbf023108bf5a67501c',
    'e50732e4cfb2da4c30deb6930c966909b5b080661176613694629b0746d41340',
    '737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20',
    'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
    'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
    '7ee9f63dcb8e2031a9c936626b3bed9f78c2e911b33376ee1bdedd2dc6bc3daf',
    '4a5fd32877ffe6c5991c689e17be0e57897682ee45a1ca5ed62017d2aaf6b658',
    '941678323e2e3219a065d7400663e331b08c091a5fe3942d40f8f3bc6b766882',
    'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
    'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
    'c00a1b396d0a8816a72ad74cd976f7c6ebdb4fd9e41880aa6bf4fd25611bf48d',
    'b4f48bc98873169fe2913ee2257d504fa51fd7295fae70560363c94287761572',
    '01be50fec7665916f4b8288d3c3d690e30303c8b9d3bc9bfcd76fdfb2e25228d',
    '135db139c438ac3d07ba424c0b719518751b286a9ae222424da7bc9b52b986ec',
    '55ead4b8174060f59c95f0d1b05a68b2ce30d4ab671b18143eebcd082e5c924a',
    '8858989d876956ff76fed9ec0a8d1852b676cb71c2341e184128b036415c74a7',
    '28d86778615f6af47bb1bc4f40face756749768e5111f114cfa234a5060c25af',
    '927fa0ae3879b4607ea88ec5fbdfb7a03a77d52491a7418055e3cba286a43ee1',
    '737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20',
    'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
    'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
    '9a23bc16d23643a81efec9781728ef65c74020182f1cd48517726942a70a65b7',
    'b5b24283786f8187a58b0b2d4dc66835b4f034ae374c293b39fe9045963d28a0',
    '0e25236c98d26268eae1378ab848eb6de083468e03643f32d6c23b5d4277f9fa',
    'e27c6899dcd112e5d4cfbe08d78c3d2b38bbe9edc4b494105f0d55a79716801d',
    '79bc0a16f5ed6bc0db0f672b99cb0007fefc879112a6e85431622b843806b8fb',
    '3cfe90f3af936f730fc84a93f4e4562f607afea6ee8311520f539e917eb26242',
    '5c2eb0c55c1b846ffd0121c5eb4c0cf67c839897894d9c9c338024627209d474',
    '737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20',
    '5cb5be9093d7e18b304172cd8dda6d0991f0dbc17a04afb060a883f0377c8cf6',
    'ed65044da0011588a523934c4d18b4c35795a2a0db9530fb43e519d9f065342f',
    '238e16428597d3524aaec2bc3ac7b612229b32a5c953e65e3c8d4b29f748eb2c',
    'b2c74ca95b80dde73945d90b16103c0207e2c98f3eacc575da276ca1dc482a6e',
    'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
    'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
    '1907c2dd3e64ce0bcc521fbfcc8b513e175fa2de416d670913bc746161e5e5b7',
    'd6a15bfa72861c670ff54fc1c1aab63200ea2a4046c09ea912431ba2a948ebba',
    '62488192d22efe0db863bf190a312309b2dbdd937b28046fd2c5d2bc4c12feb2',
    'ae29c6f067d3280da307938ea7bf686e6d17e8b9e4e49deca622f6bb4caa4f23',
    'e27c6899dcd112e5d4cfbe08d78c3d2b38bbe9edc4b494105f0d55a79716801d',
    '79bc0a16f5ed6bc0db0f672b99cb0007fefc879112a6e85431622b843806b8fb',
    'c1b557cc790084eb6918c18511cbf55bb1f54f0ac8786eabcff144fbc18f84ae',
    'f935d085151e5d3a32f04af6c802147b4867c534c1660f992d6504c850b1a883',
    '737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20',
    '5ea54e78717c1092039cfb4d1e5c76dac759e9fab92a14b34a714bbe78581e71',
    'e1b0c6a692608aee055521016a40b10fcb4fb9e4121cd766efdd8cf5929ad90c',
    '1f7ccc73abba4fb29e4400d94ec5ddc98b4a50b1814ba3d883fb4702a06557fd',
    'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
    'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
    'db07729def69930ef532b80201c690bd18422664ae223c2be9066bf406880d10',
    '5df914c2d6ca89977a2b14c9414938ef69db55309283da001d5104f8564ceb90',
    '48bb12b77662f5d3eaaf4f7e38d49df374d9dfcafda2b7e0d295a0b57dc4e20a',
    '576c4e26a029ec0854d16d626b9b6cc63ad86abf0b15d0d6b31afd423086ccb4',
    'dcd230cb86aad31745f3123dd39f24ef5875e085df638f5d8b2023e455f6ef5b',
    '738525671a864b1ff6b6a00570dd20aec07ca8bd384f3e3fe9fcae77f9c611be',
    '5eb3a825914a315eac64f5758fc4997420105bffbdc7b6d403fb6e6459bd4347',
    'fa14332275b214ce870cc67828317354f9770c9e40cc33958d231663584229f4',
    'be92034d9cb21f2b65a127951f8ab5285b4bf6307bcb481ccfe8facd7b2dc3be',
    '7ffa93a934758b5bed027a62e8dcb8176365a0afb86f0727299f9b1ed0750451',
    '05dcbe5c1e75f8cd321ed7f1250c30fda46132f0db3ecd528e4eb6d3e123da44',
    '737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20',
    '09b83320240f3b4d1966c2295f467fc5bd4087fdfb41c6bba458f34d3c059459',
    'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
  ]],
  [227, [
    '55a1d22f94ed8b71b67d2f9b77f93e265166838615cfa730fb34f6c1acf03544',
    '25c0ce30de8a8519e1e0b5d820ebd51d476dc2dc708a76d44b64a187670c8cc8',
    '92321147850ab9ef25932714b81960800bd14da230f683d289ba30b12f7d3bfb',
    '6b825b9ded5cb0187e41832926f652ea7af3ff99c01fada6a30a5468dc322d67',
    'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
    'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
    'a0c4b618920a9fd33ebcb84bca8089272a532f05f59637f42fc19e6fcf142e1e',
    '1a00790b687f5b1c42c1a28f59548c112f96e16eef70123963177862a4cad4c0',
    '6e211a1d9e5d78b36ea785f0df4efccd46702df20184b7e31c6daa04d29c2b80',
    '938e8cacc728b2a8474b1d9856c6fc3dbe3230742e65df3ed9cae0146e1bc918',
    'fecfcecefc6747a90b5cbb5fe833e1d59115e0c8a9ff4d6e1d16d045f7bff209',
    '390762058746e6f8e273266b7784d18bf06b851dde6bbff6ed8d58d620eb6ca7',
    'b278ee4feb36a46caf5c65152a232492a8ba7e3f8dba339c6bb79111a43a15ec',
    'fc99b0b7a9a63c5087863c25848780ad16926affac27fbc12edae29e64b3df49',
    'f3c37e29d6074e72db76efff56628617853badf5ec7623e7ab2a2e22681ac5e2',
    'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
  ]],
  [248, [
    '1c7d2c64b89406ca6e052e8d96e68472193cb6a4588e97ce09478d4b664b345a',
    'b7bb9e0723d4ca801d7c415eb60721610c24bdbcc7695b4a9e8af1fbc5f10eb4',
    '89c1aba229788a9080b7e07a9bd0a2182ce4be21e1a11152d3c450ede8a0a3f2',
    'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
    'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
    '957a741b9d1e4cd7e34c081b5ab16b572716bcf5ea3ec218cd45a4d55eb53646',
    '14253e9a521ab74569f9c40f69d9b5d3eacf95307746703a0159686bbfd739b5',
    'a6eff07a69d4fa5754822b577213922f28857f9989852b09dd0e79e5bb3ceed0',
    'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
  ]],
];
const selected = sections.map(([first, hashes]) => hashes.map((hash, i) => {
  const line = lines[first + i - 1];
  assert.equal(createHash('sha256').update(line).digest('hex'), hash, `${path}:${first + i}`);
  return line;
}).join('\n')).join('\n');

// Lair 417befa1, src/remote/shared.ts:516–525.
const constants = {
  WEB_DEVICE_COOKIE: '__Host-lair-device',
  WEB_PREP_COOKIE: '__Host-lair-web-prep',
  WEB_DEVICE_COOKIE_DEV: 'lair-device-dev',
  WEB_PREP_COOKIE_DEV: 'lair-web-prep-dev',
  WEB_DEVICE_COOKIE_SSH: 'lair-device-ssh',
  WEB_PREP_COOKIE_SSH: 'lair-web-prep-ssh',
  WEB_CSRF_HEADER: 'x-lair-web-csrf',
  WEB_PROTOCOL_HEADER: 'x-lair-web',
};
const api = Function('wire', ...Object.keys(constants), stripTypeScriptTypes(selected) + `
  return {POLLUTED_HEADERS, headerOne, rejectPollutedHeaders, rejectMalformedSecurityHeaders,
    websocketProtocols, parseCookies, cookiePolicy, setCookie, expiryFor, webExpired};
`)(x => x, ...Object.values(constants));

const names = [...api.POLLUTED_HEADERS];
const ladder = names.join('\n');
const bytes = text => Buffer.byteLength(text);
const hex = text => Buffer.from(text).toString('hex') || '-';
const rawText = pairs => pairs.map(([name, value]) => `${name}\n${value}\n`).join('');
const refuseWire = (_status, _kind, marker) => ({marker});
function refusal(check, request) {
  try {
    check(request, refuseWire);
    return '';
  } catch (error) {
    if (!Object.hasOwn(error, 'marker')) throw error;
    return error.marker;
  }
}
function verdict(check, request) {
  const marker = refusal(check, request);
  if (!marker) return 0;
  const base = marker === 'wireDoor.web.dupSecurityHeader' ? 0 : 1000;
  assert.equal(marker, base ? 'wireDoor.web.badSecurityHeader' : 'wireDoor.web.dupSecurityHeader');
  try {
    for (const [i, name] of names.entries()) {
      api.POLLUTED_HEADERS.splice(0, api.POLLUTED_HEADERS.length, name);
      if (refusal(check, request) === marker) return base + i + 1;
    }
  } finally {
    api.POLLUTED_HEADERS.splice(0, api.POLLUTED_HEADERS.length, ...names);
  }
  assert.fail('no name reproduces the oracle verdict');
}

const rows = [];
const counts = {};
function add(kind, fields, expected) {
  rows.push([kind, ...fields, Array.isArray(expected) ? expected.join(',') : expected].join(' '));
  counts[kind] = (counts[kind] || 0) + 1;
}
function matches(pairs, name) {
  const found = [];
  let offset = 0;
  for (const [key, value] of pairs) {
    offset += bytes(key) + 1;
    if (key.toLowerCase() === name.toLowerCase()) found.push([value, offset]);
    offset += bytes(value) + 1;
  }
  return found;
}
function trimmedOffset(value, offset) {
  return offset + bytes(value) - bytes(value.trimStart());
}
function headers(pairs, query) {
  const request = {rawHeaders: pairs.flat()};
  const raw = hex(rawText(pairs));
  add('dup', [raw, hex(ladder)], verdict(api.rejectPollutedHeaders, request));
  add('verdict', [raw, hex(ladder)], verdict(api.rejectMalformedSecurityHeaders, request));
  const one = api.headerOne(request, query);
  const found = matches(pairs, query);
  let result;
  if (one !== null) {
    assert.equal(found.length, 1);
    result = [0, trimmedOffset(...found[0]), bytes(one)];
  } else {
    result = [found.length === 0 ? 1 : found.length > 1 ? 2 : found[0][0].trim() ? 4 : 3, 0, 0];
  }
  add('one', [raw, hex(query)], result);

  const protocols = api.websocketProtocols(request);
  const ws = [protocols === null ? 1 : 0];
  if (protocols?.length) {
    const [[value, offset]] = matches(pairs, 'sec-websocket-protocol');
    let at = offset;
    const projected = [];
    for (const part of value.split(',')) {
      if (part.trim()) {
        projected.push(part.trim());
        ws.push(trimmedOffset(part, at), bytes(part.trim()));
      }
      at += bytes(part) + 1;
    }
    assert.deepEqual(projected, protocols);
  }
  add('ws', [raw], ws);
}
function cookies(text) {
  const out = api.parseCookies({headers: {cookie: text}});
  const spans = [out === null ? 1 : 0];
  if (out?.size) {
    let at = 0;
    const projected = [];
    for (const part of text.split(';')) {
      const eq = part.indexOf('=');
      const key = part.slice(0, eq);
      const value = part.slice(eq + 1);
      spans.push(trimmedOffset(key, at), bytes(key.trim()),
        trimmedOffset(value, at + bytes(key) + 1), bytes(value.trim()));
      projected.push([key.trim(), decodeURIComponent(value.trim())]);
      at += bytes(part) + 1;
    }
    assert.deepEqual(projected, [...out]);
  }
  add('cookies', [hex(text)], spans);
}
function decode(text) {
  let result;
  try { result = [0, ...Buffer.from(decodeURIComponent(text))]; }
  catch (error) {
    if (!(error instanceof URIError)) throw error;
    result = [1];
  }
  add('pct', [hex(text)], result);
}
function policy(ssh, development, packaged) {
  const result = api.cookiePolicy({ssh: !!ssh, development: !!development}, !!packaged);
  const code = [constants.WEB_DEVICE_COOKIE, constants.WEB_DEVICE_COOKIE_DEV,
    constants.WEB_DEVICE_COOKIE_SSH].indexOf(result.device);
  assert.ok(code >= 0);
  assert.equal(result.secure, code === 0);
  assert.equal(result.prep, [constants.WEB_PREP_COOKIE, constants.WEB_PREP_COOKIE_DEV,
    constants.WEB_PREP_COOKIE_SSH][code]);
  add('policy', [ssh, development, packaged], code);
}
function set(name, value, flag, age, clear, secure) {
  let captured;
  const response = {getHeader: () => undefined, setHeader: (key, values) => {
    assert.equal(key, 'set-cookie');
    assert.equal(values.length, 1);
    [captured] = values;
  }};
  api.setCookie(response, name, value, {clear: !!clear, maxAge: flag ? age : undefined}, !!secure);
  add('set', [hex(name), hex(value), flag, age, clear, secure], hex(captured));
}
function expiry(mode, now) {
  add('expiry', [mode], Date.parse(api.expiryFor(mode === 1 ? 'public' : 'remembered', now)) - now);
}
function expired(has, expires, now) {
  const webCredential = has ? {expiresAt: new Date(expires).toISOString()} : undefined;
  add('expired', [has, expires, now], Number(api.webExpired({webCredential}, now)));
}

for (const name of names) {
  for (const value of ['', ' \t\v\f', ' a ', 'é🦝 ', ' a, b ', ',,a,, b,']) {
    for (const count of [0, 1, 2]) {
      headers(Array.from({length: count}, (_, i) => [i ? name : name.toUpperCase(), value]), name);
    }
  }
}
headers([[names[0], ''], [names[7], 'ok'], [names[7], 'again']], names[0]);
headers([[names[7], 'a'], [names[7], 'b'], [names[0], 'c'], [names[0], 'd']], names[0]);
headers([[names[7], ''], [names[0], ',']], names[7]);
for (let n = 1; n <= 16; n++) {
  cookies(Array.from({length: n}, (_, i) => ` k${i} = ${'%C3%A9abc'.repeat(i)} `).join(';'));
}
for (const text of ['', ' ', ';', 'x', '=x', ' =x', 'a=', 'a=b=c', 'a=b;', 'a=b;;c=d',
  'a=b; a=c', 'a=b;A=c', 'é=%00', ' \r\nkey\v=\tvalue\f ', 'a=%', 'a=%A', 'a=%GG', 'a=%2f', 'a=+']) cookies(text);
for (const text of ['', ...Array.from({length: 128}, (_, i) => String.fromCharCode(i)),
  '%', '%A', '%g0', '%0G', '%00', '%25', '%2f', '%C3%A9', '🦝', '%F0%9F%A6%9D', '%20'.repeat(300)]) decode(text);
for (const a of [0, 1]) for (const b of [0, 1]) for (const c of [0, 1]) {
  policy(a, b, c);
  for (const age of [-3, 0, 1, 9_007_199_254_740_991]) {
    for (const value of ['', "Az09-_.!~*'() /+=é🦝", '🍪'.repeat(300)]) set('cookie', value, a, age, b, c);
  }
}
for (const mode of [-1, 0, 1, 2]) expiry(mode, 1000);
for (const has of [0, 1]) for (const delta of [-1, 0, 1]) expired(has, 1000 + delta, 1000);

// Node-only behavior at the host boundary.
assert.equal(api.headerOne({rawHeaders: ['x', '\u00a0ok\u2028']}, 'x'), 'ok');
assert.equal(api.headerOne({rawHeaders: ['\u212a', 'ok']}, 'k'), 'ok');
for (const text of ['%FF', '%C0%AF', '%ED%A0%80', '%F0%9F']) {
  assert.equal(api.parseCookies({headers: {cookie: `a=${text}`}}), null);
}

let state = BigInt.asUintN(32, BigInt(seed));
function rng(limit) {
  state = (1664525n * state + 1013904223n) & 0xffffffffn;
  return Number(state >> 8n) % limit;
}
const sample = items => items[rng(items.length)];
const values = ['', ' ', '\tx\f', 'a,b', ', ,', '🦝', 'alpha', ' x, éx, y '];
const encoded = ['', 'abc', '%7b', '%C3%A9', '✨', '+', '%00', '%25', '%GG'];
for (let i = 0; i < Number(randomCount); i++) {
  const pairs = Array.from({length: rng(13)}, () => {
    const name = sample([...names, 'ignored']);
    return [rng(2) ? name.toUpperCase() : name, sample(values)];
  });
  headers(pairs, sample([...names, 'ignored', 'absent']));
  cookies(Array.from({length: rng(10)}, () => ` k${rng(20)} = ${sample(encoded)} `).join(';'));
  decode(Array.from({length: rng(8)}, () => sample(encoded)).join(''));
  policy(rng(2), rng(2), rng(2));
  set(sample(['cookie', 'prep']), sample(values) + sample(encoded), rng(2), rng(100000) - 50000, rng(2), rng(2));
  expiry(rng(4) - 1, rng(1000000));
  const now = rng(1000000);
  expired(rng(2), now + rng(5) - 2, now);
}

writeFileSync(wirePath, rows.join('\n') + '\n');
console.log(`Node ${rows.length} cases (seed ${seed}, random ${randomCount}) ${JSON.stringify(counts)}; 6 Node-only assertions`);
