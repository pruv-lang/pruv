import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {stripTypeScriptTypes} from 'node:module';

const [lair, seed, randomCount] = process.argv.slice(2);
const source = readFileSync(join(lair, 'src/backend/store-compactions.ts'), 'utf8')
  .replaceAll('\r\n', '\n');
const pinned = [
  `export function migrateCompactionRows(db: DatabaseSync, formatError: Error): void {
  const plain = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value);
  const ids = (db.prepare('SELECT id FROM sessions').all() as Array<{ id: string }>).map(row => row.id);
  const read = db.prepare('SELECT record FROM sessions WHERE id=?');
  const update = db.prepare('UPDATE sessions SET record=? WHERE id=?');
  const insert = db.prepare('INSERT INTO session_compactions (session_id, id, seq, record) VALUES (?, ?, ?, ?)');
  const move = db.prepare('UPDATE session_compactions SET seq=? WHERE session_id=? AND id=?');
  for (const sessionId of ids) {
    const value = JSON.parse(String((read.get(sessionId) as { record: string }).record)) as unknown;
    if (!plain(value) || !('compactions' in value)) continue;
    if (Array.isArray(value.compactions)) {
      const seen = new Map<string, string>();
      value.compactions.forEach((item: unknown, seq: number) => {
        if (!plain(item) || typeof item.id !== 'string') return;
        const text = JSON.stringify(item);
        const earlier = seen.get(item.id);
        if (earlier !== undefined) {
          if (earlier !== text) throw formatError;
          move.run(seq, sessionId, item.id);
          return;
        }
        seen.set(item.id, text);
        insert.run(sessionId, item.id, seq, text);
      });
    }
    delete value.compactions;
    update.run(JSON.stringify(value), sessionId);
  }
}`,
  `export function readCompactionRows(db: DatabaseSync, print: (text: string) => string): Map<string, { texts: string[]; memory: CompactionMemory }> {
  const out = new Map<string, { texts: string[]; memory: CompactionMemory }>();
  for (const row of db.prepare('SELECT session_id, id, seq, record FROM session_compactions ORDER BY session_id, seq, id').iterate() as unknown as
    Iterable<{ session_id: string; id: string; seq: number; record: string }>) {
    const entry = out.get(row.session_id) ?? { texts: [], memory: { prints: new Map<string, string>(), order: [], maxSeq: -1 } };
    const text = String(row.record);
    entry.texts.push(text);
    entry.memory.prints.set(row.id, print(text));
    entry.memory.order.push(row.id);
    entry.memory.maxSeq = Math.max(entry.memory.maxSeq, row.seq);
    out.set(row.session_id, entry);
  }
  return out;
}`,
  `export function planCompactionRows(list: readonly { id: string }[] | undefined, print: (text: string) => string): CompactionItem[] {
  return (list ?? []).map(item => {
    const text = JSON.stringify(item);
    return { id: item.id, text, print: print(text) };
  });
}`,
  `export function writeCompactionRows(db: DatabaseSync, sessionId: string, items: CompactionItem[], memory: CompactionMemory | undefined): CompactionMemory {
  let known = memory;
  if (!known) {
    known = { prints: new Map<string, string>(), order: [], maxSeq: -1 };
    for (const row of db.prepare('SELECT id, seq FROM session_compactions WHERE session_id=? ORDER BY seq, id').all(sessionId) as Array<{ id: string; seq: number }>) {
      known.prints.set(row.id, '');
      known.order.push(row.id);
      known.maxSeq = Math.max(known.maxSeq, row.seq);
    }
  }
  // 같은 번호가 목록에 여럿이면 마지막 원소만 그 번호의 원소로 본다(원문·지문·순서 자리 모두).
  const lastAt = new Map<string, number>();
  items.forEach((item, at) => lastAt.set(item.id, at));
  const list = lastAt.size === items.length ? items : items.filter((item, at) => lastAt.get(item.id) === at);
  const next: CompactionMemory = { prints: new Map<string, string>(), order: [], maxSeq: known.maxSeq };
  for (const item of list) next.prints.set(item.id, item.print);
  let reorder = false;
  let cursor = 0;
  let sawNew = false;
  for (const item of list) {
    next.order.push(item.id);
    if (!known.prints.has(item.id)) { sawNew = true; continue; }
    while (cursor < known.order.length && !next.prints.has(known.order[cursor])) cursor++;
    if (sawNew || known.order[cursor++] !== item.id) reorder = true;
  }
  if (reorder) {
    next.maxSeq = next.order.length - 1;
    let upsert: StatementSync | undefined;
    let move: StatementSync | undefined;
    const position = new Map<string, number>(next.order.map((id, seq) => [id, seq]));
    for (const item of list) {
      const seq = position.get(item.id) as number;
      if (known.prints.get(item.id) === item.print) {
        move ??= db.prepare('UPDATE session_compactions SET seq=? WHERE session_id=? AND id=?');
        move.run(seq, sessionId, item.id);
      } else {
        upsert ??= db.prepare('INSERT INTO session_compactions (session_id, id, seq, record) VALUES (?, ?, ?, ?)'
          + ' ON CONFLICT(session_id, id) DO UPDATE SET record=excluded.record, seq=excluded.seq');
        upsert.run(sessionId, item.id, seq, item.text);
      }
    }
  } else {
    let upsert: StatementSync | undefined;
    for (const item of list) {
      if (known.prints.get(item.id) === item.print) continue;
      upsert ??= db.prepare('INSERT INTO session_compactions (session_id, id, seq, record) VALUES (?, ?, ?, ?)'
        + ' ON CONFLICT(session_id, id) DO UPDATE SET record=excluded.record');
      upsert.run(sessionId, item.id, known.prints.has(item.id) ? known.maxSeq : ++next.maxSeq, item.text);
    }
  }
  let remove: StatementSync | undefined;
  for (const id of known.prints.keys()) {
    if (next.prints.has(id)) continue;
    remove ??= db.prepare('DELETE FROM session_compactions WHERE session_id=? AND id=?');
    remove.run(sessionId, id);
  }
  return next;
}`
];
for (const block of pinned) {
  assert.equal(source.split(block).length, 2, block.split('\n')[0]);
}
const oracle = new Function(stripTypeScriptTypes(pinned.join('\n')).replaceAll(/^export /gm, '') +
  '\nreturn {migrateCompactionRows, readCompactionRows, planCompactionRows, writeCompactionRows};')();

const session = '대화';
const sessions = 'SELECT id FROM sessions';
const head = 'SELECT record FROM sessions WHERE id=?';
const update = 'UPDATE sessions SET record=? WHERE id=?';
const insert = 'INSERT INTO session_compactions (session_id, id, seq, record) VALUES (?, ?, ?, ?)';
const move = 'UPDATE session_compactions SET seq=? WHERE session_id=? AND id=?';
const read = 'SELECT session_id, id, seq, record FROM session_compactions ORDER BY session_id, seq, id';
const lookup = 'SELECT id, seq FROM session_compactions WHERE session_id=? ORDER BY seq, id';
const upsert = insert + ' ON CONFLICT(session_id, id) DO UPDATE SET record=excluded.record';
const resequence = upsert + ', seq=excluded.seq';
const remove = 'DELETE FROM session_compactions WHERE session_id=? AND id=?';

class DatabaseSync {
  constructor(replies) {
    this.replies = replies;
    this.calls = [];
  }

  prepare(sql) {
    this.calls.push(['prepare', sql]);
    return Object.fromEntries(['run', 'get', 'all', 'iterate'].map(method => [
      method, (...args) => {
        this.calls.push([method, sql, ...args]);
        if (method === 'run') return;
        assert(this.replies.has(sql), sql);
        return this.replies.get(sql);
      },
    ]));
  }
}

const print = text => 'print:' + text;
const hex = text => 'x' + Buffer.from(text, 'utf8').toString('hex');
const column = values => values.length ? values.join(',') : '_';
const cases = [];
function add(kind, cols, expected) {
  cases.push({input: [kind, ...cols.map(column)].join(' '), expected: expected.join(',')});
}

function migration(values) {
  const record = JSON.stringify({keep: true, compactions: values});
  const db = new DatabaseSync(new Map([[sessions, [{id: session}]], [head, {record}]]));
  const prefix = [
    ['prepare', sessions], ['all', sessions], ['prepare', head], ['prepare', update],
    ['prepare', insert], ['prepare', move], ['get', head, session],
  ];
  const formatError = new Error('format error');
  let expected = [0];
  try {
    oracle.migrateCompactionRows(db, formatError);
  } catch (error) {
    assert.equal(error, formatError);
    expected = [1];
  }
  const items = JSON.parse(record).compactions;
  const ok = items.map(item => item !== null && typeof item === 'object' &&
    !Array.isArray(item) && typeof item.id === 'string');
  const ids = items.map((item, i) => ok[i] ? item.id : '');
  const texts = items.map((item, i) => ok[i] ? JSON.stringify(item) : '');
  const writes = db.calls.slice(prefix.length);
  assert.deepEqual(db.calls.slice(0, prefix.length), prefix);
  if (expected[0] === 0) {
    assert.deepEqual(writes.pop(), ['run', update, '{"keep":true}', session]);
    for (const call of writes) {
      if (call[1] === move) expected.push(1, call[2]);
      else {
        assert.equal(call[1], insert);
        expected.push(0, call[4]);
      }
    }
    const replay = [];
    for (let i = 1; i < expected.length; i += 2) {
      const seq = expected[i + 1];
      replay.push(expected[i] === 0 ? ['run', insert, session, ids[seq], seq, texts[seq]]
        : ['run', move, seq, session, ids[seq]]);
    }
    assert.deepEqual(replay, writes);
  } else {
    assert(writes.every(call => call[1] === move || call[1] === insert));
  }
  add('migrate', [ok.map(Number), ids.map(hex), texts.map(hex)], expected);
}

const binaryOrder = (a, b) => Buffer.compare(Buffer.from(a), Buffer.from(b));
function grouping(rows) {
  rows.sort((a, b) => binaryOrder(a.session_id, b.session_id) ||
    a.seq - b.seq || binaryOrder(a.id, b.id));
  const db = new DatabaseSync(new Map([[read, rows]]));
  const memory = oracle.readCompactionRows(db, print);
  assert.deepEqual(db.calls, [['prepare', read], ['iterate', read]]);
  const expected = [];
  let start = 0;
  for (const [id, entry] of memory) {
    const end = start + entry.texts.length;
    const group = rows.slice(start, end);
    assert(group.every(row => row.session_id === id));
    assert.deepEqual(group.map(row => row.record), entry.texts);
    assert.deepEqual(group.map(row => row.id), entry.memory.order);
    assert.deepEqual(new Map(group.map(row => [row.id, print(row.record)])), entry.memory.prints);
    expected.push(start, end, entry.memory.maxSeq);
    start = end;
  }
  assert.equal(start, rows.length);
  add('read', [rows.map(row => hex(row.session_id)), rows.map(row => row.seq)], expected);
}

function writing(list, ids, prints, max, cold = false) {
  const items = oracle.planCompactionRows(list, print);
  const rows = ids.map((id, i) => ({id, seq: max - ids.length + 1 + i}));
  const db = new DatabaseSync(new Map([[lookup, rows]]));
  const memory = cold ? undefined : {order: ids, prints: new Map(ids.map((id, i) => [id, prints[i]])), maxSeq: max};
  const next = oracle.writeCompactionRows(db, session, items, memory);
  if (cold) {
    max = Math.max(-1, ...rows.map(row => row.seq));
    prints = ids.map(() => '');
  }
  const last = new Map(items.map((item, i) => [item.id, i]));
  const order = next.order.map(id => last.get(id));
  const ops = [];
  const dels = [];
  let reorder = 0;
  for (const [method, sql, ...args] of db.calls) {
    if (method !== 'run') continue;
    if (sql === move) {
      reorder = 1;
      ops.push(0, last.get(args[2]), args[0]);
    } else if (sql === remove) {
      dels.push(ids.indexOf(args[1]));
    } else {
      assert(sql === upsert || sql === resequence, sql);
      if (sql === resequence) reorder = 1;
      ops.push(1, last.get(args[1]), args[2]);
    }
  }

  const replay = cold ? [['prepare', lookup], ['all', lookup, session]] : [];
  const prepared = new Set();
  function run(sql, ...args) {
    if (!prepared.has(sql)) {
      prepared.add(sql);
      replay.push(['prepare', sql]);
    }
    replay.push(['run', sql, ...args]);
  }
  for (let i = 0; i < ops.length; i += 3) {
    const [kind, at, seq] = ops.slice(i, i + 3);
    const {id, text} = items[at];
    if (kind === 0) run(move, seq, session, id);
    else run(reorder ? resequence : upsert, session, id, seq, text);
  }
  for (const i of dels) run(remove, session, ids[i]);
  assert.deepEqual(replay, db.calls);
  assert.deepEqual(order.map(i => items[i].id), next.order);
  assert.deepEqual(order.map(i => [items[i].id, items[i].print]), [...next.prints]);
  add('write', [items.map(item => hex(item.id)), items.map(item => hex(item.print)),
    ids.map(hex), prints.map(hex), [max]],
    [reorder, next.maxSeq, ops.length / 3, dels.length, order.length, ...ops, ...dels, ...order]);
}

const a = {id: 'a', v: 0};
const b = {id: 'b', v: 0};
const c = {id: '한🙂', v: 0};
const changed = {id: 'a', v: 1};
for (const list of [[], [null, [], 2, false, 'a', {}, {id: 1}], [a, a], [a, changed],
  [a, {v: 0, id: 'a'}], [b, null, c, b, b], [{id: ''}, {id: ''}]]) migration(list);
grouping([]);
grouping([
  {session_id: '', id: 'b', seq: -7, record: 'negative'},
  {session_id: '한', id: 'c', seq: -4, record: 'negative'},
  {session_id: '한', id: 'b', seq: 8, record: 'highest'},
  {session_id: '한', id: 'a', seq: 8, record: 'tie'},
  {session_id: '🙂', id: 'c', seq: 0, record: 'zero'},
]);
const ab = [a, b];
const prints = ab.map(item => print(JSON.stringify(item)));
for (const list of [undefined, [], [a], [b], [b, a], [a, c, b], [c, a, b], [a, b, c],
  [b, c], [changed, b], [a, b, changed], [a, a], [a, changed, a]]) {
  for (const cold of [false, true]) writing(list, ['a', 'b'], prints, 7, cold);
}
writing([], [], [], -1);
writing([c], [], [], -1, true);

let state = Number(seed) >>> 0;
function rnd(n) {
  state = (Math.imul(1664525, state) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
const pool = ['', 'a', 'b', 'c', '한', '🙂', 'é', 'e\u0301', '\0'];
const randomItem = () => ({id: pool[rnd(pool.length)], v: rnd(3)});
const many = (n, fn) => Array.from({length: rnd(n)}, fn);
for (let i = 0; i < Number(randomCount); i++) {
  migration(many(18, () => [null, 2, [], {}, {id: false}, randomItem(), a, c][rnd(8)]));
  grouping(many(22, (_, ix) => ({
    session_id: pool[rnd(pool.length)], id: String(ix), seq: rnd(30) - 15, record: 'text' + ix,
  })));
  const ids = [...new Set(many(13, () => pool[rnd(pool.length)]))];
  writing(many(20, randomItem), ids, ids.map(id => print(JSON.stringify({id, v: rnd(3)}))),
    ids.length ? ids.length + rnd(12) : -1, rnd(2) === 0);
}
console.log(JSON.stringify(cases));
