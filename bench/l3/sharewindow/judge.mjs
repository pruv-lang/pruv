import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync, writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {join} from 'node:path';
import {parseArgs} from 'node:util';

const {values, positionals} = parseArgs({
  args: process.argv.slice(2),
  options: {'lair-copy': {type: 'string'}, seed: {type: 'string', default: '2026'},
    random: {type: 'string', default: '5000'}},
  allowPositionals: true,
});
assert(values['lair-copy'] && positionals.length === 1,
  'usage: node judge.mjs --lair-copy DIR [--seed N] [--random N] WIRE');
const seed = Number(values.seed);
const randomCount = Number(values.random);
assert(Number.isSafeInteger(seed) && Number.isSafeInteger(randomCount) && randomCount >= 0);

// Lair 417befa1, SHA-256 of each source line without its newline.
const hashes = [
  'bd62d91c73cd55da8ba6173f8a499c08fb744fb832b3e8827658fa0f2ceccc7f',
  'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
  '7f449a6882ebbdbb8ac1ed06855297919028da418e442618d85def6d1eff5e48',
  '6c3bf1adc019dcf2df9930b86fe795309aeaf8555ef4d09d5e3a97d2ccc87b42',
  'a98c54dc558634ee079d5dd6eccf44c88d513452e889bde8a8294ca983b60416',
  'a4f54b00570fcbc0a319afd5ef3feff187ee3ee439dbaf53ad72bf7c86107454',
  '37356a48a29d51c3b4f4814b23e231a6a7063f2cca557944619e9107a43b93d6',
  '7f18cdbf6554ea6dd2e2c720ed169c458c7c309ea2a030fb191edccf609f4045',
  '5302c4e59c1eaf31bb9e1fb8e08bb9d3f35c0e3c5edfd2c14236f76aaf597869',
  'a4633384a0a01e97cd1776edf9f7f0a7878e014be8a51cd28ae419c2ec05f03f',
  '574eedcce151ca9925e3253c0ca73efbd3058d1c6837f53a069463636d6615d6',
  '4f078d4f32e7b08ae6f5d5b68336c2126e0c2c75291b8f532668ab1fc51f99f3',
  'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
  'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
  '7600c62397e428b320653ddb01d8142dc44cc930f2bf196fdaf9b7448efbb360',
  'e19600a74811bccf036e40c009a7917d263f4d774f3825f1d06035f0925f19fb',
  '948c54d54417f7f7c6bd7eb1d0584006440e175fc5f07a5f821ea59273e43eeb',
  '135b32b5633800a95efc8a45dbb3364e113f2459ff166fb2eb50edc4b7ec47f1',
  '3501cc4e4f74f53727666f97a9ecf1f4c0bb0301b212ebe38adfc615592f2fcf',
  '9c081005be4696c17341a414fce4540a008b02c2f00f5f18d5d56196fe39dbf4',
  '737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20',
  '2fd515f5bfda003030f995563c6e08ca614cb39b238d61fab66a0885887cbcc0',
  'cebecae1dac59ebc8263bbf6bea4c30f2abe351af6319f36cd50203bd41fb0a2',
  'ff3157143c220ea8f52bc4b7a06d404c7c30236c3405704b581c1af486c297cf',
  'f0f178a080adc0a869fc954cbf824cec7e63bc5d820eba1197b0bb77bff875fd',
  '2811cab0897e64e411dbf93ac8f8b7abcf74e58795190adebd12bbb1ed1d817b',
  '737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20',
  '90d398b54ba1c68f4df36f11c2ae5b0656f1bc9f4baed1a7777e4139fd9c2282',
  '6c0e05599128b301e6f8af57eed11ac90a0168d7321655fd0ae4165145e3945f',
  'c86f5c2b5227175db029a2673285f4f0387d8289b722f139e8ad511a61fe0979',
  'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
  '456d2f7a9ef4986ac8257f346c5dd6dfe0d58ce729911ef5029952372072a4dc',
  '5464f39f915122455a16edcb9eaa85edcf1233efea9ae718558fd7aed2172459',
  '74fd18d176d70ab4aee062ae91b9011cad0f8410f9e26a82057bf797a608e31c',
  'f50054f753c3a3e942249b62d826053e7e6bda1d73604cd205316f57960769e9',
  'aa3a7218e8c9fdf1dbc8a0cb484fae6e71f21599bba7583ba8a969653ab27ecc',
  '86bc1fd0c37503c7bd3c4b76934e75fcec5bfe40debddeddc4e5f270b3f0628d',
  '109627630244973a3df607f0a98e7605ea96510abf8d4f6292f9900d04e81d69',
  '1e7758748e4aa68faece28850e7b46b8c37857a568f82374611c04ffbbb813c8',
  '145f36b7a6e9406e6cfb63605b74f299529daa060808ebfcc3db88e54e82e671',
  '1bad0d1dfa0910287677ed5b50a7de3daa385add231b7d2d292c82d628a5da8a',
  '2a44168318e224e1f830fe9ab620aa00dd4f7b3fb19ef4399abf59593cf0756d',
  'f61f5bbc379fd349ffd484746f91dcd132c4bb0b0a919ca7ec94604bf9ca2435',
  'd8382e569de849f0dbab28e11ae07b35600157a5be9b566a6259b6b6a7f935dc',
  '45595b13e560922d8d8547497dff9e7e696a43133375d2a27c7260c218ade167',
  '28d86778615f6af47bb1bc4f40face756749768e5111f114cfa234a5060c25af',
  'e4fdfe80ce35604004f4a92a346d2d7c85b0cd861efae01a5f7b45522a8c2c5a',
  '737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20',
];
const source = readFileSync(join(values['lair-copy'], 'src/remote/share-route.ts'), 'utf8').split('\n');
const excerpts = [[49, 79], [99, 115]];
let hashIndex = 0;
const [definitions, eviction] = excerpts.map(([first, last]) => {
  const lines = source.slice(first - 1, last);
  assert.equal(lines.length, last - first + 1);
  lines.forEach((line, i) => assert.equal(createHash('sha256').update(line).digest('hex'),
    hashes[hashIndex++], 'Lair share-route.ts line ' + (first + i)));
  return lines.join('\n');
});
assert.equal(hashIndex, hashes.length);

let recorded;
const record = tags => (recorded = tags);
const rate = {perShare: {count: 3, windowMs: 1000}};
// Node 26 strips types but does not lower TS parameter properties.
const constructor = 'constructor(private readonly count: number, private readonly windowMs: number) {}';
assert(definitions.includes(constructor));
const stripReady = definitions.replace(constructor,
  'constructor(count: number, windowMs: number) { this.count = count; this.windowMs = windowMs; }');
const script = '(function (languageFromPreferred, SHARE_RATE) {\n' + stripReady +
  '\nreturn {requestLanguage, Window, MAP_MAX, forMap: (perShare) => {\n' +
  eviction + '\nreturn shareWindow;\n}};\n})';
const factory = new Function('return ' + stripTypeScriptTypes(script))();
const {requestLanguage, Window, MAP_MAX, forMap} = factory(record, rate);

const rows = [];
const hex = value => Buffer.from(value, 'utf8').toString('hex') || '-';
const tagWire = tags => tags.map(hex).join(',') || '-';
const vector = data => data.join(',') || '-';
const add = (...fields) => rows.push(fields.join('|'));

function rank(value, difference) {
  const raw = Array.isArray(value) ? value.join(',') : value ?? '';
  recorded = undefined;
  assert.equal(requestLanguage({headers: {'accept-language': value}}), recorded);
  assert(Array.isArray(recorded));
  if (difference) {
    assert.deepEqual(recorded, difference.ts);
    add('R', hex(raw), tagWire(difference.port));
    return;
  }
  // Recover the tag spans by replaying the split on the capped header.
  // Duplicate tag texts are interchangeable because the harness compares text.
  const candidates = new Map();
  let start = 0;
  for (const part of raw.slice(0, 500).split(',')) {
    const untrimmed = part.split(';', 1)[0];
    const tag = untrimmed.trim();
    if (tag) {
      const lo = start + untrimmed.indexOf(tag);
      const spans = candidates.get(tag) ?? [];
      spans.push([Buffer.byteLength(raw.slice(0, lo)), Buffer.byteLength(tag)]);
      candidates.set(tag, spans);
    }
    start += part.length + 1;
  }
  const bytes = Buffer.from(raw);
  const tags = recorded.map(tag => {
    const [offset, length] = candidates.get(tag).shift();
    return bytes.subarray(offset, offset + length).toString('utf8');
  });
  assert.deepEqual(tags, recorded);
  add('R', hex(raw), tagWire(tags));
}

const params = ['', 'q=', 'q=1', 'q=1.', 'q=.5', 'q=5', 'q=0', 'q=0.',
  'q=.', 'q=..', 'q=0.5.5', 'q=00.5', 'q=abc', ' q = 0.8', 'Q=0.3', 'q=0.0',
  'q=1.0', '\tQ=0.30 \r', 'q=0.001', 'q=1.2.3', 'q=1 0', 'q= .5'];
for (const first of params) {
  for (const second of params) {
    rank(' \vfr\f ;' + first + ';' + second + ',en;q=0.7,ko;q=1,,');
    rank(['a;' + first + ', b;' + second, 'c;q=.5', 'd;q=1.0']);
  }
}
for (const header of [undefined, '', ' \t\r\n', ',,', ';;;', 'é한;q=5,ko',
  'a'.repeat(497) + ',abcd', 'a'.repeat(499) + 'éx',
  'a'.repeat(498) + '😀x', 'a'.repeat(500) + ',ko',
  Array.from({length: 110}, (_, i) => 'x' + i + ';q=1').join(','),
  'first;q=1.000,second;q=0001,last;q=1.',
  'a;q=0.5;b;q=5,c;q=0.7',
  'a;q=abc;q=0,b;q=0.5', 'a;q=0.5;b;q=0,c;q=0.001,d;q=5']) rank(header);

// Each divergence asserts the actual TS behavior before emitting port expectations.
rank('a;q=1,b;q=1.00000000000000001', {ts: ['a', 'b'], port: ['b', 'a']});
rank('a;q=' + '9'.repeat(309) + ',b', {ts: ['b'], port: ['a', 'b']});
rank('a;q=0.' + '0'.repeat(400) + '1,b', {ts: ['b'], port: ['b', 'a']});
const prefix = 'a'.repeat(499);
rank(prefix + '😀', {ts: [prefix + '\uD83D'], port: [prefix]});
rank('\u00a0en\u00a0,ko;q=0.5', {ts: ['en', 'ko'], port: ['\u00a0en\u00a0', 'ko']});
rank('a;\u2003q=0.2,b;q=0.5', {ts: ['b', 'a'], port: ['a', 'b']});
rank('a;q=abc,b;q=.5', {ts: ['a', 'b'], port: ['a', 'b']});

function windowCases(stamps, head, now, count, ms, difference) {
  const fresh = () => {
    const instance = new Window(count, ms);
    stamps.slice(head).forEach(stamp => instance.hit(stamp));
    return instance;
  };
  const sweep = fresh();
  sweep.sweep(now);
  const retry = fresh();
  const seconds = retry.retryAfter(now);
  const at = stamps.length - sweep.stamps.length;
  assert.deepEqual(retry.stamps, sweep.stamps);
  assert.deepEqual(sweep.stamps, stamps.slice(at));
  const encoded = vector(stamps);
  add('P', encoded, head, now, ms, at);
  if (difference) assert.equal(seconds, difference.ts);
  add('W', encoded, head, now, count, ms, difference?.port ?? seconds);
  add('I', encoded, at, Number(sweep.idle));
}
const ticks = [0, 1, 999, 1000, 1001, 1999, 2000];
for (const a of ticks) for (const b of ticks) for (const c of ticks) {
  for (let head = 0; head <= 3; head++) {
    for (const count of [1, 3]) for (const ms of [0, 1000]) {
      windowCases([a, b, c], head, 1000, count, ms);
    }
  }
}
windowCases([], 0, 0, 1, 0);
windowCases([9007199254740000], 0, 9007199254740000, 1, 1);
windowCases([9007199254740991], 0, 9007199254740992, 1, 1002, {ts: 1, port: 2});
add('I', '3', 0, 0);
add('I', '-', 3, 1);
add('M', MAP_MAX);

function evict(flags) {
  const now = 2000;
  const removed = [];
  class ObservedMap extends Map {
    delete(key) {
      removed.push({key, idle: this.get(key).idle});
      return super.delete(key);
    }
  }
  const map = new ObservedMap();
  flags.forEach((flag, i) => {
    const entry = new Window(rate.perShare.count, rate.perShare.windowMs);
    if (flag !== 1) entry.hit(now - rate.perShare.windowMs);
    if (flag === 0) entry.hit(now - rate.perShare.windowMs + 1);
    map.set(String(i), entry);
  });
  const shareWindow = forMap(map);
  if (flags.length > 0) assert.equal(shareWindow('0', now), map.get('0'));
  assert.equal(removed.length, 0);
  assert.equal(shareWindow('new', now), map.get('new'));
  const swept = removed.filter(event => event.idle).map(event => event.key);
  const dropped = removed.filter(event => !event.idle).map(event => event.key);
  const keys = flags.map((_, i) => String(i));
  assert.deepEqual(swept, flags.length >= MAP_MAX ? keys.filter((_, i) => flags[i] !== 0) : []);
  assert.deepEqual(dropped, flags.length >= MAP_MAX ?
    keys.filter((_, i) => flags[i] === 0).slice(0, dropped.length) : []);
  assert.deepEqual([...map.keys()], [...keys.filter(key => !swept.includes(key) && !dropped.includes(key)), 'new']);
  add('E', vector(flags), MAP_MAX, flags.length < MAP_MAX ? -1 : dropped.length);
}
for (const size of [0, MAP_MAX - 1, MAP_MAX, MAP_MAX + 1, MAP_MAX + 4]) {
  evict(Array(size).fill(0));
  evict(Array(size).fill(1));
  evict(Array.from({length: size}, (_, i) => i % 3 === 0 ? -1 : 0));
  evict(Array.from({length: size}, (_, i) => i === 1 ? -1 : 0));
}

let state = seed >>> 0;
function random(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return Math.floor(state * n / 4294967296);
}
for (let i = 0; i < randomCount; i++) {
  const tags = Array.from({length: random(30)}, () =>
    [' aa ', 'en', 'ko', '', 'é'][random(5)] + ';' + params[random(params.length)]);
  rank(i % 2 ? tags : tags.join(','));
  const stamps = Array.from({length: random(40)}, () => random(6000));
  if (i % 2 === 0) stamps.sort((a, b) => a - b);
  windowCases(stamps, random(stamps.length + 1), random(6000), random(8) + 1, random(4000));
  if (i % 512 === 0) {
    const size = MAP_MAX - 3 + random(9);
    const density = 1 + random(50);
    evict(Array.from({length: size}, () => random(density) === 0 ? -1 : 0));
  }
}
assert(rows.length >= 15000);
writeFileSync(positionals[0], rows.join('\n') + '\n');
console.log('Node oracle: ' + rows.length + ' cases (seed ' + seed + ')');
