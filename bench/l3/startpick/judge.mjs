import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Runs the exact Lair lines (start-pick.ts, limit-scope.ts, listed-model.ts, start-engine-pick.ts and their callees from
// limit-now.ts, engine-model.ts and role-policy-core.ts, assembled and sha256-checked by run.py) and prints one answer line
// per case. Every case is answered by the known-difference (KD) spec: the same lines with
//   KD-case:    toLowerCase() folding ASCII letters only (the port folds ASCII; JS folds full Unicode),
//   KD-room:    room = -max(used) instead of 100 - max(used) (distinct maxima that round to the same 100 - x tie in JS),
//   KD-minutes: evidence minutes clamped to +-3e11 (the port's i64 end; no JS time can tell the difference).
// `--count` prints how many cases JS and the spec disagree, in total and per KD (each swap alone).
const [source, data, mode] = process.argv.slice(2);
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const opt = value => value === undefined || value === null ? '~' : hex(value);

const javascript = stripTypeScriptTypes(readFileSync(source, 'utf8'), { mode: 'strip' });
const SWAPS = {
  case: [/\.toLowerCase\(\)/g, '.replace(/[A-Z]+/g, s => s.toLowerCase())'],
  room: [/100 - Math\.max\(\.\.\.applied\.map\(window => window\.usedPercent\)\)/g, '-Math.max(...applied.map(window => window.usedPercent))'],
  minutes: [/\(?window\.minutes\s*\)?\s*\* 60_000/g, 'Math.min(Math.max(window.minutes, -3e11), 3e11) * 60_000'],
};
const EXPECT = { case: 4, room: 1, minutes: 2 };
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

const omit = obj => Object.fromEntries(Object.entries(obj).filter(([, v]) => v !== undefined && v !== null));

function model(m) {
  return omit({ id: m.id, label: m.label, labelI18n: m.labelI18n ?? undefined,
    efforts: m.efforts ? m.efforts.map(value => ({ value, label: value })) : undefined,
    speeds: m.speeds ? m.speeds.map(id => ({ id, label: id })) : undefined });
}

function candidate(c) {
  const windows = c.windows.map(w => omit({ id: w.id, label: w.id, usedPercent: w.usedPercent, minutes: w.minutes, resetsAt: w.resetsAt,
    checkedAt: w.checkedAt, scope: w.scope }));
  const limits = c.noLimits ? undefined : omit({ windows, credits: c.credits ?? undefined });
  const info = omit({ state: c.state, limitResetsAt: c.limitResetsAt, limits, models: c.models ? c.models.map(model) : undefined });
  return omit({ account: c.account, info, creditUse: c.creditUse, metered: c.metered, preferred: c.preferred, unusable: c.unusable ?? undefined });
}

function showPick(p) {
  if (p === undefined) return 'none';
  const sw = p.switched ? `${opt(p.switched.fromAccount)}:${p.switched.reason}:${opt(p.switched.scope)}:${p.switched.credit ? 1 : 0}` : '~';
  const reset = p.resetAt === undefined ? '~' : String(Date.parse(p.resetAt));
  const by = p.blockedBy ? `${p.blockedBy.reason}:${opt(p.blockedBy.scope)}` : '~';
  return `${opt(p.account)}|${sw}|${p.credit ? 1 : 0}|${p.blocked ? 1 : 0}|${reset}|${by}`;
}

function run(c, a) {
  switch (c.op) {
    case 'P': case 'A': {
      const input = omit({ engine: c.engine, model: c.model ? omit({ id: c.model.id, label: c.model.label }) : undefined,
        effort: c.effort, speed: c.speed, candidates: c.candidates.map(candidate), checkSingleLimit: c.checkSingle,
        creditsAllowed: c.creditsAllowed, now: c.now });
      return showPick(c.op === 'P' ? a.pickStartAccount(input) : a.pickAvailableStartAccount(input));
    }
    case 'S': return String(a.scopeMatchesModel(c.scope, omit({ id: c.model.id, label: c.model.label, labelI18n: c.model.labelI18n })));
    case 'L': {
      const models = c.models ? c.models.map(model) : undefined;
      const found = a.engineListedModel(c.engine, models, c.id);
      return found ? String(models.indexOf(found)) : '~';
    }
    case 'E': {
      const order = c.order.map(([engine, model]) => ({ engine: ENGINES[engine], model }));
      const step = a.pickStartEngine(ENGINES[c.engine], order, s => {
        const p = c.picks[order.indexOf(s)];
        return p === 0 ? undefined : p === 1 ? { blocked: true } : { account: 'a' };
      }, c.tried.map(t => ENGINES[t]));
      return step ? `${step.engine}:${hex(step.model)}` : '~';
    }
    case 'T': {
      const found = a.tierModels(TIERS[c.tier], c.defaultModel, c.ids.map(id => ({ id })));
      return found.length ? found.map(hex).join(',') : '~';
    }
    case 'K': return opt(a.pickTierModel(TIERS[c.tier], c.defaultModel, c.ids.map(id => ({ id }))));
    default: throw new Error('op ' + c.op);
  }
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
