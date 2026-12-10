import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync, writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {join} from 'node:path';

const [copy, wirePath, seed, randomCount] = process.argv.slice(2);
// SHA-256 of each source line, excluding its LF, at Lair dc75b4738.
const pins = [
  ['src/renderer/screen-ai-result.ts', [
    [38, `
cd6baba2d17f17e85c28048673b1034254edfddbb2661b5e23c0ba0a57d43a5d
a6670236436a7eb6ea51b586c1ba4b1c402ba7bb47634dd4153887204f04c24b
8aff0676af8507b0755bef2cbcb5e2278b2cc7035cc380efb18f980e5c98b751
d1b2b2b33861e94b82169618262d6c9f20aef0bfa30b01be29ad451a5066cd96
b085245b04c1690e67f64f897ab1ba513a6405491ba834bbff5b852e51896a21
8b0c62ceb35343e436033964abf86da3293fd0b1daa8ddc4d2087fd9f34e316c
923fa4be30916da87b66851df05207d719db5130009766fccff4ea3f091fbc90
7abc3e0efdc3f9535b6921770cc42eab035002f0df2d164aa8394e0203701d52
`],
    [50, `
fd477a3807774a920087573f863214c642cd5196c94f21e33bce50ce31598441
20d8321e1040e0a7237286f3b8873dba93fe097de9b4a8399dc2558c941783dd
7cc209c5321660e17279ddb769090a642f0390f578b9682863eef57d197ddda0
42b30470d4fd3f096a517596a1c98674d17021ad95af7a1e4b4d485d5f1f1904
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
`],
    [90, `
67f753c3d11790337727f9e28eab07f38a946acdf528ea977abae59dc31db1a0
53eb5ffd32a4f5d8acc7b255b376afbd03cc9461d21a9a2875a1e48fb09d1aa6
5341fa035020635771b561cb6d3b976aed8abea1c34be81a11aadf685af141ed
1df89cc733d4ad4a9339717cc24c8d84657c2b311be6878e1fb464d6b78d145c
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
`],
    [100, `
1f221720474b8c31f37e8b2bb238960b14950b4339eb89ab92ba46bc6b63dc41
c4610f19a22501fbefb39f888f156bc7be2e56c2e83dec0bdf7c393e31afe41f
7dfa7ab1c192184a4b12488c57f36d62ba32f7c1fa3cc88662d3af41aa3d2dd0
da42ba6750735f243a398de04df21ac6f55554b1ea2097efdde0964cd6228017
657e9153688402f6bc3ada8829dc9a6e51c423226071b48832ca74155e7f37c0
7c1f3c187f6770443ea7bf26e1edf70c414b9e89047b212d8095f89a7b753a8f
da0157afb8d67dc84ada77ad75125b68e9b54d1a7955ea5c7f43efe8d5bb516a
4fe74b43ed46944db047410f0088c237f8d100a432765b9ede530e69bff808c8
ba18bdff165fa00c94656091a15e2fd3ed3c8fe506c387195788ff38bc287ff6
737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20
c7cfc6b5f44392fab6325178c48acf9dc514f222c6f4733f2cdad79472308c13
7bd753428891b47f9af35694f19ade609baf7daf289020581a745ef4a8da5278
fa7862b1d99e8e586c0c786ee56962fec16f28e966fbe0f0d4ce96b74e6121b8
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
`],
  ]],
  ['src/desktop/transfer/coordinator.ts', [
    [55, `
3b018e3ea6d2691d42ca2fa8b4c6fceaf32f1b51b3922e8b0cbf49fcb6ed6b91
5d0470ca64198cc4a7bf472845abaa2bb4361fb24fcf95d1b2c17b78aec42073
536d28b5b45a4cf15434aed751c3e2fd3165b872fe5b9d7af1a9aebacf51f969
ad4bd82ba88c3461befe364698257b4706b99f3284f46b57d3bf135b1f8bb054
ee1ab29542bcc70186a46efc7ac916b299d0913f0dbf6bb6248b41b7ec1e920f
73e5626e2e2907b166fe153b49b3e375d44ea1c8cbbec37a064ede689b21a809
c5e945f5d8fbb040a47d06d641d3b94dc0b4e2f5c94b504c223aa594409a6e5f
6ef48a1c2a56aeabf0db2a1f63570ca1fd9a2e22611f7d55ed2cad5c1ac89ac3
4279942eb409908d6c3a7908cc7104410ff34129ef0b65fccad6dd790f78676a
3510cc475772d483630ce0b4904d7a63daa58be57892ccc2255004d5765f4532
`],
    [69, `
385357e9e9bf3b033df867d1f02d22ef6fc2919220f6acd816b8799ae3c08b84
`],
    [72, `
cbbdef3cdb801c1b041e0a14e1f4e5b60b21016e7845f76abd5fb2756c9edce0
`],
    [77, `
ee8b8afce0836e6fdfdac02457fd36ac4fa3e9730413cc42fd28fcce4a4e4641
4b4f807db18a87172da633baf87d652a0752a8210b1d921a554e1d92905874aa
5279a153ca38767e964854e39af13fc9177ac5ad6e41d84a2fedae90ee058933
a585529cd6ae4293cf36989fa596a897af6ca85e790822a96046d349c3cbee18
204b7cb3d788ab09d9705fea39f7e92ee7a382da90602ea5b2f682e989aa8726
50a88117634d6e454ca48a35e3ffe6e9532d4027e66bdfb46091d7da3ac96931
794545e8594a9c54caf3d930f5f38a5001b73744ad7ea0ae340ae961374c895c
19248c4a3d78f52dac094f9ec0c4466d8a4396132795343cf35fded68cf5cfd3
996f2c42a1e23d4908bddeae1758e1b57ac0e1b4c671e906f868cd4abc914389
d022cda9d402a5d4b0625178b884cb82565c90ce606b2e02597845e36bf606dc
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
`],
    [89, `
a3d217fad685383ff5e43d59d5984742de7e431f4e8fa69120da57f93302e8d3
`],
    [91, `
eaab5551fdcc65e7cf9e07189c3f77e4de469440e471282985a2ac13ecaa6f06
18675999d5057a48f6014d50a5859f13befde74980e066d5c8f011869f86cdcc
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
`],
    [99, `
6987e7f74472b289e33f5d858d201a4846fb12878a788eede1f90b7f7c4499e6
194400ef0016e50b402813f9c86cb60ffe589830e3be53fa95d691666fbed2cf
ef357d6cab1fd6337a5ca25356fbacf389fd147892a351e6f530446e316b3394
15151adfa4e228ddfd481a455f32006cf660d2c606786861a04776d8672019e2
fd40d50a7bba1af2bf020d85c51ce3326bf920238f0bf717798c09069b5b70f5
737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20
35c04c723014ca9f1098c162259098217a3454645b3663afa6bb20a8e8b6f94e
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
ff8ad805a2175ab51df8b7acf95b0390c292e1e8ab05fbe74682d46f3d2af297
76f304c023581efc9a32a41c9d7b55b0d74a0a3cbf83e0f89964a04ae0c92332
6ee026ca49f9dffeb7f5eb45307736f9b6634716739df53e9fd9ff8fb21cdd52
bdb11eaacb8d63541fd415ba8aea02257c483c9457127b27d3d66a7bc8dc5ed1
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
b1d33b23741eecfda8337fad5af2301070bb96f6c9b37153530aa25a16bc7bbf
f17c763aa0ab54a12137a27003fdd0fbafc31b23b3a6ebe806d6834ba29e7b7e
37970bc7eebcd585727125371beaf933bb95dabbd623748435f0edb4533fe191
0eb2a27b37168beb4ba3bf406a91a7ff9eefac053e9f28a7cdd525c5a5304113
b1dffb6975be281f531f89e433c14bda7b014c1f1a026ca418c16f69aaf1c86b
ddf9f1039e18ee6d88bd719f3d13a793c00c4983c3e58f1d33c23f61ef9f6791
158905ec59cb7a575bf369383a748963656882374fec80cca569f14fc63dd473
95a96b241de5766b74fd41771ec5526a1566021ac6a9d6d657c2f384f3402f6b
d741583e3fdee8ec1f29e8ad7fccd5570e17d69261c9e9ea8bf4cab2508fa08e
54ac500c1eb633367d22f44021494458ea513b4a4e97eb7931c4216ce9058d4b
5c0254acd0251619029b7742ce33ed692f1099571cf182117eb4e87b71bcf031
593ab360d360881a36121e32d94c8c01eacd1c519e8f8fa5dcf7033f6fd5039b
c9c2ad3623b33da31b181c5ea22b00a0d6a92408a0b812869c52dfbea11ad320
02c078bf6b8b75cb01d6dd1de49d9b102ece8d84fe1134f55210c8cb559b0a3a
757297f7f2ae5c0ba9d1208de09d3310884c2e80c7670088f3b7039cec4fd8a5
a04932295c4b0fdb3eb8330be49c4d36887fbf2ac432f258fce98bb6378d5ba7
967592a281b67c9b806105ce65a1a886977994876bc0d56639b3535a23939edb
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
`],
    [134, `
9563f50430240bcdb9e7dc379c46d9dbc16097d77c1087b1c2aedc1e8bba5efe
c15b8d00ece0ed531871c9657ba4db6864863164a0ef2855c7ca15414a267883
`],
    [141, `
e649861e9cb3b009c4254841fc9f907eaec3e98d96ca02f255ae305056130c11
f214f9fcf895059e9d6c5d4da80a1015459c2bd8617541da833e96bda5c17ef2
27f14274591797ecd117b9a2ae4a7fd8e65cd322079d8abad09fa0e2f7bc84bd
9e375cb0143862dd5e985684721d7a63dbb4703b3c26c7f2f201a4a2fddb1544
d3b7a4d3f92d2b58112908a9c804c5e121b90b136e9367de4507c49b8bc18306
b09a562544afe4cf685cf9afe8d7032df4cb9b445343066710668b2d395ad5ba
88884e2aa2da6fae7471b5c027c275990696095d2a2b691ff9ab1b388d476f20
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
`],
    [163, `
3ea59767433e402ed37200905ff4bf4f55c6cda93bec97c8769bf4d020f00715
f3a6b0318571c2b9b8713e163745212415d1a52bcc5d3cd0a61815744bc7298e
ca487dee501df0fc4425fc181e0d1c72b23e96f2b8b04303329fa07cce66e0ef
a9370d212a41152ce76acb3f7e793e053e3bfeeaea1d8fc3824eb4cf12fd78a4
2e66679f954cab3dbb0f96110d592ece4eb2c07699b48aa85fb4aa1379241b04
ca9e27ea7c43a4f0907290eabaa394b1ec140a86e5cdef199146d0ac3507ac36
1343437a209c035b603818020738e0061c8bf2670ce131e6d52a19752419c296
a928dfb8a1d8449cb77d6a8cf86d544282934ac3533a5a0e55cf7c904e9d779f
737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20
`],
    [173, `
32dc3f011691f411b5fc7c089ea3e46c57ca21aea120590b4dc03191708f272f
f8e9dd23d5bae3e208ec27c02b78be00b4d7722fd8bcd300cf7bed0571d57538
72b4fcedd728b931eea88ecb7cfc9ef719f29f7c288ee83e9af4a6f014176178
816957a3721c6d0da82a8b595321a300f7c3fd0d70369a21ea29f41d4531cc44
3a87fec0088b6da1bd416902b25f06b2dcb391067e81aed553e17021e6ba4f95
2a1ad62d721e239e770228261fa9ca5a50f3dbb7b934525c8cbae17eae788498
468497a0ac8bafc5ec2416ab78f1e5e9744325ab31162d5483eb500d6cd141eb
77dca453cdf089187983a589036bdd1a2f99cd2c33de7b87e16406ab2f9e5adb
5f9baee50abd108d8e06d77c63566fbc33f64e7e1a2ad3e70b00ade9301a2ea0
d9853204f6b7e315e1f60b48a8b38d9af7669416f6cff082337ab78fa2474ca7
5c0254acd0251619029b7742ce33ed692f1099571cf182117eb4e87b71bcf031
`],
    [186, `
0a143f857af3abef5529448de28d024253a5acd8b452a13d42127a618752f1a1
ebefc3c5c47c9768dc813e0467cd7b0a6c090cf6e979ecb33f17bfa892d26498
f410017d5e5d722587727420207e35f5aedfe9f13d076acea0b605bce037ae7b
d69ac651bf9f8a90ac725c6b3aef87a7564ea2897335cb7b09b40a70efdbcbbc
4936f78999e0c615f52276a840900f17ea541dbe0f94b2fd5b464d0bf4d5ea80
83a9bda7951f36ad8e61fb23ad220b56385d9ba189e13fe2f14e58292fcc93fe
8ce90b3320ed6f9ab92bc00b9725628b5892661241207ec84a7cd82f674b603a
4374d33b745201af93633d47a09e2bcbd8f3ef06d026bdd58476a320992ce82a
8b79382087492f8509536bd2d6f101508e0f59e3e407cd40b8e753e6eb441143
8c3951a5c307ac1e329ac1d0d8548586739fe359371f10417db04e7e13a86ea6
229d4987245c9c8cf287376a7633fd5e57166719407f61ed843346befab80e8a
43b66b67d2dbe8d5ac9985178009ead745a8a679325c03d8877b37fc1aab6485
3665694b9d0a3df1475a074ab44da1f680413f74a2d609af98145558690cdb52
737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20
`],
  ]],
  ['src/backend/requests/ai-result.ts', [
    [5, `
e982a4b15987564c5f37eb3ab888ad39efaf336ea0133848b5530403ccbf79b5
`],
    [47, `
48ffbd6f45d811588628f4d76eaf78207bd3caedf8d8c17ff317a49ca05ee382
80e3e2e8015aee895fd0a77414de0e12874aa8c5b776116ecca4373026fb3d9f
f534c9718804bba5db722b9212e5938793f53126d6b703a837d636411ebdb4a4
42b19eb2851087ae07c45d32707a924234aa72b6a43df51d9e36d5d2b381336c
ce623112d2681848a35e07c3b4ae653e678c0be53e644d36311af3420fc83170
a5fefb2ec85c2f72ac7d58a36ee028a99261e7a4b11e35c9193b7431708c44a9
6d049d081b2afb5b613e9732014c61a6676e9056ef38d07652544a07313b54d0
84d46e9496b396c700abc06089a64592d3cbadf4fb13b92b9ebc28f80350b765
505b6ead0974f6478562e1be0b0eadebdffc08bc7ac12e740335d2b436e65674
db53310e1df44a0f595b0df8983f914e2039a529f338f293599b84406ae6bca1
28d86778615f6af47bb1bc4f40face756749768e5111f114cfa234a5060c25af
746f1762108e22e2d3ccf39313f8442211e94062d64879321ebe3d4551a201db
8006a438d7b9b81e353cf855bb24fdba79ddebfdab82fb2ca05752948f1969a2
8918205c87aec718d8ed26668abe0962b53a36e38887e5434ec02d59639e3ec1
bcaf21940463f8ebdcc1ca1cbf897036026cd71ed9c22b320bb9d91fe0bba831
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
`],
  ]],
  ['src/shared/app-action-wire.ts', [
    [92, `
1c5e6ce9b36c6611809526274e8d19500f90eca80ecf33a4045e54d452cc7f92
`],
    [97, `
1c3e57ac53f58c0afc11fe3fc1e19f91c849b76724d3cbf6e987ca531788e064
`],
    [102, `
eb4274e0c2cef635589807c4b79ade82169e53403f56454ced80f602155275a9
`],
  ]],
];

const [screen, coordinator, backend, wire] = pins.map(([name, ranges]) => {
  const source = readFileSync(join(copy, name), 'utf8').split('\n');
  return ranges.flatMap(([start, hashes]) => hashes.trim().split('\n').map((hash, i) => {
    const line = source[start + i - 1];
    assert.equal(line === undefined ? undefined : createHash('sha256').update(line).digest('hex'),
      hash, `${name}:${start + i}`);
    return line;
  })).join('\n').replace(/^export /gm, '');
});

// Load only pinned definitions. These fakes stand in for renderer and coordinator hosts.
let message;
let byteSize;
let connection;
let clock;
let delay;
let sent;
const load = new Function('messageOf', 'bytesOf', 'deps', 'Date', 'setTimeout', 'progressListeners',
  stripTypeScriptTypes(`
    ${wire}
    ${backend}
    ${screen}
    ${coordinator}
  `) + `
    return {cut, shown, shownTail, shownReason, pageOffset, pagedData, fitPage, safeOffset,
      fitsInline, slimFolderTarget, previewHead, previewForAi, itemForAi, slimItem, peer, errorResult, progress,
      PROGRESS_MS, AI_INLINE_LIST_BYTES, AI_SINGLE_ITEM_BYTES, AI_PAGE_MAX_ITEMS,
      CANDIDATE_TTL_MS, AI_FOLDER_HEAD_BYTES, SCREEN_COMMAND_DATA_MAX_BYTES, AI_RESULT_BYTES,
      SCREEN_CUT_MARK, SCREEN_EDGE_MARK};
  `);
const lair = load(() => message, value => byteSize(value), {connection: () => connection},
  {now: () => clock}, (_, ms) => { delay = ms; return {unref() {}}; },
  [() => { sent = true; }]);

const hex = s => 'x' + Buffer.from(s).toString('hex');
const word = v => typeof v === 'string' ? hex(v) : typeof v === 'boolean' ? Number(v)
  : Array.isArray(v) ? v.length ? v.map(word).join(',') : '-' : v;
// Enum words are passed as `raw(..)` so they are not hex encoded.
const raw = text => ({text});
const arg = v => v?.text ?? word(v);
const maybe = v => v === undefined || v === -1 ? '-' : v;
const rows = [];
const kd = new Map();
function emit(entry, args, original, spec = original, reason) {
  if (!Object.is(original, spec)) {
    assert.ok(reason, entry);
    kd.set(reason, (kd.get(reason) ?? 0) + 1);
  }
  rows.push([entry, ...args.map(arg), '=>', arg(spec)].join(' '));
}

for (const name of ['progress_ms', 'ai_inline_list_bytes', 'ai_single_item_bytes',
  'ai_page_max_items', 'candidate_ttl_ms', 'ai_folder_head_bytes',
  'screen_command_data_max_bytes', 'ai_result_bytes']) emit(name, [], lair[name.toUpperCase()]);

const cutMark = lair.SCREEN_CUT_MARK;
const edgeMark = lair.SCREEN_EDGE_MARK;
const cleanEnd = s => /[\uD800-\uDBFF]$/.test(s) ? s.slice(0, -1) : s;
const cleanStart = s => /^[\uDC00-\uDFFF]/.test(s) ? s.slice(1) : s;
const shownSpec = (s, max) => s.length > max ? cleanEnd(s.slice(0, max - 1)) + cutMark : s;
function strings(s, max, original, msg) {
  const cut = lair.cut(s, max);
  emit('cut_end', [s, max], Buffer.byteLength(cut), Buffer.byteLength(cleanEnd(cut)), 'split pair');
  if (max >= 1) {
    emit('shown', [s, max], lair.shown(s, max), shownSpec(s, max), 'split pair');
    message = msg;
    const asciiTrim = original.replace(/^[\x09-\x0d ]+|[\x09-\x0d ]+$/g, '');
    const same = asciiTrim === msg;
    const spec = shownSpec(same ? msg : edgeMark + msg, max);
    emit('shown_reason', [original, msg, max], lair.shownReason(original, max), spec,
      same !== (original.trim() === msg) ? 'Unicode trim' : 'split pair');
  }
  if (max >= 2) {
    emit('shown_tail', [s, max], lair.shownTail(s, max),
      s.length > max ? cutMark + cleanStart(s.slice(-(max - 1))) : s, 'split pair');
  }
}

function pages(sizes, offset, base, slim, single) {
  const items = sizes.map((size, i) => ({size, i}));
  const start = Math.min(offset, items.length);
  // pagedData directly serializes its inputs. Use actual JSON strings of the requested byte sizes.
  const jsonItems = sizes.map(size => 'a'.repeat(size - 2));
  const head = {pad: ''};
  const headSize = Buffer.byteLength(JSON.stringify({...head, items: [], nextOffset: Number.MAX_SAFE_INTEGER}));
  head.pad = 'a'.repeat(base - headSize);
  const data = lair.pagedData('items', jsonItems, offset, head);
  emit('paged_data', [sizes, offset, base], raw(data === null ? 'null'
    : `page ${start} ${start + data.items.length} ${maybe(data.nextOffset)}`));

  const build = (shown, next) => ({shown, next});
  byteSize = v => v.shown ? (v.shown.length ? single : base) : v.size;
  const page = lair.fitPage(items, offset, build, slim ? item => ({...item, slim: true}) : undefined);
  emit('fit_page', [sizes, offset, base, slim, single],
    raw(`${page.shown[0]?.slim ? 'slim' : 'full'} ${start} ${start + page.shown.length} ${maybe(page.next)}`));
}

function inlineCases(sizes, present, inline) {
  const items = sizes.map(size => ({size}));
  byteSize = v => v.size;
  emit('fits_inline', [sizes], lair.fitsInline(items));
  const {head, lists} = lair.previewHead({excluded: present ? items : undefined}, inline);
  emit('preview_keep', [present, inline, sizes], raw(head.excluded ? 'inline' : lists.excluded ? 'listed' : 'absent'));
}

function paths(defaultPath, path, bytes) {
  byteSize = () => bytes;
  const kept = lair.slimFolderTarget({defaultPath, path, root: ''});
  emit('folder_paths_kept', [bytes], 'root' in kept);
  byteSize = () => 1200;
  emit('default_path_kept', [defaultPath, path],
    'defaultPath' in lair.slimFolderTarget({defaultPath, path, root: ''}));
}

function preview(counts, next) {
  const items = next === -1 ? [] : [{size: 3000}, {size: 3000}];
  const [excluded, needsValue, projects, boards] = counts.map(n => Array.from({length: n}, () => ({size: 300})));
  byteSize = value => value.size ?? 100;
  const result = lair.previewForAi({preview: {items, excluded, needsValue,
    projectTargets: {options: projects}, boardTargets: {options: boards}}}, undefined);
  assert.equal(result.nextOffset ?? -1, next);
  const side = !!result.lists;
  emit('preview_side', counts, side);
  emit('preview_continue', [side, raw(maybe(next))], !!result.continueWith);
}

const kinds = [undefined, 'notes', 'boards', 'sessions', 'pane-sets', 'folder', 'skills', 'mcp', 'themes'];
const codes = ['failed', 'peer-offline', 'peer-outdated', 'denied', 'too-large', 'undo-blocked'];
const peerWords = {'peer-offline': 'offline', 'peer-outdated': 'outdated', denied: 'denied'};
function peer(connected, features, kind, full, participant) {
  connection = {state: {phase: connected ? 'connected' : 'connecting', hostFeatures: features,
    permission: full ? 'full' : 'read', participant}};
  let verdict = 'ok';
  try { lair.peer({}, kind); } catch (error) {
    verdict = peerWords[error.transferError];
    assert.ok(verdict, String(error));
  }
  emit('peer_check', [connected, features, raw(kind ?? '-'), full, participant], raw(verdict));
}

function error(transferError, appActionCode, code, key) {
  const result = lair.errorResult({transferError, appActionCode, code, i18n: {key}});
  assert.ok(codes.includes(result.error));
  emit('error_code', [transferError, appActionCode, code, key], raw(result.error));
}

function progress(cancelled, last, now, timer) {
  delay = undefined;
  sent = false;
  clock = now;
  const flow = {cancelled, progressAt: last, progressTimer: timer ? {unref() {}} : undefined};
  lair.progress(flow, 'test', 1, 1);
  emit('progress_action', [cancelled, last, now, timer],
    raw(sent ? 'send' : delay !== undefined ? `delay ${delay}` : flow.progressQueued ? 'queue' : 'ignore'));
}

// A preview whose items carry a theme (and a themeNames key): the host drops / nulls them and the verdicts stay.
function themedPreview() {
  const items = [0, 1].map(() => ({size: 3000, theme: {thumbnail: 'data'}}));
  byteSize = value => value.size ?? 100;
  const result = lair.previewForAi({preview: {items, themeNames: ['one'], excluded: [{size: 300}]}}, undefined);
  assert.ok(!('themeNames' in result.preview));
  assert.ok(result.preview.items.every(item => !item.theme?.thumbnail));
  assert.equal(lair.itemForAi(items[0]).theme.thumbnail, null);
  assert.ok(!('theme' in lair.slimItem(items[0])));
  emit('preview_side', [1, 0, 0, 0], !!result.lists);
  emit('preview_continue', [!!result.lists, raw(maybe(result.nextOffset))], !!result.continueWith);
  pages([3000, 3000], 0, 100, true, 3801);
}

for (const s of ['', 'a', 'aé한', '🦀', '🦀a', 'a🦀', 'a🦀b', ' 🦀\n', '\u00a0a\u3000', '\t\va\r\n', '\uFEFF']) {
  for (let max = 0; max <= s.length + 2; max++) {
    strings(s, max, s, s.trim());
    strings(s, max, 'Error: ' + s, s.trim());
  }
}
for (const present of [false, true]) for (const number of [-1, 0, 1, 1.5, 2 ** 53]) {
  const actual = present ? number : undefined;
  const value = Math.trunc(number);
  emit('page_offset', [present, Number.isInteger(number), value], raw(maybe(lair.pageOffset({offset: actual}))));
  emit('safe_offset', [Number.isSafeInteger(actual), value], lair.safeOffset(actual));
}
for (const sizes of [[], [2], [298], [299], [300], [148, 149], [149, 149], [2900, 2],
  [2899, 2], [3, 2, 2894, 2], Array(1002).fill(2)]) {
  for (const offset of [0, 1, sizes.length, sizes.length + 1]) {
    for (const base of [100, 2999, 3000, 3001]) {
      for (const single of [3799, 3800, 3801]) pages(sizes, offset, base, true, single);
    }
  }
  for (const present of [false, true]) for (const inline of [false, true]) inlineCases(sizes, present, inline);
}
for (const bytes of [1199, 1200, 1201]) for (const path of ['a', 'é']) paths('a', path, bytes);
for (let mask = 0; mask < 16; mask++) for (const next of [-1, 1]) {
  preview([1, 2, 4, 8].map(bit => Number(!!(mask & bit))), next);
}
for (const connected of [false, true]) for (const kind of kinds) {
  const needed = 'transfer-' + (kind ?? 'unknown');
  for (const fs of [[], ['transfer'], [needed], ['transfer', needed], ['other', 'transfer', needed],
    ...kinds.slice(3).map(other => ['transfer', 'transfer-' + other])]) {
    for (const full of [false, true]) for (const participant of [false, true]) peer(connected, fs, kind, full, participant);
  }
}
for (const t of ['', ...codes.slice(1, 4)]) for (const a of ['', 'computer-disconnected', 'computer-not-found']) {
  for (const c of ['', 'too-large', 'transfer-undo-blocked']) for (const k of ['', 'transfer.undoBlocked']) error(t, a, c, k);
}
for (const cancelled of [false, true]) for (const timer of [false, true]) {
  for (const now of [-1, 0, 199, 200, 201]) progress(cancelled, 0, now, timer);
  // Both ends of the timestamp domain in the progress_action contract.
  progress(cancelled, 1e15, -1e15, timer);
  progress(cancelled, -1e15, 1e15, timer);
}

themedPreview();

// Fixed cases (LMAPWXWY-T1): odd characters in every text input, empty lists. Lone surrogates stay host-side (KD-1):
// the harness reads UTF-8.
const before = rows.length;
const odd = [...Array.from({length: 32}, (_, i) => String.fromCharCode(i)), '"', '\\', '\u2028', '\u2029', '\uFEFF'];
for (const c of odd) {
  for (const s of [c, c + 'abc', 'abc' + c]) {
    for (const max of [1, 2, 3, 4, 5]) {
      strings(s, max, s, s.trim());
      strings(s, max, 'Error: ' + s, s.trim());
      strings(s, max, s, s);
    }
    byteSize = () => 1200;
    for (const [a, b] of [[s, s], [s, 'abc'], ['abc', s]]) {
      emit('default_path_kept', [a, b], 'defaultPath' in lair.slimFolderTarget({defaultPath: a, path: b, root: ''}));
    }
  }
  for (const wrap of [name => c + name, name => name + c]) {
    for (const t of codes.slice(1, 4)) error(wrap(t), '', '', '');
    for (const a of ['computer-disconnected', 'computer-not-found']) error('', wrap(a), '', '');
    for (const code of ['too-large', 'transfer-undo-blocked']) error('', '', wrap(code), '');
    error('', '', '', wrap('transfer.undoBlocked'));
    peer(true, [wrap('transfer')], undefined, true, false);
    for (const kind of kinds.slice(3)) peer(true, ['transfer', wrap('transfer-' + kind)], kind, true, false);
  }
}
strings('', 1, '', '');
strings('', 2, '', '');
byteSize = () => 1200;
emit('default_path_kept', ['', ''], 'defaultPath' in lair.slimFolderTarget({defaultPath: '', path: '', root: ''}));
error('', '', '', '');
for (const kind of kinds) peer(true, [], kind, true, false);
for (const offset of [0, 1]) pages([], offset, 100, false, 100);
inlineCases([], true, true);
const fixed = rows.length - before;

let state = Number(seed) >>> 0;
const rand = n => {
  state = (Math.imul(1664525, state) + 1013904223) >>> 0;
  return (state >>> 8) % n;
};
const pick = values => values[rand(values.length)];
const chars = ['a', 'b', 'é', '한', '🦀', '🙂', '\u00a0', '\u2003', ' ', '\r', '\t', '\0'];
for (let i = 0; i < Number(randomCount); i++) {
  const s = Array.from({length: rand(90)}, () => pick(chars)).join('');
  strings(s, rand(s.length + 3), s, pick([s.trim(), 'message', s]));
  const sizes = Array.from({length: rand(90)}, () => 2 + rand(500));
  pages(sizes, rand(sizes.length + 3), 100 + rand(3100), !!rand(2), 3600 + rand(400));
  inlineCases(sizes, !!rand(2), !!rand(2));
  progress(!!rand(2), rand(1600) - 800, rand(1600) - 800, !!rand(2));
}
writeFileSync(wirePath, rows.join('\n') + '\n');
console.log(`${rows.length} cases (${fixed} fixed odd-input cases) from pinned Lair lines (${[...kd].map(([key, n]) => key + ': ' + n).join(', ')})`);
