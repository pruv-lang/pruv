import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync, writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {isAbsolute, join, relative} from 'node:path/posix';

const [source, wirePath, seed, randomCount] = process.argv.slice(2);
// One SHA-256 per source line at Lair b7af0679.
excerpt('src/backend/file-targets.ts', 1, [
  "41faaeeab50c97cbb7c4b30ffa9c3db1917411325fae5f80ae8d924fa03654d3",
  "2d1e9aeac6f46de4d5cfc449de1a2aeecede93729eab31ab6472d46e168cc544",
  "aa46143f55888484625dd6b12e801b1f2833944762c252474c695f09f4342b32",
  "701e880473cd874d7f9c66a3a799fcdeaf249ecd6a3ad86a6455cfac803311c8",
  "2b6139af3428ae878d81fe7a55a3b3e97b6ce6f76119ac5cdb0f59b3811cfc26",
  "e43e105d655d90bb63038529710b354c6a3d4885951adc6e9ee8e6a2a5865e23",
  "fa9d16ea703d51426cdceb92313b4757417575da4b8c1078bc85f849a85e7dae",
  "f6caf2e01582321ca292bc552e016dde5b28b2d1e10f3eab1d3343b441a0ea62",
  "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
]);
const workspaceErrorLines = excerpt('src/backend/file-targets.ts', 10, [
  "abb289060aea21107c6bb96f57a2af6e834b439fa257cd668bd8f8c017340414",
  "49b1c98e0360428ca1ba4e1afa888316a828933cf7dcc90768e8f84165deaa1f",
]);
const targetLines = excerpt('src/backend/file-targets.ts', 40, [
  "df1f122eb058fed50c3c85ee79e76202f6e76000492b17a50ac6a0fd75f78b0a",
  "907b6bef14cad79b5d3eae89b874c18911aaf89838681cd6087490a1fb7f6abc",
  "4c0c19c86576d7863e619503eb5ccbf6cdbeae5eb3475bb3c79f50872bceffb9",
  "372d445f6be7009edc980a7df0460676b81142919463a99a06bff3bb21983d13",
  "549db7b0cbf6ea1592871830d4347987a6ca84db46b81d801e1f216660ad1492",
  "9f7859aaeab92a67186eec0237ed43fbd6928b9acd5e918afa68c5a009538950",
  "737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20",
  "2c68af15ac82bdb002726f24dce10d5eded7a6f980b118c7aba241a83e1db975",
  "3387b340c45ed4b20f832211d5198e4eb8c77a503f3cc2f1d1bad26049a3aa2a",
  "a23d503549f7edf4f07ef72e271d31d51290b8c60c4999efa3036cb15c32a87e",
  "c3c6c269cdeae650308649f43c99a969f6c8fa34c712379f90123751ebfbba35",
  "7b8245dadbb552bc2068c4429734c523f18043d034c1e0e36b802912acbde942",
  "4ee32d8cae3772f78bd66f768afdca628d6d8700a5d5d0e152719e67cad4e224",
  "737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20",
  "7188e84bb6310bbf8ebb4c62f952e24912a4955dac0c2c2bb1bfae02c85b8d49",
  "2a5612cfa112158c751b0c8b941a37c39eda89821ece9f070c4229ada80936d0",
  "77fdff1d0d9b6ac8a0fe939fcf1cb846b955412cb9cb8e758de08b20f892397c",
  "4df7b5cc489d631400d39c9557b59ab3128e1a3209a1d03c8f50e635bbdac1fd",
  "b97d39bda79b4bae053bbca6a9a4649d93f58646af4f4ea280d7aa99019bfe50",
  "43c0732ec9896b10bcae932a0eec188699cef0879550582caa42be5a287a987f",
  "5aa68a55296a44c53ca51510f879df5eb9b14a29d1b31ccf047808fdeef8f73f",
  "6e974e4f2e2225a6185978aa31363b2ddefe9798f90e81e93a3e005aa0391aa3",
  "ad2cfd7c30f8dfc0ee1187bb7f65dcab87a97f262d46f28b15bbd73d1591496b",
  "50bd9631eb2fc90f6ad7adf2be5efda98d7fd72f5f6733b7d457c3da590e3ea3",
  "27edb1150691f8158ccfd3539887979dd5600935a6ab92140f9506f3233ae089",
  "b1d50d2e4fe3e29fe8974d1ff8c73a7ac40e66bbfa8500bfe7e5b9487398caca",
  "737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20",
  "33d68266abcc043728e6733b2377f0726bedf85b16a514befe34c207f5c06b9d",
  "5dd56dcbdec0df6c664efbb6003627c32d52e4a0504fac08fa8cf22bb66ae1e7",
  "312f85513bcc9bf7beb002bd4885c3c92174d3afb00048b121b96cd1970dd4fc",
  "4340d19f6abc80d950ed6bd38a1e5312ff9ecbb7e54ce582ed9a42b7e1fd4a9a",
  "1ba035b0e5bd4f425cef5e120fd188a7f97f08b8e9c6924fa5a7a41cae25a569",
  "9906c37be90b8c33586b07db6311a2a764ac56902104f1302827cac66e44d99d",
  "ad2cfd7c30f8dfc0ee1187bb7f65dcab87a97f262d46f28b15bbd73d1591496b",
  "32895ab088b4440b0769b584975060088aa61407d3edb71757f22b2b8ab7396f",
  "c1c7b1838db616bfdc805604f3f86c78e41f58dae1c17dd80267531028a85ae4",
  "fd0183a2f492d3c0ef97542e15545a5870c3e3a9fdb277b8b8c019c618b56b5d",
  "59fd2d776fa59b47ba0dd2d675213ba8699f450d2d13a1bd7bcde55c4f932571",
  "29deb36538bda5ed3cab8deaec03b2482d67d5fb9f36d59a8f9f451896e7d232",
  "531a3010383b5172b4547ff60e37de4dd9a933cdc8d7cec0a061ee7f425056e0",
  "737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20",
  "f7131b481e28a4d1944e3a58583026626b17d62bb397eb73cc33c14a80832936",
  "a2a6da98c4768a8c00c9cf54c913e8f1d8110397820fd92ec2e0811c55767f35",
  "8751c4c22eb7af881d4b9f452481144439f80668186acd423f45a397bf55927c",
  "4869657781a714d3a8f711cb83a12ab6db58c57130e05468669bea7920f16395",
  "8ebf4c08f2c63ebd90bafdc09df2cf923eebf2cdac07a1da158d8ea76232c858",
  "4ce2a4cbef2d233423b6daef66b37100719975b68399c3f4fdf58d71346edba3",
  "6bc35de3ab6933ca97a182abcd66feec2d1a51f61e0e1fdd8e041fa55201957d",
  "4f571bfe884c0bf98b7e1667095abbcc14b4f17ceed7cfacf2d438ab4cf5524a",
  "737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20",
  "d9e722e5ae4014bf77caa308e525f2bade7aa297578546f8889a8940002f7a35",
  "b304a6638a1b574216d7fbef4d935e11ff61017e769323450c27f4dda3c9a616",
  "7fa75771c51e370279caef5a0756d3c36f94587df555686241aef6b208d381b9",
  "f5a6b2f0cf85b5a32ecec6ac51a418598ebdc1a4ce6a9c604a7551a9006d19e6",
  "7b4d4ad5595ec525f0c143d04e0f47ba485950432dc682ad5859146b1258f303",
  "a36dee5ea3c98e51e407e2f7765f33c9ab2a81b5c8b2ae07f1d93d044afa6757",
  "737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20",
  "bbb77cffd3b3e99d9abfcd81ae8175f3f830325ac54c0e37c976a1b93dfd7511",
  "4253cbac3dea5316b880a3d02940663cef9285a0392a75647bb56b0ab229c959",
  "0c4654627ed1ba222c4fde79c7b1fda78d90146082e337263c225d58cf8bf6bf",
  "3ef55d670e3e7995637eb0fcc568c67eeaa193a0a8821357697adaaa03289086",
  "d7bb3bf5c7f5e4a2685faf9f2499e904dbd6119809363f875b3f8f21d8beea33",
  "dce9c90bae87b90af4b4bb778cb62ce21bf2e71adb4d984701436aa9663f7129",
  "092f683e62ba49c2a40c5b9f4abc3218d97cbd0f5900666983efccb1c5a35d4e",
  "2cc565a8db1c363f546b69d879e3553f85800330b110f04c8bd895def1d59e4b",
  "82f35f36b4743772bd43db07ca6739d0a2df21175e27ee5a3bd32ad98c331084",
  "c46d094aab342558b2d9e858287b191ce67bbca27cfc6ca122122bc2ec79c159",
  "6d6562992b56c17b0189316e6d4bae91139b7892febc44ab44c3fb0ee7288824",
  "c44b265c6834674796b6803dbb94509106b669f717453b4ead532e472ee0b0df",
  "5e60e81675c80fe978c152b35dfed7525aa26455dd6dca7e5ef427c6dd867650",
  "bd9136092daf4a1fd3785346cc840295693d22b80dab8d564795bdae8763b54a",
  "275a923163c40021b18d55557a9627fd01a87b44bc2258b504d65c31f5e06a9d",
  "17398a2e6ea628f358097601e8e2044993d277d0203ceb89414c86623d2908cd",
  "181c55c28846673a09ce383ca01b582ba31b65974f3c1458e3570bcb3ee87305",
  "8ae38785e7d703733aeb1a4843564a1edfaadf7b5a5f27a9ed0b4e1524dd5d37",
  "1ec68a3ba3f1d760bd0800098aee9179dfb7e81f416c7849ae0bfc099a5407b7",
  "737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20",
  "04a8818cca27b0f1a21eaffd1d73cbeac55c522eafcc6b5769182f70acd5f635",
  "e17091907760d5580a5b7df159dee7ecc6ee8e4fb69cbc76466faef7ce7ac281",
  "5c83786883d2ab8632bb4afddee32531a7580b13bd1d409775ce8a11c0696351",
  "20c3c06eb8bee084ff60866b5a0dff8e500a8e9c311a927cfb993c479a22a690",
  "f0fe27ea4fcda49c1c3a7710d0c1570bf22065260960085c82266344ae6b4a4b",
  "ae192e986a06b67b5107c0c431bd1d1002a05705d0838f0c7686f89a322c7d0d",
  "c9df635f8cb5767c978a9e8ef1f8594372285b6510d6fb1f4c42986bdeb79704",
  "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2",
  "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
  "8d64a30d9de151b649006a1d9871037ac5649ab6162ea5d7fd77c54fed07b155",
  "62291123f79500a4078be9629b9ab08fea2ebea11ba5ab371cf632bfdc13cbff",
  "216dbff31afef17e85b7f6c5fe3cc4162077f8fc052220babc990b2969ff7c1f",
]);
const identifierLine = excerpt('src/backend/requests/common.ts', 71, [
  "183ae81f8d47c853975466302679e53398a8a480e5c5627408e88e64cdec1cc3",
]);

function excerpt(path, start, hashes) {
  const lines = readFileSync(join(source, path), 'utf8').split('\n');
  return hashes.map((hash, offset) => {
    const line = lines[start + offset - 1];
    assert.equal(createHash('sha256').update(line).digest('hex'), hash, path + ':' + (start + offset));
    return line;
  }).join('\n');
}

const stubs = `
const wire = key => key;
class WireError extends Error {
  constructor(key, message) { super(message); this.key = key; }
}
let world;
const existsSync = () => world.replyExists;
const outsideRel = rel => rel === '..' || rel.startsWith('../') || isAbsolute(rel);
const replyPathAbsolute = () => '/reply/local';
const replyPathElsewhere = (path, _base, roots) => {
  roots();
  return world.replyElsewhere ? '/reply/elsewhere' : path;
};
const replyPathRoots = () => world.replyElsewhere ? ['/elsewhere'] : [];
const systemTopLink = path => path;
const generatedImagesRoot = () => world.rootOk ? '/generated-root' : null;
const resolveReplyImage = () => ({path: '/reply-image/file', root: '/reply-image'});
`;
// The pinned range ends inside the next declaration's doc comment.
const [identifier, fileTarget, setWorld] = new Function('isAbsolute', 'join', 'relative',
  stubs + stripTypeScriptTypes((workspaceErrorLines + '\n' + identifierLine + '\n' + targetLines + "\n */").replace(/^export /gm, ''))
  + '\nreturn [identifier, fileTarget, value => { world = value; }];'
)(isAbsolute, join, relative);

const wireCodes = {
  'wireExtra.files.openCheckFile': 1,
  'wireExtra.files.openCheckPath': 3,
  'wireWork.workspace.noneChosen': 4,
  'wireExtra.files.badRequestNumber': 6,
  'wireExtra.files.conversationMissing': 7,
  'wireExtra.files.badAttachmentNumber': 8,
  'wireExtra.files.keptCopyMissing': 9,
  'wireExtra.files.requestMissing': 11,
  'wireExtra.files.attachmentMissing': 12,
  'wireExtra.files.foreignConversation': 14,
  'wireExtra.files.notMadeImage': 15,
  'wireExtra.files.codexImageFolder': 16,
  'wireExtra.files.replyPathMissing': 25,
  'wireExtra.files.notResultFile': 27,
};
const messageCodes = {
  '답 안 그림은 미리보기나 사본 저장으로만 열 수 있어.': 18,
  '답에 적힌 경로는 미리보기나 사본 저장으로만 열 수 있어.': 24,
};

const rows = [];
const counts = {I: 0, P: 0, F: 0, W: 0};
const outcomes = new Set();
const row = (kind, ...fields) => {
  counts[kind]++;
  rows.push([kind, ...fields].join(' '));
};
const hex = text => 'x' + Buffer.from(text).toString('hex');
const field = (obj, key) => !(key in obj) ? '-' : typeof obj[key] === 'string' ? hex(obj[key]) : '!';
const uuid = n => 'aabbccdd-eeff-0123-4567-' + n.toString(16).padStart(12, '0');
const [sid, tid, aid, other] = [1, 2, 3, 4].map(uuid);
const attachments = (ids, tag) => ids.map((id, index) => ({id, path: '/' + tag + '/' + index}));
const gen = '/generated/item';
const res = '/result/item';
const checkpoint = '/result/checkpoint';
const deleted = '/result/deleted';

function worldCase(value, options = {}) {
  const w = {
    workspace: true, session: true, kept: true, turn: true, foreign: false,
    rootOk: true, replyExists: true, replyElsewhere: false, view: true, copy: false,
    keptIds: [aid], turnIds: [other], steerIds: [aid], pendingIds: [],
    excludedIds: [other], queueIds: [aid], generated: [gen], results: [res],
    checkpoint: [{path: checkpoint, kind: 'added'}, {path: deleted, kind: 'deleted'}],
    ...options,
  };
  const turn = {
    id: tid, attachments: attachments(w.turnIds, 'pool'),
    steers: [{attachments: attachments(w.steerIds, 'pool')}],
    generated: w.generated.map(path => ({path})), resultFiles: w.results.map(path => ({path})),
    checkpoint: {files: w.checkpoint},
  };
  const session = {
    id: sid, projectPath: '/project', turns: w.turn ? [turn] : [],
    pendingAttachments: attachments(w.pendingIds, 'pool'), excludedScenes: attachments(w.excludedIds, 'pool'),
    queue: [{attachments: attachments(w.queueIds, 'pool')}],
  };
  let phase = 0;
  const deps = {
    workspacePath: () => w.workspace ? '/workspace' : null,
    session: id => {
      const found = w.session && id === sid;
      phase = found ? 20 : 21;
      return found ? session : undefined;
    },
    kept: id => w.kept && id === sid ? {files: attachments(w.keptIds, 'kept')} : undefined,
    foreign: () => w.foreign, checkedProject: path => path, dataDir: () => '/data',
    codexHome: () => '/codex', replyPathOf: () => '/reply/delegated',
    fillTurn: () => {}, sessionList: () => [],
  };
  setWorld(w);
  let code;
  try {
    const answer = fileTarget(deps, value, w.view, w.copy);
    const path = answer.file.path;
    if (answer.sessionId === null) code = answer.root === '/data/transfer/out' ? 2 : 5;
    else if (path.startsWith('/kept/')) code = 10;
    else if (path.startsWith('/pool/')) code = 13;
    else if (answer.root === '/generated-root') code = 17;
    else if (answer.root === '/reply-image') code = 19;
    else if (path.startsWith('/reply/')) code = 26;
    else if (path.startsWith('/result/')) code = 28;
    else throw new Error('untagged oracle return ' + path);
  } catch (error) {
    code = error.key ? wireCodes[error.key] : messageCodes[error.message];
    assert.notEqual(code, undefined, error.stack);
  }
  outcomes.add(code);
  if (phase) outcomes.add(phase);
  const object = value !== null && typeof value === 'object';
  const raw = object ? value : {};
  row('W', +object,
    ...['transferPackage', 'workspacePath', 'sessionId', 'turnId', 'attachmentId',
      'generatedPath', 'replyImage', 'replyPath', 'resultPath'].map(key => field(raw, key)),
    +Boolean(raw.delegationId), +w.workspace, +w.foreign, +w.rootOk, +w.replyExists, +w.view, +w.copy,
    w.session ? hex(session.id) : '-', w.kept ? hex(sid) : '-', w.turn ? hex(turn.id) : '-',
    ...[w.keptIds, w.turnIds, w.steerIds, w.pendingIds, w.excludedIds, w.queueIds,
      w.generated, w.results, w.checkpoint.map(f => f.kind + ':' + f.path)]
      .map(items => hex(items.join('\n'))),
    phase * 100 + code);
}

let state = Number(seed) >>> 0;
const random = n => {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
};
const pick = array => array[random(array.length)];
const bit = () => random(2) === 1;
const idCase = text => row('I', hex(text), +identifier.test(text));
for (const text of ['', aid, aid.toUpperCase(), aid + '\n', aid.slice(1),
  'g' + aid.slice(1), 'é' + aid.slice(2), 'K' + aid.slice(3)]) idCase(text);
for (const index of [8, 13, 18, 23]) {
  idCase(aid.slice(0, index) + '0' + aid.slice(index + 1));
  idCase(aid.slice(0, index - 1) + '-0' + aid.slice(index + 1));
}
for (let i = 0; i < 64; i++) {
  const text = uuid(random(1 << 24));
  const pos = random(text.length);
  idCase(bit() ? text : text.slice(0, pos) + pick(['Z', '-', 'O', 'é', 'A']) + text.slice(pos + 1));
}
const pathCase = (text, absolute) => row('P', hex(text), +absolute,
  +(absolute && text.length <= 32768 && !text.includes('\0')));
for (const char of ['a', '한', '😀']) {
  for (const length of [0, 1, 32767, 32768, 32769]) {
    const remaining = Math.max(0, length - 1);
    const text = length === 0 ? '' : '/' + char.repeat(Math.floor(remaining / char.length))
      + 'a'.repeat(remaining % char.length);
    for (const absolute of [true, false]) pathCase(text, absolute);
  }
}
for (const text of ['\0/abc', '/a\0bc', '/abc\0', '/한😀', '', '/', 'relative', 'C:\\folder']) {
  pathCase(text, isAbsolute(text));
}
for (let i = 0; i < 64; i++) {
  const text = '/' + Array.from({length: random(40)}, () => pick(['a', '한', '😀', '\0'])).join('');
  pathCase(text, bit());
}
const poolCase = (ids, id) => row('F', hex(ids.join('\n')), hex(id), ids.indexOf(id));
for (let size = 0; size <= 6; size++) {
  const ids = Array.from({length: size}, (_, i) => uuid(i));
  for (const id of [...ids, other + '0', '', aid.slice(1), aid.slice(0, -1), aid + '\n' + other]) {
    poolCase(ids, id);
  }
}
poolCase([aid, other, aid], aid);
for (let i = 0; i < 64; i++) {
  const ids = Array.from({length: random(7)}, () => uuid(random(7)));
  poolCase(ids, uuid(random(8)));
}

const withSession = extra => ({sessionId: sid, ...extra});
const withTurn = extra => withSession({turnId: tid, ...extra});
worldCase(null);
worldCase(42);
worldCase([]);
worldCase({transferPackage: aid.toUpperCase(), workspacePath: null});
for (const value of [null, '', 'relative', '/a\0', '/' + 'a'.repeat(32768)]) {
  worldCase({workspacePath: value});
}
worldCase({workspacePath: '/'}, {workspace: false});
worldCase({workspacePath: '/' + '😀'.repeat(16383) + 'a'});
for (const turnId of [null, '', 1, tid.toUpperCase()]) worldCase(withSession({turnId}));
for (const options of [{kept: false}, {keptIds: []}, {}]) {
  worldCase(withSession({attachmentId: aid}), {session: false, ...options});
}
worldCase(withSession({attachmentId: ''}), {session: false});
worldCase(withTurn({attachmentId: aid}), {session: false});
worldCase(withSession({attachmentId: aid.toUpperCase()}));
worldCase(withSession({attachmentId: aid}), {foreign: true});
worldCase(withTurn({attachmentId: aid, generatedPath: gen, replyImage: {}}));
worldCase(withTurn({generatedPath: gen, replyImage: {}}), {foreign: true});
worldCase(withTurn({generatedPath: gen, replyImage: {}}));
worldCase(withTurn({generatedPath: gen}), {rootOk: false});
worldCase(withTurn({generatedPath: null, replyImage: {}}));
worldCase(withTurn({replyImage: {}, replyPath: 'r'}), {view: false});
worldCase(withTurn({replyImage: {}, replyPath: 'r'}), {view: false, copy: true});
worldCase(withSession({replyImage: {}}));
worldCase(withTurn({replyImage: {}, replyPath: 'r', delegationId: 'd'}), {turn: false});
worldCase(withTurn({replyPath: 'r'}), {view: false});
worldCase(withTurn({replyPath: 'r'}), {replyExists: false});
worldCase(withTurn({replyPath: 'r'}), {replyElsewhere: true});
worldCase(withTurn({replyPath: 'r', delegationId: 'd'}), {turn: false, view: false, copy: true});
worldCase(withSession({replyPath: 'r'}));
for (const path of [res, checkpoint, deleted, 'absent']) worldCase(withTurn({resultPath: path}));

for (let i = 0; i < Number(randomCount); i++) {
  const value = {};
  if (random(12) === 0) value.transferPackage = pick([aid, null, 'bad', aid.toUpperCase()]);
  if (random(8) === 0) value.workspacePath = pick(['/workspace/file', 'relative', null, '/a\0b']);
  value.sessionId = random(8) === 0 ? pick([other, 'bad', null]) : sid;
  if (random(4) !== 0) value.turnId = random(8) === 0 ? pick([other, 'bad', null]) : tid;
  if (random(4) === 0) value.delegationId = pick([false, '', 'd', {}]);
  if (random(4) === 0) value.attachmentId = pick([aid, other, 'bad', null, aid.toUpperCase()]);
  if (random(4) === 0) value.generatedPath = pick([gen, 'missing', null]);
  if (random(4) === 0) value.replyImage = pick([{}, null, 'image']);
  if (random(3) === 0) value.replyPath = pick(['reply', null]);
  value.resultPath = pick([res, checkpoint, deleted, 'missing']);
  const ids = () => Array.from({length: random(4)}, () => pick([aid, other]));
  worldCase(value, {
    workspace: bit(), session: random(4) !== 0, turn: random(4) !== 0, kept: bit(),
    foreign: random(6) === 0, rootOk: bit(), replyExists: bit(), replyElsewhere: bit(), view: bit(), copy: bit(),
    keptIds: ids(), turnIds: ids(), steerIds: ids(), pendingIds: ids(), excludedIds: ids(), queueIds: ids(),
  });
}
assert.deepEqual([...outcomes].sort((a, b) => a - b),
  Array.from({length: 28}, (_, i) => i + 1).filter(code => code !== 22 && code !== 23));
writeFileSync(wirePath, rows.join('\n') + '\n');
console.log(Object.entries(counts).map(([kind, n]) => kind + '=' + n).join(' '), 'seed=' + seed);

