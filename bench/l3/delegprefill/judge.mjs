import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const dir = process.argv[2];
const install = readFileSync(join(dir, 'engine-label.ts'), 'utf8');
const prelude = `
const WRITE_TIMEOUT_DEFAULT = 30;
const CHECK_TIMEOUT_DEFAULT = 30;
const DELEGATION_TIMEOUT_DEFAULT = 15;
let facts;
const participantMode = () => facts.participant;
const inputOpen = () => facts.input_open;
const inputBlockReason = () => 'input-closed';
const composerText = key => ({
  'composer.direct.participant': 'participant',
  'composer.direct.noChat': 'no-chat',
  'composer.direct.temporary': 'temporary',
})[key];
let app;
export function block(f) {
  facts = f;
  app = { snapshot: { sessions: f.has_chat ? [{ id: 'chat', temporary: f.temporary }] : [] } };
  return directDelegationBlock('chat') || undefined;
}

export function readiness(f) {
  return engineReady({
    capabilities: { worker: f.worker }, state: f.state,
    install: f.install && {
      action: f.install.action_update ? 'update' : 'install',
      phase: f.install.waiting ? 'waiting' : 'running',
    },
  });
}
`;
const ui = `
export function ui(mode, target, supported, timeoutTouched, accounts, engineModels) {
  let timeout = {};
  const role = undefined;
  const infoOf = () => ({
    accounts: accounts.map(a => ({ id: a.id, models: a.models.map(id => ({ id })) })),
    models: engineModels.map(id => ({ id })),
  });
  const supports = () => supported;
  const renderSettings = () => {};
`;
const postlude = `
  return {
    models: account => modelsOf('engine', account).map(model => model.id),
    change: () => {
      modeChanged();
      return { target, timeoutMinutes: timeout.value === undefined ? undefined : Number(timeout.value) };
    },
  };
}
export { timeoutDefault };
`;

async function load(name) {
  const excerpt = readFileSync(join(dir, name), 'utf8');
  const boundary = '  const effectiveMode = ';
  const at = excerpt.indexOf(boundary);
  if (at < 0) throw new Error('effectiveMode excerpt missing');
  const text = prelude + install + excerpt.slice(0, at) + ui + excerpt.slice(at) + postlude;
  const js = stripTypeScriptTypes(text, { mode: 'strip' });
  return import('data:text/javascript;base64,' + Buffer.from(js).toString('base64'));
}

const opt = (encode, x) => x == null ? ['0'] : ['1', ...encode(x)];
const word = x => [String(x)];
const str = x => ['x' + Buffer.from(x, 'utf8').toString('hex')];
const bit = x => [x ? '1' : '0'];
const list = (encode, xs) => [String(xs.length), ...xs.flatMap(encode)];

const target = t => ['engine', 'model', 'effort', 'account', 'speed'].flatMap(key => opt(str, t[key]));
const selection = r => [
  ...opt(word, r.mode), ...opt(word, r.role), ...opt(target, r.target),
  ...opt(str, r.folder), ...opt(word, r.timeoutMinutes),
];
const stored = d => [
  ...str(d.task), ...word(d.mode), ...str(d.directory),
  ...['engine', 'model', 'effort', 'speed'].flatMap(key => opt(str, d[key])),
  ...opt(str, d.account?.id), ...opt(word, d.timeoutMinutes), ...opt(word, d.resolved?.by),
  ...opt(selection, d.requested), ...opt(r => [...str(r.task), ...selection(r)], d.direct),
];
const prefill = d => [...opt(str, d.task), ...selection(d), ...bit(d.fromRun)];
const blocks = f => ['participant', 'input_open', 'has_chat', 'temporary'].flatMap(key => bit(f[key]));
const engine = f => [
  ...bit(f.worker), ...word(f.state), ...opt(i => [...bit(i.action_update), ...bit(i.waiting)], f.install),
];
const strings = xs => list(str, xs);
const accounts = xs => list(a => [...str(a.id), ...strings(a.models)], xs);

const rules = {
  timeout_default: [word, (m, mode) => word(m.timeoutDefault(mode))],
  prefill_of: [stored, (m, d) => prefill(m.prefillOf(d))],
  open_block: [blocks, (m, f) => opt(word, m.block(f))],
  engine_ready: [engine, (m, f) => bit(m.readiness(f))],
  models_of: [
    (a, rows, models) => [...opt(str, a), ...accounts(rows), ...strings(models)],
    (m, a, rows, models) => strings(m.ui(undefined, {}, false, false, rows, models).models(a ?? undefined)),
  ],
  mode_changed: [
    (t, supported, touched, mode) => [...target(t), ...bit(supported), ...bit(touched), ...word(mode)],
    (m, t, supported, touched, mode) => {
      const r = m.ui(mode, { ...t }, supported, touched, [], []).change();
      return [...target(r.target), ...opt(word, r.timeoutMinutes)];
    },
  ],
};

const lair = await load('lair.ts');
const spec = await load('spec.ts');
for (const line of readFileSync(0, 'utf8').trim().split('\n').filter(Boolean)) {
  const [entry, ...args] = JSON.parse(line);
  const [encode, evaluate] = rules[entry];
  const input = [entry, ...encode(...args)];
  console.log([input, evaluate(lair, ...args), evaluate(spec, ...args)].map(row => row.join(' ')).join('\t'));
}
