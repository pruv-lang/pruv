import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync, writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {join} from 'node:path';

const [source, wirePath, seed, randomCount] = process.argv.slice(2);
const path = 'src/backend/memory-context.ts';
// One SHA-256 per source line at Lair b7af0679, lines 45–116.
const hashes = [
  '8fe9e65897d458aca1518778d0c35e4c56ed72c3be03454ba4f400768f8416e4',
  'c3938bb9e96d48e160a263b23b7ccb692716d0bd44badb29d9033dfa56e6455d',
  'ea98ef7c23c1438436af238b3b17cb4a43dae44194a7470d5a56274b82e4e000',
  'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
  '7fde5c21bf74ca0ffd9606dd830ed87312b717b4b17fedd79989221b4a39badc',
  '207cd795366f763c4d9fc0f6fbd5ea87e0c4e0ec0c25da433918998863247143',
  '5d642f28a5cdc0e7ff346c14538f7665b17969dd19cc7e33169cf5666669d740',
  'b0b65c19ca6ec14187670834adfccd4e72e7c5d62414ded005bcfb37556b82a6',
  '674ff2ab3347ee6e48550626676aa86daf63766463287525e42d69237c0d9b22',
  '6f91187830c59bb0525a5aa9eb1c4db8ee1b344be3631b159c7ccc01bdb7811b',
  '6c938b1c746cf6277efb242c3cabfdcc992691da0e188390e13228cb26bd4bd3',
  'def4aa7a0c6d07e56d910d41c28fb11e8bba45af15007c11de8fbd6463ba57ba',
  '26e2ac4fb95e003118630b1573f2c5a01559d937cc2048b36b01fad68fd45536',
  'ba508dba9984d773cf65a12851e3734c6fa04412f1c1d231b06bd492196ee930',
  '613ec645e7df4a6dc0a928db2ef57268a8a7d59860088025f74f9be70543a9bb',
  'fd1264e2ea6191c09f3d76da96541501803ad7e78bd767f5667891e0d52515b8',
  '2e1e53a32ad24348be4f29888d857eebd10eee9e2c16e58c6f3f4bde337c457a',
  'd737b10c1bc302bc0e7d0d856bab05144ba8d4bcf177aa23d52e421e78ee3140',
  '8a5008feee14b48fc8b6d6357e20a2e59e5ee2f54d8054436cfaaf33d43eecce',
  '6fb34371fb90238e1670af5ce6ac068e4f88908e30954288b459c3c4fdd5991d',
  '2da9c9770240180ad45cf9f2356483299b1fdc252082ff0bad43b7a4bc58baf6',
  '7019859da390627a19058e2ec2aa215fa70fe48ba48f96c6948c09278f172dda',
  'effa359d19ead9493d0624cef6a7cfa753ec51dbee1c98a3ce51bd1727f0f0c0',
  '3107d9074d5c7622e2f3d3157c3095528a5e6d3305612a1190764afe6ef29c7c',
  '3d159421e176f0b5fdd10ccd1fea8c2b6cccdb31f9ff9d0b8fa38c2ce84b2f41',
  'f9a6bed65108044ab4c103abb02fb15f0586f118573ada2f6a0d091cf2cca1a3',
  'ed03f8394efea2089b1976fe3186ed70b3663a2cf3799f5accf791d6de3386d9',
  'fbbb41a4aa62c5f77a1cb520a85fe51c4dce90f74b0c3aff922843b6a503870c',
  '5e5e1877d22152818117a253fe8ea0d93caa1a10ebfed10c572f1d186891c981',
  'a1d3b87ea858e0f82415bcca237bebdc7b9776a898bf8d8a39c7473d388fec64',
  '67dc5abc07ddad655071af8a99de63fba0c553ff472db0f63e7ed7f0701c284d',
  'cf2bd751fe8e4e0c128d4ecc04e798f1b781e12273039b74f9f9bc7d4ddfc893',
  '2e05055ede67b57861cd2e80ee1ac72f958d6e20e996fd16e9c3aceda0c1f288',
  '2a29700103eddea5c46294f3665779f6daafe8c9b8e95a8df76ac778a55225a9',
  'd2277926d5dea3ed90b137f87c168bccabb264e60e6c3b45e5bee33fb33a92a2',
  '28d86778615f6af47bb1bc4f40face756749768e5111f114cfa234a5060c25af',
  '737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20',
  'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
  'e27a87f133293309b5ebb1e314e77954a2c2231185ac89c557fe8ea6b576762a',
  '032483e19679401ba787e53136cb0183c1c5867227a5e8fde7bc2cf6df52d3fc',
  '064f5510734f435b43f1d778082ac03ee95757f2e551ac2c53332643fe942be7',
  '552e8731ac6f747f02431fd63d73717023a6481da613a3e6b67c4ef2b4352c62',
  'e0a3e6c9250db82e519231a03b2fa0bf2699abc91046fb97aba716f2b070b7c9',
  '525069bbbc80547543eea9f89466c13786339e9fd4ead3dd21e98976efb436df',
  '81f18b7fa42e92280c3690958c10dcb4eaf36cb5cd7b86e2bdf4e8942343c765',
  'dde3ebbd896a3718de57ccf1f8da059fafc17d9f90c59614851312044262ea30',
  'd10347d5d5f6cbea75382d4cda93a3d3d2d16ad75eb0b07b33a141ac265e25c2',
  '57f65197935c14a72b9a99acc6ce670ea0e7892de26c2de173d624d307aab04b',
  '5d642f28a5cdc0e7ff346c14538f7665b17969dd19cc7e33169cf5666669d740',
  '343efe30465e01bb3cec8dde70f479951b18742b36540813ce06525269647d7f',
  'cb0f34fc51076732f4d3852576e2e8f83e1ac65359537c94c84f1fe5daa0e769',
  '5339e0b88be15e8c3b7b8a77b80b25b9b5ffd32182549d878e443ba6d30706b2',
  'e137b5913bb3b6e603fd986961e5ec83b5ed0bd0862b7bc3c4e3acaf1718ceba',
  '3388a384af1123d024f574c3c198a243b54534926bde235e9cf46ead7d1fd2f1',
  'e8664a3e109ea384556f44ecec5d650105b48f59338c72bce98716b1715a6270',
  'b190c86fac56a440964bc8a0c133167bd10fbc790eb71970421a19e586eb9fa7',
  '4bebe48077d9dbddb5786412721b6c227426d78a0751b3964f11f976222e3b6f',
  '2c363ee8731049cb0346651d9279098d9701071e278d52988ad51895ba7bf7c3',
  'af373f11c83441f434812f45eabe999cc7aa5a296448d8834cf202811127e876',
  'e9805a91278051dc9127d5337b8b0b952522be705db2ef51a1802fdbc79b7c51',
  '9d4f53d34f60285ceb8858a8222edb56cc38f3425daddd5e375816936df79be6',
  'a456a0406a38673d3172e046480a8d414ddf9079eead804ed1640eebc36b3562',
  '84d41982b28939cb7107723a6789dbf1badcf5fa9037e564b474e8a2c55f95f6',
  'f61f5bbc379fd349ffd484746f91dcd132c4bb0b0a919ca7ec94604bf9ca2435',
  'c6435424ed7a10ffe67fbd88d492157700e8d111d394c15c4891ccf753bf7389',
  '232bf6b1696e365477b0afbf30d098bc4ea24274bed9d8d00ad35bd511e53100',
  '0cab0cc9f93d52b3d7e964e807a26c5cde5e28c2eba72a17114535bf139a39e2',
  '2e05055ede67b57861cd2e80ee1ac72f958d6e20e996fd16e9c3aceda0c1f288',
  'd5d129d8d361102f9fed233d950eb08fc4c2a541b57910f2bc66a37c378478a3',
  'd32c73aa9040bee30461f9e0d52ed6bfaea536082cd5159d33a8dd2edd304984',
  '28d86778615f6af47bb1bc4f40face756749768e5111f114cfa234a5060c25af',
  '737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20',
];
const lines = readFileSync(join(source, path), 'utf8').split('\n');
const excerpt = hashes.map((hash, offset) => {
  const line = lines[44 + offset];
  assert.equal(createHash('sha256').update(line ?? '').digest('hex'), hash, path + ':' + (45 + offset));
  return line;
}).join('\n');

const stubs = {
  ENGINE_TEXT: {commonMemory: {
    withdrawn: 'W',
    block: (version, global, project, own) => JSON.stringify([version, global, project ?? null, own]),
  }},
  engineText: text => text,
  withExpiryNote: text => text,
  memoryChars: text => text.length,
  message: String,
};
const createMemoryContext = new Function('createHash', ...Object.keys(stubs),
  stripTypeScriptTypes(excerpt.replace(/^export /, '') +
    '\nreturn {pinCommonMemory, memoryTextFor, memoryPins};\n}\n') +
  '\nreturn createMemoryContext;'
)(createHash, ...Object.values(stubs));

const rows = [];
const counts = {project: 0, stop: 0, pick: 0, bucket: 0, end: 0, random_pin: 0, random_restore: 0};
function row(group, kind, ...fields) {
  counts[group]++;
  rows.push([kind, ...fields].join(' '));
}

const scopes = ['global', 'project', 'session'];
const states = [undefined, 'sent', 'withdrawn', 'off'];
const bits = [false, true];
const makeItem = (scope, id, projectId = 'project') =>
  ({id, rev: 1, scope: scopes[scope], text: id, projectId});

function context({known = false, items = [], revisions = new Map()} = {}) {
  return createMemoryContext({
    tables: {
      list: () => items.filter(item => item.scope !== 'session'),
      listSession: () => items.filter(item => item.scope === 'session'),
      revisionText: (id, rev) => {
        assert.equal(rev, 1);
        return revisions.get(id);
      },
    },
    hasProject: id => known && id === 'project',
    project: id => ({name: id}),
    engineLanguageOf: () => 'en',
    reportError: error => { throw new Error(error); },
  });
}

function observePin(hasId, known, temporary, memoryOff, otherSent, storeCounts) {
  const items = storeCounts.flatMap((count, scope) =>
    Array.from({length: count}, (_, index) => makeItem(scope, scope + ':' + index)));
  const ctx = context({known, items});
  // The current turn's prior sent state must never trigger withdrawal.
  const turn = {id: 'current', memory: {state: 'sent'}};
  const other = {id: 'other', memory: {state: otherSent ? 'sent' : 'off'}};
  const session = {id: 'session', projectId: hasId ? 'project' : undefined,
    temporary, memoryOff, turns: [turn, other]};
  ctx.pinCommonMemory(session, turn);
  const pin = ctx.memoryPins.get(turn.id);
  const keep = +(pin.projectId === 'project');
  const memory = turn.memory;
  if (memory.state === 'sent') {
    assert.equal(JSON.parse(pin.text)[0], memory.version);
    return [keep, 0];
  }
  const reason = {'temporary': 1, 'session-off': 2, empty: 3}[memory.reason];
  assert.ok(reason);
  if (memory.state === 'withdrawn') {
    assert.equal(pin.text, 'W');
    return [keep, reason + 3];
  }
  assert.equal(memory.state, 'off');
  assert.equal(pin.text, undefined);
  return [keep, reason];
}

function observeRestore(pinned, state, hasVersion, facts) {
  const items = facts.map(([, scope], index) => makeItem(scope, 'item' + index));
  const revisions = new Map(items.filter((_, index) => facts[index][0]).map(item => [item.id, item]));
  const ctx = context({revisions});
  let readItems = false;
  const memory = {
    state: states[state],
    version: hasVersion ? 'version' : '',
    get items() { readItems = true; return items; },
  };
  const turn = {id: 'current', memory: state === 0 ? undefined : memory};
  if (pinned) ctx.memoryPins.set(turn.id, {text: 'P'});
  const answer = ctx.memoryTextFor(turn, {id: 'session'});
  if (answer === 'P') return {pick: 1};
  if (answer === 'W') return {pick: 2};
  if (!readItems) {
    assert.equal(answer, undefined);
    return {pick: 0};
  }
  // Reading the item list distinguishes a rebuild with no survivors from an early return.
  if (answer === undefined) return {pick: 3, end: 0, buckets: [[], [], []]};
  const [version, global, project, own] = JSON.parse(answer);
  assert.equal(version, memory.version);
  return {pick: 3, end: project === null ? 1 : 2, buckets: [global, project?.items ?? [], own]};
}

for (const hasId of bits) for (const known of bits) {
  const [keep] = observePin(hasId, known, false, false, false, [0, 0, 0]);
  row('project', 'Q', +hasId, +known, keep);
}
for (const temporary of bits) for (const off of bits) for (const withdrawn of bits) {
  for (const picked of [0, 1, 3]) {
    const [, stop] = observePin(false, false, temporary, off, withdrawn, [picked, 0, 0]);
    row('stop', 'T', +temporary, +off, +withdrawn, picked, stop);
  }
}
for (const pinned of bits) for (const state of states.keys()) for (const version of bits) {
  const {pick} = observeRestore(pinned, state, version, []);
  row('pick', 'R', +pinned, state, +version, pick);
}
for (const found of bits) for (const scope of scopes.keys()) {
  const {buckets} = observeRestore(false, 1, true, [[found, scope]]);
  const observed = buckets.findIndex(items => items.includes('item0'));
  row('bucket', 'I', +found, scope, [0, 1, 3, 2][observed + 1]);
}
for (const global of [0, 1, 2]) for (const project of [0, 1, 2]) for (const own of [0, 1, 2]) {
  const facts = [global, project, own].flatMap((count, scope) =>
    Array.from({length: count}, () => [true, scope]));
  const {end, buckets} = observeRestore(false, 1, true, facts);
  assert.deepEqual(buckets.map(items => items.length), [global, project, own]);
  row('end', 'E', global, project, own, end);
}

let rng = Number(seed) >>> 0;
function random(n) {
  rng = (Math.imul(rng, 1664525) + 1013904223) >>> 0;
  return (rng >>> 8) % n;
}
const bit = () => random(2) === 1;
for (let i = 0; i < Number(randomCount); i++) {
  const flags = Array.from({length: 5}, bit);
  const store = scopes.map(() => random(4));
  const expected = observePin(...flags, store);
  row('random_pin', 'X', ...flags.map(Number), ...store, expected.join(','));

  const pinned = bit(), state = random(4), version = bit();
  const facts = Array.from({length: random(10)}, () => [bit(), random(3)]);
  const {pick, end, buckets} = observeRestore(pinned, state, version, facts);
  const outcome = buckets ? [pick, end, ...buckets.map(items => items.length)] : [pick];
  row('random_restore', 'W', +pinned, state, +version, ...facts.flatMap(([found, scope]) =>
    [+found, scope]), outcome.join(','));
}

writeFileSync(wirePath, rows.join('\n') + '\n');
console.log(Object.entries(counts).map(([group, count]) => group + '=' + count).join(' '), 'seed=' + seed);
