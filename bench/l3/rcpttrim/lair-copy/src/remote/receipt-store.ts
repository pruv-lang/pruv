/**
 * 접수 장부의 디스크 쪽(폰 약속 4.2, 설계 5.9). 원격 문 전용 SQLite 파일이고 앱 본체 DB(lair.sqlite)와 따로 둔다.
 * 기억하는 것은 요청 번호·내용 대조값·결과뿐이다. 본문 원문은 저장하지 않는다.
 * 모든 DB 오류는 밖으로 던지지 않고 log 로 알리며, 실패한 호출은 null/false 를 돌려준다.
 */
import { mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { DatabaseSync } from 'node:sqlite';

const DAY_MS = 86_400_000;
const MAX_ROWS = 10_000;
const MAX_BYTES = 16 * 1024 * 1024;

/** 이 크기를 넘는 결과 JSON 은 DB 에 남기지 않고 done 만 남긴다. */
export const RESULT_STORE_LIMIT = 1_048_576;

export interface StoredReceipt {
  hash: string;
  /** interrupted: 앞 프로세스가 실행 중에 끝나 실행 여부를 모른다. */
  state: 'processing' | 'done' | 'interrupted';
  result?: unknown;
}

export class ReceiptStore {
  private readonly db: DatabaseSync;
  private sinceAt = 0;

  private constructor(db: DatabaseSync, private readonly log: (line: string) => void) {
    this.db = db;
  }

  /** 열기에 실패하면 log 로 남기고 null 을 돌려준다(부르는 쪽은 메모리 장부만 쓴다). */
  static open(dataDir: string, log: (line: string) => void): ReceiptStore | null {
    try {
      const directory = join(dataDir, 'remote');
      mkdirSync(directory, { recursive: true, mode: 0o700 });
      const db = new DatabaseSync(join(directory, 'receipts.sqlite'));
      try {
        db.exec('PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA busy_timeout=3000;');
        db.exec('CREATE TABLE IF NOT EXISTS receipts (device_id TEXT NOT NULL, request_id TEXT NOT NULL, hash TEXT NOT NULL, state TEXT NOT NULL, result TEXT, at INTEGER NOT NULL, size INTEGER NOT NULL, PRIMARY KEY (device_id, request_id))');
        db.exec('CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL)');
        db.prepare("INSERT OR IGNORE INTO meta (key, value) VALUES ('since', ?)").run(String(Date.now()));
        // 앞 프로세스가 실행 중에 끝난 줄: 실행됐는지 모르므로 다시 실행하지 않는다.
        db.exec("UPDATE receipts SET state = 'interrupted' WHERE state = 'processing'");
        const store = new ReceiptStore(db, log);
        const row = db.prepare("SELECT value FROM meta WHERE key = 'since'").get() as { value: string } | undefined;
        store.sinceAt = row ? Number(row.value) : Date.now();
        return store;
      } catch (error) {
        try { db.close(); } catch { /* 이미 닫힘 */ }
        throw error;
      }
    } catch (error) {
      log(`접수 장부 파일을 열지 못해 메모리 장부만 써 · ${error instanceof Error ? error.message : String(error)}`);
      return null;
    }
  }

  private fail(what: string, error: unknown): void {
    this.log(`접수 장부 파일 ${what}에 실패했어 · ${error instanceof Error ? error.message : String(error)}`);
  }

  /** 기록이 없으면 null, 읽기 오류면 'error'(없음으로 오해해 다시 실행하지 않게 구분한다). */
  get(deviceId: string, requestId: string): StoredReceipt | null | 'error' {
    try {
      const row = this.db.prepare('SELECT hash, state, result FROM receipts WHERE device_id = ? AND request_id = ?').get(deviceId, requestId) as
        { hash: string; state: string; result: string | null } | undefined;
      if (!row) return null;
      const state = row.state === 'done' ? 'done' : row.state === 'processing' ? 'processing' : 'interrupted';
      if (state === 'done' && row.result !== null) {
        try { return { hash: row.hash, state, result: JSON.parse(row.result) as unknown }; }
        catch { return { hash: row.hash, state }; }
      }
      return { hash: row.hash, state };
    } catch (error) {
      this.fail('읽기', error);
      return 'error';
    }
  }

  begin(deviceId: string, requestId: string, hash: string, at: number): boolean {
    try {
      this.db.prepare("INSERT OR IGNORE INTO receipts (device_id, request_id, hash, state, result, at, size) VALUES (?, ?, ?, 'processing', NULL, ?, ?)")
        .run(deviceId, requestId, hash, at, Buffer.byteLength(requestId) + hash.length);
      return true;
    } catch (error) {
      this.fail('기록', error);
      return false;
    }
  }

  /** resultJson 이 null 이면 결과를 남기지 못한 done 이다. */
  finish(deviceId: string, requestId: string, resultJson: string | null, size: number): boolean {
    try {
      this.db.prepare("UPDATE receipts SET state = 'done', result = ?, size = ? WHERE device_id = ? AND request_id = ?")
        .run(resultJson, size, deviceId, requestId);
      return true;
    } catch (error) {
      this.fail('완료 기록', error);
      return false;
    }
  }

  /** 24시간이 지난 줄과 한도(1만 개·16MB)를 넘는 오래된 줄을 지운다. 실행 중인 줄은 지우지 않는다. */
  trim(deviceId: string, now: number): boolean {
    let inTransaction = false;
    try {
      // 행 삭제와 지운 경계(droppedBefore) 갱신은 한 트랜잭션이라 중간에 끝나도 경계가 남는다.
      this.db.exec('BEGIN IMMEDIATE');
      inTransaction = true;
      this.db.prepare("DELETE FROM receipts WHERE device_id = ? AND state != 'processing' AND at < ?").run(deviceId, now - DAY_MS);
      const total = this.db.prepare('SELECT COUNT(*) AS count, COALESCE(SUM(size), 0) AS bytes FROM receipts WHERE device_id = ?').get(deviceId) as { count: number; bytes: number };
      let count = total.count;
      let bytes = total.bytes;
      if (count > MAX_ROWS || bytes > MAX_BYTES) {
        const rows = this.db.prepare("SELECT request_id, at, size FROM receipts WHERE device_id = ? AND state != 'processing' ORDER BY at ASC").all(deviceId) as Array<{ request_id: string; at: number; size: number }>;
        let dropped = 0;
        for (const row of rows) {
          if (count <= MAX_ROWS && bytes <= MAX_BYTES) break;
          this.db.prepare('DELETE FROM receipts WHERE device_id = ? AND request_id = ?').run(deviceId, row.request_id);
          count -= 1;
          bytes -= row.size;
          if (now - row.at <= DAY_MS) dropped = Math.max(dropped, row.at);
        }
        if (dropped > 0) {
          const current = this.droppedBefore();
          if (dropped > current) this.db.prepare("INSERT OR REPLACE INTO meta (key, value) VALUES ('droppedBefore', ?)").run(String(dropped));
        }
      }
      this.db.exec('COMMIT');
      inTransaction = false;
      return true;
    } catch (error) {
      if (inTransaction) {
        try { this.db.exec('ROLLBACK'); } catch { /* 이미 끝난 트랜잭션 */ }
      }
      this.fail('정리', error);
      return false;
    }
  }

  /** 장부를 처음 만든 시각(ms). */
  since(): number { return this.sinceAt; }

  /** 한도 때문에 지운 기록 중 가장 늦은 at. 읽지 못하면 0. */
  droppedBefore(): number {
    try {
      const row = this.db.prepare("SELECT value FROM meta WHERE key = 'droppedBefore'").get() as { value: string } | undefined;
      const value = row ? Number(row.value) : 0;
      return Number.isFinite(value) ? value : 0;
    } catch (error) {
      this.fail('읽기', error);
      return 0;
    }
  }

  close(): void {
    try { this.db.close(); } catch (error) { this.fail('닫기', error); }
  }
}
