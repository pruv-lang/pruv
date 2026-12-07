import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const [pinPath, copy, seed, random] = process.argv.slice(2);
const pin = JSON.parse(readFileSync(pinPath, 'utf8'));
for (const [path, ranges] of Object.entries(pin)) {
  const actual = readFileSync(join(copy, path), 'utf8').split(/\r?\n/);
  for (const [range, lines] of Object.entries(ranges)) {
    const [first, last] = range.split(':').map(Number);
    assert.equal(lines.length, last - first + 1);
    lines.forEach((line, i) => assert.equal(actual[first + i - 1], line, path + ':' + (first + i)));
  }
}
const source = range => pin['src/renderer/start-board.ts'][range].join('\n').replaceAll('export function', 'function');
const oracle = runInNewContext(stripTypeScriptTypes(`
(() => {
  let ui, app, ENGINE_WIDE, ENGINE_LABELS;
  const visibleEngineIds = () => app.snapshot.visible;
  const isEngineOn = (id, on) => on[id] === true;
  function targetOf(snapshot, id) {
    const engine = snapshot.engines[id];
    const chosen = snapshot.newChatDefault.accounts[id];
    const account = engine?.accounts.find(item => item.id === chosen);
    const none = chosen === null;
    const removed = chosen === undefined && snapshot.engineLogins[id]?.removed === true;
    const own = account && !ENGINE_WIDE.has(engine.state);
    return { account, none, removed, info: (own ? account : engine) ?? {} };
  }
  ${['212:215','221:223','229:236','238:245','254:254','257:272','274:286','297:305',
     '313:326','447:452','595:600','618:621'].map(source).join('\n')}
  function focus(account) {
    ${source('517:518')}
    return state;
  }
  function connect(snapshot) {
    const nodes = [];
    const text = x => x, startText = x => x, sideLinks = x => x, linkButton = () => true;
    ${source('529:530')}
    ${source('542:542')}
    return [nodes.find(x => typeof x === 'string') ?? '', nodes.includes(true)];
  }
  return {
    setup(engines, visible, board, boardUi) {
      ui = boardUi;
      ENGINE_WIDE = new Set(engines.filter(e => e.wide).map(e => e.state));
      app = { snapshot: {
        engines: Object.fromEntries(engines.filter(e => e.present).map(e => [e.id, e])),
        visible, engineEnabled: Object.fromEntries(engines.map(e => [e.id, e.on])),
        engineLogins: Object.fromEntries(engines.map(e => [e.id, { removed: e.removed }])),
        firstRun: board,
        newChatDefault: { engine: board.engine, accounts: Object.fromEntries(engines.map(e => [e.id, e.chosen])),
                          models: board.models ?? {}, saved: board.saved },
        workspace: board.workspace ?? {},
      } };
      return { snapshot: app.snapshot, target: targetOf(app.snapshot, board.engine) };
    },
    engineReady, boardExplicit, folderReady, pathDraft, folderDone, accountLoggedIn,
    candidateOf, orderOn, orderedEngines, isDefaultCandidate, defaultModelOf, accountView,
    installedNonApp, focus, connect, createdIdOf,
    name(label, names) {
      ENGINE_LABELS = { claude: label };
      return defaultAccountName('claude', names.map(name => ({ name })));
    }
  };
})()
`));

const hex = s => 's' + Buffer.from(s).toString('hex');
const opt = s => s == null ? '-' : hex(s);
const bool = b => Number(Boolean(b));
const list = (xs, encode) => [xs.length, ...xs.flatMap(encode)];
const phase = a => !a.login ? 0 : a.login.state === 'failed' ? 2 : 1;
const reasons = ['', 'no-default', 'engine-login-removed', 'login-required'];
const reasonKeys = ['', 'start.board.reasonNone', 'start.board.reasonRemoved', 'start.board.reasonLogin'];
const accountPacket = a => [hex(a.id), bool(a.state === 'ready'), bool(a.available), phase(a), bool(a.authBusy)];
const enginePacket = e => [hex(e.id), bool(e.present), bool(e.install), bool(e.wide), bool(e.available),
  bool(e.state === 'ready'), bool(e.removed), bool(e.on), hex(e.state), opt(e.chosen), ...list(e.accounts, accountPacket)];
const candidate = c => c ? (c.account ? ['app', hex(c.account.id)] : ['cli']) : ['nothing'];
const view = v => v.kind === 'focus' ? ['focus', hex(v.account.id)]
  : v.kind === 'detected' ? ['detected', hex(v.candidate.engine), opt(v.candidate.account?.id)] : [v.kind];
const cases = [];
function add(op, args, expected, perf = false) {
  cases.push({ op, input: [op, ...args].join(' '), expected: expected.join(' '), perf });
}
function account(id, overrides = {}) {
  return { id, state: 'ready', available: true, login: null, authBusy: false, ...overrides };
}
function engine(id, overrides = {}) {
  return { id, present: true, install: false, wide: false, available: true, state: 'ready',
    removed: false, on: true, accounts: [], ...overrides };
}
function scenario(engines, visible = engines.map(e => e.id), overrides = {}, ui = {}, perf = false) {
  const b = { engine: 'claude', finished: false, later: false, step: 0, saved: false, accountBlock: '', ...overrides };
  ui = { scene: 'auto', optLink: false, ...ui };
  const { snapshot: s, target: t } = oracle.setup(engines, visible, b, ui);
  const ready = oracle.engineReady(s), explicit = oracle.boardExplicit(s);
  const flags = [bool(t.info.available), bool(t.none), bool(t.removed), bool(b.accountBlock)];
  const firstRun = [bool(b.finished), bool(b.later), b.step, bool(b.saved)];
  const e = list(engines, enginePacket), v = list(visible, hex);
  add('engine_ready', flags, [bool(ready)]);
  add('board_explicit', firstRun, [bool(explicit)], perf);
  add('order_on', e, oracle.orderOn(s).map(hex));
  add('ordered_engines', [...e, ...v], oracle.orderedEngines(s).map(hex), perf && engines.length <= 3);
  add('installed_non_app', [...e, ...v], oracle.installedNonApp(s).map(hex));
  add('account_view', [bool(ui.scene === 'auto'), hex(ui.link?.engine ?? ''), opt(ui.link?.id),
    bool(ui.optLink), ...flags.slice(0, 3), reasons.indexOf(b.accountBlock), ...firstRun,
    hex(b.engine), opt(t.account?.id), ...e, ...v], view(oracle.accountView(s)), perf);
  const [reason, keep] = oracle.connect(s);
  add('connect', [reasons.indexOf(b.accountBlock), bool(ready), bool(explicit)], [reasonKeys.indexOf(reason), bool(keep)]);
  for (const item of engines) {
    add('candidate_of', enginePacket(item), candidate(oracle.candidateOf(s, item.id)));
    for (const id of [null, item.chosen ?? 'other', 'different']) {
      const c = { engine: item.id, account: id === null ? null : { id } };
      add('is_default_candidate', [bool(explicit), bool(ready), hex(b.engine), hex(item.id), opt(item.chosen), opt(id)],
        [bool(oracle.isDefaultCandidate(s, c))]);
    }
    const model = [b.models?.[item.id] ?? '', item.present ? item.defaultModel ?? '' : '',
      item.present ? item.models?.[0]?.id ?? '' : ''];
    add('default_model_of', model.map(hex), [hex(oracle.defaultModelOf(s, item.id))]);
  }
}
for (let bits = 0; bits < 32; bits++) {
  const b = { finished: !!(bits & 1), later: !!(bits & 2), saved: !!(bits & 4),
    step: bits >> 3, engine: 'claude' };
  for (const accountBlock of reasons) scenario([engine('claude')], ['claude'], { ...b, accountBlock });
}
for (let bits = 0; bits < 32; bits++) {
  const path = bits & 1 ? '/ok' : '';
  const trusted = !!(bits & 2), restart = !!(bits & 4), problem = !!(bits & 8), edit = !!(bits & 16);
  for (const draft of ['', '/ok', '/new']) {
    const { snapshot: s } = oracle.setup([], [], { trusted, trustedRoot: '/ok',
      workspace: { path, restartRequired: restart, problem } }, { path: draft, editFolder: edit });
    const f = [hex(path), bool(trusted), bool(restart), bool(problem)];
    add('folder_ready', f, [bool(oracle.folderReady(s))]);
    add('path_draft', [hex(draft), bool(trusted), hex('/ok')], [bool(oracle.pathDraft(s))]);
    add('folder_done', [...f, bool(edit), hex(draft), hex('/ok')], [bool(oracle.folderDone(s))]);
  }
}
for (const login of [null, { state: 'running' }, { state: 'failed' }]) {
  for (let bits = 0; bits < 8; bits++) {
    const a = account('a', { login, available: !!(bits & 1), state: bits & 2 ? 'ready' : 'login-required', authBusy: !!(bits & 4) });
    const ready = oracle.accountLoggedIn(a);
    add('account_logged_in', accountPacket(a).slice(1), [bool(ready)]);
    add('focus_state', [phase(a), bool(ready)], [oracle.focus(a)], true);
  }
}

const first = account('first'), selected = account('selected');
for (const chosen of [undefined, null, 'missing', 'selected', '']) {
  for (const mode of ['normal', 'removed', 'busy', 'wide', 'install', 'absent']) {
    const claude = engine('claude', { chosen, removed: mode === 'removed', wide: mode === 'wide',
      state: mode === 'wide' ? 'unsupported-version' : 'ready', install: mode === 'install', present: mode !== 'absent',
      accounts: [first, { ...selected, authBusy: mode === 'busy' }], defaultModel: 'fallback', models: [{ id: 'first-model' }] });
    const es = [engine('grok', { on: false }), engine('codex', { available: false }), claude,
      engine('other', { state: 'checking' }), engine('local')];
    const visible = ['local', 'grok', 'ghost', 'other', 'claude'];
    scenario(es, visible);
    scenario(es, visible, { models: { claude: 'saved' } }, { scene: 'connect', link: { engine: 'claude', id: 'first' } });
    scenario(es, visible, { engine: 'other' }, { link: { engine: 'claude', id: 'first' }, optLink: true });
  }
}
scenario([engine('claude', { models: [{ id: 'first-model' }] })]);
scenario([], []);
scenario([engine('grok', { present: false, on: true }), engine('codex'), engine('claude', { on: false })]);

function name(label, names, perf = false) {
  add('default_account_name', [hex(label), ...list(names, hex)], [hex(oracle.name(label, names))], perf);
}
function created(rows, before, name, perf = false) {
  const actual = oracle.createdIdOf({ engines: { claude: { accounts: rows } } }, 'claude', name, new Set(before));
  add('created_id', [...list(rows, a => [hex(a.id), hex(a.name)]), ...list(before, hex), hex(name)], [opt(actual)], perf);
}
name('Claude', [], true);
name('Claude', ['claude 2', 'CLAUDE 2', 'Claude 4']);
name('Claude', ['CLAUDE 2', 'claude 3', 'Claude 5']);
name('Claude', Array.from({ length: 400 }, (_, i) => 'claude ' + (i + 2)), true);
name('Claude', ['CLAUDE 2'], true);
assert.equal(oracle.name('Ä', ['ä 2']), 'Ä 3');
add('default_account_name', [hex('Ä'), ...list(['ä 2'], hex)], [hex('Ä 2')]);
cases.at(-1).knownDifference = 'LMAPRB-P2';
const rows = [{ id: 'old', name: 'match' }, { id: 'a', name: 'first' }, { id: 'b', name: 'match' }];
created(rows, ['old'], 'match');
created(rows, ['old'], 'unknown');
created(rows, ['old', 'a', 'b'], 'match');
created([], [], '', true);
created(rows, [], 'none', true);
const many = Array.from({ length: 400 }, (_, i) => ({ id: 'a' + i, name: 'name ' + i }));
created(many, many.slice(0, 399).map(a => a.id), 'name 399', true);
for (const count of [3, 40]) {
  const engines = Array.from({ length: count }, (_, i) => engine(['claude', 'codex', 'grok'][i] ?? 'e' + i,
    { available: false, accounts: Array.from({ length: i % 21 }, (_, j) => account('a' + j, { available: i === count - 1 })) }));
  scenario(engines, undefined, {}, {}, true);
}

let state = Number(seed) >>> 0;
function pick(n) { state = (Math.imul(state, 1664525) + 1013904223) >>> 0; return (state >>> 8) % n; }
for (let i = 0; i < Number(random); i++) {
  const es = ['claude', 'codex', 'grok', 'local', 'other'].map(id => {
    const accounts = Array.from({ length: pick(21) }, (_, j) => account('a' + j, {
      available: !!pick(2), authBusy: !!pick(2), state: pick(2) ? 'ready' : 'login-required',
      login: [null, null, { state: 'failed' }, { state: 'running' }][pick(4)],
    }));
    return engine(id, { present: !!pick(2), install: !pick(5), available: !!pick(2), removed: !!pick(2),
      state: ['ready', 'missing', 'checking', 'login-required'][pick(4)], on: !!pick(2),
      chosen: [undefined, null, 'missing', 'a0', 'a3'][pick(5)], accounts });
  });
  const visible = es.filter(() => pick(2)).map(e => e.id);
  if (pick(2)) visible.reverse();
  scenario(es, visible, { engine: es[pick(es.length)].id, finished: !!pick(2), later: !!pick(2),
    saved: !!pick(2), step: pick(4), accountBlock: reasons[pick(4)] },
    { scene: pick(2) ? 'auto' : 'connect', link: pick(2) ? { engine: es[pick(es.length)].id, id: 'a0' } : undefined, optLink: !!pick(2) });
  name('Claude', Array.from({ length: pick(30) }, () => (pick(2) ? 'claude ' : 'CLAUDE ') + (2 + pick(35))));
  created(many.slice(0, pick(25)), many.slice(0, pick(25)).map(a => a.id), 'name ' + pick(25));
}

console.log(JSON.stringify(cases));
