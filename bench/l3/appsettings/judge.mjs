import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { spawnSync } from 'node:child_process';
import { join } from 'node:path';

const [copy, seed, count, runner, lane] = process.argv.slice(2);
const pin = '6fc47362c';
const sources = {
  'src/backend/requests/app-settings.ts': '77f6bd966e0cee7c993a23e683c650227b1e8d46b52923d6f3697840aa342adc',
  'src/logic/engines.ts': 'eec7df27aab12ab5474e7b9bb59a9c90edd4c17202990ac1fac29273139af0d0',
  'src/backend/context-cap.ts': 'bf56be371e51b3d68db98d49c143bbf63161513853279811818a7ea6f9bf84f2',
  'src/shared/requests/view-options.ts': 'cca12420f1ea88819c6367a9d24c336d47ef25ea22df3918653c9cfbc8a697bf',
  'src/shared/engine-release-data.ts': '9747a2fa8eacbc61ebc9e918db88ef25f98430bec08ff4aeecb39111c6707c4a',
  'src/shared/context-limits.ts': 'aefb1202fcf135151febf78c3cc1d52f7690d346156a8846a4ba16492993c83f',
};
function load(path, imports, names) {
  let bytes;
  if (copy !== '-') bytes = readFileSync(join(copy, path));
  else {
    const repo = process.env.LAIR_REPO ?? '/Users/spica4345/Projects/lair';
    const git = spawnSync('git', ['-C', repo, 'show', pin + ':' + path]);
    if (git.error || git.status !== 0) throw new Error(String(git.error ?? git.stderr));
    bytes = git.stdout;
  }
  assert.equal(createHash('sha256').update(bytes).digest('hex'), sources[path], pin + ':' + path);
  const source = bytes.toString('utf8').replace(/^import[\s\S]*?;\r?\n/gm, '')
    .replace(/^export \{[^{}]*\} from .*?;\r?$/gm, '');
  const js = stripTypeScriptTypes(source).replace(/^export /gm, '');
  return new Function(...Object.keys(imports), js + '\nreturn {' + names.join(',') + '};')(...Object.values(imports));
}

const ENGINE_IDS = ['codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor'];
const approval = ['full', 'ask', 'plan'];
const pane = ['grow', 'sidebar', 'new-set'];
const views = load('src/shared/requests/view-options.ts', {}, ['MENTION_KINDS', 'VIEW_OPTION_DEFAULTS']);
const releases = load('src/shared/engine-release-data.ts', {}, ['DEFAULT_OFF_ENGINE_IDS']);
const engines = load('src/logic/engines.ts', { ENGINE_IDS, ...releases }, ['engineEnabledMap']);
const limits = load('src/shared/context-limits.ts', {}, ['AUTO_COMPACT_LEGACY', 'CONTEXT_CAP_TOKENS']);
const context = load('src/backend/context-cap.ts', limits, ['effectiveAutoCompact', 'autoCompactToPhone']);
class WireError extends Error { constructor(key) { super(key); } }
let events;
const inc = key => { events[key]++; };
const app = load('src/backend/requests/app-settings.ts', {
  ENGINE_IDS, ENGINE_LABELS: {}, ENGINE_SWITCH_REFUSALS: { last: 'last-engine' },
  ...views, ...engines, ...context, WireError, wire: key => key,
  assertEngineOn: (engine, on) => { if (!on[engine]) throw new WireError('engine-off'); },
  markQuickSetup: () => inc('mark'), keepUserConsent: () => inc('keep'), forgetUserConsent: () => inc('forget'),
  keepSpeed: lists => lists.speed, explicitSpeed: lists => lists.speed,
}, ['consentBy', 'createAppSettingRequests', 'viewOptionsOf', 'appSettingViews']);

const E = i => ENGINE_IDS[i];
const map = row => Object.fromEntries(ENGINE_IDS.map((e, i) => [e, row[i]]));
const B = x => Number(Boolean(x));
const bits = row => row.map(B).join('');
const fields = (...values) => values.map(v => v == null ? '-' : typeof v === 'boolean' ? B(v) : v).join(' ');
const hex = s => Buffer.from(s, 'utf8').toString('hex');
const kinds = views.MENTION_KINDS;
const own = (o, k) => Object.hasOwn(o ?? {}, k);
const edit = (o, k, given) => !given ? 0 : own(o, k) ? 1 : 2;
const stamp = { at: 'fixed', by: 'old' };

function host(initial, deps = {}) {
  let state = structuredClone(initial);
  events = { save: 0, changed: 0, mark: 0, keep: 0, forget: 0, after: 0 };
  const api = app.createAppSettingRequests({
    settings: () => state, snapshot: () => state,
    commitSettings: fn => { inc('save'); const draft = { ...state }; fn(draft); state = draft; },
    changed: () => inc('changed'), newChatEngine: () => 'codex',
    defaultModel: () => 'model', ...deps,
  });
  return { api, state: () => state };
}

let randomState = Number(seed) >>> 0;
function rand(n) {
  randomState = (Math.imul(randomState, 1664525) + 1013904223) >>> 0;
  return Math.floor(randomState / 2 ** 32 * n);
}
const bit = () => rand(2) === 1;
const one = a => a[rand(a.length)];
const optional = a => one([undefined, ...a]);
const ob = () => optional([false, true]);
const row = () => ENGINE_IDS.map(bit);
const cases = [];
let kd = 0;
function add(wire, expected) { cases.push([wire.trimEnd(), String(expected).trimEnd()]); }

function by(s) {
  let value = app.consentBy(s);
  if (/[\uD800-\uDBFF]$/.test(value)) {
    value = value.slice(0, -1);
    kd++;
  }
  add(fields('by', hex(s ?? '')), hex(value));
}
function engineMap(saved) {
  const settings = { engineEnabled: Object.fromEntries(saved.map(([e, on]) => [E(e), on])) };
  const got = app.appSettingViews(settings).engineEnabled;
  add(fields('map', ...saved.flat(), '-'), bits(ENGINE_IDS.map(e => got[e])));
}
function pick(saved, on) {
  const { api } = host({ newChat: { engine: E(saved), models: {} }, engineEnabled: map(on) });
  const result = api.newChatDefault();
  add(fields('pick', saved, bits(on)), fields(ENGINE_IDS.indexOf(result.engine), result.saved));
}
function enable(e, enabled, on) {
  const { api } = host({ engineEnabled: map(on) });
  let outcome;
  try { api.setEngineEnabled(E(e), enabled); outcome = events.save ? 2 : 0; }
  catch (err) { assert.equal(err.message, 'wireEngine.switch.lastEngine'); outcome = 1; }
  add(fields('enable', e, enabled, bits(on)), outcome);
}
function accounts(entries) {
  const groups = [];
  for (let i = 0; i < entries.length; i += 10) groups.push(entries.slice(i, i + 10));
  const decisions = groups.flatMap(group => {
    const accountEngine = new Map(group.filter(r => r[2] !== undefined).map(([, id, e]) => [id, E(e)]));
    // newChatDefault consumes a keyed record, so each batch has unique engines.
    const { api } = host({ newChat: { models: {}, accounts: Object.fromEntries(group.map(([e, id]) => [E(e), id])) } },
      { accountEngine: id => accountEngine.get(id) });
    const got = api.newChatDefault().accounts;
    return group.map(([e]) => own(got, E(e)));
  });
  add(fields('accounts', entries.length, ...entries.flatMap(([e, id, a]) => [e, id === null ? '-' : 'x' + hex(id), a])),
      bits(decisions));
}
function auto(curOn, off, on, e, enabled) {
  const current = { on: curOn, engines: Object.fromEntries(ENGINE_IDS.filter((_, i) => off[i]).map(engine => [engine, false])) };
  const { api } = host({ engineAutoUpdate: current });
  const got = api.setEngineAutoUpdate({ on, engine: E(e), enabled }, () => inc('after')).engineAutoUpdate;
  const noop = !events.save;
  assert.equal(events.after, events.save);
  // The plan also reports whether the effective empty record can be deleted, even on a no-op.
  const nextOn = got?.on ?? false;
  const nextOff = ENGINE_IDS.map(engine => got?.engines[engine] === false);
  add(fields('auto', curOn, on, e, enabled, bits(off)), fields(noop, !nextOn && !nextOff.some(Boolean), nextOn, bits(nextOff)));
}
function approvals(next, consent, has, saved, answered) {
  const settings = { approvalConsent: has ? stamp : undefined,
    newChat: { models: {}, approval: approval[saved] }, quickSetup: { answered: answered ? ['work-style'] : [] } };
  const { api } = host(settings);
  const got = api.setNewChatApproval(approval[next], consent).approvalConsent;
  add(fields('approval', next, consent, has, saved, answered), fields(events.keep, !events.save, !has && !!got));
}
function consent(on, has, saved, answered) {
  const { api } = host({ approvalConsent: has ? stamp : undefined, newChat: { models: {}, approval: approval[saved] },
    quickSetup: { answered: answered ? ['work-style'] : [] } });
  const got = api.setApprovalConsent(on);
  let outcome;
  if (events.forget) outcome = !events.save ? 0 : saved === 1 || saved === 2 ? 2 : 1;
  else if (events.keep) outcome = events.save ? 4 : 5;
  else outcome = 3;
  assert.equal(!!got.approvalConsent, on);
  add(fields('consent', on, has, saved, answered), outcome);
}
function viewset(marks, empty, given) {
  const { api } = host({ changeMarks: false, emptyPaneOpen: 'sidebar', mentionHidden: ['file'] });
  const got = api.setViewOptions({ changeMarks: marks, emptyPaneOpen: pane[empty], mentionHidden: given });
  add(fields('viewset', marks, empty, given !== undefined, ...(given ?? []).map(s => 'x' + hex(s))),
      fields(edit(got, 'changeMarks', marks !== undefined), edit(got, 'emptyPaneOpen', empty !== undefined),
        edit(got, 'mentionHidden', given !== undefined), given ? (got.mentionHidden ?? []).map(s => kinds.indexOf(s)).join('') : ''));
}
function view(marks, empty, tokens, off) {
  const settings = { changeMarks: marks, emptyPaneOpen: pane[empty], autoCompactTokens: tokens, outputFolderOff: off };
  const got = app.appSettingViews(settings);
  assert.deepEqual(got.viewOptions, app.viewOptionsOf(settings));
  add(fields('view', marks, empty, false, tokens, off), fields(got.viewOptions.changeMarks,
    pane.indexOf(got.viewOptions.emptyPaneOpen), got.autoCompactTokens, got.autoCompact, got.outputFolderOff));
}
function viewRead(marks, empty, hidden) {
  const got = app.viewOptionsOf({ changeMarks: marks, emptyPaneOpen: pane[empty], mentionHidden: hidden });
  add(fields('viewread', marks, empty, hidden !== undefined, ...(hidden ?? []).map(s => kinds.indexOf(s))),
    fields(got.changeMarks, pane.indexOf(got.emptyPaneOpen), got.mentionHidden.map(s => kinds.indexOf(s)).join('')));
}
function fullView(marks, empty, tokens, off, paths, saved) {
  const [outputRoot, worktreeRoot, answerDetail] = paths;
  const got = app.appSettingViews({ changeMarks: marks, emptyPaneOpen: pane[empty], autoCompactTokens: tokens,
    outputFolderOff: off, outputRoot, worktreeRoot, answerDetail,
    engineEnabled: Object.fromEntries(saved.map(([e, on]) => [E(e), on])) });
  add(fields('app', marks, empty, false, tokens, off, ...paths.map(s => 'x' + hex(s ?? '')), ...saved.flat(), '-'),
    fields(got.viewOptions.changeMarks, pane.indexOf(got.viewOptions.emptyPaneOpen), got.autoCompactTokens,
      got.autoCompact, got.outputFolderOff, bits(ENGINE_IDS.map(e => got.engineEnabled[e])),
      own(got, 'outputRoot'), own(got, 'worktreeRoot'), own(got, 'answerDetail')));
}
function chat(engineOn, action, pickable, matches, nonempty, prior, removed, effort, speed, explicitSpeed = false) {
  const from = prior === 2 ? 'old' : prior === 1 ? null : undefined;
  const id = nonempty ? 'new' : '';
  const old = { engine: 'codex', models: { codex: 'old-model' }, accounts: from === undefined ? {} : { codex: from },
    efforts: { codex: 'old-effort' }, speeds: { codex: 'old-speed' }, approval: 'plan' };
  const { api } = host({ newChat: old, engineEnabled: { codex: engineOn } }, {
    assertAccountPickable: () => { if (!pickable) throw new WireError('unpickable'); },
    accountEngine: () => matches ? 'codex' : 'claude',
    removedLoginReason: () => removed ? { i18n: 'removed', text: '' } : undefined,
    explicitEffort: () => effort ? 'effort' : null,
    speedLists: () => ({ speed: speed ? 'speed' : null }),
  });
  let expected;
  try {
    const got = api.setNewChatDefault('codex', 'model', [undefined, id, null][action], undefined, false, explicitSpeed ? 'speed' : undefined).newChat;
    const next = got.accounts?.codex;
    assert.equal(got.models.codex, 'model');
    assert.equal(got.approval, 'plan');
    assert.equal(events.mark, 1);
    const acctEdit = next === 'new' ? 1 : action === 2 && next === undefined ? 2 : 0;
    expected = fields(0, acctEdit, own(got.efforts, 'codex') ? 1 : 2, own(got.speeds, 'codex') ? 1 : 2);
  } catch (err) {
    const verdict = { 'engine-off': 1, unpickable: 2, 'wireEngine.account.defaultPickNotFound': 2, removed: 3 }[err.message];
    if (verdict === undefined) throw err;
    expected = fields(verdict, 0, 0, 0);
  }
  add(fields('chat', engineOn, action, pickable, matches, nonempty, prior !== 0, removed, effort, speed), expected);
}
function seen(current, version) {
  const { api } = host({ releaseNotes: current === undefined ? undefined : { seen: current } });
  assert.equal(api.setReleaseNotesSeen(version).releaseNotes.seen, version);
  add(fields('seen', current === undefined ? '-' : 'x' + hex(current), hex(version)), events.save ? 1 : 0);
}
function release(enabled, remaining, wasOff = true) {
  const { api } = host({ releaseNotes: { ...(remaining ? { seen: '1.2.3' } : {}), ...(wasOff ? { showAfterUpdate: false } : {}) } });
  const got = api.setReleaseNotesAfterUpdate(enabled);
  add(fields('release', enabled, remaining), fields(edit(got, 'releaseNotes', true), edit(got.releaseNotes, 'showAfterUpdate', true)));
}

const spaces = [9,10,11,12,13,32,160,5760,8192,8193,8194,8195,8196,8197,8198,8199,8200,8201,8202,8232,8233,8239,8287,12288,65279]
  .map(x => String.fromCodePoint(x));
for (const s of [undefined, '', 'a', '\u0085', '\u200b', '\u180e', ...spaces, ...spaces.map(s => s + '가' + s)]) by(s);
for (let n = 78; n <= 82; n++) for (const ch of ['x', '가', '😀', 'e\u0301']) by(' ' + ch.repeat(n) + ' ');
by('x'.repeat(79) + '😀x');
engineMap([]);
const allOff = ENGINE_IDS.map(() => false);
for (let e = 0; e < 10; e++) {
  const only = allOff.map((_, i) => i === e);
  for (const b of [false, true]) {
    engineMap([[e, b]]);
    enable(e, b, only);
    enable(e, b, allOff);
  }
  pick(undefined, only); pick(e, only); pick(e, allOff);
}
pick(undefined, allOff); accounts([]); accounts([[0, null], [1, 'wrong', 0], [2, '', 2], [3, 'unknown']]);
accounts(Array.from({ length: 2000 }, (_, i) => [i % 10, i % 4 === 0 ? null : 'acct' + i, i % 3 === 0 ? i % 10 : undefined]));
for (const on of [undefined, false, true]) for (const b of [undefined, false, true]) {
  auto(false, allOff, on, undefined, b);
  auto(false, allOff, on, 9, b);
  auto(true, allOff.map((_, i) => i === 9), on, 9, b);
}
for (const saved of [undefined, 0, 1, 2]) for (const has of [false, true])
  for (const answered of [false, true]) for (const b of [false, true]) {
    consent(b, has, saved, answered);
    for (let a = 0; a < 3; a++) approvals(a, b, has, saved, answered);
  }
for (const marks of [undefined, false, true]) for (const empty of [undefined, 0, 1, 2]) {
  viewRead(marks, empty, undefined);
  viewRead(marks, empty, ['note', 'file', 'note']);
  for (const given of [undefined, [], [...kinds].reverse(), ['note', 'bad', 'note', 'file', '']]) viewset(marks, empty, given);
  for (const tokens of [undefined, 0, 150000, 200000, 250000]) for (const off of [false, true]) view(marks, empty, tokens, off);
}
for (let action = 0; action < 3; action++) for (let prior = 0; prior < 3; prior++) {
  chat(true, action, true, true, true, prior, true, true, false);
  chat(true, action, true, true, false, prior, false, false, true, true);
}
for (const current of [undefined, '1.2.3', '2.3.4']) seen(current, '1.2.3');
for (const b of [false, true]) for (const r of [false, true]) release(b, r);
fullView(undefined, undefined, undefined, false, [undefined, '', undefined], []);
fullView(false, 2, 250000, true, ['/tmp/output', '/tmp/worktree', 'simple'], [[0, false], [9, true]]);
const generators = [
  () => fullView(ob(), optional([0,1,2]), optional([0,150000,200000,250000]), bit(),
    [optional(['', '/o']), optional(['', '/w']), optional(['', 'simple', 'detailed'])],
    ENGINE_IDS.flatMap((_, i) => bit() ? [[i, bit()]] : [])),
  () => by(Array.from({ length: rand(105) }, () => one(['a','가','😀','\0','é',...spaces])).join('')),
  () => engineMap(ENGINE_IDS.flatMap((_, i) => bit() ? [[i, bit()]] : [])),
  () => pick(optional(ENGINE_IDS.map((_, i) => i)), row()),
  () => enable(rand(10), bit(), row()),
  () => accounts(ENGINE_IDS.flatMap((_, i) => bit() ? [[i, one([null, 'a' + i]), optional([i, rand(10)])]] : [])),
  () => auto(bit(), row(), ob(), optional(ENGINE_IDS.map((_, i) => i)), ob()),
  () => approvals(rand(3), bit(), bit(), optional([0,1,2]), bit()),
  () => consent(bit(), bit(), optional([0,1,2]), bit()),
  () => viewset(ob(), optional([0,1,2]), bit() ? undefined : Array.from({ length: rand(65) }, () => one([...kinds, 'invalid']))),
  () => view(ob(), optional([0,1,2]), optional([0,150000,200000,250000]), bit()),
  () => chat(bit(), rand(3), bit(), bit(), bit(), rand(3), bit(), bit(), bit(), bit()),
  () => seen(optional(['1.2.3','2.3.4']), one(['1.2.3','2.3.4'])),
  () => release(bit(), bit(), bit()),
];
for (let i = 0; i < Number(count); i++) generators[i % generators.length]();
if (!runner) {
  console.log(cases.length + ' cases, KD-1=' + kd);
} else {
  const input = cases.map(c => c[0]).join('\n') + '\n';
  const result = spawnSync(runner, [lane], { input, encoding: 'utf8', maxBuffer: 16 * 1024 * 1024, timeout: 120000 });
  if (result.error || result.status !== 0) {
    console.error(result.error ?? result.stderr ?? result.signal);
    process.exit(2);
  }
  const got = result.stdout.replace(/\n$/, '').split('\n').map(s => s.trimEnd());
  assert.equal(got.length, cases.length);
  const diffs = cases.flatMap(([wire, expected], i) => expected === got[i] ? [] : [{ i, wire, expected, got: got[i] }]);
  for (const diff of diffs.slice(0, 5)) console.error(JSON.stringify(diff));
  console.log((cases.length - diffs.length) + '/' + cases.length + ' cases, KD-1=' + kd);
  process.exitCode = Number(diffs.length > 0);
}
