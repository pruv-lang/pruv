mod pruv_impl {
#[allow(unused_macros)]
macro_rules! assert { ($($t:tt)*) => { core::assert!($($t)*) } }
#[allow(unused_macros)]
macro_rules! eprintln { ($($t:tt)*) => { std::eprintln!($($t)*) } }
#[allow(unused_macros)]
macro_rules! format_args { ($($t:tt)*) => { core::format_args!($($t)*) } }
#[allow(unused_macros)]
macro_rules! matches { ($($t:tt)*) => { core::matches!($($t)*) } }
#[allow(unused_macros)]
macro_rules! panic { ($($t:tt)*) => { core::panic!($($t)*) } }
#[allow(unused_macros)]
macro_rules! println { ($($t:tt)*) => { std::println!($($t)*) } }
#[allow(unused_macros)]
macro_rules! unreachable { ($($t:tt)*) => { core::unreachable!($($t)*) } }
#[allow(unused_macros)]
macro_rules! vec { ($($t:tt)*) => { std::vec!($($t)*) } }
#[allow(dead_code, non_camel_case_types, non_snake_case, private_interfaces)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Watch { pub open: bool, pub told: bool, pub short: bool, pub closing: bool }

#[allow(dead_code, non_camel_case_types, non_snake_case, private_interfaces)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seen { pub cancel: bool, pub exited: bool, pub room: bool }

#[allow(dead_code, non_camel_case_types, non_snake_case, private_interfaces)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hold { pub reading: bool, pub waits: bool, pub busy: bool, pub closing: bool, pub handles: i64, pub left: i64 }


#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline(always)]
pub fn live_watch_child(open: bool, told: bool) -> bool {
    return (!(open && told));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline(always)]
pub fn live_watch_room(short: bool, closing: bool) -> bool {
    return (short || closing);
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline(always)]
pub fn live_woke(index: i64, child: bool, room: bool) -> Seen {
    let mut room_at: i64 = 1i64;
    if child {
        room_at = 2i64;
    }
    return (Seen { cancel: (index == 0i64), exited: (child && (index == 1i64)), room: (room && (index == room_at)) });
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline(always)]
pub fn live_ended(code: i64) -> bool {
    return (((code == 109i64) || (code == 232i64)) || (code == 233i64));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline]
pub fn live_settle(w: &mut Watch, bytes: i64, code: i64, cancel: bool, exited: bool, room: bool) -> ::std::option::Option<i64> {
    if (bytes > 0i64) {
        return Some::<i64>(bytes);
    }
    let over: bool = live_ended(code);
    if over {
        w.open = false;
    }
    if (((((code != 0i64) && (!over)) && (!cancel)) && (!exited)) && (!room)) {
        return Some::<i64>((-2i64));
    }
    if cancel {
        return Some::<i64>((-1i64));
    }
    if exited {
        if (!(*w).open) {
            return Some::<i64>(0i64);
        }
        if (!(*w).told) {
            w.told = true;
            return Some::<i64>((-3i64));
        }
    }
    if room {
        w.closing = false;
        if (*w).short {
            w.short = false;
            return Some::<i64>((-4i64));
        }
    }
    return None::<i64>;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline]
pub fn live_park(h: &mut Hold, stream: bool) -> i64 {
    if (((*h).busy || (*h).closing) || (*h).reading) {
        return (-1i64);
    }
    h.busy = true;
    h.waits = true;
    h.reading = stream;
    if stream {
        return 1i64;
    }
    return 0i64;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline(always)]
pub fn live_watch(h: &mut Hold) -> bool {
    h.waits = true;
    return true;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline(always)]
pub fn live_piped(h: &mut Hold) -> bool {
    h.handles = 2i64;
    return true;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline(always)]
pub fn live_leave(h: &mut Hold) -> bool {
    let stop: bool = (*h).reading;
    h.busy = false;
    h.reading = false;
    return stop;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline(always)]
pub fn live_resume(h: Hold) -> bool {
    return (h.busy && (!h.closing));
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline]
pub fn live_woken(bytes: i64, code: i64, index: i64, stream: bool) -> i64 {
    if ((bytes > 0i64) || (code != 0i64)) {
        return 0i64;
    }
    if (index < 0i64) {
        return (-1i64);
    }
    if stream {
        return 1i64;
    }
    return 0i64;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline]
pub fn live_close_step(h: &mut Hold) -> i64 {
    if (*h).reading {
        h.reading = false;
        return 1i64;
    }
    if (*h).waits {
        h.waits = false;
        return 2i64;
    }
    if (*h).busy {
        h.busy = false;
        return 3i64;
    }
    if (!(*h).closing) {
        h.closing = true;
        h.left = (*h).handles;
        return 4i64;
    }
    return 0i64;
}

#[allow(unused_mut, unused_variables, unused_parens, non_snake_case, non_camel_case_types, dead_code, unreachable_code, unreachable_patterns, unconditional_panic, arithmetic_overflow)]
#[inline(always)]
pub fn live_closed(h: &mut Hold) -> bool {
    if ((!(*h).closing) || ((*h).left <= 0i64)) {
        return false;
    }
    h.left = ((*h).left - 1i64);
    return (((((*h).left == 0i64) && (!(*h).reading)) && (!(*h).waits)) && (!(*h).busy));
}

}
#[allow(unused_imports)]
pub use self::pruv_impl::*;
