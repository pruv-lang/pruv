import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Runs the exact Lair lines (schedules.ts pickScheduleStart / pickAutoStart, schedule-credit-stop.ts
// earliestScheduleReset / addScheduleLimitRemedies, start-engine-pick.ts pickStartEngine / tierModels and
// role-policy-core.ts tierOf; assembled and sha256-checked by run.py) and prints one answer line per case. The callees
// the port takes as host facts are stubs over the case (README "host facts"):
//   isEngineOn             the case's `on` flag,
//   startCandidates        the case's candidates with `preferred` set by start-account.ts lines 49 and 59,
//   pickAvailableStartAccount  the case's answer for (engine, model); undefined for an empty candidate list or no answer;
//                          the one-candidate call of addScheduleLimitRemedies (no `effort` key) reads alonePref / aloneOther,
//   refreshStalePreferred  records (engine, preferredAccount),
//   choiceAccount          { id } (names are display only),
//   scheduledTargetLimit   undefined (the pinned start comes back as is),
//   creditsAvailable / resetCreditOffered  the candidate's flags.
// Every case is answered by the known-difference (KD) spec: the same lines with
//   KD-case: toLowerCase() folding ASCII letters only (the port folds ASCII; JS folds full Unicode),
//   KD-iso:  earliestScheduleReset's ISO text sort as a millisecond sort (same order for years 0000-9999).
// `--count` prints how many cases JS and the spec disagree, in total and per KD (each swap alone).
const [source, data, mode] = process.argv.slice(2);
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const opt = value => value === undefined || value === null ? '~' : hex(value);

const STUBS = `
const ENGINES = ['codex', 'claude', 'grok', 'agy', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor'];
const C = () => globalThis.__case;
const engineOf = engine => C().engines[ENGINES.indexOf(engine)];
const isoOf = ms => new Date(ms).toISOString();
function isEngineOn(engine, enabled) { return enabled[engine]; }
function creditsAvailable(limits) { return limits.credits; }
function resetCreditOffered(limits) { return limits.reset; }
function startCandidates(engine, preferredAccount, deps) {
  return engineOf(engine).cands.map(c => ({ ...(c.account === null ? {} : { account: c.account }),
    info: { limits: { credits: c.credits, reset: c.resetOffered } }, creditUse: c.creditUse, metered: c.metered, unusable: c.unusable,
    preferred: c.account === null ? preferredAccount === undefined : c.account === preferredAccount, host: c }));
}
function pickAvailableStartAccount(input) {
  const e = engineOf(input.engine);
  const row = e.avail.findIndex(a => a.model === input.model.id);
  if (!('effort' in input)) {
    const c = input.candidates[0];
    return { blocked: (c.preferred ? c.host.alonePref : c.host.aloneOther)[row] ?? false };
  }
  if (!input.candidates.length || row < 0 || !e.avail[row].found) return undefined;
  const a = e.avail[row];
  return { ...(a.account === null ? {} : { account: a.account }),
    switched: a.switched ? { ...(a.switched.from === null ? {} : { fromAccount: a.switched.from }), reason: a.switched.reason,
      ...(a.switched.scope === null ? {} : { scope: a.switched.scope }) } : undefined,
    blocked: a.blocked, blockedBy: a.by ? { reason: a.by.reason, ...(a.by.scope === null ? {} : { scope: a.by.scope }) } : undefined,
    resetAt: a.resetAt === null ? undefined : isoOf(a.resetAt) };
}
function refreshStalePreferred(engine, preferredAccount, candidates, now, deps) { C().refresh.push([engine, preferredAccount]); }
function choiceAccount(engine, id, deps) { return id === undefined ? {} : { id }; }
function scheduledTargetLimit(start, now, accounts) { C().pinned = start; return undefined; }
`;

const javascript = STUBS + stripTypeScriptTypes(readFileSync(source, 'utf8'), { mode: 'strip' });
const SWAPS = {
  case: [/\.toLowerCase\(\)/g, '.replace(/[A-Z]+/g, s => s.toLowerCase())'],
  iso: [/times\.sort\(\)\[0\]/g, 'times.sort((x, y) => Date.parse(x) - Date.parse(y))[0]'],
};
const EXPECT = { case: 1, iso: 1 };
function swapped(names) {
  let code = javascript;
  for (const name of names) {
    const [pattern, replacement] = SWAPS[name];
    const hits = code.match(pattern)?.length ?? 0;
    if (hits !== EXPECT[name]) throw new Error(`KD swap ${name} matched ${hits} sites, expected ${EXPECT[name]}`);
    code = code.replace(pattern, replacement);
  }
  return code;
}
const load = async code => import('data:text/javascript;base64,' + Buffer.from(code).toString('base64'));
const api = await load(javascript);
const specApi = await load(swapped(Object.keys(SWAPS)));
const oneApi = {};
for (const name of Object.keys(SWAPS)) oneApi[name] = await load(swapped([name]));

const ENGINES = ['codex', 'claude', 'grok', 'agy', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor'];
const TIERS = ['cheap', 'mid', 'strong'];
const omit = obj => Object.fromEntries(Object.entries(obj).filter(([, v]) => v !== undefined));

function account(a) {
  if (a === undefined) return '!';
  return a.id === undefined ? '~' : hex(a.id);
}

function showStart(s) {
  const c = s.choice;
  const choice = c ? [c.engine, c.toEngine ?? '~', opt(c.toModel), account(c.fromAccount), account(c.toAccount), c.reason, opt(c.scope),
    c.allBlocked ? 1 : 0, c.resetAt === undefined ? '~' : String(Date.parse(c.resetAt))].join(',') : '~';
  const remedies = (s.remedies ?? []).map(r => `${r.engine}/${opt(r.account)}/${r.code}`).join(';') || '~';
  return `${s.engine}:${hex(s.model)}:${opt(s.effort)}:${opt(s.account)}:${choice}:${remedies}`;
}

function run(c, a) {
  const host = { engines: c.engines, refresh: [], pinned: undefined };
  globalThis.__case = host;
  const input = omit({ engine: ENGINES[c.input.engine], model: c.input.model, effort: c.input.effort ?? undefined,
    account: c.input.account ?? undefined, script: c.input.script || undefined,
    engineAny: c.input.tier === null ? undefined : { tier: TIERS[c.input.tier] }, startFallback: c.input.startFallback ?? undefined });
  const target = c.target === null ? undefined : omit({ engine: c.target.engine === null ? undefined : ENGINES[c.target.engine],
    model: c.target.model, effort: c.target.effort, account: c.target.account ?? undefined });
  const enabled = Object.fromEntries(ENGINES.map((name, i) => [name, c.engines[i].on]));
  const options = {
    defaultEngine: () => ENGINES[c.defaultEngine],
    scheduleEngine: () => c.scheduleEngine === null ? undefined : ENGINES[c.scheduleEngine],
    defaultModel: () => { throw new Error('defaultModel is not read'); },
    engineDefaultModel: engine => c.engines[ENGINES.indexOf(engine)].defaultModel,
    preferredAccount: engine => c.engines[ENGINES.indexOf(engine)].preferred ?? undefined,
    recoveryOrder: () => c.order.map(([engine, model, acct]) => omit({ engine: ENGINES[engine], model, account: acct ?? undefined })),
    startFallback: () => c.startFallback,
    accounts: {},
    models: engine => c.engines[ENGINES.indexOf(engine)].models.map(id => ({ id })),
  };
  const result = a.pickScheduleStart(input, target, 1_765_000_000_000, enabled, options);
  const same = c.target !== null && !c.input.script;
  const way = result === undefined ? 'none' : result === host.pinned ? (same ? 'pinned-same' : 'pinned-input') : 'auto';
  const start = way === 'auto' ? showStart(result) : '-';
  const refresh = host.refresh.map(([engine, acct]) => `${engine}/${opt(acct)}`).join(';') || '~';
  return `${way}|${start}|${refresh}`;
}

const cases = JSON.parse(readFileSync(data, 'utf8'));
const lines = [];
let differ = 0;
const per = Object.fromEntries(Object.keys(SWAPS).map(name => [name, 0]));
for (const c of cases) {
  const answer = run(c, specApi);
  const js = run(c, api);
  if (js !== answer) {
    differ += 1;
    for (const name of Object.keys(SWAPS)) if (run(c, oneApi[name]) !== js) per[name] += 1;
  }
  lines.push(answer);
}
console.log(lines.join('\n'));
if (mode === '--count') console.error(`kd-differ ${differ} (${Object.entries(per).map(([k, v]) => `KD-${k} ${v}`).join(', ')})`);
