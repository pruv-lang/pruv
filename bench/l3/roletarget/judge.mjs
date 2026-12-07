import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Runs the exact Lair lines (role-policy-resolve.ts + path-compare.ts withinKey, assembled and sha256-checked by run.py)
// against host facts built from each case. Host callees are stubs below.
const [source, data] = process.argv.slice(2);
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const optHex = value => value === undefined || value === null ? '~' : hex(value);
const ENGINES = ['codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor'];
let platform = 'linux';

globalThis.ENGINE_IDS = ENGINES;
globalThis.ENGINE_LABELS = new Proxy({}, { get: (_, key) => String(key) });
globalThis.ENGINE_SWITCH_REFUSALS = { off: 'off' };
globalThis.engineText = table => table;
globalThis.SERVICE_ENGINE_TEXT = new Proxy({
  targetUnknownKey: key => ['unknownKey', key],
  targetValueText: key => ['valueText', key],
  targetUnknownEngine: text => ['unknownEngine', text],
  targetEngineOff: text => ['engineOff', text],
  targetEmpty: ['empty'],
  folderUnreadable: 'unreadable',
  folderMismatch: 'mismatch',
}, { get: (table, key) => key in table ? table[key] : () => 'text' });
globalThis.wire = (key, args) => ({ key, args });
globalThis.reasonWire = () => 0;
globalThis.reasonText = () => 'text';
globalThis.listedModel = (models, id) => models?.find(model => model.id === id);
globalThis.limitBlocksPicked = (_engine, info) => Boolean(info.limited);
globalThis.limitBlocksNoCredits = (_engine, info) => Boolean(info.limited);
globalThis.within = (root, path) => !root.startsWith('!') && !path.startsWith('!') && api.withinKey(root, path, true, platform);

const javascript = stripTypeScriptTypes(readFileSync(source, 'utf8'), { mode: 'strip' });
const api = await import('data:text/javascript;base64,' + Buffer.from(javascript).toString('base64'));

const worker = { runWorker: () => {}, capabilities: { workerModes: ['write'] } };
const withEngines = make => Object.fromEntries(ENGINES.map(engine => [engine, make(engine)]));

// Slot rows -> the Lair policy and readiness context. Usable rows carry listed models, unusable rows a blocked account `x<i>`.
function lair(slots) {
  const infos = new Map();
  const running = new Map();
  const infoOf = (engine, account) => {
    const key = ENGINES[engine] + '|' + account;
    if (!infos.has(key)) infos.set(key, { state: 'ready', models: [], limited: false });
    return infos.get(key);
  };
  slots.forEach(([usable, , engine, model, effort, speed, account, count], index) => {
    const key = ENGINES[engine] + '|' + account;
    if (running.has(key) && running.get(key) !== count) throw new Error('running differs for ' + key);
    running.set(key, count);
    if (!usable) {
      if (account === 'default') throw new Error('unusable row needs a blocked account');
      return;
    }
    const info = infoOf(engine, account);
    let entry = info.models.find(item => item.id === model);
    if (!entry) info.models.push(entry = { id: model, efforts: [], speeds: [] });
    if (effort) entry.efforts.push({ value: effort });
    if (speed) entry.speeds.push({ id: speed });
  });
  const context = {
    engines: withEngines(() => worker),
    info: withEngines(engine => infoOf(ENGINES.indexOf(engine), 'default')),
    installing: () => false,
    accounts: id => {
      const at = slots.findIndex(row => row[6] === id);
      if (at < 0) return undefined;
      const engine = ENGINES[slots[at][2]];
      if (!slots[at][0]) return { engine, name: id, info: { state: 'ready' }, blocked: 'blocked#' + at };
      return { engine, name: id, info: infoOf(slots[at][2], id) };
    },
    running: (engine, account) => running.get(engine + '|' + (account ?? 'default')) ?? 0,
  };
  const targets = slots.map(([, , engine, model, effort, speed, account]) => ({
    target: {
      engine: ENGINES[engine], model, account,
      ...(effort === null ? {} : { effort }), ...(speed === null ? {} : { speed }),
    },
    source: 'global',
  }));
  const policy = { roles: { implement: { targets } }, rules: { allowedTargets: 'all' } };
  return { policy, context, skip: new Set(slots.flatMap((row, index) => row[1] ? [index] : [])) };
}

const verdicts = {
  noWorker: 'noWorker', accountMissing: 'accountMissing', installing: 'installing', missing: 'missing',
  unsupportedVersion: 'unsupportedVersion', loginDefault: 'loginDefault', usageDefault: 'usageDefault',
  loginAccount: 'loginAccount', usageAccount: 'usageAccount', modelMissingDefault: 'modelMissingDefault',
  modelMissingAccount: 'modelMissingAccount', speedMissing: 'speedMissing',
};
const objectOf = matcher => {
  const [engine, model, effort, account] = matcher;
  return {
    engine: ENGINES[engine], ...(model === null ? {} : { model }), ...(effort === null ? {} : { effort }),
    ...(account === null ? {} : { account }),
  };
};
const optional = value => value === null ? undefined : value;

function evaluate([op, ...args]) {
  switch (op) {
    case 'W': {
      const [path, roots, win] = args;
      platform = win ? 'win32' : 'linux';
      const projects = new Map(roots.map(([ok, key], index) => [String(index), { path: ok ? key : '!' + key }]));
      const best = api.containingProject(path === null ? undefined : path, projects);
      return best ? `1 ${[...projects.values()].indexOf(best)}` : '0 0';
    }
    case 'A': {
      const [account, representative, mainSame, mainAccount] = args;
      const main = { engine: mainSame ? 'codex' : 'claude', account: optional(mainAccount) };
      const result = api.targetAccountId({ engine: 'codex', account: optional(account) }, main,
        { codex: optional(representative) });
      return optHex(result);
    }
    case 'R': {
      const [bits, state, effortListed, hasEffort] = args;
      const [hasWorker, hasAccount, found, same, blocked, loginBlocked, installing, limited, modelsKnown,
        modelListed, hasSpeed, speedListed] = bits;
      const model = { id: modelListed ? 'm' : 'other', efforts: effortListed ? [{ value: 'e' }] : [],
        speeds: speedListed ? [{ id: 's' }] : [] };
      const info = { state, limited, models: modelsKnown ? [model] : undefined };
      const context = {
        engines: { codex: hasWorker ? worker : { capabilities: {} } },
        info: { codex: info },
        installing: () => installing,
        accounts: () => found ? { engine: same ? 'codex' : 'claude', name: 'acct', info, ...(blocked ? { blocked: 'b' } : {}) } : undefined,
        engineLoginBlocked: () => loginBlocked ? { text: 'login', i18n: {} } : undefined,
      };
      const target = { engine: 'codex', model: 'm', ...(hasAccount ? { account: 'acct' } : {}),
        ...(hasSpeed ? { speed: 's' } : {}), ...(hasEffort ? { effort: 'e' } : {}) };
      const result = api.targetReadiness(target, 'write', context);
      if (result.target) return `good ${Number(result.target.effort !== undefined)}`;
      const code = result.reasonCode.code;
      if (code === 'accountBlocked') return result.reasonCode.name === 'acct' ? 'accountBlocked 0' : 'loginBlocked 0';
      return `${verdicts[code]} 0`;
    }
    case 'L': {
      const [slots, assigned] = args;
      const { policy, context, skip } = lair(slots);
      const out = api.selectRoleTarget(policy, 'implement', 'write', context, 'en', skip, new Set(assigned));
      const picked = out.selected;
      if (!picked) return '0 0 0 0';
      const lead = picked.fallback === undefined ? 0 : Number(/blocked#(\d+)/.exec(picked.fallback)[1]);
      return `1 ${picked.index} ${Number(picked.fallback !== undefined)} ${lead}`;
    }
    case 'S': {
      const [slots, first, count] = args;
      const { policy, context } = lair(slots);
      const others = new Set(slots.flatMap((_, index) => index === first ? [] : [index]));
      const start = api.selectRoleTarget(policy, 'implement', 'write', context, 'en', others).selected;
      if (!start || start.index !== first) throw new Error('first row must be usable');
      const picked = api.spreadRoleTargets(policy, 'implement', 'write', context, 'en', start, count);
      return [picked.length, ...picked.map(target => target.index)].join(' ');
    }
    case 'P': return api.modeDefaultRole(args[0]);
    case 'T': {
      const [entries, enabled] = args;
      const value = {};
      entries.forEach(([name, kind, text], index) => {
        value[name] = kind === 'u' ? undefined : kind === 'n' ? [5, null, {}, [], true][index % 5] : text;
      });
      const flags = enabled.length ? Object.fromEntries(ENGINES.map((engine, index) => [engine, enabled[index]])) : undefined;
      const result = api.parseDelegateTarget(value, 'en', flags);
      if (result.target) {
        const t = result.target;
        return ['accepted', t.engine === undefined ? '-' : ENGINES.indexOf(t.engine), optHex(t.model),
          optHex(t.effort), optHex(t.account), optHex(t.speed)].join(' ');
      }
      const [code, key] = result.error;
      if (code === 'empty') return 'empty';
      const name = code === 'unknownEngine' || code === 'engineOff' ? 'engine' : key;
      return `${code} ${entries.findIndex(entry => entry[0] === name)}`;
    }
    case 'F': {
      const [folder, directory] = args;
      const bad = value => value === '#' ? 42 : optional(value);
      const result = api.parseDelegateFolder(bad(folder), bad(directory), 'en');
      if (result.error) return result.error;
      return result.folder === undefined ? 'absent' : 'good ' + hex(result.folder);
    }
    case 'Q': {
      const [all, matchers, engine, model, effort, account] = args;
      const policy = { rules: { allowedTargets: all ? 'all' : matchers.map(objectOf) } };
      return String(Number(api.targetAllowed(policy,
        { engine: ENGINES[engine], model, effort: optional(effort), account: optional(account) })));
    }
    case 'M': {
      const [matcher, engine, model, effort, account] = args;
      return String(Number(api.matchesTarget(objectOf(matcher),
        { engine: ENGINES[engine], model, effort: optional(effort), account: optional(account) })));
    }
    default: throw new Error('Unknown operation ' + op);
  }
}

for (const { input } of JSON.parse(readFileSync(data, 'utf8'))) {
  console.log(evaluate(input));
}
