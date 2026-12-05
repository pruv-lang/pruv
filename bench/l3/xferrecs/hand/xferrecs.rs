// LMAP-FL hand Rust (written first): Lair d4ba65e3 src/backend/transfer/records.ts, the decision half of the chat copy
// record allow-lists. The field tables are one fixed spec array (check code + 16 * required + 32 * oneOf size) over
// all 16 tables; the host reads every own field of the `unknown` record into a kind code and a member value
// (README.md "Entries") and builds the output objects from the flags.

// ENGINE_IDS (src/shared/contracts.ts:472): codex, claude, agy, grok, opencode, kiro, qwen, gemini, copilot, cursor
pub fn engine_count() -> i64 {
    10
}

// WORKER_MODE (records.ts:119): research, generate, write, check
pub fn worker_mode_count() -> i64 {
    4
}

// tables: 0 ATTACHMENT, 1 EXECUTION, 2 TURN_DELIVERY, 3 AUTO_CONTINUE, 4 STEER, 5 STEER_CUT, 6 TURN, 7 TARGET,
// 8 REQUESTED, 9 DIRECT, 10 PRIOR_USAGE, 11 RUN, 12 LAUNCH, 13 CONTRACT, 14 TIMES, 15 DELEGATION
pub fn table_count() -> i64 {
    16
}

fn table_start(t: i64) -> i64 {
    let start: [i64; 17] = [0, 9, 22, 26, 28, 37, 40, 98, 102, 107, 118, 123, 145, 147, 151, 156, 216];
    start[t as usize]
}

// one word per field, in the TS key order of each table: check + 16 * required + 32 * oneOf size. Checks: 1 isString,
// 2 isNumber, 3 isBoolean, 4 isTrue, 5 isObject, 6 oneOf, 7 listOf(isString), 8 listOf(isObject),
// 9 listOf(activityItem), 10 orNull(isString), 11 orNull(isObject), 12 orNull(isNumber)
fn field_spec(i: i64) -> i64 {
    if i < 0 || i >= 216 {
        return 0;
    }
    let spec: [i64; 216] = [
        17, 17, 17, 86, 18, 1, 17, 2, 5, 342, 17, 17, 54, 150, 1, 10, 1, 1, 4, 1,
        5, 7, 23, 18, 1, 7, 17, 18, 17, 17, 17, 150, 7, 3, 8, 5, 4, 17, 1, 1,
        17, 150, 17, 17, 17, 1, 11, 1, 1, 5, 5, 230, 70, 38, 1, 1, 70, 1, 8, 8,
        8, 5, 8, 8, 8, 5, 5, 4, 5, 5, 5, 5, 1, 1, 7, 2, 5, 5, 5, 5,
        5, 5, 8, 8, 8, 9, 8, 2, 5, 5, 1, 8, 2, 7, 5, 5, 8, 1, 326, 1,
        1, 1, 5, 1, 134, 1, 2, 17, 17, 17, 17, 17, 5, 1, 134, 1, 2, 1, 342, 17,
        11, 7, 2, 17, 150, 1, 17, 21, 342, 17, 1, 1, 1, 1, 5, 3, 21, 24, 11, 5,
        1, 2, 5, 7, 2, 17, 86, 1, 23, 86, 1, 17, 1, 1, 1, 1, 17, 17, 214, 182,
        17, 17, 17, 326, 1, 1, 1, 2, 12, 3, 1, 5, 1, 1, 5, 102, 1, 2, 1, 1,
        2, 134, 1, 1, 3, 3, 5, 1, 8, 1, 5, 11, 7, 2, 1, 1, 1, 1, 1, 1,
        1, 1, 5, 5, 4, 38, 70, 5, 1, 5, 8, 1, 5, 8, 8, 166,
    ];
    spec[i as usize]
}

pub fn field_count(table: i64) -> i64 {
    if table < 0 || table >= 16 {
        return 0;
    }
    let n = table_start(table + 1) - table_start(table);
    if n < 0 {
        return 0;
    }
    n
}

// kinds: 0 absent / undefined, 1 string, 2 finite number, 3 other number, 4 boolean, 5 object, 6 array, 7 null.
// member: string -> index in the field's oneOf list (-1 none); boolean -> 1 for true; array -> element bits
// (1 all strings, 2 all plain objects, 4 all activity items; an empty array is 7).
fn check_ok(spec: i64, kind: i64, member: i64) -> bool {
    let c = spec % 16;
    if c == 1 {
        return kind == 1;
    }
    if c == 2 {
        return kind == 2;
    }
    if c == 3 {
        return kind == 4;
    }
    if c == 4 {
        return kind == 4 && member == 1;
    }
    if c == 5 {
        return kind == 5;
    }
    if c == 6 {
        return kind == 1 && member >= 0 && member < spec / 32;
    }
    if c == 7 {
        return kind == 6 && member >= 0 && member % 2 == 1;
    }
    if c == 8 {
        return kind == 6 && member >= 0 && member / 2 % 2 == 1;
    }
    if c == 9 {
        return kind == 6 && member >= 0 && member / 4 % 2 == 1;
    }
    if c == 10 {
        return kind == 7 || kind == 1;
    }
    if c == 11 {
        return kind == 7 || kind == 5;
    }
    if c == 12 {
        return kind == 7 || kind == 2;
    }
    false
}

// the keep flag of field f of the record at kinds[0..] (field spec words from a); 0 past the record
fn flag(a: i64, kinds: &[i64], members: &[i64], f: usize) -> i64 {
    if f >= kinds.len() || f >= members.len() {
        return 0;
    }
    check_ok(field_spec(a + f as i64), kinds[f], members[f]) as i64
}

// pick's early return: false when a required field is missing or fails its check (n fields at kinds[base..])
fn pick_ok(a: i64, n: usize, kinds: &[i64], members: &[i64], base: usize) -> bool {
    let mut f = 0;
    while f < n {
        let spec = field_spec(a + f as i64);
        if spec / 16 % 2 == 1 && !check_ok(spec, kinds[base + f], members[base + f]) {
            return false;
        }
        f += 1;
    }
    true
}

// pick's copy loop: one keep flag per field (present and passing its check)
fn push_flags(a: i64, n: usize, kinds: &[i64], members: &[i64], base: usize, mut out: Vec<i64>) -> Vec<i64> {
    let mut f = 0;
    while f < n {
        out.push(check_ok(field_spec(a + f as i64), kinds[base + f], members[base + f]) as i64);
        f += 1;
    }
    out
}

// a nested group behind the outer field flag `top`: its flags, then its keep flag (`if (x) out.x = x; else delete`)
fn push_group(a: i64, kinds: &[i64], members: &[i64], top: i64, out: Vec<i64>) -> Vec<i64> {
    let n = kinds.len();
    let mut out = push_flags(a, n, kinds, members, 0, out);
    out.push((top == 1 && pick_ok(a, n, kinds, members, 0)) as i64);
    out
}

// pick: [0, flags..], [-1] when a required field fails, [-2] when the field count is not the table's
pub fn pick_mask(table: i64, kinds: &[i64], members: &[i64]) -> Vec<i64> {
    let n = field_count(table);
    let mut out: Vec<i64> = Vec::new();
    if n == 0 || kinds.len() as i64 != n || members.len() as i64 != n {
        out.push(-2);
        return out;
    }
    let a = table_start(table);
    if !pick_ok(a, kinds.len(), kinds, members, 0) {
        out.push(-1);
        return out;
    }
    out.push(0);
    out = push_flags(a, kinds.len(), kinds, members, 0, out);
    out
}

// pickEach over elements of n fields each: per kept element its index and its n flags, in order; [-2] on a bad count
pub fn pick_each(table: i64, kinds: &[i64], members: &[i64]) -> Vec<i64> {
    let n = field_count(table);
    let mut out: Vec<i64> = Vec::new();
    if n == 0 || kinds.len() as i64 % n != 0 || members.len() != kinds.len() {
        out.push(-2);
        return out;
    }
    let a = table_start(table);
    let n = n as usize;
    let mut base = 0;
    let mut e: i64 = 0;
    while base + n <= kinds.len() {
        if pick_ok(a, n, kinds, members, base) {
            out.push(e);
            out = push_flags(a, n, kinds, members, base, out);
        }
        base += n;
        e += 1;
    }
    out
}

// transferTurn: [0, 58 turn flags, progress default, usage default, 13 execution flags, execution keep, 4 delivery
// flags, delivery keep, 2 autoContinue flags, autoContinue keep]; [-1] = 'transfer-invalid-record'; [-2] bad counts.
// Turn field indexes: progress 5, usage 6, execution 25, delivery 38, autoContinue 49.
pub fn turn_plan(turn_kinds: &[i64], turn_members: &[i64], exec_kinds: &[i64], exec_members: &[i64],
                 delivery_kinds: &[i64], delivery_members: &[i64], auto_kinds: &[i64], auto_members: &[i64]) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    if turn_kinds.len() as i64 != field_count(6) || turn_members.len() != turn_kinds.len()
        || exec_kinds.len() as i64 != field_count(1) || exec_members.len() != exec_kinds.len()
        || delivery_kinds.len() as i64 != field_count(2) || delivery_members.len() != delivery_kinds.len()
        || auto_kinds.len() as i64 != field_count(3) || auto_members.len() != auto_kinds.len() {
        out.push(-2);
        return out;
    }
    let a = table_start(6);
    if !pick_ok(a, turn_kinds.len(), turn_kinds, turn_members, 0) {
        out.push(-1);
        return out;
    }
    out.push(0);
    out = push_flags(a, turn_kinds.len(), turn_kinds, turn_members, 0, out);
    out.push(1 - flag(a, turn_kinds, turn_members, 5));
    out.push(1 - flag(a, turn_kinds, turn_members, 6));
    out = push_group(table_start(1), exec_kinds, exec_members, flag(a, turn_kinds, turn_members, 25), out);
    out = push_group(table_start(2), delivery_kinds, delivery_members, flag(a, turn_kinds, turn_members, 38), out);
    out = push_group(table_start(3), auto_kinds, auto_members, flag(a, turn_kinds, turn_members, 49), out);
    out
}

// transferDelegation: [0, 60 delegation flags, 5 requested flags, requested keep, 4 target flags, target keep,
// 11 direct flags, direct keep, 4 target flags, target keep]; [-1] = 'transfer-invalid-record'; [-2] bad counts.
// Delegation field indexes: requested 47, direct 51; target is field 0 of REQUESTED and field 5 of DIRECT. withTarget's
// target pick has no required field, so the target group is kept whenever its record is kept with a target object.
pub fn delegation_plan(d_kinds: &[i64], d_members: &[i64], r_kinds: &[i64], r_members: &[i64], rt_kinds: &[i64],
                       rt_members: &[i64], x_kinds: &[i64], x_members: &[i64], xt_kinds: &[i64], xt_members: &[i64]) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    if d_kinds.len() as i64 != field_count(15) || d_members.len() != d_kinds.len()
        || r_kinds.len() as i64 != field_count(8) || r_members.len() != r_kinds.len()
        || rt_kinds.len() as i64 != field_count(7) || rt_members.len() != rt_kinds.len()
        || x_kinds.len() as i64 != field_count(9) || x_members.len() != x_kinds.len()
        || xt_kinds.len() as i64 != field_count(7) || xt_members.len() != xt_kinds.len() {
        out.push(-2);
        return out;
    }
    let a = table_start(15);
    if !pick_ok(a, d_kinds.len(), d_kinds, d_members, 0) {
        out.push(-1);
        return out;
    }
    out.push(0);
    out = push_flags(a, d_kinds.len(), d_kinds, d_members, 0, out);
    let r = table_start(8);
    let x = table_start(9);
    let r_keep = flag(a, d_kinds, d_members, 47) == 1 && pick_ok(r, r_kinds.len(), r_kinds, r_members, 0);
    let x_keep = flag(a, d_kinds, d_members, 51) == 1 && pick_ok(x, x_kinds.len(), x_kinds, x_members, 0);
    out = push_group(r, r_kinds, r_members, r_keep as i64, out);
    out = push_group(table_start(7), rt_kinds, rt_members, (r_keep && flag(r, r_kinds, r_members, 0) == 1) as i64, out);
    out = push_group(x, x_kinds, x_members, x_keep as i64, out);
    out = push_group(table_start(7), xt_kinds, xt_members, (x_keep && flag(x, x_kinds, x_members, 5) == 1) as i64, out);
    out
}

// the runs flatMap: a run stays when it, its contract and its times all pass; kept run indexes in order
pub fn run_keep(run_ok: &[bool], contract_ok: &[bool], times_ok: &[bool]) -> Vec<i64> {
    let n = run_ok.len();
    let mut out: Vec<i64> = Vec::new();
    if contract_ok.len() != n || times_ok.len() != n {
        return out;
    }
    let mut i = 0;
    while i < n {
        if run_ok[i] && contract_ok[i] && times_ok[i] {
            out.push(i as i64);
        }
        i += 1;
    }
    out
}
