"""Compile both interfaces and compare with hand Rust and an independent JSON oracle."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import sqlite3
import statistics
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
COMPILER = Path(sys.argv[1]).resolve()


def compact(obj):
    return json.dumps(obj, ensure_ascii=False, separators=(",", ":"))


def fixture(path, count):
    turns, details, records, items = [], [], [], []
    total = 0
    for i in range(count):
        key = f'turn-{i}한글"\\\n\t\x00\x1f'
        body = {"prompt": "test " + str(i), "reply": "value" * 12}
        detail = {"delivery": {"text": "777" if i % 3 == 0 else "sample"}}
        records.append({"id": key, "body": body, "detail": detail})
        if "777" in detail["delivery"]["text"]:
            total += 1
            if total <= 60:
                items.append({"turnId": key, "where": ["delivery"]})
        turns.append(("sid", i, key, compact(body)))
        details.append(("sid", i, key, compact(detail)))
    db = sqlite3.connect(path)
    for table, data in (("turns", turns), ("turn_details", details)):
        db.execute(f"CREATE TABLE {table}(session_id TEXT,position INTEGER,id TEXT,record TEXT,PRIMARY KEY(session_id,position))")
        db.executemany(f"INSERT INTO {table} VALUES(?,?,?,?)", data)
    db.execute("INSERT INTO turn_details VALUES('bad-id', 0, CAST(x'ff' AS TEXT), '{}')")
    db.execute("INSERT INTO turn_details VALUES('null-body', 0, 'id', NULL)")
    db.execute("INSERT INTO turn_details VALUES('bad-index', 'x', 'id', '{}')")
    db.commit()
    db.close()
    result = {"items": items, "total": total, "offset": 0}
    if total > 60:
        result["nextOffset"] = 60
    for suffix, obj in ((".detail", {"session": {"turns": records}}), (".search", result)):
        path.with_suffix(suffix).write_bytes(compact(obj).encode())


def emit(source, dest, kind="napi", extra=()):
    return subprocess.run([COMPILER, source, "--emit", kind, "--rust-extern", "pruv_sqlite=adapter",
                           "-o", dest, *extra], capture_output=True, text=True)


def check(work):
    src = HERE / "request.pruv"
    for kind, dest in (("rs", "generated.rs"), ("napi", "lib.rs")):
        r = emit(src, work / dest, kind, ("--foreign-checks", "off") if kind == "rs" else ())
        assert r.returncode == 0, r
    generated = (work / "generated.rs").read_text(encoding="utf-8")
    assert "s.push_str(" in generated and "mem::take(s)" not in generated
    assert "for (k, &byte) in bytes.iter().enumerate()" in generated
    assert "for i in 0i64..count" in generated
    assert "let Some(mut q)" in generated and "let Some(mut row)" in generated
    assert "Option<&'a str>" in generated and "Option<::std::vec::Vec<u8>>" in generated
    assert all(f"let Some({name})" in generated for name in ("pos", "id", "body", "extra"))
    assert 'if pruv_b >= 128 { pruv_g6_repr("char"); } pruv_b as char' in generated
    assert '::std::write!(out, "{}", hits)' in generated and "pruv_g6_string_push_int(" not in generated
    reject(work)
    shutil.copy(HERE / "hand.rs", work)
    shutil.copy(ROOT / "bridge/node/build.rs", work)
    (work / "Cargo.toml").write_text(f'''[package]
name = "iod"
version = "0.1.0"
edition = "2021"
[lib]
crate-type = ["cdylib"]
path = "lib.rs"
[[bin]]
name = "kernel"
path = "kernel.rs"
[dependencies]
pruv_sqlite = {{ path = "{(ROOT / 'bridge/sqlite').as_posix()}" }}
rusqlite = {{ version = "=0.40.0", features = ["bundled"] }}
napi = {{ version = "=3.17.0", default-features = false, features = ["napi8"] }}
napi-derive = "=3.8.0"
[build-dependencies]
napi-build = "=2.7.0"
[profile.release]
codegen-units = 1
''', encoding="utf-8")
    shutil.copy(HERE / "kernel.rs", work)
    target = Path(os.environ.get("IOD_TARGET", work / "target")).resolve()
    subprocess.run(["cargo", "build", "--release", "-j4", "--target-dir", target], cwd=work, check=True)
    release = target / "release"
    lib = {"win32": "iod.dll", "darwin": "libiod.dylib"}.get(sys.platform, "libiod.so")
    addon = work / "iod.node"
    shutil.copy(release / lib, addon)
    db = work / "fixture"
    n = 10000 if "--bench" in sys.argv else 211
    fixture(db, n)
    subprocess.run(["node", HERE / "check.cjs", addon, db, str(n)], check=True, timeout=60)
    kernel = release / ("kernel.exe" if os.name == "nt" else "kernel")
    for mode in ("detail", "search"):
        want = hashlib.sha256(db.with_suffix("." + mode).read_bytes()).hexdigest()
        samples = {"hand": [], "pruv": []}
        for i in range(12 if "--bench" in sys.argv else 1):
            for impl in (reversed(samples) if i % 2 else samples):
                cmd = [kernel, db, str(n), mode, impl]
                if "--bench" in sys.argv:
                    cmd = ["/usr/bin/time", "-l", *cmd, "--bench"]
                p = subprocess.run(cmd, capture_output=True, check=True)
                assert hashlib.sha256(p.stdout).hexdigest() == want
                if "--bench" not in sys.argv:
                    continue
                lines = p.stderr.decode().splitlines()
                rss = next(int(row.split()[0]) for row in lines if "maximum resident set size" in row)
                samples[impl].append((int(lines[0]), rss))
        if "--bench" in sys.argv:
            print(mode, samples, flush=True)
            for k, label in enumerate(("ns", "RSS")):
                hand, pruv = [statistics.median(x[k] for x in series) for series in samples.values()]
                print(label, hand, pruv, pruv / hand)


def reject(work):
    prefix = (HERE / "request.pruv").read_text(encoding="utf-8").split("fn push_escaped")[0]
    prefix += 'trusted rust fn connected(db: Connection) -> bool ensures true = "::pruv_sqlite::connected";\n'
    prefix += 'trusted rust fn make_db() -> Connection ! fs ensures true = "::pruv_sqlite::make_db";\n'
    db = "let Some(db) = open_read(path) else { return false; }; "
    close = "return close(move db);"
    finish = "finish(move rows); finalize(move q); " + close
    release = "release_row(move row); " + finish
    stmt = db + 'let Some(q) = prepare(db, "SELECT 1") else { ' + close + ' }; '
    rows = stmt + "let mut rows: Rows = query(inout q); "
    row = rows + "let Some(row) = step(inout rows) else { " + finish + " }; "
    cases = [
        (db + "return true;", "foreign_unconsumed"),
        ('if let Some(x) = open_read(path) { return close(move x); } return false;', "borrow_escape"),
        (db + "let flag: bool = db.connected; " + close, "unknown_field"),
        (db + "assert connected(db); " + close, "foreign_contract"),
        (row + "let a: i64 = kind(row, 1); let b: i64 = kind(row, 1); assert a == b; " + release, "assert"),
        (db + 'if let Some(x) = prepare(db, "") { finalize(move x); } ' + close, "borrow_escape"),
        (stmt + 'q = move q; finalize(move q); ' + close, "foreign_move"),
        (stmt + close, "foreign_unconsumed"),
        (row + finish, "foreign_unconsumed"),
        (stmt + "let copy: Statement = move q; finalize(move copy); " + close, "borrow_escape"),
        (db + 'let q: Option<Statement> = prepare(db, ""); ' + close, "type_argument"),
        (db + "let x: bool = db == db; " + close, "eq_type"),
        (db + "let x: Option<Connection> = Some(move db); return true;", "type_argument"),
        (db + "let c: bool = connected(make_db()); " + close, "foreign_unconsumed"),
        (db + "let v: Vec<Connection> = vec_new::<Connection>(); " + close, "type_argument"),
        (row + "let Some(t) = text(row, 0) else { " + release + " }; release_row(move row); let n: i64 = len(t); " + finish, "borrow_conflict"),
        (db + "let c: bool = close(move db); " + close, "foreign_move"),
        (db + "let other: Connection = db; " + close, "foreign_move"),
        ("let db: Connection = Connection {}; " + close, "foreign_owned_type"),
        (stmt + "let c: bool = close(move db); finalize(move q); return c;", "borrow_conflict"),
        (rows + "let c: bool = prepared(q); " + finish, "borrow_conflict"),
        (row + "let done: bool = at_end(inout rows); " + release, "borrow_conflict"),
        (rows + "let alias: Rows = move rows; finish(move alias); finalize(move q); " + close, "borrow_escape"),
        (rows + "if len(path) > 1 { return true; } " + finish, "foreign_unconsumed"),
        (row + "let s: i64 = kind(row, 0); assert s == 1; " + release, "assert"),
    ]
    bad = work / "bad.pruv"
    for body, expected in cases:
        bad.write_text(prefix + "pub fn check(path: str) -> bool ! fs, alloc { " + body + " }", encoding="utf-8")
        r = emit(bad, work / "bad.rs")
        assert r.returncode != 0 and json.loads(r.stdout or r.stderr)["code"] == expected, (body, r)

    for decl, expected in [
        ('trusted rust fn alone() -> Statement ensures true = "::pruv_sqlite::alone";', "borrow_escape"),
        ('trusted rust fn pop(take q: Statement) -> Connection ensures true = "::pruv_sqlite::pop"; '
         'pub fn escaped(path: str) -> bool ! fs, alloc { ' + stmt
         + 'let a: Connection = pop(move q); let b: bool = close(move a); ' + close + ' }', "borrow_escape"),
        ("pub fn second(z: bool, db: Connection) -> bool { return connected(db); }", "entry_signature"),
        ("pub fn hidden(q: Statement) -> bool { return prepared(q); }", "entry_signature"),
        ("pub fn mutable(inout db: Connection) -> bool ! fs { return connected(db); }", "entry_signature"),
        ("pub fn echo(take db: Connection) -> Connection ! fs { return move db; }", "entry_signature"),
        ("struct Bad { db: Connection }", "field_type"),
        ("enum Bad { Value(db: Connection) }", "field_type"),
        ("fn escape(db: Connection) -> Statement ! fs { return prepare(db, \"\"); }", "borrow_escape"),
        ("fn consume(db: Connection) -> bool ! fs { return close(move db); }", "foreign_move"),
        ("pub fn effect(path: str) -> bool { " + db + close + " }", "missing_effect"),
    ]:
        public = prefix.replace("trusted rust type Statement", "pub trusted rust type Statement")
        bad.write_text(public + decl + "\npub fn root() -> bool { return true; }", encoding="utf-8")
        r = emit(bad, work / "bad.rs")
        assert r.returncode != 0 and json.loads(r.stdout or r.stderr)["code"] == expected, (decl, r)
    for decl in [
        "pub fn is_open(db: Connection) -> bool { return connected(db); }",
        "pub fn alloc_only(db: Connection) -> bool ! alloc { return connected(db); }",
        'trusted rust fn local_db() -> Connection ensures true = "::pruv_sqlite::local_db"; '
        'pub fn new_local() -> Connection { return local_db(); }',
    ]:
        bad.write_text(prefix + decl, encoding="utf-8")
        ordinary = emit(bad, work / "plain.rs", "rs")
        assert ordinary.returncode == 0, (decl, ordinary)
        r = emit(bad, work / "bad.rs")
        assert r.returncode != 0 and json.loads(r.stdout or r.stderr)["code"] == "entry_signature", (decl, r)
    llvm = emit(HERE / "request.pruv", work / "unsupported.ll", "ll", ("--backend", "llvm"))
    assert llvm.returncode != 0 and json.loads(llvm.stdout or llvm.stderr)["code"] == "unsupported_type", llvm


if __name__ == "__main__":
    if "--bench" in sys.argv and sys.platform != "darwin":
        sys.exit("--bench requires macOS /usr/bin/time -l")
    with tempfile.TemporaryDirectory(prefix="IOD_") as tmp:
        check(Path(tmp))
