import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync, writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {join} from 'node:path';

const [source, wirePath, seed, randomCount] = process.argv.slice(2);
const file = 'remote/phone-policy.ts';
const pins = {
  "16": [
    "f53f3a7293489954e6831b7232ca9debb7601340349ae99d13491501c5e3fa00",
    "1182d4ddd684bc33f2790df27ea5a96d4d833a2c76fe4208c97f182d63c7d4ca",
    "323cc2ac7bd2eb221ef2f98838c64fa5930fe6ec4f979b276079d25863066926",
    "7266071ca0248ab4b9f96e4cdb84f62bdeaec0d680a9367a3e24f92fc0b14c7d"
  ],
  "46": [
    "1ab9d73981601d4e867e8c6c8158c204ee6f05b1966954c88064714a946e3fb1",
    "f3d4e331e97ee94c8b10d794ffa8b17a003be2f1aa7c137a8eae653cf4e2e44e",
    "f01930511fe91ca92da466b33705bb25951ed5e208a25dc41b2408da3ed0e47a",
    "b77a3d6f2f4d80351ca05597fd4e5f597a920d9552cd4453117c9bf38d47ab32",
    "f68d7db83d3edd4a025fce321c973ca5c6d3cc67e9f9a9ff1f862a509cee5c34",
    "9798f9bc3080152d382ac1a47f056776ae8e94fb52cd9aa8c5a92ec6bcde4f86",
    "d4110d62517d258e018adeace1838ed0f84d3602a5f7ffd6d5166e24c7b7301f",
    "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2",
    "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
    "ae7c3fe3454f46630c12d490660cfcfecf0f451ac0c091f1cf4c356750b5ebc2"
  ],
  "61": [
    "e49f3ca6a805529444897cb262dc2da79fd37a5173ed88bbc0ef8bde2307c4f3",
    "2758f4bf368855196966e0a81696d844223bd4345c0717462feb4811d9833ffd",
    "11c5071d113c33c8c7d0295a421fa5ff82996f7b143c49049776e192c535cc9d",
    "b678ab9442ee183e17abcec683e2303e33b424f42830485493085f4a8ce7ddb1",
    "f333826a2e2e253fabbb3a6cbc03e2900e66b3138844ca022b2837eb86456b0e",
    "e8e77b1d7e5152d5fd01a729ef891086d31670015d5a1b6307eb93f606d27b36",
    "ec7492a947ba41cb67a01d61e6987736cf2d2374cc291b4e9a4fb924d92dbacb",
    "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2"
  ],
  "71": [
    "9e9867bd4cf88c15d184bec876a43c06727bf814fd74a7a203ba28e125d93333",
    "6b5f1cad4af2cab5bc00a690db79b4b44f77448abcbb364828d2c53bbfe20c1c",
    "3e2b4894c00808c18ddfbe72f8642bc4a3057b5cb06293f429591e1216dccec2",
    "16766aa3913c819cde85614a0ab8d5eaf4c462b970d03d6d12a35f0d9150827b",
    "1cf9c582ce4436c76e4141107fec5766b8958f9cf547532acb3c284448a877be",
    "03b27ffea673f61f73dcf5363ff5f8bac0b817000c21ec2dbab5871c7ff17325",
    "8ec35322c1d3a364cad52f448831239bb2cb212d1f27ac4e953f47ba9759a575",
    "1793111e5bc75667c3fb0c6d1c6275072c40af429b922ef2185e1e0854763935",
    "5c0254acd0251619029b7742ce33ed692f1099571cf182117eb4e87b71bcf031",
    "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2"
  ],
  "83": [
    "2b2d6260f5a06302b18b16cea24ec685be36f964b1cd69462f19bcd025b8c8b2",
    "b506a6d903b6f89b9627fd987f8c099123492cfc7bd89f32eb4ccb5511001fd2",
    "88a5fbb851e69d083dbe277d1e0829f4284688bc4a78c7d23667bc19b4e635b8",
    "3401f709be3e45f44f0889cb762003e9410bfe7533efe12bed19227ec83d70f6",
    "40231964567d89cf42fb2f91ee16cfe17ed3be94d62927f4364d286a8b0fbdf0",
    "d91e062fcf57226befe112e84bb15d52b2f3d502e7cbc5721b9f652098a4ad77",
    "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2"
  ],
  "92": [
    "add09b32e86824f6760212bbdc2ad18d095b6ea904297a19b3eeeda9de5a26a0",
    "eb0777e2426324bfd76eb692e5e965906e867c3e3703a059a2e2e122486f9944",
    "2ee2348fed74aca276ed3baba0f13e386c3ee97f583f6dfe9e35bfd1d5f6405b",
    "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2"
  ],
  "102": [
    "8a7883ad68bd19eb1eeb586d8b26ab63d9a388d356e062a6c6aecb160bc51415",
    "3cc08f65599015c0ba738daa15dd218ebe34f513a5e83ca5d89d1638d4d05a08",
    "9aa619622c87383fc4f3cba113b5530146acc2523536749bd60f65c2395c14c4",
    "09a9cbf753d483f5ca7ac7653ed0f34acdd8c0591f588c70ea53210ed2736018",
    "435a4a0c6144b38d7cff5f60cea555a020b57519d5ee084c76712abd22cdb876",
    "a742dc174736bce8b59670cd6d172896ed95a068505e01ec4e6f4e90eb99ba18",
    "9da312bc5e6a3854876ec968ce6483d34212db19a8727d2804a6e6a103725e64",
    "039a1e5a362eaa09c7f03e44444a3047df8c82b462d3fa612a92645c13388908",
    "737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20",
    "39d822478b6853dc193d8e635ecfe063f9e1c266a1df81bcf4dce46a7047de37",
    "cb948e0d6e35f2949964cc83595d655c2cc0eea367b16351b05fb7f8d06a0dfa",
    "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
    "7a5bfed95a33dbe6c61cd227a5a0c078c1dbeb47f129a3ab910e6ffadd2ae8a2",
    "7d67f7aec14d4842350666929646445c3e26075dbaffdf45be9aa9da4e3c2635",
    "94807c6f31d5e28cf4ff2d2598a96bf6e3eb92998b6680a6e600cd0952ca7f4c",
    "787524b3478f679c4446ea15b90d79dac08b575b732755c3780d8b34b1c98320",
    "1fc6ee5cbfe05fadee918ebf2f0097419716cb8405d890b2ee8c2266fcd282f5",
    "652ada286c7f4c536c1169199945959f9e4c5798091fb5eb42a5e23c22e75d38",
    "661a40cb32a3951f93f5ec7c85b01033e8bddfc0363777b276c7a189d1b3a9e0",
    "192c553e38fae405b202645dc4065c0d24479229dc0a8593fa08bffeb0525744",
    "4efce33e4fd52606179cae1572e2701a3c9efc693aa09be8684195ddb5b0f2f8",
    "b13692001a07e6ef75f611bb67a66dc10d83a6b9876fe05b2b7aaeeebf02ee11",
    "26b52e8ff53869cf1aa3f5e39fa2f1dc4b31fca567f0d606dfb291eb052ffde1",
    "c456c00ee01174a82a80dd424304cc876c9b85b87159d2f4fc62c3c7c03d26c6",
    "28d86778615f6af47bb1bc4f40face756749768e5111f114cfa234a5060c25af",
    "737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20",
    "41d4be2aa6fea24c8f32af100277df72f92b4584d303c5e1184c1f30fc084bf4",
    "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
    "49deff9395bef40bc313e39f27ed66f91bb1e9ef53ff5b2d94e1f304d102ab5e",
    "b9dca7fc1757d52f80923aab63ad3f9a4a5d201aaf01d22b05ddf7c8941e426e",
    "b9c891346c248c88064be76064b1ae8eb0d2397e9b779e66ddb5d52e35c9a064",
    "87b4c630f930d8e2b0bf25f07783741d11701ce1e09b085607a009f3bf3483db",
    "27d15c87451f6a2be49de0f29247861dfca186fd4078ceaaced3da1ced6d0bf3",
    "06efb3e20be828f37bea05f79f0ea8cd73f3d27f090f2aea8023e2fdd252866a",
    "16766aa3913c819cde85614a0ab8d5eaf4c462b970d03d6d12a35f0d9150827b",
    "45ea5d945db53a24ea91b4a7b43f57db6f0f76a75da8d67da4f0d153d1a45b81",
    "daa63f87896807c20144cbae0b7760d0b2c3aad494d0cf110a238ae5f6a4635d",
    "cc7475ae7a852c6980fe059ea3b8c7aaa463a4a77515634873d9d3416aee867c",
    "1db7ac6bfcd4257c2c7363ee7ea5086e97421aebeccce1660d1cb84affd7e90e",
    "c90802e82473eafb49f045a43364f970c7e468baecc306c4ee59471ae8eda5b6",
    "8c77dfc8ccedd7d8dcfc7d69528ef00b77501e92ef563c31e618e683a365e5fe",
    "3db1a60859ce74114bd63908036a70efd0a537a7c8b5011a49cab20773c9bf71",
    "e6e90591316851a62c0f492876c5ad7a0092c679c8c35fb72b782b681fca8577",
    "5c0254acd0251619029b7742ce33ed692f1099571cf182117eb4e87b71bcf031",
    "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2"
  ]
};

const lines = readFileSync(join(source, 'src', file), 'utf8').split('\n');
const pinned = Object.entries(pins).map(([start, hashes]) => hashes.map((hash, offset) => {
  const number = Number(start) + offset;
  const line = lines[number - 1];
  assert.notEqual(line, undefined, file + ':' + number);
  assert.equal(createHash('sha256').update(line).digest('hex'), hash, file + ':' + number);
  return line;
}).join('\n')).join('\n').replace(/^export /gm, '');

// Host fakes: the valibot schemas become flags on the value, resolvePolicy records its layer names.
const fake = {resolveBad: false};
const RolePolicy = value => value.parseOk !== false;
const ResolvedPolicy = value => value.active !== 'BAD';
const v = {safeParse: (schema, value) => ({success: schema(value), output: value})};
const RULE_KEYS = ['frequency', 'reviewRounds', 'allowWrite', 'mainApplies', 'allowedTargets', 'notes', 'delegationAccounts'];
const calls = [];
const resolvePolicy = layers => {
  calls.push(Object.keys(layers));
  return {
    active: fake.resolveBad ? 'BAD' : 'ok', roles: [],
    rules: Object.fromEntries(RULE_KEYS.map(key => [key, key])),
    ruleSources: Object.fromEntries(RULE_KEYS.map(key => [key, 'app'])),
    accountSources: {x: 'global'},
  };
};
const {layerOf, wireResolved, policyGet} = new Function('v', 'RolePolicy', 'ResolvedPolicy', 'resolvePolicy',
  stripTypeScriptTypes(pinned) + '\nreturn {layerOf, wireResolved, policyGet};')(v, RolePolicy, ResolvedPolicy, resolvePolicy);
const UNREADABLE = 'policy-unreadable', MISMATCH = 'policy-mismatch';

let state = (Number(seed) >>> 0) || 1;
const rnd = n => { state ^= state << 13; state >>>= 0; state ^= state >>> 17; state ^= state << 5; state >>>= 0; return state % n; };
const pick = list => list[rnd(list.length)];
const coin = (num = 1, den = 2) => rnd(den) < num;

const rows = [];
const counts = {L: 0, Z: 0, Y: 0, P: 0, E: 0, F: 0};
const push = (tag, ...fields) => { counts[tag]++; rows.push([tag, ...fields].join(' ')); };
const list = flags => flags.length ? flags.join(',') : '-';

// L: layerOf. state codes 0 undefined, 1 retired, 2 unknown, 3 invalid. Result 0 ok-null, 1 ok, 2 unreadable, 3 mismatch.
const STATES = [undefined, 'retired', 'unknown', 'invalid'];
function layerRow(stateCode, policyFlag, parseOk) {
  const policy = policyFlag === 0 ? pick([undefined, null]) : {parseOk: parseOk === 1};
  const layer = layerOf(policy, STATES[stateCode]);
  const code = layer.ok ? (layer.wire.policy === null ? 0 : 1) : layer.reason === UNREADABLE ? 2 : (assert.equal(layer.reason, MISMATCH), 3);
  push('L', stateCode, policyFlag, parseOk, code);
}
for (let s = 0; s < 4; s++) for (let p = 0; p < 2; p++) for (let q = 0; q < 2; q++) layerRow(s, p, q);

// F: which resolved rule fields are kept by wireResolved.
{
  const wire = wireResolved(resolvePolicy({}));
  RULE_KEYS.forEach((key, index) => {
    assert.equal(key in wire.rules, key in wire.ruleSources);
    push('F', index, key in wire.rules ? 1 : 0);
  });
  assert.equal('accountSources' in wire, false);
  push('F', 7, 0); push('F', -1, 0);
}

// Scenario driver: a fake PolicyHost for policyGet.
let scenarioCount = 0;
async function scenario() {
  const scope = pick(['global', 'project', 'session']);
  const scopeCode = scope === 'global' ? 0 : scope === 'project' ? 1 : 2;
  const policyOf = () => { const k = rnd(4); return k === 0 ? undefined : k === 1 ? null : {parseOk: coin(3, 4)}; };
  const layerState = () => pick([undefined, undefined, undefined, 'retired', 'unknown', 'invalid']);
  const globalMissing = coin(1, 5);
  const metaFails = coin(1, 8);
  const setting = globalMissing ? undefined : {policy: policyOf(), policyInvalid: coin(1, 6), policyState: layerState(),
    policyRevision: coin(2, 3) ? (coin(1, 8) ? 'unavailable' : 'G' + rnd(9)) : undefined};
  const projectId = 'p1';
  const sessionProjectId = pick([null, undefined, 'p1']);
  const policyProjectId = pick([null, undefined, 'p1']);
  const rowsFail = coin(1, 8);
  const found = coin(7, 8);
  const projectRow = {id: projectId, rolePolicy: policyOf(), rolePolicyState: layerState(),
    rolePolicyRevision: coin(2, 3) ? (coin(1, 8) ? 'unavailable' : 'P' + rnd(9)) : undefined};
  const sessionRow = {projectId: sessionProjectId, policyProjectId, rolePolicy: policyOf(), rolePolicyState: layerState(),
    rolePolicyRevision: coin(2, 3) ? (coin(1, 8) ? 'unavailable' : 'S' + rnd(9)) : undefined};
  const can = coin(3, 4);
  fake.resolveBad = coin(1, 6);
  const target = scope === 'global' ? {scope} : scope === 'project' ? {scope, projectId} : {scope, sessionId: 's1'};
  const host = {
    meta: async () => { if (metaFails) throw new Error('soft'); return {settings: {delegation: setting}}; },
    rows: async () => { if (rowsFail) throw new Error('soft'); return {projects: found ? [projectRow, {id: 'other'}] : [{id: 'other'}]}; },
    open: async () => ({state: {session: sessionRow}, row: {}}),
    fatal: () => false, notFound: kind => new Error('notfound ' + kind), conflict: () => new Error('conflict'),
    canChange: () => can,
  };
  let out;
  try { out = await policyGet(target, host); } catch (error) { assert.match(error.message, /^notfound project$/); return; }
  scenarioCount++;
  const hasProject = out.projectId !== null;
  const names = scope === 'global' ? ['global'] : scope === 'project' ? ['global', 'project'] : hasProject ? ['global', 'project', 'session'] : ['global', 'session'];
  assert.deepEqual(Object.keys(out.layers), names.slice().sort((a, b) => ['global', 'project', 'session'].indexOf(a) - ['global', 'project', 'session'].indexOf(b)));
  const flags = names.map(name => out.layers[name].state === 'ok' ? 1 : 0);
  const reasons = names.map(name => { const r = out.layers[name].reason; return r === UNREADABLE ? 1 : r === MISMATCH ? 2 : (assert.equal(r, undefined), 0); });
  const parentFlags = scope === 'global' ? [] : flags.slice(0, -1);
  push('Z', list(parentFlags), fake.resolveBad ? 0 : 1, out.inherited.state === 'ok' ? 0 : 1);
  push('Z', list(flags), fake.resolveBad ? 0 : 1, out.effective.state === 'ok' ? 0 : 1);
  const gRev = metaFails ? undefined : setting?.policyRevision;
  const pRev = rowsFail || !found ? undefined : projectRow.rolePolicyRevision;
  const has = (scope === 'global' ? gRev : scope === 'project' ? pRev : sessionRow.rolePolicyRevision) !== undefined;
  const text = scope === 'global' ? gRev : scope === 'project' ? pRev : sessionRow.rolePolicyRevision;
  assert.equal(out.revision, has ? text : 'unavailable');
  const g = gRev !== undefined, p = pRev !== undefined, s = sessionRow.rolePolicyRevision !== undefined;
  const pickCode = has ? scopeCode + 1 : 0;
  push('P', scopeCode, g ? 1 : 0, p ? 1 : 0, s ? 1 : 0, pickCode);
  const literal = has && text === 'unavailable' ? 1 : 0;
  const reasonCode = out.reason === undefined ? 0 : out.reason === UNREADABLE ? 1 : (assert.equal(out.reason, MISMATCH), 2);
  push('E', list(flags), list(reasons), pickCode, literal, can ? 1 : 0, reasonCode * 2 + (out.editable ? 1 : 0));
}
const TARGET = Number(randomCount);
while (scenarioCount < TARGET) await scenario();

// Y: layers_for. Parents / all masks (bit 0 global, 1 project, 2 session), result parents * 8 + all, from the layer names resolvePolicy saw.
{
  fake.resolveBad = false;
  for (const scope of ['global', 'project', 'session']) for (const hasProject of [false, true]) {
    if (scope === 'project' && !hasProject) continue;
    const ok = {policy: undefined};
    const host = {
      meta: async () => ({settings: {delegation: {policy: undefined}}}),
      rows: async () => ({projects: [{id: 'p1'}]}),
      open: async () => ({state: {session: {projectId: hasProject ? 'p1' : null}}, row: {}}),
      fatal: () => false, notFound: () => new Error('nf'), conflict: () => new Error('c'), canChange: () => true,
    };
    calls.length = 0;
    const target = scope === 'global' ? {scope} : scope === 'project' ? {scope, projectId: 'p1'} : {scope, sessionId: 's1'};
    await policyGet(target, host);
    assert.equal(calls.length, 2);
    const bit = names => names.reduce((m, n) => m | {global: 1, project: 2, session: 4}[n], 0);
    const scopeCode = scope === 'global' ? 0 : scope === 'project' ? 1 : 2;
    push('Y', scopeCode, hasProject ? 1 : 0, bit(calls[0]) * 8 + bit(calls[1]));
  }
}
writeFileSync(wirePath, rows.join('\n') + '\n');
console.log(rows.length + ' rows: ' + Object.entries(counts).map(([k, v]) => k + ' ' + v).join(', '));
