import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync, writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {join, resolve} from 'node:path';
import {parseArgs} from 'node:util';

const {values: options, positionals: [wirePath]} = parseArgs({
  options: {'lair-copy': {type: 'string'}, seed: {type: 'string', default: '2026'},
    random: {type: 'string', default: '2000'}},
  allowPositionals: true,
});
assert.ok(options['lair-copy'] && wirePath, 'usage: judge.mjs --lair-copy DIR [--seed N] [--random N] WIRE');
const seed = Number(options.seed);
const randomCount = Number(options.random);
assert.ok(Number.isSafeInteger(seed) && Number.isSafeInteger(randomCount) && randomCount >= 0);

// Lair 417befa1, lines 37–125, hashed without newline delimiters.
const hashes = [
  '4705988938d955d181bcb8255acccadbc58d6fa6f80ae0be7f7e69f80d71c08e',
  '7dbc85c7e5d56741e125761cecb394ffd3a61e9d86b5be52c3ef65ff94b34dce',
  '2d1d191187b38bd14d7cfa829236e76a7c0074d1b200f0206867033c82fe1cd3',
  '4e9e531c633f92b2027298c362e59ec6b785ecae1bd56e6b101ebbd2ea720db6',
  '848a29f3b716dd62f59d6a04500b44427d23125effe6771aab3fee2799920701',
  '47485c7fe6cb068ac6095bf679db37aeadaa997140cd928b12daabb4b16d13e9',
  'ef1d081de065f2a87660cddc8f0b264bc867a0e2372c8d0107ffe5a2b6436705',
  '8da094a20ef786f283ff5c70d079785fa7d39ce90c5f9c53cf1a8bab60bb3680',
  '691c39b62486628bfb70bcc40cb904f300e0ae3a2e022cd9ca5307c7a84db778',
  '8e0a77ab2e5031cafe314c069c5ed621efc7792bbd54b8866ad682048ad7d7fa',
  '2ecfde8cecac287066575777b0376cedad68e01b05b92da4c7bcd474f26e5595',
  '57591340a68d8ef815b548b483d7c074354830f64bad54bb37073d03bd22c6aa',
  '76d09a2cbf20e54e5941e314e49f959e3c683f8f8762ff0eb7a2e08d32a3f157',
  '2cf2fcbc19f6bf7c21d1a49f23026d70cab3d3dc7ef65ff0f6c7a10ec9b04d91',
  '75fd69bb60c3e1bb11a60e92036dab798729046af2ff1f9f3848a1d5c68a1503',
  'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
  '5139170fcf0aac9178118b9375234d5fee0a1e1d0ea9e046c0305100ec817b22',
  '0083550cf92e5e36c8346934253bce12b378bc3706ac26b3d392f9f5ad265f94',
  'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
  '8181bceb691b040904919b34b2b213082031e5c8d692f2cf6e5a19034d58caa3',
  '9b8821ee6195f0ad0583559979e1fddd62aff2ddeb23000dfa43eeb5abe5f7d3',
  '6280b20523c1302e7ec76425d4c30cc33160d22b319d8ad5abfc4747be0eb1f1',
  '107129c6a74bef8969b603bd9bd8cc89b2c0f500de808cd49dafc90a9eaee9ad',
  'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
  '8d64a30d9de151b649006a1d9871037ac5649ab6162ea5d7fd77c54fed07b155',
  '35ae8471e13cd4d33842b6c4bb875759d3fba8f6b40bac70b48f4d42a762941a',
  'e673556b244eafdbff44254218034dd5a80fd4dec84839cafcf43fad9ded8104',
  '4962d93c7ed03d9e81e69cac9f6d829b0097c7866f71f0abf29d993f70b7f464',
  '0d81066b8eac7fe3f272e1d95eb023543952fdf81d1cc368f2505e2c8ff05ef7',
  '46942b5825df4bfbb67dbe01d40ae9cdbc1e003ba748c205114c0deda9d6ae03',
  '533a9f1155720e5ec0eeca021f8c261af4cac8d334f12b856f2c8f3941a2c611',
  'abf7fb1a739212602ddcb6fd63e9aea4a4384666105776a1587ed26bb94dca13',
  '4274646d70475b4a4dc6f2b000c102c7c5b2d33663eda3e3c2fa477124cee9d5',
  'bd604f3032e49889d0487bb334e8cfcfd6eb043569efd7a55342c286b077a780',
  '1750a936a85db7e2371a92b50d8b6bbb82a100f54b7c0ff7ce63ecaa060d05d3',
  'a21da758729f2f2dfa7bb1197c5bf7806c389f61898368cc83288dcaf73f2a4f',
  '69ac0543ca2f54674b35e7d52ced042fb3ac7ffb941dacddaef379e042885788',
  '303648e48ef69dcdf057a1e3d53825354f86b954ef9e722033036a34a98eef2a',
  'c0755fbc896b4410cec1e26661976a30581418032350f6ae4059dbcecb5a9441',
  'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
  'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
  '8d64a30d9de151b649006a1d9871037ac5649ab6162ea5d7fd77c54fed07b155',
  '511b3fecac07c3fa238759955d6b770c4e5f104653bc838150cea60f826f5a9e',
  '529d783c90df3dd95b01b47d49147c419ac68182846dc6fda80b879e47f606ca',
  '533a9f1155720e5ec0eeca021f8c261af4cac8d334f12b856f2c8f3941a2c611',
  '171d98592fbbd4c413942e276b218b5f03d033f079bedcef77c563315f5e9e12',
  '025abd815f52c16b78f4356ac21fafcd689d711c5f0848573fb7c75055ba7f34',
  '346b5d4d44f348c1d7544f5bd51aad5f0069aa3bce3c0a21f721714dc75a6a93',
  '0cb1598b2cd7a656a64996baf4b452bb3b5bbe2677b2fd04505a0d0efbac91c1',
  '4d313f97c8b774fdbfe9a88801a86257f3be78facffeb388ca99ac8ad5401916',
  '2773ca11c95c2edb0d055a4f2d6c6677264a3cc01b514156ccf3892f6b585a7e',
  'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
  'fafc3a904f17d8fbcabdaf2dcd452c56799a2f8b57dc6c0b5726125f4ae3e91d',
  'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
  '26387a85904204110991377889afd8067b71dfa2483f2ec000347b1db0ca15f8',
  '58d3b08af6b0238bcd7c64cb790e107a0ca4654c2a7cb3976ca5c2bae889aa4a',
  'd48918bd338d06cd5c723a1feebe83e98adaac8088b6479128e91b7f8cbe5995',
  'f3c161eee19d52674ca1696619766c8cdaa21c41e09c44ca26b1edba120f2de8',
  'b60f6cb4a7fa2532d26827b0fc5f92c8d9ea1804b1d408a080133467f06284bd',
  'b045868befdc0d32fc5a37dd624e445769bb422d3d16f3cd6e9ec78596acd187',
  'cfc8671e6befbc64a2fb7a64c983b928e79cb2745fd9cae4ecd133851d7f64e5',
  '0c9223a218ebeaa66dcd8e9a31de07fbba30737e88b751c5b209fa6a62fb6031',
  '44016a78e114503827ccb1fe700fede01b20c1e90ae69b87d0895989c499c481',
  'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
  'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
  '8d64a30d9de151b649006a1d9871037ac5649ab6162ea5d7fd77c54fed07b155',
  'a7eb00e0b95af31c7b97e048d9c2a3d52b400468ed44e981b0839ff3834a81f1',
  'bec321f19b7b4a2498ab3b60db44b311a4aca68021b6ef309fd1f6986d404f06',
  '533a9f1155720e5ec0eeca021f8c261af4cac8d334f12b856f2c8f3941a2c611',
  '18de7b1181169665ab403c9f81e1f2d055da21afc876ac29586071bb44c4886c',
  'd48918bd338d06cd5c723a1feebe83e98adaac8088b6479128e91b7f8cbe5995',
  'f64ded4e996d62c26b15e899adfadfe92199191eafab09b5089048c7a6f26e4a',
  '42b1221d3673a1f196a3089866a60d006cc197c942cc9130ea0ead51d910de1b',
  'ba4e90dc74ca974220bd07297770c00505e810851e4bf4e1c2cfab32307b60bd',
  'ca8d924cfb570d7e0dda3a6a8fedcf029520f63134df11ae8a9589c086ce03a3',
  '1fcfb5e421e0ff2399faa69ddc820ea954bc43fa59ca885fd6cd1aeaae57a902',
  'ef3e19535266e33e2f099d9023746ffbe28e1e65a96bcddee3ee35011a46c4b2',
  'ac1948b830d465bcc2b4bf41d8afcf2c6f3203afc7868678c0a18e25e409152c',
  'f3c161eee19d52674ca1696619766c8cdaa21c41e09c44ca26b1edba120f2de8',
  '0e5ff99d99dc470cb3aa22060ec9242327fbe51b287d5e556739bec1532304e1',
  '88302d295f8eb286907dcf587f1f3ba964ab2dd271df9c6ccff55049c91064e3',
  '0ff9b2c7d813bc19120ffc3104837201c14957d4a5d005e8ed47f4aac3e17005',
  '43c6abc6ac61f813b3de1cbf7381c5e6f14c458e24ab64bac5ccf9cf37026a1a',
  '88e1eb0aa6dcad24482c3133408bb8ba4d6efc4aea1ef5dc44c31709ee6ac60b',
  '3f7973e57b39457094b0f54d67180fcee334a403d75f2fbe3a651e5eecdd86e7',
  '034519193983fa359c8e8c1dd1e5c8866e398b06f48e029aa45fc0238493bcd8',
  'f4b94fa0bb13a680e38864dd525ee7931a63fb8d0152d80798468e2cfe957552',
  '135e79442341a6f71e34327737f90911836fb4887d2312493e51b519f1e1adb2',
  'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
];
const path = 'src/backend/grok-worker.ts';
const lines = readFileSync(join(options['lair-copy'], path), 'utf8').split('\n');
assert.equal(hashes.length, 89);
const excerpt = hashes.map((hash, offset) => {
  const line = lines[36 + offset];
  assert.equal(createHash('sha256').update(line).digest('hex'), hash, path + ':' + (37 + offset));
  return line;
}).join('\n');

const calls = [];
const R = {
  textOnly: 'T', toolUnavailable: () => 'U', inputTooLong: 'L', needPath: 'P',
  outside: raw => { calls.push(['outside-message', raw]); return 'O'; },
};
const stubs = {
  engineText: () => R,
  ENGINE_TEXT: {grokWorker: {}},
  realpath: async path => path,
  within: () => { calls.push(['read']); return true; },
  checkWritePath: async (_root, _dir, raw) => { calls.push(['write', raw]); return {ok: true}; },
  resolve,
  DELEGATION_ACTIVITY_TARGET_MAX: 500,
};
const ts = new Function(...Object.keys(stubs), stripTypeScriptTypes(
  excerpt.replace(/^export /m, '')
) + '\nreturn {judge, judgeWrite, workerBoundary, workerWebOn, acpTarget, ACP_KIND, READ_TOOLS, WEB_TOOLS, WRITE_TOOLS, COMMAND_TOOL, MAX_COMMAND, MAX_FAILURES, MAX_FAILURE_TEXT};'
)(...Object.values(stubs));

const rows = [];
const row = (...fields) => rows.push(fields.join(' '));
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const fieldKind = value => value == null || value === '' ? 0 : typeof value === 'string' ? 2 : 1;
const pathFlags = value => +value.startsWith('~') + 2 * +/[$%]/.test(value);
const modes = ['research', 'generate', 'write', 'check'];
const bits = [false, true];
const tools = ['', ...Object.keys(ts.READ_TOOLS), ...ts.WEB_TOOLS, ...ts.WRITE_TOOLS, ts.COMMAND_TOOL];
const inherited = ['constructor', 'toString', 'hasOwnProperty', '__proto__'];
const toolCases = [...tools, ...inherited, 'unknown_tool'];
const rawCases = [undefined, null, '', 0, 7, 'a', '~x', 'a$b', '%x', 'a/b'];
const webStates = [
  ['policy', {}], ['policy', {off: false}], ['policy', {off: true}],
  ['policy', undefined], ['none', {}],
];
const makeInput = (mode, shell, [webCapability, web]) => ({
  mode, capabilities: {shell: shell ? 'approval' : 'none', web: webCapability},
  web, directory: '/work', instructionLanguage: 'en',
});

async function observe(mode, tool, shell, webState, truncated, raw) {
  const input = makeInput(modes[mode], shell, webState);
  const field = Object.hasOwn(ts.READ_TOOLS, tool) ? ts.READ_TOOLS[tool] : 'file_path';
  calls.length = 0;
  const result = await ts.judge(input, '/work', tool, {[field]: raw}, truncated);
  const checks = calls.filter(([call]) => call === 'read' || call === 'write');
  assert.ok(checks.length <= 1);
  let expected;
  if (result === undefined) {
    expected = checks.length === 0 ? 0 : checks[0][0] === 'read' ? 6 : 7;
  } else {
    assert.equal(checks.length, 0);
    expected = ['T', 'U', 'L', 'P', 'O'].indexOf(result) + 1;
    assert.ok(expected);
  }
  if (inherited.includes(tool) && mode !== 1) {
    assert.equal(expected, truncated ? 3 : 4);
    expected = 2; // KD-a
  }
  row('J', mode, hex(tool), +shell, +ts.workerWebOn(input), +truncated, fieldKind(raw),
    hex(typeof raw === 'string' ? raw : ''), expected);
}

for (const tool of toolCases) row('T', hex(tool), Math.max(0, tools.indexOf(tool)));
for (const [i, constant] of [ts.MAX_COMMAND, ts.MAX_FAILURES, ts.MAX_FAILURE_TEXT,
  stubs.DELEGATION_ACTIVITY_TARGET_MAX].entries()) row('C', i, constant);

for (const [mode, name] of modes.entries()) {
  for (const web of bits) {
    const b = ts.workerBoundary(name, web);
    const dims = [b.read.files, b.read.shell, b.write.files, b.write.shell, b.shell, b.network.shell, b.network.web];
    for (const [dim, means] of dims.entries()) {
      const code = ['app', 'engine-rule', 'none'].indexOf(means[0]);
      assert.ok(code >= 0 && means.length === 1);
      row('B', mode, +web, dim, code);
    }
  }
  for (const tool of toolCases)
    for (const shell of bits)
      for (const webState of webStates)
        for (const truncated of bits)
          for (const raw of rawCases) await observe(mode, tool, shell, webState, truncated, raw);
}

for (const kind of [...Object.keys(ts.ACP_KIND), '', 'unknown', ...inherited]) {
  const value = ts.ACP_KIND[kind] ?? 'other';
  if (inherited.includes(kind)) assert.equal(value, Reflect.get(Object.prototype, kind, ts.ACP_KIND)); // KD-a
  const code = inherited.includes(kind) ? 0 : ['other', 'read', 'search', 'command', 'web', 'edit'].indexOf(value);
  assert.ok(code >= 0);
  row('K', hex(kind), code);
}

const targetNames = ['command', 'file_path', 'path', 'pattern', 'url', 'query'];
function target(raw) {
  const choices = targetNames.map(name => typeof raw?.[name] === 'string' ? raw[name] : '');
  const observed = ts.acpTarget(raw);
  if (observed === undefined) {
    assert.ok(choices.every(value => !value));
    row('A', ...choices.map(hex), '0,0');
    return;
  }
  const index = choices.findIndex(value => value && value.startsWith(observed));
  assert.ok(index >= 0);
  let kept = observed;
  if (/[\uD800-\uDBFF]$/.test(kept)) {
    assert.match(choices[index].slice(kept.length, kept.length + 1), /^[\uDC00-\uDFFF]$/);
    kept = kept.slice(0, -1); // KD-b
  }
  row('A', ...choices.map(hex), [index + 1, Buffer.byteLength(kept)].join(','));
}

target(undefined);
target({command: 7, path: null, url: ''});
const targetTexts = [0, 1, 499, 500, 501, 1000].map(n => 'a'.repeat(n));
for (const char of ['é', '한', '😀']) {
  for (const n of [498, 499, 500]) targetTexts.push('a'.repeat(n) + char + 'z');
  targetTexts.push(char.repeat(501));
}
for (const [index, field] of targetNames.entries()) {
  for (const value of targetTexts) {
    const raw = Object.fromEntries(targetNames.map((name, i) =>
      [name, i < index ? [null, '', 0][i % 3] : i === index ? value : 'later ' + name]));
    target(raw);
  }
}
for (const value of targetTexts) {
  const observed = ts.acpTarget({command: value}) ?? '';
  const kept = observed.replace(/[\uD800-\uDBFF]$/, '');
  row('E', hex(value), Buffer.byteLength(kept));
}

for (const file of [undefined, null, '', 0, 'file path']) {
  for (const path of [undefined, null, '', 7, 'second path']) {
    calls.length = 0;
    const result = await ts.judgeWrite(makeInput('write', false, webStates[0]), '/work',
      {file_path: file, path}, false);
    const selected = result === R.needPath ? 0 : calls[0][1] === String(file) ? 1 : 2;
    row('W', fieldKind(file), fieldKind(path), selected);
  }
}

let state = seed >>> 0;
function pick(values) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return values[Math.floor(state / 2 ** 32 * values.length)];
}

for (const value of ['', 'normal', '~', 'a~', '$', '%', '~%$', 'é /하위\t$file', '😀\npath']) {
  row('P', hex(value), pathFlags(value));
}
for (let i = 0; i < randomCount; i++) {
  const path = Array.from({length: pick([0, 1, 4, 12])}, () => pick(['x', '~', '$', '%', '/', ' ', '한'])).join('');
  row('P', hex(path), pathFlags(path));
  await observe(pick([0, 1, 2, 3]), pick(toolCases), pick(bits), pick(webStates), pick(bits), pick([...rawCases, path]));
  const first = pick(targetNames);
  target({[first]: pick(targetTexts), query: 'fallback', ...(first === 'query' ? {query: path} : {})});
}
writeFileSync(wirePath, rows.join('\n') + '\n');
console.log(rows.length + ' cases');
