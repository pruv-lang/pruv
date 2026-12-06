import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync, writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {join} from 'node:path';

const [source, wirePath, seed, randomCount] = process.argv.slice(2);
// One SHA-256 per executed source line at Lair 417befa1.
const ranges = [
  ['preview.ts', 17, [
    'e85f32562a39e8195b968b265bc8929f1d8110f99233face9e7a3e02da291c77',
    '00698a3930806140d13f18d8b70b41f22ce564bd944d58bfbe5584b3713c5a6c',
    '679a39a91cee61d7d91f60b105a6e1705b0659a83c59c49da8ee3b98748c5a18',
    'df3982fd610173599241fca93c7c866683f58f541eced1c2098102145477164c',
  ]],
  ['preview.ts', 33, [
    'd9f9b2f2de199e098d65bd0581b631c57701d8c8ecdd5bb9f943485a37e8029d',
    'bef5efdd671d09c3cf3b0688d2594568638cc0b75dd5a067f6e20e46ba09e64e',
    'fedd30c50fbf7e3f1a48454988bfe34a68e46061112ccaa3eeac4625b7625e4a',
    '924ba45fcc54d8f098c5f00c24ba2c368df5a6aec1fca415c241cbfbb3ff5cf6',
    '0819cad1c17cf1b8c1cd14f51ea8901446b5c76af7dc0b2a7a1e4de01152f866',
    '737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20',
    '44110befd2518370f0e76fb2edbb159cec02c439f74ac6c1464b9b15af3ed36e',
    'b2917d2e10157d51b2b0f71e96e98a96003a6b712af359f7bbdad9eeaab895d6',
    '83493b81b57194be5b28af72889fe76bb4b9a67b38d279a00e972f2a465f18be',
    '737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20',
    '995ce9fe175480329b5cf7aa602830405786ef2128781f77d14de0ab42b9f6f5',
    'f5bc1328952c0addfdc0907cebe31c1e237d2026f18f66e626c385748efe64d9',
    '5bc20364e6167205431b79bb65bceb2ae263838fbfc9eae91a55544df511716d',
    '0819cad1c17cf1b8c1cd14f51ea8901446b5c76af7dc0b2a7a1e4de01152f866',
    '737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20',
    'e5dc97b27d86686cde022acde3fa8b6c55cf353997f51e5b047678a0d8cfefc3',
    'd3482e446da6f9ff7f2a8006b16d541650794d13f97ef62db2ccd40e110f917e',
    'd90a000b650b28bb495747c4c47f386475c2aea95f95c717e4eb273fd9711062',
    'a9a622ebb990be6e74101d8e409457b0c1331a01f80a88ce6649045d2b7ac6d2',
    'ffb862b6c74bb0559715a0b76f73cd8e73c0234bb9eec00e9ca361e98a85c2a4',
    '48e0188164de17277826898cd9e35e841ede6f92c77e95f7632b69550a739d86',
    '5bafa6a20b05232e27cc23641beb5297fc99edd05f5143d1cf6b027eb9c01937',
    'f8fecc7e8c2f90587a492c96259c0b08cbd1c6e85d1117a2223ee4deaad07409',
    'e9f812c6b49e1cdf4f01691fd13871b73532b26c07bdeb5d99537410cf1d45f2',
    '211b01814ee7598e232df0bb8b1dbd118ab20265a6cf5d1112406556e2ea60b6',
    '7628b7d9fd7c60fe56802574de5124a521878fdb7580b7c7a881815687e0c547',
    'cb4b36485b5ef67d9ab187867a9b0c48b8ca476a706cfcb1c20695c49f0d77c5',
    'e6e3f0285cefa71f7c65a2718abd8eef8f10b52ee6d68190fc2ae88e53f7206d',
    '6c90487070fb776a4da73ce62226841d4b20d84386ec7c2333b7b400f827c287',
    '9bfb4314d7b3b2141466dd93886248048f940dbb58c79193c9b5850459728831',
    'd595dd4d4fa3c965896b35eda20b48f682d7a4b0a6fcd4d9b208ad9c22f26cc6',
    '737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20',
    '3800c4ad6cb1483cea1b8d7150ee1b8700d2cdeb3d5f4667b23ace9e8755c0ce',
    'd332936891401d9144b6dcfc6924f1013c331fd90ba03d5d9668cd20b926af37',
    'a2876fb1b1fca6efab78d35220302c20d49d9fdd4cba4235dfd401fe86942ef7',
    '17b9b05a012b341fb2f0e21989827c100cfed449e9752a2bbf3219ef702a5761',
    '423e7bf217b8f68cf2a26cb405d4900a3d93025009c6f5ae2071f69f6f85e30f',
    'a95bd858cf0fac4c18bcfd32e4d36e52647e8ed59924c4ea9a1351ecf69b2e14',
    'c94771c080dac5f8f6d2041e22d2d264dffc986513e099636d1c3048f4cbcad3',
    '28eed6105040d552eaa054ce0c480d783ece12a45ceef643a743ed25859933ff',
    'b54c9ca5cad8cd6bab2e9b9a70a63fd36467962572533f29d8c3d0d6dd558b5f',
    '59944662438513e3b3022662fe89d7fe693fe4d1c2b2a23dce93adf9f28af080',
    'b6746fb6bd8f1280de2c7db56d5c2302b106f5ec5a2da708e734152e68f2d5e5',
    'ab4b7eddf556873a075223983fb5d6191905e7a4ecd5239c3b7999dd34b4e405',
    'd28d61641fc7eaab782ea097cc729f71f7eeac23e4485390dc04aa97840663a3',
    '28d86778615f6af47bb1bc4f40face756749768e5111f114cfa234a5060c25af',
    '737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20',
    '35b60b79e00051fc9f92b41c47324270694ab2cbf6d1ac5ab65f922000a37782',
    'e5854d3684c526bd0c161a9b3b597c1b132b452ee9683c0db67bf4a514346731',
    'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
  ]],
  ['requests.ts', 278, [
    '4aed0067cabbf043d8f2becdb0d9ca83f504ca397e7b064d0a9284950a525854',
    'c45727d8e01f0e47a6fc15e0e34c9f902d438f0f4c7c709bfa3677529a3f28f2',
    '3ff8bfafc8df8f57d1564a6ddd864fdf663747ea4b36f19e4b51f8f8e63a13cf',
    '37f3ec90587de7ced40cd5049062786c8f07700bce5233250ad4d99ef3f42b01',
    'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
  ]],
];
const [table, preview, chosen] = ranges.map(([file, start, hashes]) => {
  const path = 'src/backend/transfer/' + file;
  const lines = readFileSync(join(source, path), 'utf8').split('\n');
  return hashes.map((hash, offset) => {
    const line = lines[start - 1 + offset];
    assert.notEqual(line, undefined, path + ':' + (start + offset));
    assert.equal(createHash('sha256').update(line).digest('hex'), hash, path + ':' + (start + offset));
    return line;
  }).join('\n');
});

const createPreview = new Function('BOARD_MAX_CARDS', 'BOARD_IMAGE_MAX_BYTES',
  'BOARD_CLIP_BUNDLE_MAX_BYTES', 'copyTitle',
  stripTypeScriptTypes(table + '\n' + preview.replace(/^export /, '')) + '\nreturn {choices, previewPackage};');
const chosenFrom = new Function(stripTypeScriptTypes(chosen) + '\nreturn chosenFrom;')();
const {choices} = createPreview(0, 100, 200, String);
const stateNames = ['new', 'same-name', 'received', 'received-changed'];
const choiceNames = [undefined, 'create', 'skip', 'copy', 'overwrite'];
const pack = list => Number(list.map(choice => {
  const code = choiceNames.indexOf(choice);
  assert.ok(code > 0);
  return code;
}).join(''));

function observe(available, cards, note) {
  const localCards = cards.flatMap(([existing], index) =>
    existing ? [{id: 'local' + index, text: 'local'}] : []);
  const {previewPackage} = createPreview(available + localCards.length, 100, 200, String);
  const store = {
    listNotes: () => note && (note[0] || note[2]) ? [{id: 'note', title: 'name'}] : [],
    boardList: () => [{id: 'board', name: 'board'}],
    boardRead: () => ({cards: localCards}),
    transfer: {origins: (kind, _computerId, id) => {
      if (kind === 'note') return note[0] ? [{local_id: 'note', source_updated_at: note[1] ? 1 : 2}] : [];
      const [existing, sameUpdate] = cards[Number(id)];
      return existing ? [{local_id: 'local' + id, source_updated_at: sameUpdate ? 1 : 2}] : [];
    }},
  };
  const manifest = {
    kind: 'board', source: {computerId: 'source', computerName: 'Source'},
    notes: note ? [{sourceId: 'note', title: 'name', updatedAt: 1, body: ''}] : [],
    boards: [{name: 'board', cards: cards.map(([, , bytes, video], index) => ({
      sourceId: String(index), kind: video ? 'video' : 'image', updatedAt: 1, files: [String(index)],
    }))}],
    blobs: cards.map(([, , bytes], index) => ({name: String(index), bytes})),
  };
  return previewPackage(store, manifest, 'package', 0, 'en').items;
}

const skipOnly = observe(0, [[0, 0, 0, 0]])[0].choices;
const offered = state => state === 4 ? skipOnly : (choices[stateNames[state]] ?? []);
const keyName = id => 'key:' + id;
function observeChosen(selected, items) {
  const request = {choices: selected.map(([id, choice]) => ({key: keyName(id), choice: choiceNames[choice]}))};
  const rows = items.map(([id, state]) => ({key: keyName(id), choices: offered(state)}));
  const accepted = req => {
    try {
      const result = chosenFrom(req, rows);
      assert.deepEqual([...result], req.choices.map(({key, choice}) => [key, choice]));
      return true;
    } catch (error) {
      assert.equal(error.message, 'transfer-invalid-choice');
      return false;
    }
  };
  if (accepted(request)) return 0;
  if (new Set(request.choices.map(({key}) => key)).size !== selected.length) return 1;
  const first = request.choices.find(choice => !accepted({choices: [choice]}));
  assert.ok(first);
  return rows.some(({key}) => key === first.key) ? 3 : 2;
}

const rows = [];
const counts = {};
function row(group, kind, ...fields) {
  counts[group] = (counts[group] ?? 0) + 1;
  rows.push([kind, ...fields].join(' '));
}

for (const state of [-1, 0, 1, 2, 3, 4, 5]) {
  row('table', 'T', state, pack(offered(state)));
  for (const choice of [-1, 0, 1, 2, 3, 4, 5]) {
    row('membership', 'M', state, choice, +offered(state).includes(choiceNames[choice]));
  }
}
for (const origin of [0, 1]) for (const same of [0, 1]) for (const existing of [0, 1]) {
  // When an origin exists, the preview resolves it by ID, independent of the title.
  row('state', 'S', origin, same, existing, stateNames.indexOf(observe(0, [], [origin, same, existing])[0].state));
}

function cardRows(group, available, cards) {
  // Small fresh cards after the candidate rows reveal the remaining capacity.
  const probes = Array.from({length: Math.max(0, available)}, () => [0, 0, 0, 0]);
  const output = observe(available, [...cards, ...probes]);
  const remaining = available < 0 ? available : output.slice(cards.length)
    .filter(item => item.defaultChoice === 'create').length;
  const facts = cards.flatMap(([existing, , bytes, video], index) => {
    const entry = output[index];
    assert.equal(entry.defaultChoice, entry.choices[0]);
    assert.equal(+!!entry.existing, existing);
    return [+(bytes > (video ? 200 : 100)), existing, stateNames.indexOf(entry.state)];
  });
  const expected = [...output.slice(0, cards.length).map(item => pack(item.choices)), remaining + 1024];
  row(group, 'C', available + 1024, ...facts, expected.join(','));
}
for (const available of [-2, -1, 0, 1, 2]) for (const existing of [0, 1]) {
  for (const same of [0, 1]) for (const video of [0, 1]) {
    const max = video ? 200 : 100;
    for (const bytes of [max - 1, max, max + 1]) {
      cardRows('card', available, [[existing, same, bytes, video]]);
    }
  }
}

function chosenRow(group, selected, items) {
  row(group, 'V', selected.length, ...selected.flat(), ...items.flat(), observeChosen(selected, items));
}
for (const [selected, items] of [
  [[], []], [[[0, 1]], []], [[[0, 1], [0, 1]], []],
  [[[0, 3]], [[0, 0]]], [[[0, 1]], [[0, 0]]],
  [[[0, 3]], [[0, 0], [0, 1]]], [[[0, 1]], [[0, 1], [1, 0]]],
  [[[0, 1], [1, 1]], [[0, 1]]],
  [[[0, 1], [1, 1]], [[1, 1]]],
  [[[-1, 2]], [[-1, 4]]], [[[-1, 3]], [[-1, 4]]],
]) chosenRow('chosen', selected, items);

let rng = Number(seed) >>> 0;
function random(n) {
  rng = (Math.imul(rng, 1664525) + 1013904223) >>> 0;
  return (rng >>> 8) % n;
}
for (let i = 0; i < Number(randomCount); i++) {
  const cards = Array.from({length: 1 + random(12)}, () => {
    const video = random(2);
    return [random(2), random(2), (video ? 200 : 100) + random(3) - 1, video];
  });
  cardRows('random_card', random(10) - 2, cards);
  const items = Array.from({length: random(25)}, () => [random(14) - 7, random(5)]);
  const selected = Array.from({length: random(12)}, () => [random(16) - 8, random(6)]);
  chosenRow('random_chosen', selected, items);
}

writeFileSync(wirePath, rows.join('\n') + '\n');
console.log(Object.entries(counts).map(([group, n]) => group + '=' + n).join(' '), 'seed=' + seed);
