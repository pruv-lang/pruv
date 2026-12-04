// LMAP-AM hand Rust (written first): Lair 657ef63e command allow list, src/backend/command-allows.ts lines 9-59
// (sameCommandAllowKey, repeatableCommand, findCommandAllow, addCommandAllow, removeCommandAllow, commandAllowPage;
// validCommandAllow and readCommandAllows are not ported). The record and the three limits are copied from
// src/shared/requests/command-allows.ts. Text is UTF-8 (`&str`); `===` on strings is byte equality. `from?` is an
// i64 code (FROM_NONE / FROM_LOCAL / FROM_DEVICE). addCommandAllow's oldest pick compares `at` by bytes where the TS
// `<` compares UTF-16 units (KD-1). README.md has the rows.
#![allow(dead_code)]

pub const COMMAND_ALLOWS_MAX: i64 = 50;
pub const COMMAND_ALLOW_COMMAND_MAX: i64 = 4000;
pub const COMMAND_ALLOWS_PAGE: i64 = 20;

// `from?: AnsweredFrom`: absent, 'local', 'device'
pub const FROM_NONE: i64 = 0;
pub const FROM_LOCAL: i64 = 1;
pub const FROM_DEVICE: i64 = 2;

// `nextOffset` absent
pub const NO_NEXT: i64 = -1;

// Number.MAX_SAFE_INTEGER
pub const SAFE_MAX: i64 = 9007199254740991;

pub struct CommandAllow {
    pub id: String,
    pub engine: String,
    pub tool: String,
    pub command: String,
    pub cwd: String,
    pub at: String,
    pub from: i64,
}

// ---------------------------------------------------------------- sameCommandAllowKey
pub fn same_command_allow_key(a_engine: &str, a_tool: &str, a_command: &str, a_cwd: &str,
                              b_engine: &str, b_tool: &str, b_command: &str, b_cwd: &str) -> bool {
    a_engine == b_engine && a_tool == b_tool && a_command == b_command && a_cwd == b_cwd
}

// ---------------------------------------------------------------- repeatableCommand
// `shown.length`: UTF-16 units, one per char below U+10000 and two above (a lead byte >= 0xF0).
fn utf16_len(s: &str) -> i64 {
    let b = s.as_bytes();
    let mut units: i64 = 0;
    let mut k = 0;
    while k < b.len() {
        let c = b[k];
        if c >= 0xF0 {
            units += 2;
        } else if c < 0x80 || c >= 0xC0 {
            units += 1;
        }
        k += 1;
    }
    units
}

pub fn repeatable_command(shown: &str, original: &str) -> bool {
    let units = utf16_len(shown);
    shown == original && units > 0 && units <= COMMAND_ALLOW_COMMAND_MAX
}

// ---------------------------------------------------------------- findCommandAllow
// The index of the first item with the key, NO_NEXT (-1) for undefined.
pub fn find_command_allow(list: &[CommandAllow], engine: &str, tool: &str, command: &str, cwd: &str) -> i64 {
    let mut i = 0;
    while i < list.len() {
        let item = &list[i];
        if same_command_allow_key(&item.engine, &item.tool, &item.command, &item.cwd, engine, tool, command, cwd) {
            return i as i64;
        }
        i += 1;
    }
    -1
}

// ---------------------------------------------------------------- addCommandAllow
// `a < b` on `at`, by bytes (KD-1: the TS compares UTF-16 units).
fn at_less(a: &str, b: &str) -> bool {
    let x = a.as_bytes();
    let y = b.as_bytes();
    let mut k = 0;
    while k < x.len() && k < y.len() {
        if x[k] != y[k] {
            return x[k] < y[k];
        }
        k += 1;
    }
    x.len() < y.len()
}

// One field of `{ ...item }`: one allocation.
fn own(s: &str) -> String {
    s.to_string()
}

// `{ ...item }`, with `at` / `from` replaced for the item that has the key of `next`.
fn copy_allow(a: &CommandAllow, at: &str, from: i64) -> CommandAllow {
    CommandAllow { id: own(&a.id), engine: own(&a.engine), tool: own(&a.tool), command: own(&a.command),
                   cwd: own(&a.cwd), at: own(at), from }
}

// `next` comes as its fields. The copy loop writes the found item's new `at` / `from` (`same.at = next.at`, `from`
// set or deleted); the first item with the key is the one `find` returns.
pub fn add_command_allow(list: &[CommandAllow], id: &str, engine: &str, tool: &str, command: &str, cwd: &str,
                         at: &str, from: i64) -> Vec<CommandAllow> {
    let same = find_command_allow(list, engine, tool, command, cwd);
    let mut items: Vec<CommandAllow> = Vec::new();
    let mut k = 0;
    while k < list.len() {
        let item = &list[k];
        if k as i64 == same {
            items.push(copy_allow(item, at, from));
        } else {
            items.push(copy_allow(item, &item.at, item.from));
        }
        k += 1;
    }
    if same < 0 {
        items.push(CommandAllow { id: own(id), engine: own(engine), tool: own(tool), command: own(command),
                                  cwd: own(cwd), at: own(at), from });
    }
    while items.len() as i64 > COMMAND_ALLOWS_MAX {
        let mut oldest = 0;
        let mut i = 1;
        while i < items.len() {
            if at_less(&items[i].at, &items[oldest].at) {
                oldest = i;
            }
            i += 1;
        }
        items.drain(oldest..oldest + 1);
    }
    items
}

// ---------------------------------------------------------------- removeCommandAllow
pub struct Removed {
    pub items: Vec<CommandAllow>,
    pub removed: bool,
}

fn remove_command_allow(list: &[CommandAllow], allow_id: &str) -> Removed {
    let mut items: Vec<CommandAllow> = Vec::new();
    let mut k = 0;
    while k < list.len() {
        let item = &list[k];
        if item.id != allow_id {
            items.push(copy_allow(item, &item.at, item.from));
        }
        k += 1;
    }
    let removed = items.len() != list.len();
    Removed { items, removed }
}

// `{ items, removed }` per field (LMAPAH-G1 shape: a struct result with a Vec of records has no C ABI on rs/llvm).
pub fn remove_command_allow_items(list: &[CommandAllow], allow_id: &str) -> Vec<CommandAllow> {
    remove_command_allow(list, allow_id).items
}

pub fn remove_command_allow_removed(list: &[CommandAllow], allow_id: &str) -> bool {
    remove_command_allow(list, allow_id).removed
}

// ---------------------------------------------------------------- commandAllowPage
// `offset: unknown` is `is_int` (a number with Number.isInteger, the driver's encoding) and its value; a number
// outside the i64 range saturates and stays outside the safe range.
pub struct Page {
    pub items: Vec<CommandAllow>,
    pub total: i64,
    pub next_offset: i64,
}

fn command_allow_page(list: &[CommandAllow], is_int: bool, offset: i64) -> Page {
    let n = list.len() as i64;
    let mut from: i64 = 0;
    if is_int && offset <= SAFE_MAX && offset > 0 {
        from = offset;
    }
    let mut items: Vec<CommandAllow> = Vec::new();
    let mut k = from;
    while k < n && k < from + COMMAND_ALLOWS_PAGE {
        let item = &list[k as usize];
        items.push(copy_allow(item, &item.at, item.from));
        k += 1;
    }
    let end = from + items.len() as i64;
    let mut next_offset = NO_NEXT;
    if end < n {
        next_offset = end;
    }
    Page { items, total: n, next_offset }
}

pub fn command_allow_page_items(list: &[CommandAllow], is_int: bool, offset: i64) -> Vec<CommandAllow> {
    command_allow_page(list, is_int, offset).items
}

pub fn command_allow_page_total(list: &[CommandAllow], is_int: bool, offset: i64) -> i64 {
    command_allow_page(list, is_int, offset).total
}

pub fn command_allow_page_next_offset(list: &[CommandAllow], is_int: bool, offset: i64) -> i64 {
    command_allow_page(list, is_int, offset).next_offset
}
