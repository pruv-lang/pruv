// LMAP-EW hand Rust: Lair 5ee126a9 src/backend/save-commit.ts (decision half), written as a Rust programmer would:
// i64 codes for the `SAVE_*` strings and the `err.code` strings, decimal text for the bigint stat fields, one entry per
// file-system step the host performs (README "Entries"). Same pub fns in the same order as root.pruv.

// save codes (0 ok; 1..8 the SAVE_SETTLED_CODES; 9 a raw OS error passed through unchanged)
const OK: i64 = 0;
const CONFLICT: i64 = 1;
const CHANGED: i64 = 2;
const NOT_FILE: i64 = 3;
const BUSY: i64 = 4;
const UNCONFIRMED: i64 = 5;
const SAME_SOURCE: i64 = 6;
const VERIFY_FAILED: i64 = 7;
const REFUSED: i64 = 8;
const RAW: i64 = 9;
// save target codes (parseSaveTarget); a refusal is CHANGED
const TARGET_CREATE: i64 = 0;
const TARGET_REPLACE: i64 = 10;
// target mode field codes (0 absent / other)
const MODE_CREATE: i64 = 1;
const MODE_REPLACE: i64 = 2;
// errno codes (POSIX numbers from the portable `code` string; 0 no error, -1 any other)
const EPERM: i64 = 1;
const ENOENT: i64 = 2;
const EACCES: i64 = 13;
const EBUSY: i64 = 16;
const EEXIST: i64 = 17;
const ENOTDIR: i64 = 20;
// refusedBeforeWrite kinds
const RETHROW: i64 = 0;
const WIRE_REFUSED: i64 = 1;
const SOURCE_FAILED: i64 = 2;
// the DECIMAL regex bound
const DECIMAL_MAX: usize = 40;

// SAVE_SETTLED_CODES.has(code) (l25)
pub fn settled(code: i64) -> bool {
    code >= CONFLICT && code <= REFUSED
}

// refusedBeforeWrite (l28): 0 rethrow as is, 1 refused with the wire text kept, 2 refused with sourceFailed(detail)
pub fn refused_before_write(code: i64, is_wire: i64) -> i64 {
    if settled(code) {
        return RETHROW;
    }
    if is_wire != 0 {
        return WIRE_REFUSED;
    }
    SOURCE_FAILED
}

// mapped (l44): EPERM / EACCES / EBUSY -> busy, any other error passes through; 0 no error
pub fn errno_code(errno: i64) -> i64 {
    if errno == 0 {
        return OK;
    }
    if errno == EPERM || errno == EACCES || errno == EBUSY {
        return BUSY;
    }
    RAW
}

// DECIMAL.test (l57): 1..40 ASCII digits
pub fn decimal_ok(text: &str) -> bool {
    let b = text.as_bytes();
    if b.is_empty() || b.len() > DECIMAL_MAX {
        return false;
    }
    let mut k: usize = 0;
    while k < b.len() {
        let c = b[k];
        if c < b'0' || c > b'9' {
            return false;
        }
        k += 1;
    }
    true
}

// `String(bigint) === text` (l77, l81): length, then bytes; a leading zero is a mismatch as in the TS
pub fn decimal_eq(a: &str, b: &str) -> bool {
    let x = a.as_bytes();
    let y = b.as_bytes();
    if x.len() != y.len() {
        return false;
    }
    let mut k: usize = 0;
    while k < x.len() {
        if x[k] != y[k] {
            return false;
        }
        k += 1;
    }
    true
}

// sameFile (l49)
pub fn same_file(a_dev: &str, a_ino: &str, b_dev: &str, b_ino: &str) -> bool {
    decimal_eq(a_dev, b_dev) && decimal_eq(a_ino, b_ino)
}

// parseSaveTarget (l61) over host-read fields: 0 create, 10 replace, 2 refused (target-changed)
#[allow(clippy::too_many_arguments)]
pub fn target_code(nullish: i64, mode: i64, expected_object: i64, dev_is_text: i64, dev: &str, ino_is_text: i64, ino: &str,
                   size_is_text: i64, size: &str, mtime_is_text: i64, mtime: &str, ctime_is_text: i64, ctime: &str) -> i64 {
    if nullish != 0 {
        return TARGET_CREATE;
    }
    if mode == MODE_CREATE {
        return TARGET_CREATE;
    }
    if mode == MODE_REPLACE && expected_object != 0
        && dev_is_text != 0 && decimal_ok(dev) && ino_is_text != 0 && decimal_ok(ino) && size_is_text != 0 && decimal_ok(size)
        && mtime_is_text != 0 && decimal_ok(mtime) && ctime_is_text != 0 && decimal_ok(ctime) {
        return TARGET_REPLACE;
    }
    CHANGED
}

// assertNotSource (l80): the replace target is the opened source itself
pub fn source_code(target: i64, exp_dev: &str, exp_ino: &str, src_dev: &str, src_ino: &str) -> i64 {
    if target == TARGET_REPLACE && decimal_eq(exp_dev, src_dev) && decimal_eq(exp_ino, src_ino) {
        return SAME_SOURCE;
    }
    OK
}

// matches (l77), EXPECTED_KEYS order
#[allow(clippy::too_many_arguments)]
fn matches(dev: &str, ino: &str, size: &str, mtime: &str, ctime: &str,
           e_dev: &str, e_ino: &str, e_size: &str, e_mtime: &str, e_ctime: &str) -> bool {
    decimal_eq(dev, e_dev) && decimal_eq(ino, e_ino) && decimal_eq(size, e_size) && decimal_eq(mtime, e_mtime)
        && decimal_eq(ctime, e_ctime)
}

// verifyReplace (l93) up to the probe: 0 means the host opens the write probe next (probe_code)
#[allow(clippy::too_many_arguments)]
pub fn replace_code(errno: i64, is_link: i64, is_file: i64, dev: &str, ino: &str, size: &str, mtime: &str, ctime: &str,
                    e_dev: &str, e_ino: &str, e_size: &str, e_mtime: &str, e_ctime: &str) -> i64 {
    if errno == ENOENT {
        return CHANGED;
    }
    if errno != 0 {
        return errno_code(errno);
    }
    if is_link != 0 || is_file == 0 {
        return NOT_FILE;
    }
    if !matches(dev, ino, size, mtime, ctime, e_dev, e_ino, e_size, e_mtime, e_ctime) {
        return CHANGED;
    }
    OK
}

// the verifyReplace write-open probe (l98): any failure is busy
pub fn probe_code(opened: i64) -> i64 {
    if opened == 0 {
        return BUSY;
    }
    OK
}

// checkedFolder (l86) lstat part, with the openPending catch (l118) when `opening`; 0 means the host asks isPlainPath
pub fn folder_code(errno: i64, is_dir: i64, is_link: i64, opening: i64) -> i64 {
    if errno != 0 {
        if opening != 0 && (errno == ENOENT || errno == ENOTDIR) {
            return REFUSED;
        }
        return RAW;
    }
    if is_dir == 0 || is_link != 0 {
        return VERIFY_FAILED;
    }
    OK
}

// the isPlainPath answer (l88, l156)
pub fn plain_code(plain: i64) -> i64 {
    if plain == 0 {
        return VERIFY_FAILED;
    }
    OK
}

// openPending create check (l120): the name exists -> conflict, ENOENT -> go on, any other error passes through
pub fn create_code(errno: i64) -> i64 {
    if errno == 0 {
        return CONFLICT;
    }
    if errno == ENOENT {
        return OK;
    }
    RAW
}

// openPending temp stat (l127)
pub fn temp_stat_code(is_file: i64) -> i64 {
    if is_file == 0 {
        return VERIFY_FAILED;
    }
    OK
}

// commitPending after sync (l145): the handle still names our temp file with `size` bytes
#[allow(clippy::too_many_arguments)]
pub fn written_code(is_file: i64, dev: &str, ino: &str, id_dev: &str, id_ino: &str, size: &str, want: &str) -> i64 {
    if is_file == 0 || !same_file(dev, ino, id_dev, id_ino) || !decimal_eq(size, want) {
        return VERIFY_FAILED;
    }
    OK
}

// commitPending left temp check (l155) before the isPlainPath / folder probes; an lstat error passes through
#[allow(clippy::too_many_arguments)]
pub fn left_code(errno: i64, is_file: i64, is_link: i64, dev: &str, ino: &str, id_dev: &str, id_ino: &str, size: &str,
                 written_size: &str) -> i64 {
    if errno != 0 {
        return RAW;
    }
    if is_file == 0 || is_link != 0 || !same_file(dev, ino, id_dev, id_ino) || !decimal_eq(size, written_size) {
        return VERIFY_FAILED;
    }
    OK
}

// commitPending folder identity (l156)
pub fn parent_code(dev: &str, ino: &str, p_dev: &str, p_ino: &str) -> i64 {
    if !same_file(dev, ino, p_dev, p_ino) {
        return VERIFY_FAILED;
    }
    OK
}

// commitPending create link (l159): EEXIST -> conflict, else mapped
pub fn link_code(errno: i64) -> i64 {
    if errno == EEXIST {
        return CONFLICT;
    }
    errno_code(errno)
}

// commitPending saved check (l168-169): any failure after the commit is unconfirmed
#[allow(clippy::too_many_arguments)]
pub fn saved_code(errno: i64, is_file: i64, is_link: i64, dev: &str, ino: &str, id_dev: &str, id_ino: &str, size: &str,
                  want: &str) -> i64 {
    if errno != 0 || is_file == 0 || is_link != 0 || !same_file(dev, ino, id_dev, id_ino) || !decimal_eq(size, want) {
        return UNCONFIRMED;
    }
    OK
}

// commitPending temp unlink / folder sync (l170-171): any failure is unconfirmed
pub fn after_code(errno: i64) -> i64 {
    if errno != 0 {
        return UNCONFIRMED;
    }
    OK
}

// abandonPending (l179-180): unlink only our own temp file (the host returns before the lstat once renamed)
pub fn abandon_unlink(errno: i64, is_file: i64, dev: &str, ino: &str, id_dev: &str, id_ino: &str) -> bool {
    errno == 0 && is_file != 0 && same_file(dev, ino, id_dev, id_ino)
}
