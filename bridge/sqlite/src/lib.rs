//! Read-only SQLite boundary. No pointer registry, self-reference or lifetime extension.
use rusqlite::{types::ValueRef, CachedStatement, OpenFlags, ToSql};

pub type Connection = rusqlite::Connection;
pub type Statement<'db> = CachedStatement<'db>;
pub type Rows<'stmt> = rusqlite::Rows<'stmt>;
pub type Row<'a> = &'a rusqlite::Row<'a>;

pub fn open_read(path: &str) -> Option<Connection> {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()
}

pub fn close(db: Connection) -> bool {
    db.close().is_ok()
}

#[inline]
pub fn prepare<'a>(db: &'a Connection, sql: &str) -> Option<Statement<'a>> {
    db.prepare_cached(sql).ok().filter(|s| s.readonly())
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
        Some(ValueRef::Text(b)) if std::str::from_utf8(b).is_ok() => 3,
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
    value(row, i)?.as_str().ok()
}

pub fn blob_len(row: &Row, i: i64) -> i64 {
    value(row, i)
        .and_then(|v| v.as_blob().ok())
        .map_or(-1, |b| b.len() as i64)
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
