import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [tree, seed, random] = process.argv.slice(2);
function pinned(path, digest) {
  const source = readFileSync(join(tree, path));
  assert.equal(createHash('sha256').update(source).digest('hex'), digest, path);
  return source.toString('utf8');
}

const shared = pinned('src/shared/settings-topics.ts',
  '7b0335c57d903e2b3c1c18174206eaf7295fc75faee76ccc4eb009d1884ba162');
const logic = pinned('src/logic/settings-topics.ts',
  '545ea57f9cdac52b4b1d9af93c6f4a1544bc0c9c59d9d25cee44d5a80ad8b023');
const moduleUrl = source => 'data:text/javascript;base64,' +
  Buffer.from(stripTypeScriptTypes(source, { mode: 'strip' })).toString('base64');
const sharedUrl = moduleUrl(shared);
const originalImport = "import { SETTINGS_TOPICS } from '../shared/settings-topics';";
const replacement = "import { SETTINGS_TOPICS } from '" + sharedUrl + "';";
const lines = logic.split('\n');
assert.equal(lines.filter(line => line === originalImport).length, 1);
const rewritten = logic.replace(originalImport, replacement);
rewritten.split('\n').forEach((line, i) =>
  assert.equal(line, lines[i] === originalImport ? replacement : lines[i], String(i + 1)));
const { SETTINGS_TOPICS } = await import(sharedUrl);
const { topicOfTurn, topicDone, settingsTopicsView } = await import(moduleUrl(rewritten));

const known = SETTINGS_TOPICS.map(topic => topic.id);
assert.deepEqual(known, ['check', 'approval', 'engine', 'delegation', 'comfort', 'session']);
const cases = [];
const bit = value => Number(Boolean(value));
const hex = value => Buffer.from(value).toString('hex') || '-';
const col = (values, encode = value => value) => [values.length, ...values.map(encode)];
function add(entry, inputs, expected) {
  cases.push({ input: [entry, ...inputs.flat()].join(' '), expected: String(expected) });
}
add('table', [], [known.length, ...SETTINGS_TOPICS.flatMap(t =>
  [bit(t.kind === 'review'), bit(t.sessionOnly)])].join(','));

const completed = 'completed';
const running = 'running';
const waiting = 'waiting-approval';
const stopping = 'stopping';
const other = 'failed';
const statusCode = status => status === completed ? 0 :
  [running, waiting, stopping].includes(status) ? 1 : 2;
const turn = (id, settingsTopic, status = completed) => ({ id, settingsTopic, status });
const prop = (turnId, topic, ...states) => ({ turnId, topic, items: states.map(state => ({ state })) });
const pending = 'pending';
const applied = 'applied';
const skipped = 'dismissed';

function fixture(turns, proposals, assistant, busy, query, target) {
  const session = { turns, settingsProposals: proposals, settingsAssistant: assistant };
  const props = proposals ?? [];
  const codes = new Map(known.map((name, i) => [name, i]));
  function code(name) {
    if (!name) return -1;
    if (!codes.has(name)) codes.set(name, codes.size);
    return codes.get(name);
  }
  const turnIds = col(turns.map(t => t.id), hex);
  const topics = col(turns.map(t => t.settingsTopic), code);
  const propTopics = col(props.map(p => p.topic), code);
  const propIds = col(props.map(p => p.turnId), hex);
  const states = col(props.flatMap(p => p.items), item =>
    item.state === pending ? 0 : item.state === applied ? 1 : 2);
  let end = 0;
  const ends = col(props.map(p => end += p.items.length));
  add('of', [turnIds, topics, hex(query)], code(topicOfTurn(session, query)));
  add('done', [code(target), topics, col(turns, t => bit(t.status === completed)),
    propTopics, states, ends], bit(topicDone(session, target)));

  const last = turns.at(-1);
  const status = statusCode(last?.status);
  const stored = assistant?.topics;
  const view = settingsTopicsView(session, busy);
  const current = status === 1 ? topicOfTurn(session, last.id) : undefined;
  add('view', [turnIds, topics, status, bit(busy), bit(assistant), bit(assistant?.fromSessionId),
    col(assistant?.doneTopics ?? [], code), bit(stored), hex(stored?.turnId ?? ''), bit(stored?.show),
    propIds, states, ends],
  [bit(view.showEnd), code(current), ...view.items.flatMap(t =>
    [code(t.id), bit(t.done), bit(t.current)])].join(','));
}

fixture([], undefined, undefined, false, '', 'check');
fixture([turn('a', 'check')], [], {}, false, 'a', 'check');
fixture([turn('a', 'check')], [], undefined, false, 'a', 'check');
fixture([turn('a', 'check')], [], { fromSessionId: '', doneTopics: ['check'] }, true, 'missing', 'check');
fixture([turn('', 'check')], [], { topics: { turnId: '', show: false } }, false, '', 'check');
fixture([turn('a', 'engine')], [prop('a', 'engine', pending)],
  { topics: { turnId: 'a', show: true } }, false, 'a', 'engine');
fixture([turn('a', 'check')], [prop('a', 'check', pending)],
  { topics: { turnId: 'stale', show: true } }, false, 'a', 'check');
fixture([turn('a', 'check'), turn('a', 'engine', running)], [], undefined, false, 'a', 'engine');
fixture([turn('a', 'engine'), turn('a', 'check')], [], {}, false, 'a', 'check');
fixture([turn('a', 'session'), turn('b', '', waiting)], [],
  { fromSessionId: 'origin', doneTopics: ['session'] }, false, 'b', 'session');
fixture([turn('a', 'future 🇰🇷'), turn('b', undefined, stopping)],
  [prop('b', 'future 🧪', pending), prop('a', 'future 🇰🇷', applied)], {}, false, 'b', 'future 🇰🇷');
fixture([turn('a', 'engine')], [prop('a', 'engine')], {}, false, 'a', 'engine');
fixture([turn('a', 'engine')], [prop('b', 'engine', skipped)], {}, false, 'a', 'engine');
fixture([turn('a', 'check')], [prop('a', 'check', applied), prop('a', 'check', pending)], {}, false, 'a', 'check');
fixture([turn('a', 'check', other)], [prop('a', 'check', applied)], {}, false, 'a', 'check');
fixture([turn('a', 'check')], [prop('a', 'check', skipped), prop('a', 'check', applied)], {}, false, 'a', 'check');

let state = Number(seed) >>> 0;
function rand(limit) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % limit;
}
const pick = xs => xs[rand(xs.length)];
const many = (limit, make) => Array.from({ length: rand(limit) }, make);
const ids = ['a', 'b', 'c', '', '한 글', 'x\0y', '🧪'];
const candidates = [...known, 'future', 'future 🧪'];
for (let i = 0; i < Number(random); i++) {
  const turns = many(9, () => turn(pick(ids), pick([...candidates, '', undefined]),
    pick([completed, running, waiting, stopping, other])));
  const proposals = rand(5) ? many(9, () => prop(pick(ids), pick(candidates),
    ...many(5, () => pick([pending, applied, skipped])))) : undefined;
  const assistant = rand(4) ? {
    fromSessionId: pick([undefined, '', 'origin']),
    doneTopics: rand(4) ? many(8, () => pick(candidates)) : undefined,
    topics: rand(2) ? { turnId: pick(ids), show: Boolean(rand(2)) } : undefined,
  } : undefined;
  fixture(turns, proposals, assistant, Boolean(rand(4) === 0), pick(ids), pick(candidates));
}
process.stdout.write(JSON.stringify(cases));
