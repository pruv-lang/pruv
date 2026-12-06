import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { runInNewContext } from 'node:vm';

const [sourceDir, casePath] = process.argv.slice(2);
const ui = 'src/renderer/participant-run-ui.ts';
const contracts = 'src/shared/contracts.ts';
const pins = new Map(readFileSync(new URL('./lair-lines.sha256', import.meta.url), 'utf8')
  .trim().split('\n').map(row => {
    const [hash, location] = row.split(/\s+/);
    return [location, hash];
  }));
const sources = new Map([ui, contracts].map(path => [
  path, readFileSync(sourceDir + '/' + path, 'utf8').split(/\r?\n/),
]));

function lines(first, last = first, path = ui) {
  const result = [];
  for (let n = first; n <= last; n++) {
    const line = sources.get(path)[n - 1];
    const hash = line === undefined ? '' : createHash('sha256').update(line).digest('hex');
    if (!pins.has(path + ':' + n) || hash !== pins.get(path + ':' + n)) {
      throw new Error('Lair pin mismatch at ' + path + ':' + n);
    }
    result.push(line);
  }
  return result.join('\n');
}

const stub = {
  app: {},
  participantMode: () => stub.mode,
  participantInfo: () => stub.info,
  guestConnected: () => stub.connected,
  t: (key, args) => args?.providers ?? key,
  wireLocal: (_wire, text) => text,
  projectNameOf: () => null,
  toast: () => {},
  openParticipantKeys: () => {},
  confirmDialog: () => {
    stub.confirmed = true;
    return Promise.resolve(false);
  },
  node: (tag, _className, text) => ({
    tag, text, children: [], listeners: {},
    append(...children) { this.children.push(...children); },
    setAttribute() {},
    addEventListener(name, handler) { this.listeners[name] = handler; },
  }),
};

const declarations = [
  lines(1736, 1737, contracts), lines(14), lines(17, 18), lines(23, 35),
  lines(38, 70), lines(79, 81), lines(101, 119), lines(121, 133),
  lines(141, 144), lines(292, 297),
  'function openRule(session: unknown, participantRunSession: (s: unknown) => unknown) {',
  lines(136, 138), 'return participantRunOpen(session); }',
  'function modelSwap(model: string, engine: ParticipantRunEngine) {',
  'const state = {model, engine}; const next = engine;',
  // Use a setter so assigning the same default still records that the branch ran.
  'let swapped = false; Object.defineProperty(state, "model", { get: () => model, set: () => { swapped = true; } });',
  lines(204), 'return swapped; }',
  'function createBlocked(value: string, busy: boolean) {',
  'const model = {value}; const state = {busy};',
  lines(210, 211), 'return false; }',
  'function createInputBlocked(value: string, busy: boolean) {',
  'const state = {busy, model: ""}; const create = {disabled: false};',
  'const model = {value, addEventListener: (_event: string, handler: () => void) => handler()};',
  lines(223), 'return create.disabled; }',
  'function saveBlocked(value: string, busy: boolean) {',
  'const provider = ""; const state = {busy, values: {[provider]: ""}};',
  'const events: Record<string, (event?: unknown) => void> = {};',
  'const input = {value, addEventListener: (name: string, callback: (event?: unknown) => void) => { events[name] = callback; }};',
  'let clicked = false;',
  'const button = (_t: string, _f: () => void, options: {disabled: boolean}) => ({...options, click: () => { clicked = true; }});',
  'const commonText = t; const submit = () => {};',
  lines(256, 258),
  'const initial = save.disabled; events.input();',
  'events.keydown({key: "Enter", isComposing: false, preventDefault() {}});',
  'if (initial !== save.disabled || clicked !== !initial) throw new Error("Save gates differ");',
  'return initial; }',
  'function removeBlocked(raw: string | undefined, busy: boolean) {',
  'const keys = {anthropic: raw}; const provider = "anthropic"; const state = {busy};',
  'const button = (_t: string, _f: () => void, options: {disabled: boolean}) => options;',
  'const submit = () => {};',
  lines(252), lines(259), 'return remove.disabled; }',
  '({boundaryLine, keysLine, runAllowRow, ownerSeesParticipantSession, runView, projectIdOf,',
  'participantIsEditor, participantMayRun, participantRunSession, participantRunNote, ensureParticipantKey,',
  'openRule, modelSwap, createBlocked, createInputBlocked, saveBlocked, removeBlocked, PARTICIPANT_RUN_ENGINES});',
].join('\n');
const oracle = runInNewContext(stripTypeScriptTypes(declarations.replace(/^export /gm, '')),
  stub, {filename: ui});

const engines = oracle.PARTICIPANT_RUN_ENGINES;
const role = code => code === 1 ? 'editor' : 'viewer';
const providerCode = provider => ['anthropic', 'openai'].indexOf(provider);
const asciiTrim = value => value.replace(/^[\x09-\x0d\x20]+|[\x09-\x0d\x20]+$/g, '');
function setupView(present, personId, projectIds = [], keys = {}) {
  stub.app.snapshot = {participant: present ? {personId, run: {projectIds, keys}} : null};
}

function renderAllow(editor, run, allowed, available, disabled) {
  const boundary = available ? {available: true} : undefined;
  return oracle.runAllowRow({personId: 'person'}, {role: role(+editor), run},
    {participantRuns: boundary, policy: allowed ? {run: {allowed: allowed === 1}} : undefined},
    () => {}, disabled);
}

function checkbox(row) {
  return row.children[1].children[0].children[0];
}

const rules = {
  boundary_code(has, available) {
    const line = oracle.boundaryLine({participantRuns: has ? {available} : undefined});
    return ['', 'workPanels.run.boundaryOk', 'workPanels.run.boundaryNo'].indexOf(line);
  },
  keys_line_mask(anthropic, openai) {
    // Reverse provider order to exercise the source's canonical ordering.
    const providers = [openai && 'openai', anthropic && 'anthropic'].filter(Boolean);
    const line = oracle.keysLine({participantKeys: [{personId: 'person', providers}]}, 'person');
    return ['', 'Anthropic', 'OpenAI', 'Anthropic·OpenAI'].indexOf(line);
  },
  run_allow_state(...args) {
    const row = renderAllow(...args);
    if (!row) return 0;
    const input = checkbox(row);
    const suffix = row.children[0].children[0].text.split('.').at(-1);
    const desc = ['policyOff', 'boundaryUnusable', 'boundaryUnknown', 'allowedDesc', 'notAllowedDesc'].indexOf(suffix) + 1;
    if (!desc) throw new Error('Unknown allowance description ' + suffix);
    return 1 + 2 * Number(suffix === 'policyOff') + 4 * Number(input.checked) + 8 * Number(input.disabled) + 16 * desc;
  },
  toggle_needs_confirm(next) {
    const input = checkbox(renderAllow(true, false, 0, true, false));
    input.checked = next;
    stub.confirmed = false;
    input.listeners.change();
    return stub.confirmed;
  },
  owner_sees(has, mode) {
    stub.mode = mode;
    return oracle.ownerSeesParticipantSession(has ? {runAs: {}} : null);
  },
  run_view_present(personId, hasRun) {
    stub.app.snapshot = {participant: {personId, run: hasRun ? {} : undefined}};
    return Boolean(oracle.runView());
  },
  project_id_source(hasOwn, found) {
    stub.app.snapshot = {projects: found ? [{path: 'path', id: 'match'}] : []};
    const id = oracle.projectIdOf({projectId: hasOwn ? '' : undefined, projectPath: 'path'});
    return [undefined, '', 'match'].indexOf(id);
  },
  is_editor(roles) {
    stub.info = {access: roles.map(code => ({role: role(code)}))};
    return oracle.participantIsEditor();
  },
  may_run(hasView, projectId, listed) {
    setupView(hasView, 'person', listed ? [projectId] : []);
    return oracle.participantMayRun(projectId);
  },
  participant_run_provider(engine) {
    return rules.run_session_provider(true, true, 'person', 'person', true, engine);
  },
  run_session_provider(hasView, hasRunAs, runAsPerson, viewPerson, may, engine) {
    setupView(hasView, viewPerson, may ? ['project'] : []);
    const session = {runAs: hasRunAs ? {personId: runAsPerson} : undefined,
      projectId: 'project', engine: engines[engine] ?? 'unsupported'};
    return providerCode(oracle.participantRunSession(session)?.provider);
  },
  key_tail_start(tail) {
    setupView(true, 'person', ['project'], {anthropic: tail ?? undefined});
    const session = {runAs: {personId: 'person'}, projectId: 'project', engine: engines[0]};
    const stripped = oracle.participantRunSession(session).keyTail;
    return stripped === null ? -1 : Buffer.byteLength(tail) - Buffer.byteLength(stripped);
  },
  run_open(hasSession, connected) {
    stub.connected = connected;
    return oracle.openRule(null, () => hasSession ? {} : null);
  },
  has_key_tail(stripped) {
    const info = {provider: 'anthropic', keyTail: stripped};
    const actual = oracle.ensureParticipantKey(info);
    if (actual !== !oracle.participantRunNote(info).action) throw new Error('Key predicates differ');
    return actual;
  },
  default_model_swap(model, engine) {
    return oracle.modelSwap(model, engines[engine]);
  },
  input_blocked(value, busy) {
    const actual = oracle.saveBlocked(value, busy);
    if (actual !== (oracle.createBlocked(value, busy) !== false) ||
        actual !== oracle.createInputBlocked(value, busy)) throw new Error('Input gates differ');
    return actual;
  },
  remove_disabled(raw, busy) {
    return oracle.removeBlocked(raw ?? undefined, busy);
  },
};

const cases = JSON.parse(readFileSync(casePath, 'utf8'));
const kd = {};
const observed = cases.map(([op, ...args]) => {
  const actual = rules[op](...args);
  let expected = actual;
  if (op === 'input_blocked') expected = args[1] || asciiTrim(args[0]) === '';
  if (op === 'default_model_swap') {
    const model = ['sonnet', 'gpt-5.6-luna'][args[1]];
    expected = model !== undefined && asciiTrim(args[0]) === model;
  }
  if (actual !== expected) {
    if (!['default_model_swap', 'input_blocked'].includes(op) || asciiTrim(args[0]) === args[0].trim()) {
      throw new Error('Unexpected oracle/spec disagreement: ' + JSON.stringify([op, ...args]));
    }
    const key = op + ' ' + JSON.stringify(args);
    kd[key] = {lair: actual, spec: expected};
  }
  return Number(expected);
});
console.log(JSON.stringify({observed, kd}));
