import assert from 'node:assert/strict';
import fs from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';

const backend = [
  "export function codexResetCredits(response: unknown): EngineResetCredits | undefined {",
  "  const credits = object(object(response)?.rateLimitResetCredits);",
  "  const count = credits?.availableCount;",
  "  if (!credits || typeof count !== 'number' || !Number.isSafeInteger(count) || count < 0) return undefined;",
  "  const expires = (Array.isArray(credits.credits) ? credits.credits : []).flatMap(raw => {",
  "    const item = object(raw);",
  "    const at = item?.expiresAt;",
  "    return item && item.status === 'available' && item.resetType === 'codexRateLimits' && typeof at === 'number' && Number.isSafeInteger(at) && at > 0 ? [at] : [];",
  "  });",
  "  const earliest = expires.length ? epoch(Math.min(...expires)) : undefined;",
  "  return { available: count, ...(earliest ? { earliestExpiresAt: earliest } : {}) };",
  "}",
  "",
  "const key = (window: LimitWindow) => `${window.id}:${window.scope?.toLowerCase() ?? ''}`;",
  "",
  "// 한도 판정(isLimitedNow)과 그 의존은 화면도 쓰므로 src/logic 에 둔다(B-521). 기존 사용처가 바뀌지 않게 여기서 다시 내보낸다.",
  "export { REQUEST_ONLY_WINDOW_IDS, creditsAvailable, hasLiveLimitEvidence, isLimitedNow, limitBlocksNoCredits, limitBlocksPicked, limitSpendState, limitSpendsCredits } from '../logic/limit-now';",
  "",
  "/** 조회(full)는 그 엔진의 창 전체를 바꾸되 만료 전 요청 전용 창은 남기고, 요청 중 사건은 받은 창만 바꾼다(docs/notes/limits-2026-09-24.md 5번, B-180 G5). */",
  "export function mergeLimits(previous: EngineLimits | undefined, windows: LimitWindow[], full: boolean, now = new Date()): EngineLimits {",
  "  const incoming = new Set(windows.map(key));",
  "  const at = now.getTime();",
  "  const kept = (previous?.windows ?? []).filter(window => !incoming.has(key(window)) && (!full || (isRequestOnly(window) && evidenceAlive(window, at))));",
  "  const { error: _error, errorI18n: _errorI18n, ...rest } = previous ?? { windows: [] };",
  "  return { ...rest, windows: [...windows, ...kept].slice(0, 12), checkedAt: now.toISOString() };",
  "}",
  "",
  "/**",
  " * 한도 조회(full) 결과를 반영한 한도와 상태(B-180 감사 1). 해제 시각 없이 요청 전용 창만으로 걸린 usage-limit 은 그 창이 만료돼 조회가 지우면",
  " * isLimitedNow 가 이미 풀었던 판정과 같게 ready 로 둔다. 그 밖의 상태는 그대로다.",
  " */",
  "export function queriedLimitsInfo(info: EngineInfo, windows: LimitWindow[], credits?: EngineCredits, resetCredits?: EngineResetCredits, now = new Date()): Pick<EngineInfo, 'limits' | 'state'> {",
  "  // 전체 조회라 크레딧·초기화권도 통째로 바꾼다: 주어지면 그 값, 없으면 앞 값을 지운다(옛 Codex 는 모름).",
  "  const { credits: _previousCredits, resetCredits: _previousResetCredits, ...merged } = mergeLimits(info.limits, windows, true, now);",
  "  const limits: EngineLimits = { ...merged, ...(credits ? { credits } : {}), ...(resetCredits ? { resetCredits } : {}) };",
  "  const hadEvidence = (info.limits?.windows ?? []).some(isRequestOnly);",
  "  const released = info.state === 'usage-limit' && !info.limitResetsAt && hadEvidence && !limits.windows.some(isRequestOnly);",
  "  return { limits, state: released ? 'ready' : info.state };",
  "}",
  "",
  "/** 요청 전용 창을 뺀 한도(성공한 요청은 한도가 풀렸다는 증거, B-180 G2). 한도가 없으면 없다. */",
  "export function withoutRequestOnlyWindows(limits: EngineLimits | undefined): EngineLimits | undefined {",
  "  if (!limits || !limits.windows.some(isRequestOnly)) return limits;",
  "  return { ...limits, windows: limits.windows.filter(window => !isRequestOnly(window)) };",
  "}",
  "",
  "/** 준비 확인 결과가 ready 여도 이전 한도(또는 결과의 한도)에 살아 있는 증거 창이 있으면 usage-limit 으로 둔다. available 은 결과 그대로다(B-180 논쟁 필수 3). */",
  "export function withLimitEvidence(info: EngineInfo, previous: EngineLimits | undefined, now = Date.now()): EngineInfo {",
  "  return info.state === 'ready' && (hasLiveLimitEvidence(info.limits, now) || hasLiveLimitEvidence(previous, now)) ? { ...info, state: 'usage-limit' } : info;",
  "}",
].join("\n");
const logic = [
  "import type { EngineId, EngineInfo, EngineLimits, LimitWindow } from '../shared/contracts';",
  "",
  "/**",
  " * 한도 조회가 만들지 않고 요청 오류로만 아는 창의 id(docs/notes/grok-limit-agy-auth-phone-lists-2026-10-19.md B-180 G5).",
  " * 조회(full) 합치기가 이 창을 지우지 않고, 증거가 끝나는 때(checkedAt+minutes)에 버린다.",
  " */",
  "export const REQUEST_ONLY_WINDOW_IDS: readonly string[] = ['grok-free'];",
  "",
  "export const isRequestOnly = (window: LimitWindow) => REQUEST_ONLY_WINDOW_IDS.includes(window.id);",
  "",
  "/** 요청 전용 창의 증거가 아직 살아 있나. 길이나 받은 시각을 모르면 살아 있다고 보지 않는다. */",
  "export function evidenceAlive(window: LimitWindow, now: number): boolean {",
  "  const checked = Date.parse(window.checkedAt);",
  "  return typeof window.minutes === 'number' && Number.isFinite(checked) && checked + window.minutes * 60_000 > now;",
  "}",
  "",
  "/** 오류로 확인한 100% 이상 한도 증거가 아직 살아 있는 요청 전용 창이 있나. */",
  "export function hasLiveLimitEvidence(limits: EngineLimits | undefined, now = Date.now()): boolean {",
  "  return !!limits?.windows.some(window => isRequestOnly(window) && window.usedPercent >= 100 && evidenceAlive(window, now));",
  "}",
].join("\n");
const [backendPath, logicPath, wire, random, seed] = process.argv.slice(2);
function check(path, first, snapshot) {
  const lines = fs.readFileSync(path, 'utf8').split(/\r?\n/);
  snapshot.split('\n').forEach((line, i) =>
    assert.equal(lines[first + i - 1], line, path + ':' + (first + i)));
}
check(backendPath, 176, backend);
check(logicPath, 1, logic);

const text = logic.split('\n').slice(1).join('\n') + '\n' +
  backend.split('\n').filter(line => !line.startsWith('export {')).join('\n');
const executable = stripTypeScriptTypes(text).replace(/^export /gm, '');
const build = new Function('object', 'epoch', 'Date', executable + '\nreturn {' +
  'REQUEST_ONLY_WINDOW_IDS,isRequestOnly,evidenceAlive,hasLiveLimitEvidence,' +
  'mergeLimits,queriedLimitsInfo,withoutRequestOnlyWindows,withLimitEvidence,codexResetCredits};');
const object = x => x && typeof x === 'object' && !Array.isArray(x) ? x : undefined;
// epoch stays in the host. Capture its numeric argument to judge the pure entry.
const lair = build(object, x => x, Date);
const cap = 12;
const max = Number.MAX_SAFE_INTEGER;
const now = Date.parse('2026-12-05T00:00:00.000Z');
const iso = new Date(now).toISOString();
const states = ['ready', 'usage-limit', 'other'];
const stateCode = x => states.indexOf(x);
function window(id, scope, minutes, checkedAt = iso, usedPercent = 100) {
  return {id, scope, minutes, checkedAt, usedPercent};
}
function specParse(s) {
  const date = /^\d{4}-(?:0[1-9]|1[0-2])-(?:0[1-9]|[12]\d|3[01])/;
  const time = /^T(?:[01]\d|2[0-4]):[0-5]\d:[0-5]\d(?:\.\d{3})?(?:Z|[+-](?:[01]\d|2[0-3]):[0-5]\d)$/;
  if (!date.test(s) || (s.length !== 10 && !time.test(s.slice(10)))) return NaN;
  return Date.parse(s);
}
class SpecDate extends Date {
  static parse(s) { return specParse(s); }
}
const isoLair = build(object, x => x, SpecDate);
const scope = w => w.scope?.toLowerCase() ?? '';
function specMerge(previous, incoming, full) {
  return [...incoming, ...previous.filter(p =>
    !incoming.some(w => p.id === w.id && scope(p) === scope(w)) &&
    (!full || (lair.isRequestOnly(p) && isoLair.evidenceAlive(p, now))))].slice(0, cap);
}
const hex = x => Buffer.from(x, 'utf8').toString('hex') || '-';
const scalar = x => typeof x === 'boolean' ? Number(x) : typeof x === 'string' ? hex(x) : x;
const encode = x => Array.isArray(x) ? x.map(scalar).join(',') || '_' : scalar(x);
const rows = [];
function add(entry, expected, args = [], kd = '-') {
  rows.push([entry, encode(expected), kd, ...args.map(encode)].join('\t'));
}
const ids = ws => ws.map(w => w.id);
const scopes = ws => ws.map(scope);
const hasMinutes = ws => ws.map(w => typeof w.minutes === 'number');
const minutes = ws => ws.map(w => w.minutes ?? 0);
const checked = ws => ws.map(w => w.checkedAt);
const liveArgs = ws => [ids(ws), ws.map(w => w.usedPercent >= 100), hasMinutes(ws), minutes(ws), checked(ws)];
function batch(p, w, full, state, reset, allowed = []) {
  const previous = {windows: p};
  const date = new Date(now);
  const info = {state: states[state], limitResetsAt: reset ? iso : undefined, limits: previous};
  const request = ws => ws.some(lair.isRequestOnly);
  const kept = ws => ws.slice(Math.min(w.length, cap)).map(x => p.indexOf(x));
  const choose = (actual, spec, label) => {
    if (encode(actual) === encode(spec)) return [actual, '-'];
    assert(allowed.includes(label), 'unexpected oracle/spec difference: ' + label);
    return [spec, label];
  };
  const args = [ids(w), scopes(w), ids(p), scopes(p), hasMinutes(p), minutes(p), checked(p)];
  const label = allowed.includes('KD-key') ? 'KD-key' : 'KD-date';
  const merged = lair.mergeLimits(previous, w, full, date).windows;
  const [keep, keepKD] = choose(kept(merged), kept(specMerge(p,w,full)), label);
  add('merge_keep', keep, [...args, full, now], keepKD);
  const actual = lair.queriedLimitsInfo(info, w, undefined, undefined, date);
  const specRelease = state === 1 && !reset && request(p) && !request(specMerge(p,w,true));
  const [queried, queryKD] = choose(stateCode(actual.state), specRelease ? 0 : state, label);
  add('queried_state', queried, [state, reset, ...args, now], queryKD);
  add('merged_len', lair.mergeLimits(undefined, [...w, ...p], false, date).windows.length, [w.length, p.length]);
  add('has_request_only', request(p), [ids(p)]);
  const filtered = lair.withoutRequestOnlyWindows(previous);
  assert.equal(filtered === previous, !request(p));
  add('without_request_only', filtered.windows.map(x => p.indexOf(x)), [ids(p)]);
  const [live, liveKD] = choose(lair.hasLiveLimitEvidence(previous,now),
    isoLair.hasLiveLimitEvidence(previous,now), 'KD-date');
  add('has_live_limit_evidence', live, [...liveArgs(p),now], liveKD);
  const currentInfo = {...info, limits: {windows: w}};
  const [next, nextKD] = choose(stateCode(lair.withLimitEvidence(currentInfo,previous,now).state),
    stateCode(isoLair.withLimitEvidence(currentInfo,previous,now).state), 'KD-date');
  add('state_with_evidence', next, [state,...liveArgs(w),...liveArgs(p),now], nextKD);
}

const response = (availableCount, credits) => ({rateLimitResetCredits: {availableCount,credits}});
const credit = (at, status = 'available', resetType = 'codexRateLimits') => ({status,resetType,expiresAt:at});
const textField = x => typeof x === 'string' ? x : '';
const intField = x => Number.isSafeInteger(x) ? x : Number.isInteger(x) ? Math.sign(x) * (max + 1) : 0;
function credits(items, huge = false) {
  const args = [items.map(x => textField(object(x)?.status)),
    items.map(x => textField(object(x)?.resetType)), items.map(x => Number.isInteger(object(x)?.expiresAt)),
    items.map(x => intField(object(x)?.expiresAt))];
  if (!huge) {
    add('reset_credits_earliest', lair.codexResetCredits(response(0,items)).earliestExpiresAt ?? 0,args);
    return;
  }
  assert.throws(() => lair.codexResetCredits(response(0,items)), RangeError);
  const earliest = items.reduce((best, item) => Math.min(best, item.expiresAt), Infinity);
  add('reset_credits_earliest', earliest, args, 'KD-spread');
}

add('window_cap', lair.mergeLimits(undefined,Array(13).fill(window('x')),false,new Date(now)).windows.length);
add('ready_code', stateCode(lair.queriedLimitsInfo({state:'usage-limit',limits:{windows:[window('grok-free')]}},[],undefined,undefined,new Date(now)).state));
add('usage_limit_code', stateCode(lair.withLimitEvidence({state:'ready'}, {windows:[window('grok-free','',1)]},now).state));
add('safe_count_max', max);
add('request_only_count', lair.REQUEST_ONLY_WINDOW_IDS.length);
for (const i of [-1,0,1,100]) add('request_only_id', lair.REQUEST_ONLY_WINDOW_IDS[i] ?? '', [i]);
for (const s of [0,1,2]) for (const reset of [false,true])
  for (const had of [false,true]) for (const has of [false,true]) {
    const prev = had ? [window('grok-free')] : [];
    const next = has ? [window('grok-free')] : [];
    const result = lair.queriedLimitsInfo({state:states[s],limitResetsAt:reset ? iso : undefined,
      limits:{windows:prev}},next,undefined,undefined,new Date(now));
    add('released', s === 1 && result.state === 'ready', [s,reset,had,has]);
  }
for (const checkedAt of [iso,'December 5, 2026 UTC','2026-12-05','2026-12-05T01:00:00+01:00','bad'])
  for (const m of [undefined,-200000000001,-1,0,1,200000000001])
    for (const at of [now-1,now,now+59999,now+60000]) {
      const w = window('grok-free','',m,checkedAt);
      const expected = isoLair.evidenceAlive(w,at);
      add('evidence_alive',expected,[checkedAt,m !== undefined,m ?? 0,at],
        expected === lair.evidenceAlive(w,at) ? '-' : 'KD-date');
    }
for (const count of [null,'1',-1,-0.5,0,1,1.5,max-1,max,max+1,Infinity])
  add('reset_count_ok',!!lair.codexResetCredits(response(count,[])),[Number.isInteger(count),intField(count)]);
for (const at of [undefined,-1,0,1,1.5,max,max+1]) for (const status of ['available','used'])
  for (const type of ['codexRateLimits','other']) {
    const c = credit(at,status,type);
    add('usable_credit',!!lair.codexResetCredits(response(0,[c])).earliestExpiresAt,
      [status,type,Number.isInteger(at),intField(at)]);
  }
credits([]);
credits([null, [], false, 'text', {}, credit(8), credit(5), credit(5), credit(1,'used'), credit(max+1)]);
credits([credit(max)]);
credits(Array.from({length: 200000}, (_,i) => credit(200000-i)), true);
add('merged_len', 12, [9223372036854775807n,9223372036854775807n]);

batch([],[],false,1,false);
batch([window('grok-free','',0)],[],true,1,false);
batch([window('grok-free','',1)],[],true,1,false);
batch([window('grok-free','',1,'December 5, 2026 UTC')],[],true,1,false,['KD-date']);
batch([window('grok-free','',1,'December 5, 2026 UTC')],[],true,0,false,['KD-date']);
batch([window('a:b','c')],[window('a','b:c')],false,1,false,['KD-key']);
batch([window('x','İ'), window('x','other'), window('x')],[window('x','i\u0307'), window('x','')],false,1,false);
for (const n of [0,1,11,12,13]) for (const full of [false,true]) {
  const p = Array.from({length:14},(_,i) => window('grok-free',String(i),1));
  const w = Array.from({length:n},(_,i) => window('incoming',String(i)));
  if (n === 13) w[12] = window('grok-free','0');
  batch(p,w,full,1,false);
  batch([window('grok-free')],w,full,1,false);
}
let rng = Number(seed) >>> 0;
function pick(n) {
  rng = (Math.imul(rng,1664525) + 1013904223) >>> 0;
  return (rng >>> 8) % n;
}
function pickFrom(xs) { return xs[pick(xs.length)]; }
function windows() {
  return Array.from({length:pick(18)}, () =>
    window(pickFrom(['grok-free','grok-free','x','한도']),pickFrom([undefined,'','É','a','b']),
      pickFrom([undefined,-1,0,1,2]),pickFrom([iso,'2026-12-04','bad']),pickFrom([0,99.9,100,101])));
}
for (let i=0; i<Number(random); i++) {
  batch(windows(),windows(),!!pick(2),pick(3),!!pick(2));
  credits(Array.from({length:pick(15)},() => credit(pickFrom([0,1,3,8,9,max,max+1,0.1]),
    pickFrom(['available','available','used',null]), pickFrom(['codexRateLimits','codexRateLimits','x']))));
}
fs.writeFileSync(wire, rows.join('\n')+'\n');
console.log('Lair 6e7cbdaa: ' + rows.length + ' cases; pinned excerpts matched line by line');
