import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { pathToFileURL } from 'node:url';

const [lair, casesPath] = process.argv.slice(2);
const { createActionStore } = await import(pathToFileURL(join(lair, 'automation/action-store.ts')).href);
const schema = `
  CREATE TABLE task_actions(schedule_id TEXT PRIMARY KEY, data TEXT NOT NULL);
  CREATE TABLE task_events(id TEXT PRIMARY KEY, schedule_id TEXT NOT NULL, data TEXT NOT NULL);
  CREATE TABLE task_ai_accepts(event_id TEXT PRIMARY KEY, schedule_id TEXT NOT NULL);
  CREATE TABLE task_ai_calls(schedule_id TEXT NOT NULL, day TEXT NOT NULL, count INTEGER NOT NULL,
    PRIMARY KEY (schedule_id, day));
  CREATE TABLE task_claims(key TEXT PRIMARY KEY, schedule_id TEXT NOT NULL, action TEXT NOT NULL,
    state TEXT NOT NULL, at TEXT NOT NULL);
`;

const own = 'own';
const other = 'other';
const id = 'event';
const words = token => token === '-' ? [] : token.split(',');
const unhex = token => token === '-' || token === '_' ? '' : Buffer.from(token, 'hex').toString('utf8');
const eventState = token => token === 'nostate' ? undefined : token;
const event = (eventId, scheduleId, state) => ({ id: eventId, scheduleId, state });
const compareBinary = (a, b) => Buffer.compare(Buffer.from(a), Buffer.from(b));

function run(family, args) {
  const db = new DatabaseSync(':memory:');
  globalThis.__trims = [];
  try {
    db.exec(schema);
    const store = createActionStore(db);
    const insert = e => db.prepare('INSERT INTO task_events VALUES (?, ?, ?)').run(e.id, e.scheduleId, JSON.stringify(e));
    const events = () => db.prepare('SELECT data FROM task_events WHERE schedule_id = ?').all(own)
      .map(row => JSON.parse(row.data));
    const trims = () => {
      assert(globalThis.__trims.every(scheduleId => scheduleId === own));
      return globalThis.__trims.length;
    };
    const [first, second, third] = args;
    switch (family) {
      case 'C': {
        if (first === '1') db.prepare('INSERT INTO task_claims VALUES (?, ?, ?, ?, ?)')
          .run('key', own, 'action', unhex(second), 'before');
        const result = store.claim('key', own, 'action');
        return [Number(result.fresh), result.state];
      }
      case 'I': {
        words(first).forEach((token, i) => insert(event('own' + i, own, token === '~' ? undefined : unhex(token))));
        if (second === '1') insert(event('unrelated', other, 'waiting'));
        const accepted = store.insertEvent(event(id, own, 'pending'));
        return [Number(accepted), events().length];
      }
      case 'U': {
        insert(event(id, own, 'pending'));
        store.updateEvent(event(id, own, eventState(first)));
        return [trims()];
      }
      case 'K': {
        words(second).forEach((state, i) => insert(event('own' + i, own, eventState(state))));
        insert(event('unrelated', other, 'waiting'));
        const closed = store.closeEvents(own, words(first), 'manual close');
        assert.equal(JSON.parse(db.prepare('SELECT data FROM task_events WHERE id=?').get('unrelated').data).state, 'waiting');
        return [closed, trims(), events().map(e => e.state ?? 'nostate').sort(compareBinary).join(',')];
      }
      case 'A':
      case 'V': {
        const rows = family === 'A' ? second : first;
        const day = (family === 'A' ? third : second);
        const today = day === '-' ? '' : day;
        for (const row of words(rows)) {
          const [key, count] = row.split(':');
          db.prepare('INSERT INTO task_ai_calls VALUES (?, ?, ?)').run(own, key, Number(count));
        }
        if (family === 'V') return [store.aiUsed(own, today)];
        db.prepare('INSERT INTO task_ai_calls VALUES (?, ?, ?)').run(other, '', 42);
        if (first === '1') db.prepare('INSERT INTO task_ai_accepts VALUES (?, ?)').run(id, own);
        const accepted = store.aiAccept(own, id, today);
        assert.equal(db.prepare('SELECT count FROM task_ai_calls WHERE schedule_id=? AND day=?').get(other, '').count, 42);
        const saved = db.prepare('SELECT day, count FROM task_ai_calls WHERE schedule_id=? ORDER BY day').all(own);
        return [Number(accepted), saved.map(row => row.day + ':' + row.count).join(',')];
      }
      case 'X': {
        const initial = {
          ...event(id, first === '2' ? other : own, eventState(second)),
          attempts: 4, cause: 'retry', nextAt: 'next', closedAt: 'closed',
          values: { keep: 'old', replace: 'old' }
        };
        if (first !== '0') insert(initial);
        const values = { replace: 'new', add: 'new' };
        const resumed = third === '0' ? undefined : { id: 'resume' };
        const next = store.answer(own, id, values, resumed);
        const row = db.prepare('SELECT data FROM task_events WHERE id=?').get(id);
        const stored = row && JSON.parse(row.data);
        if (next !== undefined) {
          assert.equal(next.attempts, 0);
          assert.equal(next.cause, 'manual');
          assert.equal(next.state, 'pending');
          assert(!Object.hasOwn(next, 'nextAt'));
          assert(!Object.hasOwn(next, 'closedAt'));
          assert.deepEqual(next.values, { keep: 'old', replace: 'new', add: 'new' });
          assert.equal(Object.hasOwn(next, 'resumed'), resumed !== undefined);
          assert.deepEqual(next.resumed, resumed);
          assert.deepEqual(stored, next);
        }
        return [next === undefined ? 'none' : 'resumed', stored ? stored.state ?? 'nostate' : '-'];
      }
      default: throw new Error('bad case family ' + family);
    }
  } finally {
    db.close();
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
for (const [family, args] of cases) console.log(run(family, args).join('|'));
