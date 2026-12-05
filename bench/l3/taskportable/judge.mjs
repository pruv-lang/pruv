import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

// One SHA-256 per selected source line, in source order.
const hashes = `
bebf2bf7f859418f00818f3942b00fd4e1466534c284c4d2913df9bee5e5396f
daddbf2663d642b5803506f0f25611981a5c6d1781d8f9e2803ab2a8658202c8
18167b6e33d7920284482e4e0606b72f835e298b539ff0876eaac69f7139d848
7b7cd54507719ebb18c31573de4254f5d15c233d60980d55777c72391c1c32e3
cc6a312bdbc0a9f3aa5edebfdc6554a24bb78ac8da02660e630f3f62bc08e314
e2d0cd741d90335a5ecfa01715c9c1d9e8ee4d904d9fa10b9a2669032f18e35a
ba9801d22e0a4c850a6197b4a4127fd02bf4d9e7c10f9d31d797605a540c1065
7b295d16a4255216e869c39a387fad4b11f184473425fdabf21fd5820f0e116a
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
e703cc4c5eaa2435ad51aced2688b6a17c907fbcb562a245daca1f1046982a8e
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
9692ecefb4490888c67a1b5dc93a063cad1ebfbb9f84f841c306837b0cc1a24c
75feb988bb3bcfd85a9b4b24fb1b2d51300b0412e424047e43deb7c75620eaa5
85a3d8ad04aec2c386b8b974ce41889dfeeb60954a8e69263949fe81bccd5896
e0dadad547bd9afc044a2ae65b76cd3620db40af5801a3cee86a1a54450e811a
62f892e5cb4f4b0337f0be441ae2eb2cc37dc6bf482bd182d4eb8534236c0db6
769fa742f08275f2239ad93d1d6885c80b34839e6b3eaa578ee1118a5f2c7ecf
0c65e041e5b99be0637ce10d069a99e2aa3d3be8c05688b1db69e0071e544860
737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20
724a8091517eaa6775a4fd916cdd03c7e63d204f783332d68e25428a2cf5ada5
78c77fba2507c727db7151f9f67ba0723f9a847497789182bb3e372dd0f71657
6c49fcd2c8fd6dbcfbf94d3a5cb5eedc12aad2f8d738343191f667d3b5056def
57a17d04df839783c4e110ee1103e1251e2a52e5a1b75dcdb5e73dc75727f5b0
737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20
d6b47a39024127a65548e4ac9f1781ad2cc9c313c727aec28da63bad52ca366f
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
1161e7eea31fd0ccec60d80716ad204c61d47cbccffabb07f6ab959967e5bc2b
40a698f8fcbccdf81c0d63e808825fc752b394472fffcb2af4f840626c7c541d
093c80343f6fc494cd512b1178b78213aa87bb984030bee62362e773e0921625
b790c6ab692eab9f6e2d344704497d9e264a0e535f61567a06d8168a77fa2173
549c51751b521c648da30ebd1ec0ab319dcdf136e46e43c0ce78f8450dc006f8
28d86778615f6af47bb1bc4f40face756749768e5111f114cfa234a5060c25af
95da8c6c0b96d403d5cae9294d73e14cb1b8d251b6ff451acd5f9b99eda4228c
b67591a80e817afc0237e2be3c8da3b37d984c4b70ca64ea36aa6a20ef740cde
47189fcc3698a55eba33b14a76543358e30adce87bdd8da05678631080c1bce9
17e4c8197e37d8540182bad2bbac355805f0769f29c149f0dc8e04ed9f02978d
28d86778615f6af47bb1bc4f40face756749768e5111f114cfa234a5060c25af
3372322208f26e9cdcf256c44bae7898a64b16c15aa661456436e8c514a7c244
3ba7b3b2a9acb31d9ee184a7259bc1779d2490e3b530213b908f5ec9d2285283
15033f7ff1907ff3a4667db83746a965c4da4466ccfef6a81195d738d1c38ead
28d86778615f6af47bb1bc4f40face756749768e5111f114cfa234a5060c25af
35932faec56deba515a9f97d76bfcf1b323f2a844e67a5533d4673274da45b99
737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
fa202270c5720f34fe1325e0af850aea4954112f2382d040633ef92be1629798
3678347cfd08fabd9cd344ef7dad83b47743e4d639cbb7256d4cafde23625510
16766aa3913c819cde85614a0ab8d5eaf4c462b970d03d6d12a35f0d9150827b
ca133c24ea71233218d89dbbfce960a00af3b2a9429c1aeafcacb180fff29f4d
1640df646e42978aba0f8065fa7c9e9b08885b28f762a9667f31d137f6dba934
59eeb1bd13e74cf7a8faed1ec6a1a750e7728f1a00bd4fcfad9f5bca48053a03
5c0254acd0251619029b7742ce33ed692f1099571cf182117eb4e87b71bcf031
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
a3dcd8ea2765b4f855aa6399a5ee73b656551662d6039d2ce7cb4cf0c5b38b8f
ef07a471dba9a2c8e04140d0ec4c2dd6c444adbcf1ce81cc7104155d6202cfbd
b47d2d3a890ffa3a58c537f470e9cd0ff94629d36a4c54218aba8bbf12bc0215
b60ae2fa3f42156eeb16bc5419a8855b640c532f78f3a5de7e25927963e82f5f
16766aa3913c819cde85614a0ab8d5eaf4c462b970d03d6d12a35f0d9150827b
89f88532a349c12aadfa9b1eb2a88ed698a5cc9a32cb41850a6ea8f0c3562310
6446ad5dd22002e9e3d54c30e6dda6f3de3b33421f385ab2cfaa7a750ab0f06b
1ded98394d4fd15452f08f71591bfdd514e0324a57d184e282ec6deaaf733b95
407c775b528706443398f5e4e35a6b89bcf4f4e99ba0fdcdc34e82a86b5cd74d
5c0254acd0251619029b7742ce33ed692f1099571cf182117eb4e87b71bcf031
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
3269c9ef13aa4517febf17b58fa8f99c1b86512efcb605fa1cf82106e3e03a98
1e353112e09b6bdbe561eb56ab01d9e9b3438ffcd53b72f4870cb6edef92335d
16766aa3913c819cde85614a0ab8d5eaf4c462b970d03d6d12a35f0d9150827b
13266c100a1433cb51e2c5d571a872d3aa54975caa35a4238fbf391583fba0d6
b3a8c967600837299fce7bfbb3d610e652bfdd3d9f09edcbeb96e2ce41cf025a
6ec6ca013c9533be6dbe0dc787bcc4c265f7643ffed6ce1814f1f20aa34301dd
b41c82cbea61a3a24ac0f215041436681f0dfeabb53df6b0d7f190b59ebc5e40
9b264beea0bd360331bfd77ba0dec607eb2e442d1d5149c3063074b2d218a718
59228be46d0e54de2dc7bd2daa34138aa16b3ae483bf696dea91decf215f9aa1
5c0254acd0251619029b7742ce33ed692f1099571cf182117eb4e87b71bcf031
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
e07f9bc124ba083fccd40da0ac638097774afbf3c836d394262cacd75b8942bc
1c57755deabdd718905d169d4727514014d40a73c057829191140a32a67d1529
011cd3aedae67664062946da9cb013736881c145eaa0b6e64e159e0a4b7f8e37
8f368608bc8dabbfabd49f9c2247b69529c9e01b3e09586e9f42d87f895c5452
6c6f7e7dc538c49148e4cddd9bf3ae798cb0116f54753456fa29260992d174f9
449b5215062d48886a1c5d975176f5a4a7bf6314503c99ef94affb26a82f2ad2
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
`.trim().split('\n');

const selected = [[12, 37], [53, 111]];
const [copy, stage, seed, random] = process.argv.slice(2);
const source = readFileSync(join(copy, 'src/backend/automation/task-transfer.ts'), 'utf8');
const lines = source.split(/\r?\n/);
const pieces = selected.flatMap(([start, end]) => lines.slice(start - 1, end));
const lineNumbers = selected.flatMap(([start, end]) =>
  Array.from({ length: end - start + 1 }, (_, i) => start + i));
assert.equal(pieces.length, hashes.length);
for (const [i, line] of pieces.entries()) {
  assert.equal(createHash('sha256').update(line).digest('hex'), hashes[i],
    `Lair 8bd72631 task-transfer.ts line ${lineNumbers[i]}`);
}
const oracle = join(stage, 'oracle.mjs');
const stubs = 'const wire = key => ({ key });\nconst wireKo = text => text.key;\n'
  + 'const withoutUserinfo = url => url;\n';
const exports = 'export { NEED_LABELS, isNeedName, Needs, portableTrigger, portableScript, '
  + 'portableDefinition, definitionOf, portableAction };\n';
writeFileSync(oracle, stripTypeScriptTypes(stubs + pieces.join('\n') + '\n' + exports));
const { NEED_LABELS, isNeedName, Needs, portableTrigger, portableScript,
  portableDefinition, definitionOf, portableAction } = await import(pathToFileURL(oracle));

const names = Object.keys(NEED_LABELS);
const definitionKeys = ['effort', 'account', 'projectId', 'isolation', 'precheck',
  'local', 'script', 'stop', 'chat', 'notifyParent', 'precheckClear'];
const scriptKeys = ['url', 'profile', 'on'];
const sources = ['delegation', 'task', 'connector', 'webhook'];
const keyMask = (object, keys) => Object.keys(object).reduce((mask, key) => {
  const index = keys.indexOf(key);
  return index < 0 ? mask : mask | (1 << index);
}, 0);
const needsMask = needs => keyMask(Object.fromEntries(needs.list().map(({ name }) => [name, true])), names);
const flag = (mask, bit) => Boolean(mask & (1 << bit));
const hex = value => Buffer.from(value, 'utf8').toString('hex') || '-';
const vector = values => 'v' + values.map(hex).join(',');
const cases = [];
function emit(fields, expected) {
  const input = fields.map(value => typeof value === 'boolean' ? Number(value) : value).join(' ');
  cases.push({ input, label: input, expected: expected.map(value =>
    typeof value === 'boolean' ? Number(value) : value).join(',') });
}
const extras = ['', 'unknown', '\u{672a}\u{77e5}', '\u{e9}', 'e\u0301', '\u{1f98a}', 'toString', '__proto__', 'constructor',
  'hasOwnProperty', 'ProjectPath', 'on.cwd ', 'on\0.cwd'];
for (const name of [...names, ...extras]) {
  emit(['K', hex(name)], [isNeedName(name) ? names.indexOf(name) : -1]);
}
function carry(needs, values) {
  values.forEach((name, i) => needs.carry({ name, label: `carried:${i}` }));
}
function listOutput(needs, values) {
  return needs.list().map(({ name, label, labelI18n }) => {
    if (!isNeedName(name)) {
      assert.equal(labelI18n, undefined);
      const index = Number(label.replace(/^carried:/, ''));
      assert.equal(label, `carried:${index}`);
      assert.equal(values[index], name);
      return index;
    }
    assert.equal(label, NEED_LABELS[name]);
    assert.deepEqual(labelI18n, { key: NEED_LABELS[name] });
    const index = values.indexOf(name);
    return index >= 0 ? index : -(names.indexOf(name) + 1);
  });
}
function listCase(values, added) {
  const needs = new Needs();
  carry(needs, values);
  names.forEach((name, i) => { if (flag(added, i)) needs.add(name); });
  emit(['N', added, vector(values)], listOutput(needs, values));
}
for (let mask = 0; mask < 32; mask++) {
  listCase([], mask);
  listCase(['', 'toString', 'on.cwd', '', '__proto__', 'on.cwd', '\u{e9}', 'e\u0301', '\u{e9}'], mask);
  listCase([...names].reverse().concat(names), mask);
}
let state = Number(seed) >>> 0;
function next(limit) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return Math.floor(state / 2 ** 32 * limit);
}
const pool = [...names, ...extras];
for (let i = 0; i < Number(random); i++) {
  listCase(Array.from({ length: next(100) }, () => pool[next(pool.length)]), next(32));
}

function triggerFields(source, session, id, found, cwd) {
  return [source, session, hex(id), found, cwd];
}
function triggerInput(source, session, id, cwd) {
  return { source: sources[source], sessionId: session ? '' : undefined, scheduleId: id,
    cwd: cwd ? '' : undefined, command: 'example' };
}
const linkFor = found => () => found ? 'bundle-ref' : undefined;
for (let source = 0; source < sources.length; source++) {
  for (let mask = 0; mask < 8; mask++) {
    const [session, found, cwd] = [0, 1, 2].map(i => flag(mask, i));
    for (const id of ['', 'existing', ' ']) {
      const needs = new Needs();
      const output = portableTrigger(triggerInput(source, session, id, cwd), linkFor(found), needs);
      emit(['T', ...triggerFields(source, session, id, found, cwd)],
        [needsMask(needs), output.scheduleId === 'bundle-ref']);
    }
  }
}
for (const url of ['', 'https://example.test']) {
  for (const profile of ['', ' ']) {
    for (const hasOn of [false, true]) {
      const script = { url, profile, on: hasOn ? { source: 'webhook' } : undefined };
      emit(['S', hex(url), hex(profile), hasOn],
        [keyMask(portableScript(script, linkFor(false), new Needs()), scriptKeys)]);
    }
  }
}
const definitionValues = ['', '', '', 'isolated', {}, {}, {}, {}, { kind: 'fresh' }, false, true];
for (let keys = 0; keys < 2048; keys++) {
  const fields = Object.fromEntries(definitionKeys.flatMap((key, i) =>
    flag(keys, i) ? [[key, definitionValues[i]]] : []));
  if (keys < 1024) {
    const item = { isolation: '', precheck: null, local: null, script: null, stop: null, chat: null,
      ...fields, projectPath: '', state: 'paused' };
    emit(['M', ...definitionKeys.slice(0, 10).map((_, i) => flag(keys, i))],
      [keyMask(definitionOf(item), definitionKeys)]);
  }
  for (const path of ['', '\u{c791}\u{c5c5}']) {
    for (const same of [false, true]) {
      const needs = new Needs();
      const input = { ...fields, projectPath: path };
      if (input.chat) input.chat = { kind: same ? 'same' : 'fresh', sessionId: 'local' };
      const output = portableDefinition(input, linkFor(false), needs);
      assert.equal(output.projectPath, '');
      emit(['D', keys, hex(path), same],
        [keyMask(output, definitionKeys), needsMask(needs),
          output.chat?.kind === 'same' && Object.keys(output.chat).length === 1]);
    }
  }
}
for (const hasDeliver of [false, true]) {
  for (const prefix of [undefined, '', 'p']) {
    const needs = new Needs();
    const output = portableAction({ deliver: hasDeliver ? { sessionId: 'local', prefix } : undefined }, needs);
    const deliver = output.deliver;
    emit(['A', hasDeliver, prefix !== undefined],
      [needsMask(needs), deliver ? 1 + Object.keys(deliver).length : 0]);
  }
}
for (let source = 0; source < sources.length; source++) {
  for (let flags = 0; flags < 32; flags++) {
    const [session, found, cwd, same, prefix] = [0, 1, 2, 3, 4].map(i => flag(flags, i));
    const carried = ['unknown', 'unknown', 'on.sessionId'];
    const needs = new Needs();
    carry(needs, carried);
    const path = 'project';
    const url = 'https://example.test';
    const profile = 'profile';
    const id = flags % 3 === 0 ? '' : 'task';
    const input = { projectPath: path, projectId: 'local', precheckClear: true,
      script: { url, profile, on: triggerInput(source, session, id, cwd) },
      chat: { kind: same ? 'same' : 'fresh', sessionId: 'local' } };
    const output = portableDefinition(input, linkFor(found), needs);
    const action = portableAction({ deliver: { sessionId: 'local', prefix: prefix ? '' : undefined } }, needs);
    emit(['C', keyMask(input, definitionKeys), hex(path), same,
      hex(url), hex(profile), ...triggerFields(source, session, id, found, cwd), prefix, vector(carried)],
    [keyMask(output, definitionKeys), output.chat?.kind === 'same' && Object.keys(output.chat).length === 1,
      keyMask(output.script, scriptKeys), output.script.on.scheduleId === 'bundle-ref',
      1 + Object.keys(action.deliver).length, ...listOutput(needs, carried)]);
  }
}
console.log(JSON.stringify(cases));
