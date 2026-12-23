//! SQLite boundary. No pointer registry, self-reference or lifetime extension.
//! Reads go through `open_read`/`prepare`. Writes need `open_write`/`prepare_write`;
//! the calling .pruv decides transactions, options and retry. Failures return the
//! SQLite extended result code (positive) and never panic.
use rusqlite::{config::DbConfig, ffi, types::ValueRef, CachedStatement, OpenFlags, ToSql};

pub type Connection = rusqlite::Connection;
pub type Statement<'db> = CachedStatement<'db>;
pub type Rows<'stmt> = rusqlite::Rows<'stmt>;
pub type Row<'a> = &'a rusqlite::Row<'a>;

pub fn open_read(path: &str) -> Option<Connection> {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()
}

// Read-write without create: a missing database file is not made here.
pub fn open_write(path: &str) -> Option<Connection> {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX).ok()
}

fn code(e: rusqlite::Error) -> i64 {
    match e {
        rusqlite::Error::SqliteFailure(f, _) => i64::from(f.extended_code),
        _ => 1,
    }
}

// Read-write, creating a missing database file (first start of an app data folder).
pub fn open_create(path: &str) -> Option<Connection> {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE | OpenFlags::SQLITE_OPEN_NO_MUTEX).ok()
}

// Prepared statements kept per connection by `prepare`/`prepare_write` (rusqlite keeps 16 by default).
pub fn statement_cache(db: &Connection, capacity: i64) -> bool {
    usize::try_from(capacity).is_ok_and(|n| {
        db.set_prepared_statement_cache_capacity(n);
        true
    })
}

// Rows changed by the last finished INSERT/UPDATE/DELETE on this connection.
pub fn changes(db: &Connection) -> i64 {
    db.changes() as i64
}

pub fn last_insert_rowid(db: &Connection) -> i64 {
    db.last_insert_rowid()
}

// A handle another thread may use to stop the running statement (sqlite3_interrupt).
pub type Interrupt = rusqlite::InterruptHandle;
pub fn interrupt_handle(db: &Connection) -> Interrupt {
    db.get_interrupt_handle()
}
pub fn interrupt(h: &Interrupt) {
    h.interrupt();
}

// Online backup (sqlite3_backup) of the database at `src` into `dest`, which is created or replaced.
// rusqlite steps `pages` pages at a time until done. 0 on success, else the SQLite code.
pub fn backup_file(src: &str, dest: &str, pages: i64) -> i64 {
    let Ok(step) = std::ffi::c_int::try_from(pages) else { return 21 };
    let from = match Connection::open_with_flags(src, OpenFlags::SQLITE_OPEN_READ_ONLY) {
        Ok(c) => c,
        Err(e) => return code(e),
    };
    let mut to = match Connection::open(dest) {
        Ok(c) => c,
        Err(e) => return code(e),
    };
    let ran = rusqlite::backup::Backup::new(&from, &mut to)
        .and_then(|b| b.run_to_completion(step, std::time::Duration::ZERO, None));
    if let Err(e) = ran {
        return code(e);
    }
    match to.close() {
        Ok(()) => 0,
        Err((_, e)) => code(e),
    }
}

// sqlite3_errstr: the fixed English text for an error code (e.g. 26 "file is not a database").
pub fn error_text(code: i64) -> String {
    let Ok(code) = i32::try_from(code) else { return String::new() };
    // SAFETY: sqlite3_errstr returns a static NUL-terminated string for any code.
    unsafe { std::ffi::CStr::from_ptr(ffi::sqlite3_errstr(code)) }.to_string_lossy().into_owned()
}

// sqlite3_errmsg: the detailed text of this connection's last error (e.g. "no such table: x").
pub fn error_message(db: &Connection) -> String {
    // SAFETY: the handle is valid while `db` is borrowed; errmsg's text is copied before returning.
    unsafe { std::ffi::CStr::from_ptr(ffi::sqlite3_errmsg(db.handle())) }.to_string_lossy().into_owned()
}

// 0 or the error code. Runs every statement in `sql`; rows are discarded.
pub fn exec(db: &Connection, sql: &str) -> i64 {
    db.execute_batch(sql).map_or_else(code, |_| 0)
}

pub fn busy_timeout(db: &Connection, ms: i64) -> bool {
    u64::try_from(ms).is_ok_and(|ms| db.busy_timeout(std::time::Duration::from_millis(ms)).is_ok())
}

// SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE.
pub fn no_checkpoint_on_close(db: &Connection, on: bool) -> bool {
    db.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, on).is_ok_and(|v| v == on)
}

// SQLITE_FCNTL_PERSIST_WAL on the main database.
pub fn persist_wal(db: &Connection, on: bool) -> bool {
    let mut v: std::os::raw::c_int = i32::from(on);
    // SAFETY: the handle is live for `db`; the op reads and writes one int.
    let rc = unsafe { ffi::sqlite3_file_control(db.handle(), c"main".as_ptr(), ffi::SQLITE_FCNTL_PERSIST_WAL, (&raw mut v).cast()) };
    rc == ffi::SQLITE_OK && (v != 0) == on
}

pub fn in_transaction(db: &Connection) -> bool {
    !db.is_autocommit()
}

pub fn close(db: Connection) -> bool {
    db.close().is_ok()
}

#[inline]
pub fn prepare<'a>(db: &'a Connection, sql: &str) -> Option<Statement<'a>> {
    db.prepare_cached(sql).ok().filter(|s| s.readonly())
}

#[inline]
pub fn prepare_write<'a>(db: &'a Connection, sql: &str) -> Option<Statement<'a>> {
    db.prepare_cached(sql).ok()
}

// Changed rows, or the negated error code. Bindings stay until rebound.
pub fn execute(q: &mut Statement) -> i64 {
    q.raw_execute().map_or_else(|e| -code(e), |n| n as i64)
}

pub fn prepared(stmt: &Statement) -> bool {
    stmt.readonly()
}

fn bind(q: &mut Statement, i: i64, v: impl ToSql) -> bool {
    i > 0 && q.raw_bind_parameter(i as usize, v).is_ok()
}

pub fn bind_text(q: &mut Statement, i: i64, v: &str) -> bool {
    bind(q, i, v)
}
// TEXT from bytes the caller already knows to be UTF-8, such as a buffer it fills and reuses.
pub fn bind_text_bytes(q: &mut Statement, i: i64, v: &[u8]) -> bool {
    bind(q, i, rusqlite::types::ToSqlOutput::Borrowed(ValueRef::Text(v)))
}
pub fn bind_int(q: &mut Statement, i: i64, v: i64) -> bool {
    bind(q, i, v)
}
pub fn bind_real(q: &mut Statement, i: i64, v: f64) -> bool {
    bind(q, i, v)
}
pub fn bind_blob(q: &mut Statement, i: i64, v: &[u8]) -> bool {
    bind(q, i, v)
}
pub fn bind_null(q: &mut Statement, i: i64) -> bool {
    bind(q, i, rusqlite::types::Null)
}

#[inline]
pub fn query<'a>(stmt: &'a mut Statement<'_>) -> Rows<'a> {
    stmt.raw_query()
}

// Required row: either a read error or an early end fails the request.
#[inline]
pub fn step<'a>(rows: &'a mut Rows<'_>) -> Option<Row<'a>> {
    rows.next().ok()?
}

// Open-ended read: `None` with `err == 0` is the clean end, `None` with `err != 0` a read error.
#[inline]
pub fn next<'a>(rows: &'a mut Rows<'_>, err: &mut i64) -> Option<Row<'a>> {
    match rows.next() {
        Ok(row) => {
            *err = 0;
            row
        }
        Err(e) => {
            *err = code(e);
            None
        }
    }
}

// End check: an error or an unexpected extra row fails the request.
#[inline]
pub fn at_end(rows: &mut Rows) -> bool {
    matches!(rows.next(), Ok(None))
}

#[inline]
pub fn release_row(_: Row) {}

#[inline]
fn value<'a>(row: &'a Row, i: i64) -> Option<ValueRef<'a>> {
    row.get_ref(usize::try_from(i).ok()?).ok()
}

// -1 for an invalid index, cursor state or invalid UTF-8. Check before reading.
pub fn kind(row: &Row, i: i64) -> i64 {
    match value(row, i) {
        Some(ValueRef::Null) => 0,
        Some(ValueRef::Integer(_)) => 1,
        Some(ValueRef::Real(_)) => 2,
        Some(ValueRef::Text(b)) if simdutf8::basic::from_utf8(b).is_ok() => 3,
        Some(ValueRef::Blob(_)) => 4,
        _ => -1,
    }
}

#[inline]
pub fn integer(row: &Row, i: i64) -> Option<i64> {
    row.get(usize::try_from(i).ok()?).ok()
}

pub fn real(row: &Row, i: i64) -> f64 {
    value(row, i)
        .and_then(|v| v.as_f64().ok())
        .unwrap_or_default()
}

#[inline]
pub fn text<'a>(row: &'a Row, i: i64) -> Option<&'a str> {
    match value(row, i)? {
        ValueRef::Text(b) => simdutf8::basic::from_utf8(b).ok(),
        _ => None,
    }
}

/// The stored TEXT bytes without the UTF-8 check of `text`, for a caller that validates what it parses
/// in its own single pass.
#[inline]
pub fn text_bytes<'a>(row: &'a Row, i: i64) -> Option<&'a [u8]> {
    match value(row, i)? {
        ValueRef::Text(b) => Some(b),
        _ => None,
    }
}

pub fn blob_len(row: &Row, i: i64) -> i64 {
    value(row, i)
        .and_then(|v| v.as_blob().ok())
        .map_or(-1, |b| b.len() as i64)
}

#[inline]
pub fn blob<'a>(row: &'a Row, i: i64) -> Option<&'a [u8]> {
    value(row, i)?.as_blob().ok()
}

pub fn blob_byte(row: &Row, i: i64, index: i64) -> i64 {
    value(row, i)
        .and_then(|v| v.as_blob().ok())
        .and_then(|b| b.get(usize::try_from(index).ok()?))
        .map_or(-1, |b| i64::from(*b))
}

#[inline]
pub fn finish(_: Rows) {}
#[inline]
pub fn finalize(_: Statement) {}
