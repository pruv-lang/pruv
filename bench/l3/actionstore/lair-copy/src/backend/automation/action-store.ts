// 작업 스크립트 저장(docs/notes/automation-1c-action-2026-12-04.md D1·D3·D4·D6, 논쟁 2·3·6). 표는 store-automation.ts 의 AUTOMATION_SCHEMA(형식 65)에 있다.
import type { DatabaseSync } from 'node:sqlite';
import type { TaskActionSettings, TaskEvent } from '../../shared/task-actions';
import type { ActionStore } from './action-types';
import { insertTaskEvent, trimTaskEvents } from '../store-automation';

/** 사건의 저장 상태(data.state) */
const EVENT_STATE = "json_extract(data, '$.state')";
export function createActionStore(db: DatabaseSync): ActionStore {
  /** 던지면 아무것도 바뀌지 않는다. */
  const transaction = <T>(work: () => T): T => {
    db.exec('BEGIN IMMEDIATE;');
    try {
      const value = work();
      db.exec('COMMIT;');
      return value;
    } catch (error) {
      db.exec('ROLLBACK;');
      throw error;
    }
  };
  const readData = <T>(scheduleId: string): T | undefined => {
    const row = db.prepare(`SELECT data FROM task_actions WHERE schedule_id=?`).get(scheduleId) as { data: string } | undefined;
    return row ? JSON.parse(row.data) as T : undefined;
  };
  const writeData = (scheduleId: string, value: unknown): void => {
    if (value === null) db.prepare(`DELETE FROM task_actions WHERE schedule_id=?`).run(scheduleId);
    else db.prepare(`INSERT INTO task_actions (schedule_id, data) VALUES (?, ?) ON CONFLICT(schedule_id) DO UPDATE SET data=excluded.data`).run(scheduleId, JSON.stringify(value));
  };
  const eventOf = (row: unknown): TaskEvent | undefined => (row ? JSON.parse((row as { data: string }).data) as TaskEvent : undefined);
  const closeEvents = (scheduleId: string, states: readonly ('pending' | 'waiting')[], note: string): number => {
    if (!states.length) return 0;
    // 닫는 사건은 다음 재시도 시각을 지운다. 닫힌 줄이 늘었으면 보관량을 바로 정리한다.
    // 사람·멈춤으로 닫는 사건은 앞 시도의 결과(result)도 지운다. 결과 감시 따라잡기가 이 사건을 결과로 보고 하류를 깨우지 않게 한다(2-A 감사 7).
    const closed = Number(db.prepare(`UPDATE task_events SET data=json_remove(json_set(data, '$.state', 'closed', '$.note', ?, '$.closedAt', ?), '$.nextAt', '$.result')
      WHERE schedule_id=? AND ${EVENT_STATE} IN (${states.map(() => '?').join(',')})`).run(note, new Date().toISOString(), scheduleId, ...states).changes);
    if (closed) trimTaskEvents(db, scheduleId);
    return closed;
  };

  return {
    settings: scheduleId => readData<TaskActionSettings>(scheduleId),
    setSettings: (scheduleId, settings) => writeData(scheduleId, settings),
    removeAction(scheduleId) {
      transaction(() => {
        writeData(scheduleId, null);
        closeEvents(scheduleId, ['pending', 'waiting'], 'action-removed');
      });
    },

    lastEvent(scheduleId) {
      return eventOf(db.prepare('SELECT data FROM task_events WHERE schedule_id=? ORDER BY rowid DESC LIMIT 1').get(scheduleId));
    },
    openEvent(scheduleId) {
      return eventOf(db.prepare(`SELECT data FROM task_events WHERE schedule_id=? AND ${EVENT_STATE} IN ('pending','waiting') ORDER BY rowid ASC LIMIT 1`).get(scheduleId));
    },
    insertEvent(event) {
      return transaction(() => {
        if (db.prepare(`SELECT 1 FROM task_events WHERE schedule_id=? AND ${EVENT_STATE} IN ('pending','waiting')`).get(event.scheduleId)) return false;
        insertTaskEvent(db, event);
        return true;
      });
    },
    updateEvent(event) {
      transaction(() => {
        db.prepare('UPDATE task_events SET data=? WHERE id=?').run(JSON.stringify(event), event.id);
        // 끝나는 전이 때 완료 보관량을 정리한다(새 사건이 오지 않아도 20줄을 넘겨 남지 않게).
        if (event.state === 'closed') trimTaskEvents(db, event.scheduleId);
      });
    },
    closeEvents: (scheduleId, states, note) => transaction(() => closeEvents(scheduleId, states, note)),
    voidJudges(scheduleId) {
      db.prepare(`UPDATE task_events SET data=json_set(data, '$.judgeVoid', json('true')) WHERE schedule_id=? AND ${EVENT_STATE}='closed' AND json_extract(data, '$.result')='judge'`).run(scheduleId);
    },

    aiAccept(scheduleId, eventId, day) {
      return transaction(() => {
        // 사건마다 한 번: 표지를 처음 넣었을 때만 센다(재기동 뒤 대조가 다시 와도 두 번 세지 않는다).
        const fresh = Number(db.prepare("INSERT INTO task_ai_accepts (event_id, schedule_id) VALUES (?, ?) ON CONFLICT(event_id) DO NOTHING")
          .run(eventId, scheduleId).changes) > 0;
        if (!fresh) return false;
        // 지난 날 줄은 쓸모가 없어 지운다. 접수일이 지난 날이면(재기동 뒤 대조) 그날 줄만 남는다.
        db.prepare('DELETE FROM task_ai_calls WHERE schedule_id=? AND day<?').run(scheduleId, day);
        db.prepare('INSERT INTO task_ai_calls (schedule_id, day, count) VALUES (?, ?, 1) ON CONFLICT(schedule_id, day) DO UPDATE SET count=count+1').run(scheduleId, day);
        return true;
      });
    },
    aiAccepted(eventId) {
      return db.prepare('SELECT 1 FROM task_ai_accepts WHERE event_id=?').get(eventId) !== undefined;
    },
    aiUsed(scheduleId, day) {
      const row = db.prepare('SELECT count FROM task_ai_calls WHERE schedule_id=? AND day=?').get(scheduleId, day) as { count: number } | undefined;
      return row ? Number(row.count) : 0;
    },

    removeSchedule(scheduleId) {
      transaction(() => {
        for (const table of ['task_actions', 'task_events', 'task_ai_accepts', 'task_ai_calls', 'task_claims']) db.prepare(`DELETE FROM ${table} WHERE schedule_id=?`).run(scheduleId);
      });
    },

    claim(key, scheduleId, action) {
      const fresh = Number(db.prepare("INSERT INTO task_claims (key, schedule_id, action, state, at) VALUES (?, ?, ?, 'pending', ?) ON CONFLICT(key) DO NOTHING")
        .run(key, scheduleId, action, new Date().toISOString()).changes) > 0;
      if (fresh) return { fresh, state: 'pending' };
      const row = db.prepare('SELECT state FROM task_claims WHERE key=?').get(key) as { state: string } | undefined;
      const saved = String(row?.state ?? '');
      const state = saved === 'done' || saved === 'failed' || saved === 'unknown' ? saved : 'pending' as const;
      return { fresh, state };
    },
    settleClaim(key, state) {
      db.prepare('UPDATE task_claims SET state=? WHERE key=?').run(state, key);
    },
    releaseClaim(key) {
      db.prepare('DELETE FROM task_claims WHERE key=?').run(key);
    },

    answer(scheduleId, eventId, values, resumed) {
      return transaction(() => {
        const event = eventOf(db.prepare('SELECT data FROM task_events WHERE id=? AND schedule_id=?').get(eventId, scheduleId));
        if (event?.state !== 'waiting') return undefined;
        const { nextAt: _n, closedAt: _c, ...rest } = event;
        const next: TaskEvent = { ...rest, state: 'pending', attempts: 0, cause: 'manual', values: { ...(event.values ?? {}), ...values }, ...(resumed ? { resumed } : {}) };
        db.prepare('UPDATE task_events SET data=? WHERE id=?').run(JSON.stringify(next), eventId);
        return next;
      });
    },
  };
}
