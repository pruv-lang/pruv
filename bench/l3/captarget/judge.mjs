import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync, writeFileSync, openSync, writeSync, closeSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {join} from 'node:path';

const [copy, wirePath, pixelPath, seed, randomCount] = process.argv.slice(2);
// SHA-256 per exact line at Lair 08544590.
const pins = [
  ["src/desktop/capture-target.ts", [
    [37, [
      "0a9ac9df591c704a1004a9503e3e06b36322676f061ac2b11470714d19e83f81",
      "b1a44dd584cae360ca3f9e92af83c4d9520d993e33c94d891ba31511831e16b4",
      "221572c05cbbfd70006ff904858ddfcaf96b903d9fd37120c81c5c5cd9fd0bec",
      "d215599409002ae3bd5b461410e11d9c4426a7ed56089911f00c168eeaeea523",
      "e9ca0c9b30e50e1dacf12c9e18fb9d34aeeb52a8409c438aec393d9c50270b06",
      "d37ed2d03129fc02961214df12073dc8f5a0dab8e5bba0ee5e217f1fd9b99382",
      "fe54bd441aaafeeac7d72bf7f92a0f09c971c441cf249c584851380a2bcddfbd",
      "2a427f244ee535becad0411cec2cf65068972f4818e0c04015a96afd75520943",
      "f25c56e47c181bf5c6f44b588a446b891b46429b8b84581918a30945f7ec0220",
      "ba3ceefc5c6676ea04c60627a46031c384f6b6158429e3def39793a7a353d9e8",
      "6073f0ca4e7ce54c5a5d44fc7d27226fa13933e23be450aaab0ba9afb552cb32",
      "0beeda6e9ac66b15b6ee2b09ee2b60e51b9b8888a97078a491bf37fbcc2f5b3c",
      "ac50c60fc4deaf6d852c75b3f02ca0a2dff70e4bc99c42442a1ac88638130391",
      "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2",
    ]],
    [70, [
      "36a418821ec97765e3c43946121bb3b6f38e7f5b65f8bd83db17deac84c621dd",
      "0f4faabe941184eefa8ea34c26596f565b7d27c8217b9c34212a816504bead10",
      "13c44a5dbf22d9ccb181876ab75e412596a2ede725bcd1b94d915997ca606c19",
      "c313e9673fbd295cee93cb1c954121b22202604d26a4bd44c987e058ec18a47a",
      "fad9d587a6ee7c7a8c9cc0cd638618c9b66ea453c7e65233157f68d6d6967fde",
      "b4dd3e1a8a6598f192bf607946d0d5d17946424c4b5f426d31edf6eecdeb3a28",
    ]],
    [78, [
      "514e5d7878ccc91fcf7b93d1219bea6f86f0e2c2219997dcd83adb79cb3bc7d7",
      "8c6530d4b050638ee3eb6f2319c498a8331a1b79873fdddbd4100df47284bdea",
      "8ad502a2771858fa222ae01a68ca82dd97ce528f095ee983d44f9d038ec0def1",
      "7b5c9deda588617b869cd642fdc4aea6cfe9336e66f1f13bc332fc69c5ca74d0",
      "9e930d38afe4ed5feb327bf47b0ecc2bcd2284c584ce030e7b3c18dd2e200dbd",
      "b6c6759538ab3547da7e539773a1967eebdc360ecaf4e9e5260da0edd5b1f371",
      "adea70ed0668309500def94d13fd3c3697aa10debfc6473c50eea10da606a1f3",
      "737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20",
      "a84621b2ef15f2175f2fb13b9d5fd83d83a3966c160ad462b1af2c3f5b37c039",
      "fbe07a6d288ef838da6d795a70dc5443dfa833e59fb41970269405ba7df7f4e3",
      "0815a326c042b5ea7476d04507c7d7b62d78cd515508edf7bbb4263ee331b533",
      "68c19b40e4b30f0db8e0a2644d4b9fd77dfb5e113dec5c23bcfc45f98a7f44c1",
      "8750e01ec6aaa852803de4996ad594589da86004f2d8a1f16e6e6ea8bd304ce8",
      "f528a0b32f4129b5459fd9c67dea5aa303a336369059725dd7b49a3609fc7c06",
      "737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20",
      "1686ae29170248e4295a614b378db9085915aae2b78d6433c88105e6391fa2fc",
      "072946eadfcda85908894ef187cd41e0ce39cc621a5d24632ac82d0020ff18d5",
      "9cb4c73fbb955baf61349c11f9596b0134e74116e23426835832464dcf088102",
      "2fbe46a03adfdd4b8fff1216eefbc160abfdc54f82a8e2814ad13a6c22fbddbd",
      "cdf1fb02b30f2f37562658037a556ddad5c686ce5334974c01e8b1fc7a7e1689",
      "b5129b421f6d5143fd4836a8e0524a2f0831cd16aaf4e954e35af39d00686964",
      "be2c984052d198b37b2034b7e5841b873b52a0b98a9ec320a8cbf6af2d18e36f",
      "737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20",
      "22cfca939e2fd1679bd85003d194019550d5adcbbbb53adb8065737d029c82b3",
      "8fd94df47123de0a922bf27127e1b3c8f1a90ceceb196db359b2b1d2379e92e5",
      "6cae2d6fa9c1370b8a65f29aacbec856f11e6ec57d7171e6be220df6b1388227",
      "95603bd7feb90a7fc9ceebbc70a29005dfcd83a5992199cc9da659eec080512d",
      "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2",
    ]],
  ]],
  ["src/documents/clip-sheet.ts", [
    [6, [
      "6b2be7214bdc7149dc225f406026709a98c0deea08a760984ad2dfaa6abfd269",
      "ff02c7bc2315e145a3dcac807a763c6e64a7bafd9c8bcf633f04e402915a2921",
      "cfd8b6156b269df1d0b96decb08a02a848b3e9224c08844c210c94f5901298c7",
      "4367125f138764a05e4632285b800b2c7ab0f7176aa396033a77411bf6cb85de",
      "0050dec731c30d7267796cb622020d5311b387ebf3ab5581a06ad57da00f11cf",
      "02aee96f133aecffe70d35e0fef440fa3685907f2839bdb272220a0ffcbe64f4",
      "c8a9b9bbb0e0a52baa193fed4709836fb380fab8830e2a59944126e6558e70e2",
      "4607771b14da02f636a2423f2dc0f8cdb5cab39f109afb2d73d49c37fc61dadd",
      "bdb62ecc507f147434c61c54042faa0ed844d827518ae666ea0a49ca0f6fe454",
      "113cbbc54bd5b44e619874688e047a083360b6f4006ee57d808c5f27f1570440",
      "5c803600534c67aa642a6dd40a7f340eb44fb0b1539ac43fa9d7ecaa9036adac",
      "1aac95102b3211782f7b42b7108f0f6712047a7a7a807abd776611d1de56aeda",
      "6ee73a1103a1d3d576f784410100e9830d47b639f573bef9071f369198578418",
      "d47bed776561f0daa83afd5cdd6da792ffe068b4f5ffb6e6c0340c327e8df93a",
    ]],
    [31, [
      "6c17d8b1c108c0d447ee96957b27e571dbae965eb568316a0ce7f077c03b6fb0",
      "c2432eb815be60a409bcbd7c11f2be53bab1c8fc74011386c4ca67723c18415d",
      "baeab4b7fd69fc8e42a40874b87a2d06bc24ef47f530a4ce24e4d7ed3d0e0144",
      "4a3fa8b4312992c3373432d2bb5ec818ffd8d4c47b5e30cc9f5b9bab62c2b865",
      "132b6b3b90f24f52c07972d43948f68d446934380a5982cfb8108d8ab640a976",
      "939c80a3e0659eb0bfce9b2a654e3acb40518d8f90a152278b498c73fb4296da",
      "64b0096910245549a9fb76176ef4f27a7ebcdb392ebdcd971eff1510f9a8f6b4",
      "acf956716944b8a95dfa108f431fb5434e64569c13761505b1a239d69749fba2",
      "dbf66fcc35b9f1e0cbe75a13496c0e5a3411bd0d956097d9e6a3593d96f6d751",
      "44be7f8487733b08b0f3ed14223d885b9b667edb162048bd1de1258bc27f588e",
      "079d18d8daca46020499d3011b274b0747814afcac033b17de727b9b5153befd",
      "d306cf9dca5155f4bd55f708b4dff428b6d3f6f1cd3b89917470fe0b4c0f97ac",
      "3884c8db36c36b4fcc409ac10c6c745659a7fd86aa74ab5a476f9d4ff817ab55",
      "df3982fd610173599241fca93c7c866683f58f541eced1c2098102145477164c",
    ]],
    [46, [
      "fc3af0a5fab2f5452a6f0f2977969800c082b165de1507d0d6ea7768d94535ba",
      "528f4515888cd030b5d5a852f9ab0cf18dc10dde8206a94e35e6c8e259323245",
      "b2f56e948b96e5dcd65bb3d366bb08f71ab822a00a7cf3232cffe6e36588750f",
      "5f0487442d50bcf28ca8a357c3a90331110e3d8c4e717cd0d573ed01265f768d",
      "7bf8de881cdec79de2323541e41f8bd1c3189de1aa0b93edaad7199570f940f8",
      "56a074565644616320258620f342eae68b35ff78f22bc975201331b9b4d5cd8a",
      "e1a5020d6061bb48eed174dd2e1a3d8f4a15a4bdf0e848e3ca372a60dd0b051d",
      "956b2febc1f87e1ef32064f58c49e10143ad7c7e2f13162d20424de621dbc596",
      "60be50eb68b1263e83a0e5817226e2eab658b268344a3f86c149443d90ee7513",
      "28d86778615f6af47bb1bc4f40face756749768e5111f114cfa234a5060c25af",
      "737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20",
      "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2",
    ]],
    [59, [
      "15692c2d63348de273de1e90dfd5b50fa92b883b3db34ff8bdfc92543cb69a7e",
      "3f47b86e704cf393a46668437fac208f04ab5a83cfba6ee4f877e2b992ce88fd",
      "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2",
    ]],
    [64, [
      "ff6e19b48d090dfd7746cf9ae79f5575028c748d230fce6928004dc593aaa461",
      "4e5f924f834f745f8ebe43982ef150c03985c3f9b9cc32ea65e94855b2e855a7",
      "a4749621fb28a45dea7d5ba663418909eb4f223254f66bbd437228e9d3aa4816",
      "0b86f97e8173ca6e98381bea81cfb9504546376db4525447fd28d7fdfd84a9e4",
      "4b5391dddc7ab9e91e15fb3c117e2e397d53021e8b228a92b48d221ec57fa282",
      "d7e73bbc21983734d8378334020052f53479c941c497d34657754bc05872bef4",
      "a182248b325bd1ee063fb783d6d37dd50a2e7999118c0533fce45814104a8af6",
      "ed31eae41961c88554a3eeab1d3550ff85e3990ab51d0282e759b3683ca71db9",
      "2a44168318e224e1f830fe9ab620aa00dd4f7b3fb19ef4399abf59593cf0756d",
      "f61f5bbc379fd349ffd484746f91dcd132c4bb0b0a919ca7ec94604bf9ca2435",
      "28d86778615f6af47bb1bc4f40face756749768e5111f114cfa234a5060c25af",
      "04cd387d6a13f67046fd5269893dea2a272e43194a5ac91d9eec1185eced2223",
      "737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20",
      "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2",
    ]],
    [118, [
      "8e1f530280e37ed131fac4fbf6d25c3e476a77d3973dab9d88322e9d13c31de7",
      "8c56cf923edc27fa05e732d635814ac9ae9839a47ff6c6641afed4a5f2668044",
      "09fc3fcd492eb924e8c690e70ced08390949c5f574846773b3e83bd800ae639a",
      "38c08ad3f7e640fcb5a1213d38f394c89c1c9a675a566a25ac3392ce8252b5aa",
      "860ce209a8ffa75b320ea222d1e63c9f1e0bd16e65c87b8a6621441a109aff8f",
      "a5bc4f50b6c4fa22f00ad3a111937363e038fb48c958c5aeec7524805d8ea2be",
      "e45f98b9714beee12b7eb83352c0d8bbd5c03bcd47501e14c23340579e83ed33",
      "05c6057fcd285c87b32640d037f8c05514bafdd71b6f5685f1814a500999de2b",
      "45dd2aa027bdc03e03402a6f9b5c52fa2a5d4afacb8757c3ca4a96ed8c02686e",
      "93513ee5710ede0c968935d6f61e5eda6b4d0ec472881e005049cec0c1d37725",
      "30b0a5536ca6960768d6cb18aca86914523474890803be94199fc5ae22deed95",
      "0488065daac4fe6d0dd82056423d5179a2357b76f12594ede5878a8014878cfc",
      "a5b4cccd64f724ac70694051c037356309a316225d2ec6e17cc1d8c27ed8d352",
      "f63140ede4f0fc02fb5f25ebf0eb9e79898a2dc07c613c1a1d4e1cb7801d87a9",
      "ced0d37dce823850fb792676560fef38193315f8e48f85c69e162e7a7c2eaaec",
      "71f991b14727bdde475e09da55fa7398e0b2e3dc22f691e5b9d7e5997d544d66",
      "8918205c87aec718d8ed26668abe0962b53a36e38887e5434ec02d59639e3ec1",
    ]],
  ]],
  ["src/shared/board-video.ts", [
    [13, [
      "a27e92817f2fddd18729e9d694023ccc11d0dec19ec088c5d498bc8b26c7481d",
    ]],
  ]],
];
function excerpts([path, ranges]) {
  const lines = readFileSync(join(copy, path), 'utf8').split('\n');
  return ranges.map(([start, hashes]) => hashes.map((want, i) => {
    const line = lines[start + i - 1];
    assert.equal(createHash('sha256').update(line).digest('hex'), want, path + ':' + (start + i));
    return line;
  }).join('\n'));
}
function load(parts, result) {
  return new Function(stripTypeScriptTypes(parts.join('\n').replace(/^export /gm, '')) +
    '\nreturn ' + result)();
}
const capture = load(['const displayBounds = d => d.bounds;',
  'const wire = key => key; class WireError extends Error {}', ...excerpts(pins[0])],
  '{reservedStrips, parseCaptureTarget}');
const [constants, font, fill, width, draw, render] = excerpts(pins[1]);
const [maxCells] = excerpts(pins[2]);
const paint = load([maxCells, constants, font, fill, width, draw],
  '{fillRect, textWidth, drawText, SHEET_WIDTH, SHEET_HEIGHT}');
const traceLayout = load([maxCells, constants, width, 'function traceLayout(cells) {',
  'const calls = []; const decode = () => ({width: 1, height: 1}); const drawFitted = () => {};',
  'const fillRect = (_, ...a) => calls.push(a); const drawText = (_, ...a) => calls.push(a);',
  render, 'return calls.slice(1); }'], 'traceLayout');

const {SHEET_WIDTH: W, SHEET_HEIGHT: H} = paint;
const wire = [];
const pixels = openSync(pixelPath, 'w');
let offset = 0;
const row = (...values) => wire.push(values.join(' '));
const edges = ['top', 'bottom', 'left', 'right'];
const kinds = ['window', 'display', 'area'];
const rectKeys = ['x', 'y', 'width', 'height'];
const object = v => v !== null && typeof v === 'object' && !Array.isArray(v);
const isText = v => typeof v === 'string';
const type = (v, check) => v == null ? 0 : check(v) ? 1 : 2;
const hex = v => 'x' + Buffer.from(isText(v) ? v : '').toString('hex');
const list = (items, convert = String) => items.length ? items.map(convert).join(',') : '-';
const rect = (x, y, width, height) => ({x, y, width, height});
const fields = r => rectKeys.map(k => r[k]);
function strips(bounds, workArea) {
  const result = capture.reservedStrips({bounds, workArea}).flatMap(s => [edges.indexOf(s.edge), ...fields(s.rect)]);
  row('R', ...fields(bounds), ...fields(workArea), list(result));
}
function parse(raw) {
  let code;
  try {
    const result = capture.parseCaptureTarget(raw);
    code = ({window: 2, display: 3, area: result.strip === undefined ? 5 : 4})[result.kind];
  } catch (e) {
    assert.ok(['wireRemote.app.captureTargetShape', 'wireRemote.app.captureAreaChoice'].includes(e.message));
    code = e.message.endsWith('captureAreaChoice') ? 1 : 0;
  }
  const {kind, windowId, displayId, strip, rect} = object(raw) ? raw : {};
  row('P', +object(raw), 1 + kinds.indexOf(kind), list(object(raw) ? Object.keys(raw) : [], hex),
    type(windowId, isText), hex(windowId), type(displayId, isText), hex(displayId),
    type(strip, isText), hex(strip), type(rect, object), list(object(rect) ? Object.keys(rect) : [], hex),
    +(object(rect) && rectKeys.every(k => Number.isFinite(rect[k]))), code);
}
function layout(labels, numbers) {
  const result = [];
  if (labels.length === numbers.length) {
    try {
      const calls = traceLayout(labels.map((label, i) => ({label, number: numbers[i]})));
      for (let i = 0; i < calls.length; i += 4) {
        const [, stripTop] = calls[i];
        const [labelX, labelY] = calls[i + 1];
        const [left, top, boxW, boxH] = calls[i + 2];
        const [numberX, numberY] = calls[i + 3];
        result.push(left, top, stripTop, labelX, labelY, boxW, boxH, numberX, numberY);
      }
    } catch (e) {
      assert.match(e.message, /1~4/);
      assert.ok(labels.length === 0 || labels.length > 4);
    }
  }
  row('L', list(labels, hex), list(numbers), list(result));
  return result;
}
function buffer(op, args) {
  const data = Buffer.alloc(W * H * 4, 91);
  if (op === 'F') paint.fillRect(data, ...args.slice(0, 4), args.slice(4));
  else paint.drawText(data, ...args);
  row(op, ...args.map(v => isText(v) ? hex(v) : v), offset);
  assert.equal(writeSync(pixels, data), data.length);
  offset += data.length;
}

const bounds = rect(-100, -50, 1920, 1080);
for (let mask = 0; mask < 16; mask++) {
  const [t, b, l, r] = [1, 2, 4, 8].map(bit => Number(Boolean(mask & bit)));
  strips(bounds, rect(bounds.x + l, bounds.y + t, bounds.width - l - r, bounds.height - t - b));
}
strips(bounds, rect(-120, -60, 2000, 1200));
strips(rect(-1e12, 1e12, 1e12, -1e12), rect(1e12, -1e12, -1e12, 1e12));
// Spec checks for host-only domains.
assert.deepEqual(capture.reservedStrips({bounds: rect(0, 0, 10, 10), workArea: rect(0, .25, 10, 9.75)}),
  [{edge: 'top', rect: rect(0, 0, 10, 0.25)}]);
assert.equal(capture.parseCaptureTarget({kind: 'window', windowId: '\ud800'}).windowId.charCodeAt(0), 0xd800);
assert.equal(paint.textWidth('\ud800'), 10);

for (const raw of [undefined, null, [], 0, {}, {kind: 'other'}, {kind: 'window'},
  Object.create({kind: 'display'}), Object.create({kind: 'window', windowId: 'x'}),
  {kind: 'display'}, {kind: 'display', displayId: null}, {kind: 'display', displayId: undefined},
  {kind: 'display', extra: null}, {kind: 'window', windowId: 'x', displayId: undefined},
  {kind: 'area'}, {kind: 'area', rect: null, strip: null}, {kind: 'area', rect: {}, strip: 'top'},
  {kind: 'area', rect: null, strip: 'top'}, {kind: 'area', rect: [], strip: null},
  {kind: 'area', rect: {...rect(0, 1, 2, 3), extra: undefined}},
  {kind: 'area', rect: rect(0, 1, 2, Infinity)}, {kind: 'area', rect: rect(0, 1, NaN, 2)},
  {kind: 'area', rect: rect(0, 0, undefined, 3)}, {kind: 'area', rect: rect(.5, -1, -2, 0)},
  ...[...edges, '', 0, 'TOP', false].map(strip => ({kind: 'area', strip}))]) parse(raw);
for (const id of ['', 'x', 'é', '😀', 'a'.repeat(512), 'a'.repeat(513),
  '😀'.repeat(256), '😀'.repeat(256) + 'a', '界'.repeat(512), '界'.repeat(513), 0, false, null]) {
  parse({kind: 'window', windowId: id});
  parse({kind: 'display', displayId: id});
  parse({kind: 'area', displayId: id, strip: 'left'});
}
const labels = ['', '0123456789:.', 'é1界2😀3', '😀', '\u0000', '1'.repeat(200), '0'.repeat(2000)];
for (const label of labels) row('W', hex(label), paint.textWidth(label));
layout([], []);
layout(['a'], []);
layout(Array(5).fill('a'), [1, 2, 3, 4, 5]);
layout(['', '😀', '123', '-'], [0, -1, Number.MAX_SAFE_INTEGER, -Number.MAX_SAFE_INTEGER]);
for (const number of [9, 10, 99, 100, -9, -10, -99, -100, -1000]) layout([':'], [number]);

for (const args of [[0, 0, W, H], [-2, 0, 5, 1], [W - 1, 0, 4, 1],
  [0, H - 1, W + 1, 2], [-1, H, 4, 3], [0, -1, 2, 2], [0, 0, -1, 1],
  [0, 0, 1, -1], [0, 0, 0, 0], [0, H, 8, 1], [0, 0, 1, 1]]) buffer('F', [...args, 3, 22, 241]);
for (const label of labels) {
  const positions = layout([label], [17]);
  buffer('D', [positions[3], positions[4], label]);
}
for (const args of [[-15, 0, '😀01'], [W - 4, H - 1, '8.'],
  [0, H, '1'], [2, -5, '9'], [-2, -10, '.'], [0, 0, '😀1e\u03012界3'],
  [-12000, H - 1, labels[6]], [-12000, 0, labels[6]]]) buffer('D', args);

let state = Number(seed) >>> 0;
function random(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
const randomRect = () => rect(random(4000) - 2000, random(4000) - 2000, random(1800), random(1200));
const makeLabel = () => Array.from({length: random(85)}, () =>
  ['0', '1', '9', ':', '.', '-', '😀', 'é', '界'][random(9)]).join('');
for (let i = 0; i < Number(randomCount); i++) {
  const label = makeLabel();
  row('W', hex(label), paint.textWidth(label));
  strips(randomRect(), randomRect());
  const count = random(7);
  layout(Array.from({length: count}, makeLabel), Array.from({length: count}, () => random(1000000) - 500000));
  const raw = {kind: ['display', 'window', 'area', 'bad'][random(4)]};
  const options = [undefined, null, false, '', 'a', '😀', 'left', randomRect()];
  for (const key of ['displayId', 'windowId', 'rect', 'strip', 'extra']) {
    if (random(11) < 4) raw[key] = options[random(options.length)];
  }
  parse(raw);
  if (i < 8) {
    buffer('F', [random(W + 100) - 50, random(H + 30) - 15, random(60), random(30),
      random(256), random(256), random(256)]);
    buffer('D', [random(W + 100) - 50, random(H + 30) - 15, label]);
  }
}
closeSync(pixels);
writeFileSync(wirePath, wire.join('\n') + '\n');
console.log('Node ' + wire.length + ' cases, ' + offset / (W * H * 4) + ' full RGBA buffers');
