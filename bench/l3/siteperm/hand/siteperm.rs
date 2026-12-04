// LMAP-EM hand Rust (written first): Lair 590e20c4 src/desktop/browser/site-permissions.ts, the decision half:
// `isKind` / the kind table (src/shared/preview-tab.ts:172), `kindsOfRequest`, `kindOfCheck`, the store load row filter,
// and the broker's `decide`, `askKey` equality, `settle`, `request`, `answer`, `invalidate` and `remove` decisions. The
// maps (store rows, once marks, queues, generations), callbacks, prompt ids and logs stay on the host (README.md).
#![allow(dead_code)]

// WAITING_LIMIT (site-permissions.ts:14)
pub fn waiting_limit() -> i64 {
    20
}

// PREVIEW_SITE_PERMISSION_KINDS (preview-tab.ts:172) as codes 0..5; -1 = not a kind (`isKind`)
pub fn kind_of_name(name: &str) -> i64 {
    if name == "camera" {
        return 0;
    }
    if name == "microphone" {
        return 1;
    }
    if name == "geolocation" {
        return 2;
    }
    if name == "notifications" {
        return 3;
    }
    if name == "clipboard-read" {
        return 4;
    }
    if name == "midi" {
        return 5;
    }
    -1
}

// a media type: video -> camera, audio -> microphone, else -1
fn media_kind(media: &str) -> i64 {
    if media == "video" {
        return 0;
    }
    if media == "audio" {
        return 1;
    }
    -1
}

// a non-media permission name: midi / midiSysex -> midi; geolocation / notifications / clipboard-read -> itself; else -1
fn request_kind(permission: &str) -> i64 {
    if permission == "midi" || permission == "midiSysex" {
        return 5;
    }
    if permission == "geolocation" {
        return 2;
    }
    if permission == "notifications" {
        return 3;
    }
    if permission == "clipboard-read" {
        return 4;
    }
    -1
}

// kindsOfRequest: the kinds in first order, empty = null (every non-null answer has a kind)
pub fn kinds_of_request(permission: &str, media: &[String]) -> Vec<i64> {
    let mut kinds: Vec<i64> = Vec::new();
    if permission == "media" {
        let mut i = 0;
        while i < media.len() {
            let k = media_kind(&media[i]);
            if k < 0 {
                return Vec::new();
            }
            let mut seen = false;
            let mut j = 0;
            while j < kinds.len() {
                if kinds[j] == k {
                    seen = true;
                }
                j += 1;
            }
            if !seen {
                kinds.push(k);
            }
            i += 1;
        }
        return kinds;
    }
    let k = request_kind(permission);
    if k >= 0 {
        kinds.push(k);
    }
    kinds
}

// kindOfCheck: the kind or -1
pub fn kind_of_check(permission: &str, media: &str, has_media: bool) -> i64 {
    if permission == "media" {
        if !has_media {
            return -1;
        }
        return media_kind(media);
    }
    request_kind(permission)
}

// the store load: `raw.version === 1 && Array.isArray(raw.entries)`
pub fn load_ok(version_is_1: bool, entries_is_array: bool) -> bool {
    version_is_1 && entries_is_array
}

// one stored row: 0 drop, 1 allow, 2 block (the host passes "" for a kind / value that is not a string)
pub fn row_ok(partition_is_str: bool, origin_is_str: bool, kind: &str, value: &str) -> i64 {
    if !partition_is_str || !origin_is_str || kind_of_name(kind) < 0 {
        return 0;
    }
    if value == "allow" {
        return 1;
    }
    if value == "block" {
        return 2;
    }
    0
}

// decide: per request kind the stored value (0 none, 1 allow, 2 block) and the once mark (-1 none); 0 allow, -1 block,
// > 0 ask with bit i set for each undecided kinds[i]
pub fn decide(stored: &[i64], once_gen: &[i64], at_gen: i64) -> i64 {
    let mut mask = 0;
    let mut i = 0;
    while i < stored.len() {
        if stored[i] == 2 {
            return -1;
        }
        if stored[i] != 1 && once_gen[i] != at_gen {
            mask |= 1 << i;
        }
        i += 1;
    }
    mask
}

// askKey(waiter) == the prompt's key, as fields: the same partition, origin and undecided kinds in order
fn ask_matches(kinds: &[i64], mask: i64, partition: &str, origin: &str, prompt_partition: &str, prompt_origin: &str,
               prompt_kinds: &[i64]) -> bool {
    let mut j = 0;
    let mut i = 0;
    while i < kinds.len() {
        if mask & (1 << i) != 0 {
            if j >= prompt_kinds.len() || prompt_kinds[j] != kinds[i] {
                return false;
            }
            j += 1;
        }
        i += 1;
    }
    j == prompt_kinds.len() && partition == prompt_partition && origin == prompt_origin
}

// settle: per waiter -2 stale (refuse) or its decide code (0 answer true, -1 answer false, > 0 stays); the last element
// is the prompt action: 0 clear, 1 keep, 2 a new prompt for the first waiter that stays
pub fn settle_plan(kinds: &[i64], starts: &[i64], stored: &[i64], once_gen: &[i64], waiter_gen: &[i64], part_gen: &[i64],
                   partitions: &[String], origins: &[String], has_prompt: bool, prompt_partition: &str,
                   prompt_origin: &str, prompt_kinds: &[i64]) -> Vec<i64> {
    let n = waiter_gen.len();
    let mut out: Vec<i64> = Vec::with_capacity(n + 1);
    let mut remaining = false;
    let mut keep = false;
    let mut w = 0;
    while w < n {
        if waiter_gen[w] != part_gen[w] {
            out.push(-2);
        } else {
            let (lo, hi) = (starts[w] as usize, starts[w + 1] as usize);
            let d = decide(&stored[lo..hi], &once_gen[lo..hi], waiter_gen[w]);
            out.push(d);
            if d > 0 {
                remaining = true;
                if has_prompt && !keep && ask_matches(&kinds[lo..hi], d, &partitions[w], &origins[w], prompt_partition,
                                                      prompt_origin, prompt_kinds) {
                    keep = true;
                }
            }
        }
        w += 1;
    }
    if !remaining {
        out.push(0);
    } else if keep {
        out.push(1);
    } else {
        out.push(2);
    }
    out
}

// request: 0 answer false, 1 answer true, 2 refuse (WAITING_LIMIT waiters), 3 enqueue and settle
pub fn request_code(decision: i64, waiting: i64) -> i64 {
    if decision == 0 {
        return 1;
    }
    if decision < 0 {
        return 0;
    }
    if waiting >= waiting_limit() {
        return 2;
    }
    3
}

// answer: 0 stale or wrong prompt (false), 1 store allow, 2 store block, 3 once marks at the prompt gen, 4 dismiss
pub fn answer_code(has_prompt: bool, prompt_id: &str, id: &str, prompt_gen: i64, part_gen: i64, answer: &str) -> i64 {
    if !has_prompt || prompt_id != id || prompt_gen != part_gen {
        return 0;
    }
    if answer == "allow" {
        return 1;
    }
    if answer == "block" {
        return 2;
    }
    if answer == "once" {
        return 3;
    }
    4
}

// answer's dismiss: per waiter 1 refuse (decided at its own gen it asks with the prompt's key) or 0 keep
pub fn dismiss_plan(kinds: &[i64], starts: &[i64], stored: &[i64], once_gen: &[i64], waiter_gen: &[i64],
                    partitions: &[String], origins: &[String], prompt_partition: &str, prompt_origin: &str,
                    prompt_kinds: &[i64]) -> Vec<i64> {
    let n = waiter_gen.len();
    let mut out: Vec<i64> = Vec::with_capacity(n);
    let mut w = 0;
    while w < n {
        let (lo, hi) = (starts[w] as usize, starts[w + 1] as usize);
        let d = decide(&stored[lo..hi], &once_gen[lo..hi], waiter_gen[w]);
        if d > 0 && ask_matches(&kinds[lo..hi], d, &partitions[w], &origins[w], prompt_partition, prompt_origin,
                                prompt_kinds) {
            out.push(1);
        } else {
            out.push(0);
        }
        w += 1;
    }
    out
}

// invalidate for one queue: per waiter 1 refuse (its partition) or 0 keep; the last element -1 = the queue has no such
// waiter (untouched), 0 = prompt kept, 1 = prompt dropped
pub fn invalidate_plan(partitions: &[String], partition: &str, has_prompt: bool, prompt_partition: &str) -> Vec<i64> {
    let n = partitions.len();
    let mut out: Vec<i64> = Vec::with_capacity(n + 1);
    let mut any = false;
    let mut w = 0;
    while w < n {
        if partitions[w] == partition {
            out.push(1);
            any = true;
        } else {
            out.push(0);
        }
        w += 1;
    }
    if !any {
        out.push(-1);
    } else if has_prompt && prompt_partition == partition {
        out.push(1);
    } else {
        out.push(0);
    }
    out
}

// remove: `key.startsWith(`${partition}\n`) && key.endsWith(`\n${origin}\n${kind}`)`
pub fn once_key_drop(key: &str, partition: &str, origin: &str, kind: &str) -> bool {
    let (k, p, o, t) = (key.as_bytes(), partition.as_bytes(), origin.as_bytes(), kind.as_bytes());
    let n = k.len();
    if p.len() + 1 > n || &k[..p.len()] != p || k[p.len()] != b'\n' {
        return false;
    }
    let s = o.len() + t.len() + 2;
    if s > n {
        return false;
    }
    let at = n - s;
    k[at] == b'\n' && &k[at + 1..at + 1 + o.len()] == o && k[n - t.len() - 1] == b'\n' && &k[n - t.len()..] == t
}
