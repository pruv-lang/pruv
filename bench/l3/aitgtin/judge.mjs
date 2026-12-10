// LMAP-DP / LMAP-AAP output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one line per case on stdout.
// run.py's lair copy holds lair.ts: the judged lines at LAIR_COMMIT (dc75b4738), cut by number and checked by sha256:
// src/shared/contracts.ts (ENGINE_IDS, RETIRED_ENGINE_IDS, RETIRED_ENGINE_LABELS, ENGINE_LABELS),
// src/logic/engines.ts (isRetiredEngine), src/backend/role-policy-resolve.ts (DEFAULT_ACCOUNT) and
// src/backend/ai-targets-input.ts 26-76 (targetEngineIds, hasDelegableExtraAccount, enginesWithModel, aiTargetEngines;
// the AiTargetEnginesDeps type sits in type positions only). No Electron / node import of those files is loaded. Node
// strips the types and runs the lines as written. No spec.ts: the port has no known difference (README).
// Encodings (harness.rs prints the same): `T` / `W` -> engine positions in ENGINE_IDS `,`-joined; `D` -> `0` / `1`;
// `A` -> per returned engine, `/`-joined:
// `<position>:<default id>:<state>:<available>:<limitsApplicable>:<ready>:<readyReason or ->:<extras>` with extras
// `<kind>.<limitsApplicable>` `,`-joined (or `-`).
// aiTargetEngines' host callbacks are stubs: policyOf answers the case's `ready` (readyReason 'not-ready' when false) for
// the default account, readsLimits the case's `limits`, authKind the extra account's auth kind, loginName undefined,
// modelAllowOf / modelsSourceOf fixed (record assembly, not ported).
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);

const unhex = h => h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8');
const enabledOf = flags => Object.fromEntries(m.ENGINE_IDS.map((e, k) => [e, flags[k] === 1]));
const codes = ids => ids.map(id => m.ENGINE_IDS.indexOf(id)).join(',');
const b = x => x ? 1 : 0;

function views(c) {
  return Object.fromEntries(m.ENGINE_IDS.map((e, k) => {
    const v = c.views[k];
    const view = { state: 'ready', available: true };
    if (v.models !== null) view.models = v.models.map(x => ({ id: unhex(x) }));
    if (v.accounts !== null) {
      view.accounts = v.accounts.map((a, j) => a === null ? { id: `a${j}` } : { id: `a${j}`, models: a.map(x => ({ id: unhex(x) })) });
    }
    return [e, view];
  }));
}

function targets(c) {
  const vs = {};
  const logins = {};
  const auth = {};
  m.ENGINE_IDS.forEach((e, k) => {
    const x = c.engines[k];
    const view = { state: x.state, available: x.avail === 1, models: [] };
    if (x.kind !== null) view.account = { kind: x.kind };
    view.accounts = x.extras.map(([provider, invalid, ak], j) => {
      const id = `${e}-x${j}`;
      auth[id] = ak === null ? undefined : ak;
      const acc = { id, name: id, state: 'ready', available: true };
      if (provider !== null) acc.provider = provider;
      if (invalid !== null) acc.providerInvalid = invalid;
      return acc;
    });
    vs[e] = view;
    if (x.removed === 'absent') return;
    logins[e] = x.removed === 'nologin' ? {} : { removed: x.removed };
  });
  const policyOf = (context, id, accountId) => {
    const ready = accountId === undefined ? c.engines[m.ENGINE_IDS.indexOf(id)].ready === 1 : true;
    return ready ? { allowed: true, ready } : { allowed: true, ready, readyReason: 'not-ready' };
  };
  const out = m.aiTargetEngines({
    views: vs, enabled: enabledOf(c.enabled), context: {}, defaultName: 'Default', limitedTargets: false,
    engineLogins: c.loginsAbsent ? undefined : logins,
    readsLimits: id => c.engines[m.ENGINE_IDS.indexOf(id)].limits === 1,
    loginName: () => undefined, authKind: id => auth[id], policyOf,
    modelAllowOf: () => undefined, modelsSourceOf: () => ({ modelsSource: 'state' }),
  });
  return out.map(t => {
    const [d, ...extra] = t.accounts;
    const ex = extra.map(a => `${a.kind}.${b(a.limitsApplicable)}`).join(',') || '-';
    return `${m.ENGINE_IDS.indexOf(t.id)}:${d.id}:${d.state}:${b(d.available)}:${b(d.limitsApplicable)}:${b(d.policy.ready)}:`
      + `${d.policy.readyReason ?? '-'}:${ex}`;
  }).join('/');
}

function one(c) {
  switch (c.p) {
    case 'T': return codes(m.targetEngineIds(enabledOf(c.enabled)));
    case 'W': return codes(m.enginesWithModel(views(c), enabledOf(c.enabled), unhex(c.model)));
    case 'D': return String(b(m.hasDelegableExtraAccount(enabledOf(c.enabled), c.accounts.map(engine => ({ engine })))));
    case 'A': return targets(c);
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
for (const c of cases) process.stdout.write(`${one(c)}\n`);
