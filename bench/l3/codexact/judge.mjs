import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Judges src/backend/codex-activity.ts (createCodexActivity and its module tables) with the constant
// ACTIVITY_READ_PATHS_MAX cut from src/shared/session-run.ts. run.py cuts both by line number and sha256 and gives
// the number of the host-return line: no Lair text is kept here.
const [sourcePath, maxPath, hookLine, wire, seed, random] = process.argv.slice(2);
const source = readFileSync(sourcePath, 'utf8').replaceAll('\r\n', '\n');
const digest = 'eade6d80247bcc540d1365a7146daaf9df7fb9274f8d6d102e3ca8b6a934cfd2';
if (createHash('sha256').update(source).digest('hex') !== digest) throw Error('Pinned Lair source mismatch');
const maxLine = readFileSync(maxPath, 'utf8').replace(/^export /, '');
const hook = source.split('\n')[Number(hookLine) - 1];
// Add inspection access alongside the original host return. The functions are the pinned source.
const ts = source.replace(/^import .*;\n/gm, '').replace(/^export /gm, '')
  .replace(hook, '  inspect({agent, agents, notified, drafts, outputs, summaries});\n' + hook);
let host;
let shownCommand;
// ACTIVITY_LIMIT is a deliberate test stub, not Lair's value: the judge must never hit the engine's emission cap.
const L = new Function('inspect', 'recordCommand', 'const ACTIVITY_LIMIT = 100000;\n' + stripTypeScriptTypes(maxLine + '\n' + ts) + '\n' +
  'return {titleOf, headOf, tailOf, textEntry, contentText, STATUS, COMMAND_ACTION, PLAN_MARK, webEventOf, createCodexActivity, NATIVE_TERMINAL, ' +
  'limits: [TITLE_LIMIT,NATIVE_LIMIT,NATIVE_TASK_LIMIT,NATIVE_RESULT_LIMIT,NATIVE_ERROR_LIMIT,DETAIL_LIMIT,LIVE_INTERVAL,ACTIVITY_READ_PATHS_MAX]};' +
  '\nfunction wire() {} function shellDelegationMark(shown) {recordCommand(shown);} function isPlainSearchCommand() {return true;}' +
  '\nfunction setTimeout() {return 1;} function clearTimeout() {}'
  )(value => { host = value; }, value => { shownCommand = value; });
const init = () => {
  const events = [], observations = [];
  const engine = L.createCodexActivity(e => events.push(e), undefined, (id, phase) => observations.push([id, phase]));
  return { ...host, engine, events, observations };
};

const rows = [];
const hex = s => Buffer.from(s).toString('hex') || '~';
const repair = s => s.replace(/[\uD800-\uDBFF]$|^[\uDC00-\uDFFF]/g, '');
const str = s => typeof s === 'string' ? s : '';
const state = ['', 'starting', 'running', 'completed', 'failed', 'interrupted', 'closed', 'unconfirmed', 'declined'];
const actionCode = x => ['','read','search','list'].indexOf(x ?? '');
const option = x => [typeof x === 'string', str(x)];
// The host passes UTF-8, so two paths that differ only in lone surrogates are the same bytes (KD-3).
const bytes = x => Buffer.from(x).toString('hex');
function row(tag, input, output, kd = '-') {
  const encode = x => typeof x === 'string' ? hex(x) : Number(x);
  rows.push([tag + ' ' + input.map(encode).join(' '), output.map(encode).join(' '), kd].join('\t'));
}
row('limits', [], L.limits);
for (let i = 0; i < 8; i++) row('terminal', [i], [L.NATIVE_TERMINAL.has(state[i])]);

function scans(s) {
  const title = L.titleOf(s), h = L.headOf(s), t = L.tailOf(s);
  const cleanTitle = title.replace(/[\uD800-\uDBFF](?=…$)/, '');
  row('scan', [s], [cleanTitle, repair(h.detail ?? ''), repair(t.detail ?? ''),
    !!h.truncated, !!t.truncated, Object.hasOwn(L.textEntry(s), 'detail')],
  title !== cleanTitle || h.detail && h.detail !== repair(h.detail) ||
    t.detail && t.detail !== repair(t.detail) ? 'KD-1' : '-');
}
function content(entries) {
  row('content', [entries.length, ...entries.flatMap(e => [...option(e.text), ...option(e.type)])],
  [L.contentText(entries)]);
}
function table(key) {
  for (const done of [false, true]) {
    const inherited = !Object.hasOwn(L.STATUS,key) && Object.hasOwn(Object.prototype,key);
    const [actual] = item('commandExecution', {status: key}, done, 'item', '', 0, undefined, []);
    const status = inherited ? state[done ? 3 : 2] : actual.status;
    const mark = inherited ? '[ ]' : L.PLAN_MARK[key] ?? '[ ]';
    row('tables', [key, done], [state.indexOf(status), ['[ ]','[x]','[>]'].indexOf(mark)], inherited ? 'KD-2' : '-');
  }
}
for (const key of ['', 'inProgress', 'completed', 'failed', 'declined', 'interrupted', 'pending', 'toString', '__proto__', 'constructor']) table(key);

function agent(has, count, base, patch, force, truncated, id = 'child', closed = false) {
  const a = init();
  for (let i = 0; i < count - Number(has); i++) a.agents.set('other-' + i, {state: 'completed'});
  const old = { id, state: state[base], startedAt: 'old', completedAt: 'old', error: 'old',
    result: 'old', resultTruncated: true };
  if (has) {
    a.agents.set(id, old);
    a.notified.add(id);
  }
  if (closed) { a.engine.close(); a.events.length = 0; }
  const data = { path: '/fresh', completedAt: 'old', error: 'old', result: 'old' };
  if (patch) data.state = state[patch];
  if (truncated) data.resultTruncated = truncated === 1;
  a.agent(id, data, { completedAtMs: 10 }, force);
  const got = a.events.find(e => e.kind === 'native-agent')?.agent;
  const packed = !got ? -1 : state.indexOf(got.state)
    + (got.result === undefined && (has ? !a.notified.has(id) : true) ? 8 : 0)
    + (got.completedAt && got.completedAt !== 'old' ? 16 : 0)
    + (got.error === undefined && got.result !== undefined ? 32 : 0)
    + (a.observations.some(([, phase]) => phase === 'end') ? 64 : 0);
  row('accept', [closed, id, has, count], [!!got]);
  if (id === 'child' && !closed) row('agent', [has, count, base, patch, force], [packed]);
  if (got && !(packed & 8)) {
    row('truncated', [truncated !== 0, truncated === 1],
      [truncated === 0 && got.resultTruncated === (has ? true : undefined) ? 0 : got.resultTruncated ? 1 : 2]);
  }
}
for (const has of [false, true]) for (const force of [false, true]) {
  for (let base = 1; base <= 7; base++) for (let patch = 0; patch <= 7; patch++) {
    for (const count of [has ? 1 : 0, 9, 10, 11]) agent(has, count, base, patch, force, patch % 3);
  }
}
agent(true, 10, 6, 6, false, 1);
agent(true, 10, 6, 6, false, 2);
for (const id of ['', 'x'.repeat(200), 'x'.repeat(201), '😀'.repeat(100), '😀'.repeat(101)]) {
  for (const closed of [false, true]) agent(false, 0, 1, 2, false, 0, id, closed);
}

function web(type, aq, vq, first, url, pattern, failed, results) {
  const event = L.webEventOf('web', {action: {type, query: aq, queries: [123, first, 'later'], url, pattern},
    query: vq, status: failed ? 'failed' : 'completed', results});
  const raw = event?.query ?? '';
  const query = repair(raw);
  const known = L.webEventOf('web', {action: {type, url: 'sentinel'}, query: vq});
  const code = ['', 'search', 'open', 'find'].indexOf(known?.action ?? '');
  const selected = code === 1 && raw ? [aq, vq, first].findIndex(s => s.startsWith(raw)) + 1 : 0;
  const verdict = ['', 'failed', 'ok', 'empty', 'unknown'].indexOf(event?.status ?? '');
  let resultIndex = 0;
  const masks = results.map(r => {
    const found = str(r.url) ? event?.results?.[resultIndex++] : undefined;
    if (found && found.url !== r.url) throw Error('Result order mismatch');
    return found ? 1 + 2 * Object.hasOwn(found, 'title') + 4 * Object.hasOwn(found, 'snippet') : 0;
  });
  row('web', [type, aq, vq, first, url, pattern, failed, results.length,
    ...results.flatMap(r => [str(r.url), str(r.title), str(r.snippet)])],
  [code, selected, verdict, query, event?.results?.length ?? 0, ...masks], raw === query ? '-' : 'KD-1');
}

function item(type, payload, done, id, draft, draftCount, collected, summaries) {
  const a = init();
  if (draft !== '') a.drafts.set(id, draft);
  for (let i = a.drafts.size; i < draftCount; i++) a.drafts.set('draft-' + i, '');
  if (collected !== undefined) a.outputs.set(id, collected);
  if (summaries.length) a.summaries.set(id, summaries);
  let draftWrites = 0;
  const set = a.drafts.set.bind(a.drafts);
  a.drafts.set = (key, value) => { draftWrites++; return set(key, value); };
  a.engine.item(done ? 'item/completed' : 'item/started', {item: {id, type, ...payload}});
  return [a.events.find(e => e.kind === 'activity')?.activity, draftWrites];
}

function message(id, phase, text, draft, done, count) {
  const [emitted, writes] = item('agentMessage', {phase, text}, done, id, draft, count, undefined, []);
  const accepted = item('commandExecution', {}, true, id, '', 0, undefined, [])[0] !== undefined;
  const eligible = item('agentMessage', {phase, text:'sentinel'}, true, 'item', '', 0, undefined, [])[0] !== undefined;
  const textSentinel = 't'.repeat(text.length);
  const draftSentinel = 'd'.repeat(draft.length);
  const [selected] = item('agentMessage', {phase: 'commentary', text: textSentinel},
    done, 'item', draftSentinel, 0, undefined, []);
  const source = selected?.detail?.startsWith('d') ? 2 : 1;
  const body = emitted?.detail ?? '';
  row('message', [id, phase, text, draft, done, count],
    [accepted, eligible, source, body, state.indexOf(emitted?.status ?? ''), writes > 0]);
}
function reasoning(done, parts, collected) {
  const [emitted] = item('reasoning', {summary: parts}, done, 'item', '', 0, undefined, collected);
  // A nonblank sentinel confirms the selected source even when the real summary emits nothing.
  const [source] = item('reasoning', {summary: parts.map(p => typeof p === 'string' ? 'final' : p)},
    done, 'item', '', 0, undefined, ['collected']);
  row('reasoning', [done, parts.filter(p => typeof p === 'string').length,
    ...parts.filter(p => typeof p === 'string'), collected.length, ...collected],
    [source.title === 'final' ? 1 : 2, emitted?.title ?? '', emitted?.detail ?? '', state.indexOf(emitted?.status ?? '')]);
}
function command(done, actions, command, aggregatedOutput, collected) {
  const fields = {commandActions: actions, command, aggregatedOutput};
  const [emitted] = item('commandExecution', fields, done, 'item', '', 0, collected, []);
  const actualShown = shownCommand;
  // Distinct sentinel titles expose the chosen input even when all commands are empty.
  const [shown] = item('commandExecution', {...fields, commandActions: actions.map((a,i) =>
    ({...a, command: typeof a.command === 'string' ? 'part' + i : a.command})), command: 'fallback'},
    done, 'item', '', 0, collected, []);
  const [out] = item('commandExecution', {...fields, aggregatedOutput: aggregatedOutput === undefined ? undefined : 'aggregated'},
    done, 'item', '', 0, collected === undefined ? undefined : 'collected', []);
  const inherited = actions.length > 0 && actions.every(a => a.type === actions[0].type)
    && !Object.hasOwn(L.COMMAND_ACTION, actions[0].type) && Object.hasOwn(Object.prototype, actions[0].type);
  const listed = emitted.readPaths ?? [];
  const kept = listed.filter((path, i) => listed.findIndex(other => bytes(other) === bytes(path)) === i);
  const indices = kept.map(path => actions.findIndex(a => typeof a.path === 'string' && bytes(a.path) === bytes(path)));
  const kd = inherited ? 'KD-2' : kept.length !== listed.length ? 'KD-3'
    : emitted.detail && emitted.detail !== repair(emitted.detail) ? 'KD-1' : '-';
  row('command', [done, str(command), aggregatedOutput !== undefined, str(aggregatedOutput),
    collected !== undefined, str(collected), actions.length,
    ...actions.flatMap(a => [...option(a.type), ...option(a.command), ...option(a.path)])],
  [shown.title === 'fallback' ? 0 : 1, actualShown, emitted.title, emitted.titleCut, inherited ? 0 : actionCode(emitted.action),
    !!emitted.searchExempt, out.detail === 'aggregated' ? 1 : out.detail === 'collected' ? 2 : 0,
    repair(emitted.detail ?? ''), indices.length, ...indices], kd);
}
for (const s of ['', ' \r\n \uFEFF', '#', '# \u00a0**中**', '##\r**x**', '***x***', '****',
  '**x\ry**', '**x\u2028y**', '**x\u2029y**', '  …  ', '**…**', '\u0085x', 'hello\n \nworld',
  'a'.repeat(299) + '😀', 'a'.repeat(300), 'a'.repeat(301), 'a'.repeat(1999) + '😀',
  '😀' + 'a'.repeat(1999), 'x'.repeat(2000), 'x'.repeat(2001)]) scans(s);
content([]);
content([{text:'',type:'skip'}, {type:''}, {text:'hello'}, {type:'image'}, {text:4,type:'fallback'}]);
const types = ['', 'search', 'openPage', 'open_page', 'findInPage', 'find_in_page', 'unknown'];
for (const type of types) for (const aq of ['', 'A' + 'z'.repeat(298) + '😀'])
  for (const vq of ['', 'value']) for (const first of ['', 'first']) for (const url of ['', 'url'])
    for (const failed of [false, true]) for (const results of [[], [
      {url:''}, {url:'u1',title:'',snippet:'s'}, {url:'u2',title:'t',snippet:0},
      {url:'u3',title:'t',snippet:'s'}, {url:'u4',title:0,snippet:''}, {url:'u3',title:'duplicate'}]])
      web(type, aq, vq, first, url, 'f'.repeat(299)+'😀', failed, results);
for (const done of [false, true]) {
  for (const phase of ['', 'commentary', 'final']) for (const id of ['', '😀'.repeat(100), 'x'.repeat(201)])
    for (const [text, draft] of [['',''], ['😀','ab'], ['a',' 😀 '], [' ab ', 'a'], [' ', '']])
      for (const count of [0, 9999, 10000]) message(id, phase, text, draft, done, count);
  for (const parts of [[], [null], [''], [' ', '', 'x', '\t', 'y', ' ']]) reasoning(done, parts, ['old','body']);
  for (const kind of ['read', 'search', 'listFiles', 'other', 'toString']) {
    for (const actions of [[], [{type:kind}], [{type:kind,command:'',path:''}],
      [{type:kind,command:'x',path:'a'}, {type:kind,command:'y',path:'b'}],
      [{type:kind,command:'x',path:'a'}, {type:'search',command:'y',path:'b'}]]) {
      for (const aggregated of [undefined, '', 'aggregated'])
        command(done, actions, '# ' + 'a'.repeat(299), aggregated, 'collected');
    }
  }
}

// Fixed cases (GAPS LMAPWXWY-T1): inputs the random generator rarely or never makes.
const before = rows.length;
const read = path => ({type: 'read', command: 'cat', path});
const run = actions => command(true, actions, 'fallback', 'out', undefined);
for (let code = 0; code < 32; code++) {
  const c = String.fromCharCode(code);
  scans(c);
  scans('a' + c + 'b');
  command(false, [{type: 'read', command: 'x' + c + 'y', path: 'p' + c}, read(c), read('p' + c)], 'c' + c, undefined, c);
  command(true, [], 'c' + c + 'd', c, undefined);
  web('search', 'q' + c, '', '', 'u' + c, 'p' + c, false, [{url: c, title: c, snippet: c}]);
  web('findInPage', '', '', '', 'u' + c, c, false, []);
  web(c, '', 'v' + c, c, c, c, true, []);
  message('item', 'commentary' + c, 't' + c, 'd' + c, false, 1);
  message('item', 'commentary', c + 't' + c, c + 'dd' + c, false, 1);
  table('completed' + c);
  table(c);
}
const distinct = n => Array.from({length: n}, (_, i) => read('f' + i));
run([]);
run([{}]);
run([{}, {type: ''}, {type: 7}]);
content([{}]);
content([{text: ''}]);
content([{type: ''}]);
for (const n of [1, 19, 20, 21, 25]) run(distinct(n));
run([...distinct(20), read('f0')]);
run([read('f0'), ...distinct(19).slice(1), read('f18'), read('f0'), read('f19'), read('f20')]);
run([read('a'), read('b'), {type: 'search', command: 'rg', path: 'c'}]);
run([{type: 'toString', path: 'a'}, {type: 'toString', path: 'b'}]);
run([{type: 'other', path: 'a'}, {type: 'another', path: 'b'}]);
run([read(''), read(''), read(undefined), read(5)]);
run([read('a\u2028b'), read('a\u0085b'), read('a\u2028b'), read('\u2028')]);
run([read('\uD800'), read('\uD801')]);   // KD-3
console.log('fixed ' + (rows.length - before));

let rng = Number(seed) >>> 0;
const pick = n => (rng = (Math.imul(rng, 1664525) + 1013904223) >>> 0) % n;
const alphabet = [...' a#*\r\né漢😀…', '\u2028', '\u2029', '\u00a0', '\uFEFF'];
const randomText = () => Array.from({length: pick(25)}, () => alphabet[pick(alphabet.length)]).join('');
const kinds = ['read', 'search', 'listFiles', 'other', 'unknown', '', undefined, 3];
function randomActions() {
  const count = pick(4) ? pick(6) : 18 + pick(10);
  const same = pick(4) === 0 ? undefined : pick(3) ? 'read' : kinds[pick(kinds.length)];
  const mixed = pick(4) === 0;
  const paths = [];
  return Array.from({length: count}, (_, i) => {
    const path = [undefined, 9, '', 'src/' + pick(9), paths[pick(paths.length || 1)], '길/' + randomText(), 'f' + i, 'g' + i][pick(8)];
    if (typeof path === 'string') paths.push(path);
    return {type: mixed ? kinds[pick(kinds.length)] : same, command: pick(5) ? randomText() : undefined, path};
  });
}
for (let i = 0; i < Number(random); i++) {
  const a = randomText(), b = randomText(), c = randomText(), done = pick(2) === 0;
  scans(a.repeat(1 + pick(25)) + b);
  message('item', 'commentary', a, b, done, pick(2) ? 1 : 10000);
  reasoning(done, [a, null, b], [c, b]);
  content([{text:a}, {text:pick(2) ? b : 0, type:c}, {type:a}]);
  command(done, [{type:'search',command:a}, {type:'read',command:b}], c, undefined, a);
  command(done, randomActions(), c, undefined, a);
  web(types[pick(types.length)], a, b, c, 'url', b, done, [{url:'u',title:a,snippet:b}]);
}
writeFileSync(wire, rows.join('\n') + '\n');
