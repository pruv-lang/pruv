import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync, writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {join} from 'node:path';

const [source, wirePath, seed, randomCount] = process.argv.slice(2);
const path = 'src/backend/process-tree.ts';
// Lair 417befa1, lines 91–170. One SHA-256 per line.
const hashes = [
  '297ffa58f9209f989b21b601346cc73b516ec6b95469aef38872572a7421289b',
  'b837178083303127f423409609780f6641268d4352f7084f9b80aba7ec2db1f7',
  '2d75da3c4af543796d24631ca4b9153018405d2bb54cad26e92e8358008a6ea1',
  '6a2a9e6c2f5071bbdcc869b34a3d05ebebfdbbd016352799122d81a576b676ea',
  'f92d8f1c464adc6a16e2a5fba7655a4cabf3416db6f4aa4c031d7bffeccee60d',
  '1060d2a1b586ee349b42926ba70aa0df118d6a52a72db7f7601551c9efe58f51',
  'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
  'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
  '8d64a30d9de151b649006a1d9871037ac5649ab6162ea5d7fd77c54fed07b155',
  '544ac9cd75e95b57313a15b0d160aeed98c95a506eebb04f58236724e52135b6',
  '60c2f5469c4adf97776f86221348cf59b0fd6896a0d4f0eca1e9516eba40e0b5',
  '533a9f1155720e5ec0eeca021f8c261af4cac8d334f12b856f2c8f3941a2c611',
  '2b502c8242fa10b039140a826dbd17129814ece33efbb1ab73dd83d75f5a6139',
  'ff514f2c091b354def4d03c773ccf8c380e38ad767ce81be203b37a3c415533b',
  '3c5430f55ca8e2f6b51467031aca3b2d26036e3db28dfaf0c29f17ac7664c79a',
  'd2e08d214100125777bbceee3bbd720e45e6049c7b0e3245bbf3af9ca2453d40',
  '36487a69f81423fb20d3146a6b7f68bd0cbad2bb5d3c278fb065069e63075875',
  'b822dc428e65ac65c7963f208ddce0c1e5211595e1fc8047a05fe2e8c3ca3301',
  '58742a18ff692512c8f95f95357919d19c163d6c4f6a77f5ee6124ec381443f0',
  '08df2cd5b4dde6ddf449e1aeb569b6b7a4c2e9bf50e6777803fd80926037208c',
  '70c017a55d9a488a13843ce003fd8ea8d36d273611bd6459f0eb5cc934cc31c8',
  '6754460dddec02aa3b0c12a43890b091f63a32cab370a2788c6e137020cf9f84',
  '3a05b3dce7b8a6db18a9e1bba46ee4851c6bc64eeeef4e0fb7a3aa40ea8122f2',
  'f8249a35bbd6d88edeb34af3ff1fd8c5a64d33947104715fa3c4f218d154ce57',
  '3a17087ba0d6b44a201db43f80431fffe15339a996cbab962f707976280f7271',
  '46280782755d2423aa371888e13816673f46a08e78407c1f2101abed2c49741c',
  '8918205c87aec718d8ed26668abe0962b53a36e38887e5434ec02d59639e3ec1',
  'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
  'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
  '9da11c62009293c0281367b7fd8f2632c7996d5cdc5fcb7bb321c8a1048656fc',
  'd12dc5ab19204a710159f97caaa651b8416574cd2ef0cb01c20ea623ea64e3a5',
  '03b19bdf75059b09c4e29a34fe6cde9ac1c49ec1bea042372cf5f092cf500b69',
  '8e8b4a88c58f58995bd4f78eb33f245f3f4390321fd8f575336ec53ebc2c6816',
  'f0e57973e1d4f707e8907c5d401e56764945dc83fafc2a1ed5172a8ac149fe5c',
  '697d1006f2bae8ab2183babb72353ede2de75bb09b81cc6e068ae7ed92a182c2',
  'cdd44d4f12a70ecf6f143b905d9c771a689b9fb864b30c4344749ac0eb478025',
  'efc5624a4dddc9ecbd388ca24c8254b5172bd5e2be25929eda74c235e029d9dd',
  '315ba3c4742f854a3d8c3ab7930fb7ce48548cb639b41bba0e277ad8e62fac70',
  '4ac3e622e68f4fd9361a97b3165bffae2d80956d97b0483bbcbce6e7ac6942e1',
  '18da2361fce3e4090601cb267585cf7ee1a2f53c11da3de775332717c5377813',
  'fb7c884a4bae4c08c1e43ac85e0682422bad160dc24208348cd8d4c3bd196b86',
  '5cbeecb884ebe1771213a2fdf6cc4e3fc49fc0415a3a2ed27282479bd9d9248f',
  '37504e099f0237d95b2be7265eb57742cd0fcca33f867a664c48a7024f2753a9',
  '22e156788afe103550c62f179008646e35256f3d240249d9bad27c53e01c270d',
  'fa9ae2c0c026473ad2deef044b58db9f32716d9d35b79417ee271194071347cf',
  '6d6b371ee557bcc18bbc2b5268610abd49a1e9cbddc9d087691b1e0270446259',
  '6070aa3ab776784b4b69de25b6ae2c42a4325d044a48fc7fcd67fcbbce6968b4',
  '3488db258fc6ef0a716ff8191cf3515540b77809276d692e991174b9fb9c06ed',
  '232cf1566dd64324ecf65518c431bc03b850d91f5b6e15bf28de8732b55dae81',
  '46c986ceaab4307b042a1763731cda99a491d6a5467eaf6d2f9c729e47e0b661',
  'e3797849a7aa14f50316309d37e9be14a0bed70bc3de34e4c0c720df01c71ca2',
  '2584318a3ddd168eee8cc96a5b561237fb3b8a378d62ccb9723ba488bdad294e',
  '275a91995093baaf8a805de9bad56e235fd631b8113653753444b85e33ba3aa0',
  '28d86778615f6af47bb1bc4f40face756749768e5111f114cfa234a5060c25af',
  'e3dd99fe8aa45e6cb845e3875786ac3c2134ddbf280a3bd018104546d01345a9',
  '77d75b5f198ad88407445486f5bc83f1d770c3852946890d2f8e9698003d3095',
  '23887f5d39af4ea98be93cab1367a4dcbec707453e942b748a24c3808ea60ab3',
  'b835f5664ce5de0ce761fddf6913cb6d44c8f8dd3ca4eda27a7f2b7f6abe53a8',
  '48ecde745b91a3cdd8affea051f7999dc9badce2279d90a92beaa8673989c23a',
  '2a9f9e1ecb5d67cf7492780ba9a2d28333dd2ad91305a9e32cabb487ccc1f013',
  '140d3e7ee6238a70cad73020cec1da92dc8e04abceb2b77a8d0cda41d4bdb55d',
  '2f4733c18fbe64238563ed5bc63f9bec51f095ebf9fbf9043edac4c254a1ded4',
  '28d86778615f6af47bb1bc4f40face756749768e5111f114cfa234a5060c25af',
  'efcf34883a9aedf282a993634e9c09485b6f03bb10ec6a0d9d55306f516911c7',
  'da5bc9a8eda7870b2d5556c484c283bb59089e343fa97c255088221bc6a2e983',
  '368c6ff398905ca9238e3109084bb59a0097712a94aba6ab788f8627da473dec',
  '69500ea57f7e0422029e43a858d30103aad468b8601579fbfd6977a0f27b23cd',
  '628c402b0718c4a520464911c5918d354699a185b75c14298c3f7c6eea861223',
  '9bb49155cd7186177b96bc59d86501a6cada4b036d0be0bc32b95a559ceaf11b',
  'a5fea24ed48d9e857ca17d5a09d52461f16c6664819392799a3d6a44e2391e2e',
  '68ccf65895664c6ad7e98ef27ec995b0b57dadd5aa4f393742036d9e484b644d',
  '27e276e668dbddb7b70c84bddcb2ecf4691de56035f790bc03d345f1eb8f633f',
  'fa36547b47829f04000fe7c96468f9282e58f6c87b1d505a06f67bb8d9219982',
  '20828a7be092455b07dc8cd2978d913bfc5265eeae7a0dab872e35ad7337007c',
  '2e8718fcceb8fa88c9a4d703426dc28aa2e74b05a103b866a3c858debd00ee05',
  '919ccc267e96104c05f1c19a77bebe2503f91d189999ab5e2a10dae438919dab',
  'a9dafc6fe5a66e715dc999e6f13209453708b7670a517dd1bab1595a05da845b',
  'daad02fe5d43b02f71f6b2a8ba91a9105b743f3640a1ed640a9b306af8ecc841',
  '5d8b26fc56825b5cdfd7953d563c0615fb7b3c7f1704bae862919cbd91698036',
  'd10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2',
];
const lines = readFileSync(join(source, path), 'utf8').split('\n');
const checked = hashes.map((hash, offset) => {
  const line = lines[90 + offset];
  assert.notEqual(line, undefined, path + ':' + (91 + offset));
  assert.equal(createHash('sha256').update(line).digest('hex'), hash, path + ':' + (91 + offset));
  return line;
});
function original(first, last, name, stubs) {
  const code = checked.slice(first - 91, last - 90).join('\n').replace(/^export /gm, '');
  return new Function(...Object.keys(stubs), stripTypeScriptTypes(code) + '\nreturn ' + name)(
    ...Object.values(stubs),
  );
}

const states = ['same', 'gone', 'other', 'unknown'];
const verdicts = [false, true, null];
const bits = [0, 1];
const code = reaped => {
  const value = verdicts.indexOf(reaped);
  assert.notEqual(value, -1);
  return value;
};

async function same(nowNull, exists, recordedNull, equal) {
  const fn = original(91, 97, 'sameProcess', {
    captureStartId: async () => nowNull ? null : 'now',
    exists: () => Boolean(exists),
  });
  const answer = states.indexOf(await fn(42, recordedNull ? null : equal ? 'now' : 'before'));
  assert.notEqual(answer, -1);
  return answer;
}

async function merge(group, left) {
  let untracked = false;
  const fn = original(103, 118, 'terminateProcessTree', {
    process: {platform: 'linux'},
    terminateGroup: async () => ({reaped: verdicts[group]}),
    reapWorkerRun: async () => {
      if (left < 0) throw new Error('scripted tracking failure');
      return left;
    },
    untrackParticipantRun: () => { untracked = true; },
  });
  const answer = await fn(42, {trackKey: 'key'});
  assert.equal(untracked, left < 0);
  return code(answer.reaped);
}

const defaults = [0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 0];
let script;
let trace;
const read = index => {
  trace.inputs.add(index);
  return script[index];
};
const step = name => trace.steps.push(name);
const fail = () => { throw new Error('scripted identity failure'); };
const group = original(120, 170, 'terminateGroup', {
  process: {get platform() { return read(1) ? 'win32' : 'linux'; }},
  sameProcess: async () => {
    const state = read(trace.checks++ === 0 ? 2 : 9);
    step('check');
    if (state === 4) fail();
    return states[state];
  },
  hasWindowsJob: () => Boolean(read(5)),
  stopWindowsJob: async () => {
    step('job');
    const verdict = read(6);
    return {handled: verdict !== 3, reaped: verdicts[verdict] ?? null};
  },
  taskkill: () => step('taskkill'),
  setTimeout: () => {
    step('schedule');
    return {unref() {}};
  },
  signalGroup: (_, signal) => {
    step(signal);
    // The original ignores the SIGKILL send status.
    return signal === 'SIGTERM' ? ['sent', 'gone', 'denied'][read(7)] : 'sent';
  },
  waitGroupGone: async (_, timeout) => {
    step(timeout === 1000 ? 'kill-wait' : 'term-wait');
    return Boolean(read(timeout === 1000 ? 10 : 8));
  },
  KILL_CONFIRM_MS: 1000,
});

async function observe(facts, pid) {
  script = facts;
  trace = {inputs: new Set([0]), steps: [], checks: 0};
  const options = {
    graceMs: 3000,
    get owned() {
      return read(3) ? () => Boolean(read(4)) : undefined;
    },
    log(message) {
      if (message.includes('정리 중 오류:')) step('error');
      else if (message.includes('다른 프로세스(시작 시각 다름)')) step('other');
      else if (message.includes('작업 개체가 없으면 Windows')) step('windows-skip');
      else if (message.includes('같은 pid 가 살아 있어')) step('unknown');
      else if (message.includes('권한이 없어')) step('denied');
      else if (message.includes('SIGKILL 을 보내지 않았어')) step('blocked');
    },
  };
  const {reaped} = await group(pid, options);
  const steps = {
    job: 1, other: 2, 'windows-skip': 3, schedule: 4, unknown: 5,
    SIGTERM: 6, denied: 7, 'term-wait': 8, blocked: 9, 'kill-wait': 10, error: 11,
  };
  const last = trace.steps.at(-1);
  const stage = last === undefined ? 0 : steps[last];
  assert.notEqual(stage, undefined, trace.steps.join(','));
  const inputs = facts.map((fact, index) => trace.inputs.has(index) ? fact : defaults[index]);
  return [...inputs, 3 * stage + code(reaped)];
}

const rows = [];
const counts = {same: 0, merge: 0, plan: 0, random_plan: 0};
function row(group, kind, ...fields) {
  counts[group]++;
  rows.push([kind, ...fields].join(' '));
}

for (const nowNull of bits) for (const exists of bits) {
  for (const recordedNull of bits) for (const equal of bits) {
    row('same', 'S', nowNull, exists, recordedNull, equal,
      await same(nowNull, exists, recordedNull, equal));
  }
}
for (const group of verdicts.keys()) for (const left of [-1, 0, 1]) {
  row('merge', 'T', group, left, await merge(group, left));
}

function* grid(domains, prefix = []) {
  if (prefix.length === domains.length) {
    yield prefix;
    return;
  }
  for (const value of domains[prefix.length]) yield* grid(domains, [...prefix, value]);
}
const identities = [0, 1, 2, 3, 4];
const planDomains = [bits, identities, bits, bits, bits, [0, 1, 2, 3],
  [0, 1, 2], bits, identities, bits];
const fixed = new Set();
const leaves = new Set();
async function fixedPlan(facts, pid) {
  const observed = await observe(facts, pid);
  const key = observed.join(' ');
  if (!fixed.has(key)) {
    fixed.add(key);
    leaves.add(observed.at(-1));
    row('plan', 'P', ...observed);
  }
}
await fixedPlan(defaults, undefined);
await fixedPlan(defaults, 0);
await fixedPlan([-1, ...defaults.slice(1)], -1);
for (const facts of grid(planDomains)) await fixedPlan([1, ...facts], 42);
assert.deepEqual([...leaves].sort((a, b) => a - b),
  [2, 4, 6, 8, 9, 11, 12, 14, 17, 19, 23, 25, 29, 30, 31, 35]);

let rng = Number(seed) >>> 0;
function random(n) {
  rng = (Math.imul(rng, 1664525) + 1013904223) >>> 0;
  return (rng >>> 8) % n;
}
for (let i = 0; i < Number(randomCount); i++) {
  const pid = 1 + random(2147483647);
  const facts = planDomains.map(domain => domain[random(domain.length)]);
  row('random_plan', 'P', ...await observe([1, ...facts], pid));
}

writeFileSync(wirePath, rows.join('\n') + '\n');
console.log(Object.entries(counts).map(([group, count]) => group + '=' + count).join(' '), 'seed=' + seed);
