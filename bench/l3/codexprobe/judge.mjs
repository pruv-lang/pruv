import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { stripTypeScriptTypes } from "node:module";

const pinned = [
  [
    17,
    [
      "type RecordValue = Record<string, unknown>;"
    ]
  ],
  [
    59,
    [
      "function object(value: unknown): RecordValue | undefined {",
      "  return value !== null && typeof value === 'object' && !Array.isArray(value) ? value as RecordValue : undefined;",
      "}"
    ]
  ],
  [
    73,
    [
      "function authRejection(error: RecordValue | undefined): boolean {",
      "  const data = object(error?.data);",
      "  return [error?.code, data?.codexErrorInfo, data?.errorCode, data?.type, data?.status, data?.httpStatusCode]",
      "    .some(value => value === 401 || (typeof value === 'string' && /^(unauthorized|401)$/i.test(value)));",
      "}"
    ]
  ],
  [
    82,
    [
      "function accountFormatError(): WireError { return new WireError(wire('wireEngine.codex.accountResponseFormat'), 'Codex 계정 응답 형식을 확인할 수 없어.'); }",
      "",
      "function readAccount(value: unknown): Pick<AccountProbe, 'account' | 'requiresOpenaiAuth'> {",
      "  const result = object(value);",
      "  if (!result || typeof result.requiresOpenaiAuth !== 'boolean') throw accountFormatError();",
      "  if (result.account === null || result.account === undefined) return { account: null, requiresOpenaiAuth: result.requiresOpenaiAuth };",
      "  const raw = object(result.account);",
      "  if (!raw) throw accountFormatError();",
      "  if (raw.type !== 'chatgpt') {",
      "    return { account: { kind: raw.type === 'apiKey' ? 'api-key' : raw.type === 'amazonBedrock' ? 'bedrock' : 'other' },",
      "      requiresOpenaiAuth: result.requiresOpenaiAuth };",
      "  }",
      "  const text = (key: string) => typeof raw[key] === 'string' && raw[key] ? { [key === 'planType' ? 'plan' : key]: (raw[key] as string).slice(0, 200) } : {};",
      "  return { account: { kind: 'chatgpt', ...text('email'), ...text('planType') }, requiresOpenaiAuth: result.requiresOpenaiAuth };",
      "}"
    ]
  ],
  [
    99,
    [
      "function readLimits(value: unknown): NonNullable<AccountProbe['limits']> {",
      "  const result = object(value);",
      "  const snapshot = object(result?.rateLimits);",
      "  if (!result || !snapshot) throw new WireError(wire('wireEngine.codex.limitsResponseFormat'), 'Codex 사용 한도 응답 형식을 확인할 수 없어.');",
      "  const allowed = typeof result.ordinaryUsageAllowed === 'boolean' ? result.ordinaryUsageAllowed : null;",
      "  const limited = allowed === false || (allowed === null && typeof snapshot.rateLimitReachedType === 'string');",
      "  const ends = [snapshot.primary, snapshot.secondary].map(object).flatMap(window =>",
      "    window && typeof window.usedPercent === 'number' && window.usedPercent >= 100",
      "      && typeof window.resetsAt === 'number' && Number.isSafeInteger(window.resetsAt) && window.resetsAt > 0 ? [window.resetsAt] : []);",
      "  // 권유 칸(rateLimitUpsell)은 읽지 않는다. 사용 크레딧과 초기화권만 읽는다.",
      "  const credits = codexCredits(snapshot);",
      "  const resetCredits = codexResetCredits(result);",
      "  return { limited, ...(limited && ends.length ? { resetsAt: new Date(Math.max(...ends) * 1000).toISOString() } : {}), windows: codexWindows(snapshot),",
      "    ...(credits ? { credits } : {}), ...(resetCredits ? { resetCredits } : {}) };",
      "}"
    ]
  ]
];

const [copy, seed = '1', count = '400'] = process.argv.slice(2);
const path = resolve(copy, 'src/backend/codex-account.ts');
const source = readFileSync(path, 'utf8').split(/\r?\n/);
for (const [start, lines] of pinned) {
  for (const [i, line] of lines.entries()) {
    if (source[start - 1 + i] !== line) throw new Error(`Lair source changed at ${path}:${start + i}`);
  }
}
const prelude = `
  class WireError extends Error {
    constructor(code, message) { super(message); this.code = code; }
  }
  const wire = code => code;
  const codexCredits = snapshot => snapshot.hasCredits;
  const codexResetCredits = result => result.hasResetCredits;
  const codexWindows = snapshot => [snapshot.primary, snapshot.secondary];
`;
const { authRejection, readAccount, readLimits } = new Function(
  stripTypeScriptTypes(prelude + pinned.flatMap(([, lines]) => lines).join('\n')) +
  '\nreturn { authRejection, readAccount, readLimits };',
)();
const cases = [];
const kd = new Map();
function add(label, fields, expected) {
  cases.push({label, input: fields.join(' '), expected: String(expected)});
}
function known(id) {
  cases[cases.length - 1].known = id;
  kd.set(id, (kd.get(id) ?? 0) + 1);
}
function hex(text) {
  return Buffer.from(text, 'utf8').toString('hex') || '-';
}
function object(v) {
  return v !== null && typeof v === 'object' && !Array.isArray(v);
}
const fields = ['codexErrorInfo', 'errorCode', 'type', 'status', 'httpStatusCode'];
function auth(label, error) {
  const data = object(error?.data) ? error.data : {};
  const args = [error?.code, ...fields.map(key => data[key])].flatMap(value =>
    [value === 401 ? 1 : typeof value === 'string' ? 2 : 0, hex(typeof value === 'string' ? value : '')]);
  add(label, ['auth', ...args], +authRejection(error));
}
const tags = new Map([['chatgpt', 0], ['apiKey', 1], ['amazonBedrock', 2]]);
const kinds = new Map([[undefined, 0], ['chatgpt', 1], ['api-key', 2], ['bedrock', 3], ['other', 4]]);
function account(label, raw) {
  const a = raw?.account;
  const args = [+(object(raw) && typeof raw.requiresOpenaiAuth === 'boolean'),
    a == null ? 0 : object(a) ? 1 : 2, tags.get(a?.type) ?? 3];
  let result;
  try {
    result = readAccount(raw);
  } catch (e) {
    if (e.code !== 'wireEngine.codex.accountResponseFormat') throw e;
  }
  add(label, ['account', ...args], result ? kinds.get(result.account?.kind) : -1);
  if (result?.account?.kind === 'chatgpt') {
    for (const [key, output] of [['email', 'email'], ['planType', 'plan']]) {
      const text = typeof a[key] === 'string' ? a[key] : '';
      const oracle = result.account[output] ?? '';
      // Spec judge: longest prefix of whole Unicode scalars within 200 UTF-16 units.
      // Normalize ill-formed input at the UTF-8 host boundary.
      let spec = '';
      for (const scalar of text.toWellFormed()) {
        if (spec.length + scalar.length > 200) break;
        spec += scalar;
      }
      if (spec !== oracle && text.isWellFormed() &&
          (spec !== oracle.slice(0, -1) || !/[\uD800-\uDBFF]$/.test(oracle))) {
        throw new Error('Unexpected text discrepancy');
      }
      add(label + '-' + key, ['text', hex(text)], hex(spec === oracle ? oracle : spec));
      if (spec !== oracle) known('KD-1');
    }
  }
}
function windowArgs(window) {
  const { usedPercent: p, resetsAt: r } = object(window) ? window : {};
  const min = -(1n << 63n);
  const max = (1n << 63n) - 1n;
  const finite = Number.isFinite(p);
  const floored = finite ? BigInt(Math.floor(p)) : 0n;
  const floor = floored < min ? min : floored > max ? max : floored;
  const integer = Number.isInteger(r) && r >= -(2 ** 63) && r < 2 ** 63;
  return [floor.toString(), p === Infinity ? 2 : finite ? 1 : 0,
    integer ? BigInt(r).toString() : '0', +integer];
}
function readLimitResult(raw) {
  try {
    return readLimits(raw);
  } catch (e) {
    if (e.code === 'wireEngine.codex.limitsResponseFormat') return null;
    if (e instanceof RangeError) return { limited: true, resetsAt: '!' };
    throw e;
  }
}
function effectiveEnd(window) {
  const probe = readLimitResult({ ordinaryUsageAllowed: false, rateLimits: { primary: window } });
  if (probe.resetsAt === '!') return window.resetsAt;
  return probe.resetsAt ? Date.parse(probe.resetsAt) / 1000 : 0;
}
function limits(label, raw) {
  const s = raw?.rateLimits;
  const result = readLimitResult(raw);
  const valid = object(raw) && object(s);
  add(label, ['limited', +valid, +(typeof raw?.ordinaryUsageAllowed === 'boolean'),
    +(raw?.ordinaryUsageAllowed === true), +(typeof s?.rateLimitReachedType === 'string')], result ? +result.limited : -1);
  if (!valid) return;
  const windows = [s.primary, s.secondary];
  for (const [index, window] of windows.entries()) {
    add(label + '-window-' + index, ['window', ...windowArgs(window)], effectiveEnd(window));
  }
  add(label + '-reset', ['reset', +result.limited, ...windows.flatMap(windowArgs)], result.resetsAt ?? '-');
}
const tokens = [undefined, null, 401, 400, true, {}, [], '401', '0401', '401\n', ' unauthorized', 'unAUTHORIZED', 'unauthorized\r', 'unauthorİzed', 'ſ', ''];
for (const [slot, field] of ['code', ...fields].entries()) {
  for (const [j, value] of tokens.entries()) auth(`auth-${slot}-${j}`, field === 'code' ? { code: value } : { data: { [field]: value } });
}
auth('auth-missing', undefined);
auth('auth-array', {data: Object.assign([], {status: 401})});
auth('auth-message-only', { message: 'unauthorized', data: {message: '401'} });
const accounts = [undefined, null, [], 1, {}, {type:'apiKey'}, {type:'amazonBedrock'}, {type: 'APIKey'}, {type: 'chatgpt' }];
for (const flag of [undefined, false, true, 'true']) {
  for (const [i, value] of accounts.entries()) account(`account-${flag}-${i}`, {requiresOpenaiAuth: flag, account: value});
}
account('account-array', Object.assign([], {requiresOpenaiAuth: true}));
const texts = ['', 'a', '\u0000|\r\n', 'a'.repeat(199), 'a'.repeat(200), 'a'.repeat(201),
  '한'.repeat(201), 'é'.repeat(201), '😀'.repeat(101), 'a'.repeat(199) + '😀!', '\ud800x', 'x\udfff'];
for (const [i, value] of texts.entries()) account('text-' + i, {requiresOpenaiAuth: false, account: {type:'chatgpt', email:value, planType:value}});
account('text-wrong-type', {requiresOpenaiAuth: true, account: {type:'chatgpt', email:42, planType:false}});
for (const [i, raw] of [undefined, null, [], {}, {rateLimits:null}, {rateLimits:[]}, {rateLimits:'bad'}].entries()) limits('bad-limits-' + i, raw);
const percents = [undefined, null, '100', NaN, -Infinity, -0.5, 99, 99.999999, 100, 100.25, 101, Infinity, 1e308];
const seconds = [null, '30', NaN, -Infinity, -1, 0, 0.5, 1, 951782400, 1709164800, 253402300799,
  253402300800, 265641926400, 8640000000000, 8640000000001, Number.MAX_SAFE_INTEGER,
  Number.MAX_SAFE_INTEGER + 1, 2 ** 63, Infinity];
for (const [i, p] of percents.entries()) {
  for (const [j, r] of seconds.entries()) {
    limits(`percent-reset-${i}-${j}`, {ordinaryUsageAllowed:false, rateLimits:{primary:{usedPercent:p, resetsAt:r}}});
  }
}
for (const allowed of [null, false, true, 'false']) {
  for (const reached of [undefined, '', 'primary', false, {}]) {
    limits(`allowed-${allowed}-${String(reached)}`, {ordinaryUsageAllowed:allowed, hasResetCredits:true,
      rateLimits:{rateLimitReachedType:reached, hasCredits:true,
        primary:{usedPercent:105,resetsAt:45}, secondary:{usedPercent:100,resetsAt:90}}});
  }
}
limits('larger-primary', {ordinaryUsageAllowed:false, rateLimits:{primary:{usedPercent:100,resetsAt:90},secondary:{usedPercent:100,resetsAt:45}}});
limits('equal-windows', {ordinaryUsageAllowed:false, rateLimits:{primary:{usedPercent:100,resetsAt:90},secondary:{usedPercent:100,resetsAt:90}}});
limits('array-window', {ordinaryUsageAllowed:false, rateLimits:{primary:Object.assign([], {usedPercent:100,resetsAt:90})}});
const boundaries = cases.length;
let state = Number(seed) >>> 0;
function next() {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return state;
}
const pick = values => values[(next() >>> 12) % values.length];
for (let i = 0; i < Number(count); i++) {
  const label = 'random-' + i;
  const error = {code: pick(tokens), data: Object.fromEntries(fields.map(field => [field, pick(tokens)]))};
  auth(label + '-auth', error);
  const text = Array.from({length:(next() >>> 12) % 280}, () => pick(['x', 'é', '한', '😀', '|', '\u0000'])).join('');
  account(label + '-account', {requiresOpenaiAuth:pick([true,false,null]),
    account:pick([...accounts, {type:'chatgpt', email:text, planType:text}])});
  const window = () => pick([null, {}, {usedPercent:pick(percents), resetsAt:pick([...seconds, next(), next() * 1000])}]);
  limits(label + '-limits', {ordinaryUsageAllowed:pick([true,false,null]),
    rateLimits:{primary:window(), secondary:window(), rateLimitReachedType:pick([null, 'primary'])}});
}
console.error(`Lair 5f14b25b pinned: ${boundaries} boundary + ${cases.length - boundaries} random decisions (seed ${seed}, ${count} trials); KD-1 ${kd.get('KD-1') ?? 0}`);
console.log(JSON.stringify(cases));
