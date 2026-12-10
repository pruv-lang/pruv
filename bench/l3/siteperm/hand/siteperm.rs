// LMAP-ACU hand Rust (written first): Lair dc75b4738 src/desktop/browser/site-permissions.ts, the decision half:
// the kind table (src/shared/preview-tab.ts:177), `kindsOfRequest`, `kindOfCheck`, the store load row filter, and the
// broker's `decide`, `askKey` equality, `settle`, `request`, `answer`, `invalidate` and `remove` decisions. The maps
// (store rows, once marks, queues, generations), callbacks, prompt ids and logs stay on the host (README.md).
#![allow(dead_code)]

// WAITING_LIMIT
pub fn waiting_limit() -> usize {
    20
}

// PREVIEW_SITE_PERMISSION_KINDS, in table order
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PermKind {
    Camera,
    Microphone,
    Geolocation,
    Notifications,
    ClipboardRead,
    Midi,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StoredValue {
    Allow,
    Block,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Decision {
    Allow,
    Block,
    Ask(Vec<PermKind>),
}

// settle: what happens to one waiter
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WaiterStep {
    Stale,
    Allow,
    Block,
    Wait,
}

// settle: what happens to the prompt (New = built for the first waiter that stays)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PromptStep {
    Clear,
    Keep,
    New,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RequestStep {
    Granted,
    Denied,
    Refused,
    Enqueue,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer {
    Allow,
    Block,
    Once,
    Dismiss,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AnswerError {
    Stale,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PromptFate {
    Untouched,
    Kept,
    Dropped,
}

// one requested kind with its looked-up stored value and once mark (the generation it was given at)
#[derive(Clone, Debug)]
pub struct KindState {
    pub kind: PermKind,
    pub stored: Option<StoredValue>,
    pub once: Option<usize>,
}

// a queued request: `at` is the generation it was queued at, `part_gen` its partition's generation now
#[derive(Clone, Debug)]
pub struct Waiter {
    pub partition: String,
    pub origin: String,
    pub at: usize,
    pub part_gen: usize,
    pub kinds: Vec<KindState>,
}

#[derive(Clone, Debug)]
pub struct Prompt {
    pub id: String,
    pub at: usize,
    pub partition: String,
    pub origin: String,
    pub kinds: Vec<PermKind>,
}

#[derive(Clone, Debug)]
pub struct Settle {
    pub steps: Vec<WaiterStep>,
    pub prompt: PromptStep,
}

// invalidate for one queue: the positions of the refused waiters
#[derive(Clone, Debug)]
pub struct Invalidate {
    pub refused: Vec<usize>,
    pub prompt: PromptFate,
}

// `isKind` over the table
pub fn kind_of_name(name: &str) -> Option<PermKind> {
    if name == "camera" {
        return Some(PermKind::Camera);
    }
    if name == "microphone" {
        return Some(PermKind::Microphone);
    }
    if name == "geolocation" {
        return Some(PermKind::Geolocation);
    }
    if name == "notifications" {
        return Some(PermKind::Notifications);
    }
    if name == "clipboard-read" {
        return Some(PermKind::ClipboardRead);
    }
    if name == "midi" {
        return Some(PermKind::Midi);
    }
    None
}

// a media type: video -> camera, audio -> microphone
fn media_kind(media: &str) -> Option<PermKind> {
    if media == "video" {
        return Some(PermKind::Camera);
    }
    if media == "audio" {
        return Some(PermKind::Microphone);
    }
    None
}

// a non-media permission name: midi / midiSysex -> midi; geolocation / notifications / clipboard-read -> itself
fn request_kind(permission: &str) -> Option<PermKind> {
    if permission == "midi" || permission == "midiSysex" {
        return Some(PermKind::Midi);
    }
    if permission == "geolocation" {
        return Some(PermKind::Geolocation);
    }
    if permission == "notifications" {
        return Some(PermKind::Notifications);
    }
    if permission == "clipboard-read" {
        return Some(PermKind::ClipboardRead);
    }
    None
}

// kindsOfRequest: the kinds in first order, empty = null (every non-null answer has a kind)
pub fn kinds_of_request(permission: &str, media: &[String]) -> Vec<PermKind> {
    let mut kinds: Vec<PermKind> = Vec::new();
    if permission == "media" {
        let mut i: usize = 0;
        while i < media.len() {
            match media_kind(&media[i]) {
                Some(k) => {
                    let mut seen = false;
                    let mut j: usize = 0;
                    while j < kinds.len() {
                        if kinds[j] == k {
                            seen = true;
                        }
                        j += 1;
                    }
                    if !seen {
                        kinds.push(k);
                    }
                }
                None => return Vec::new(),
            }
            i += 1;
        }
        return kinds;
    }
    if let Some(k) = request_kind(permission) {
        kinds.push(k);
    }
    kinds
}

// kindOfCheck: `media` is the check's mediaType when it has one
pub fn kind_of_check(permission: &str, media: &Option<String>) -> Option<PermKind> {
    if permission == "media" {
        match media {
            Some(m) => return media_kind(m),
            None => return None,
        }
    }
    request_kind(permission)
}

// the store load: version is 1 and entries is an array
pub fn load_ok(version_is_1: bool, entries_is_array: bool) -> bool {
    version_is_1 && entries_is_array
}

// one stored row, each field `Some` when it is a string; None drops the row
pub fn row_value(
    partition: &Option<String>,
    origin: &Option<String>,
    kind: &Option<String>,
    value: &Option<String>,
) -> Option<StoredValue> {
    if partition.is_none() || origin.is_none() {
        return None;
    }
    match kind {
        Some(k) => {
            if kind_of_name(k).is_none() {
                return None;
            }
        }
        None => return None,
    }
    match value {
        Some(v) => {
            if v == "allow" {
                return Some(StoredValue::Allow);
            }
            if v == "block" {
                return Some(StoredValue::Block);
            }
            None
        }
        None => None,
    }
}

// decide: any block blocks; else ask for the kinds neither allowed nor marked once at generation `at`
pub fn decide(kinds: &[KindState], at: usize) -> Decision {
    let mut ask: Vec<PermKind> = Vec::new();
    let n = kinds.len();
    let mut i: usize = 0;
    while i < n {
        let s = &kinds[i];
        match s.stored {
            Some(v) => {
                if v == StoredValue::Block {
                    return Decision::Block;
                }
            }
            None => {
                if s.once != Some(at) {
                    ask.push(s.kind);
                }
            }
        }
        i += 1;
    }
    if ask.is_empty() {
        return Decision::Allow;
    }
    Decision::Ask(ask)
}

// askKey(waiter) == the prompt's key, as fields: the same partition, origin and undecided kinds in order
fn ask_matches(ask: &[PermKind], waiter: &Waiter, prompt: &Prompt) -> bool {
    let n = ask.len();
    if n != prompt.kinds.len() {
        return false;
    }
    let mut i: usize = 0;
    while i < n {
        if ask[i] != prompt.kinds[i] {
            return false;
        }
        i += 1;
    }
    waiter.partition == prompt.partition && waiter.origin == prompt.origin
}

// settle: refuse stale waiters, answer the decided ones, keep the prompt while a waiter that stays asks the same
pub fn settle_plan(waiters: &[Waiter], prompt: &Option<Prompt>) -> Settle {
    let n = waiters.len();
    let mut steps: Vec<WaiterStep> = Vec::with_capacity(n);
    let mut remaining = false;
    let mut keep = false;
    let mut w: usize = 0;
    while w < n {
        let x = &waiters[w];
        if x.at != x.part_gen {
            steps.push(WaiterStep::Stale);
        } else {
            match decide(&x.kinds, x.at) {
                Decision::Allow => steps.push(WaiterStep::Allow),
                Decision::Block => steps.push(WaiterStep::Block),
                Decision::Ask(ask) => {
                    steps.push(WaiterStep::Wait);
                    remaining = true;
                    if let Some(p) = prompt {
                        if !keep && ask_matches(&ask, x, p) {
                            keep = true;
                        }
                    }
                }
            }
        }
        w += 1;
    }
    let step = if !remaining {
        PromptStep::Clear
    } else if keep {
        PromptStep::Keep
    } else {
        PromptStep::New
    };
    Settle { steps, prompt: step }
}

// request: answer at once, refuse at WAITING_LIMIT waiters, or queue and settle
pub fn request_step(decision: &Decision, waiting: usize) -> RequestStep {
    match decision {
        Decision::Allow => RequestStep::Granted,
        Decision::Block => RequestStep::Denied,
        Decision::Ask(_) => {
            if waiting >= waiting_limit() {
                return RequestStep::Refused;
            }
            RequestStep::Enqueue
        }
    }
}

// the answer word; anything else dismisses
pub fn answer_of(answer: &str) -> Answer {
    if answer == "allow" {
        return Answer::Allow;
    }
    if answer == "block" {
        return Answer::Block;
    }
    if answer == "once" {
        return Answer::Once;
    }
    Answer::Dismiss
}

// answer's target: the current prompt's id at its partition's current generation, else Lair throws code `stale`
pub fn answer_check(prompt: &Option<Prompt>, id: &str, part_gen: usize) -> Result<(), AnswerError> {
    match prompt {
        Some(p) => {
            if p.id == id && p.at == part_gen {
                return Ok(());
            }
            Err(AnswerError::Stale)
        }
        None => Err(AnswerError::Stale),
    }
}

// answer's dismiss: the waiters that, decided at their own generation, ask with the prompt's key
pub fn dismiss_plan(waiters: &[Waiter], prompt: &Prompt) -> Vec<usize> {
    let n = waiters.len();
    let mut refused: Vec<usize> = Vec::with_capacity(n);
    let mut w: usize = 0;
    while w < n {
        let x = &waiters[w];
        if let Decision::Ask(ask) = decide(&x.kinds, x.at) {
            if ask_matches(&ask, x, prompt) {
                refused.push(w);
            }
        }
        w += 1;
    }
    refused
}

// invalidate for one queue (`partitions` per waiter): refuse the waiters of that partition; a queue without one is
// untouched, else the prompt drops when it is of that partition
pub fn invalidate_plan(partitions: &[String], partition: &str, prompt_partition: &Option<String>) -> Invalidate {
    let n = partitions.len();
    let mut refused: Vec<usize> = Vec::with_capacity(n);
    let mut w: usize = 0;
    while w < n {
        if partitions[w] == partition {
            refused.push(w);
        }
        w += 1;
    }
    let mut fate = PromptFate::Untouched;
    if !refused.is_empty() {
        fate = PromptFate::Kept;
        if let Some(p) = prompt_partition {
            if p == partition {
                fate = PromptFate::Dropped;
            }
        }
    }
    Invalidate { refused, prompt: fate }
}

// remove: the once key starts with partition + "\n" and ends with "\n" + origin + "\n" + kind
pub fn once_key_drop(key: &str, partition: &str, origin: &str, kind: &str) -> bool {
    let (k, p, o, t) = (key.as_bytes(), partition.as_bytes(), origin.as_bytes(), kind.as_bytes());
    let n = k.len();
    let pn = p.len();
    if pn >= n || &k[..pn] != p || k[pn] != b'\n' {
        return false;
    }
    let on = o.len();
    let tn = t.len();
    if on >= n || tn >= n || on + tn + 2 > n {
        return false;
    }
    let at = n - (on + tn + 2);
    k[at] == b'\n' && &k[at + 1..at + 1 + on] == o && k[n - tn - 1] == b'\n' && &k[n - tn..] == t
}
