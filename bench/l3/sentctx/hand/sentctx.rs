// LMAP-EN / LMAP-AAV hand Rust (written first): Lair dc75b4738 src/backend/sent-context.ts, the decision half:
// `RESENDLESS_ENGINES`, `pickContextBlocks`, the `markCompacted` drop test and `recordCompleted` (README.md "Entries").
// The host passes the 16-char print of each block that has text (`contextFingerprint` is crypto), maps the engine
// string to `Engine` (any other string is None) and keeps the pending map by turn id. The three blocks are written out
// one by one (a fixed array of `Block` is refused in Pruv, LMAPPLAN136-G1).
#![allow(dead_code)]

// ENGINE_IDS, in its order
#[derive(Clone, Copy)]
pub enum Engine { Codex, Claude, Agy, Grok, Opencode, Kiro, Qwen, Gemini, Copilot, Cursor }
// BLOCKS, in its order
#[derive(Clone, Copy)]
pub enum Block { Memory, Rules, Output }
// SentContext: a print per block, None = no key
#[derive(Clone)]
pub struct Prints { pub memory: Option<String>, pub rules: Option<String>, pub output: Option<String> }
// EngineThread, the fields read here; `rewind` is set when the object is there; `sent` None = no `sentContext`
#[derive(Clone)]
pub struct Binding { pub thread_id: Option<String>, pub fork: bool, pub rewind: bool, pub sent: Option<Prints> }
// the keys of ContextPick.send (the texts stay with the host)
#[derive(Clone, Copy)]
pub struct BlockSet { pub memory: bool, pub rules: bool, pub output: bool }
// ContextPick without the echoed resumeThreadId
#[derive(Clone)]
pub struct ContextPick { pub send: BlockSet, pub pending: Prints, pub skipped: bool }
// the pending entry of a turn, with its resumeThreadId
#[derive(Clone)]
pub struct Waiting { pub pick: ContextPick, pub resume: Option<String>, pub compacted: bool }

// RESENDLESS_ENGINES.has(engine)
pub fn resendless(engine: Option<Engine>) -> bool {
    match engine {
        None => false,
        Some(e) => match e {
            Engine::Claude => true,
            Engine::Codex => true,
            _ => false,
        },
    }
}

// resumeThreadId is a non-empty id and the binding is bound to it with no fork or rewind waiting
fn reusable_thread(resume: &Option<String>, binding: &Option<Binding>) -> bool {
    match resume {
        None => false,
        Some(r) => match binding {
            None => false,
            Some(b) => match &b.thread_id {
                None => false,
                Some(t) => {
                    !r.is_empty() && t == r && !b.fork && !b.rewind
                }
            },
        },
    }
}

fn same_print(stored: &Option<String>, print: &Option<String>) -> bool {
    match stored {
        None => false,
        Some(s) => match print {
            None => false,
            Some(p) => s == p,
        },
    }
}

// binding?.sentContext?.[block] === print, for a block that has text
fn already_sent(binding: &Option<Binding>, prints: &Prints, block: Block) -> bool {
    match binding {
        None => false,
        Some(b) => match &b.sent {
            None => false,
            Some(s) => match block {
                Block::Memory => same_print(&s.memory, &prints.memory),
                Block::Rules => same_print(&s.rules, &prints.rules),
                Block::Output => same_print(&s.output, &prints.output),
            },
        },
    }
}

// blocks[block] !== undefined
fn has_text(prints: &Prints, block: Block) -> bool {
    match block {
        Block::Memory => match prints.memory { None => false, Some(_) => true },
        Block::Rules => match prints.rules { None => false, Some(_) => true },
        Block::Output => match prints.output { None => false, Some(_) => true },
    }
}

// the print a listed engine keeps pending
fn pending_print(listed: bool, print: &Option<String>) -> Option<String> {
    match print {
        None => None,
        Some(p) => {
            if listed {
                Some(p.clone())
            } else {
                None
            }
        }
    }
}

// pickContextBlocks
pub fn pick_blocks(engine: Option<Engine>, resume: &Option<String>, binding: &Option<Binding>, prints: &Prints) -> ContextPick {
    let listed = resendless(engine);
    let reusable = listed && reusable_thread(resume, binding);
    let skip_memory = reusable && already_sent(binding, prints, Block::Memory);
    let skip_rules = reusable && already_sent(binding, prints, Block::Rules);
    let skip_output = reusable && already_sent(binding, prints, Block::Output);
    let send = BlockSet {
        memory: has_text(prints, Block::Memory) && !skip_memory,
        rules: has_text(prints, Block::Rules) && !skip_rules,
        output: has_text(prints, Block::Output) && !skip_output,
    };
    let pending = Prints {
        memory: pending_print(listed, &prints.memory),
        rules: pending_print(listed, &prints.rules),
        output: pending_print(listed, &prints.output),
    };
    ContextPick { send, pending, skipped: skip_memory || skip_rules || skip_output }
}

// a pending print is kept when the request resumed the result thread or its block was sent
fn kept_print(same: bool, sent: bool, pending: &Option<String>) -> Option<String> {
    match pending {
        None => None,
        Some(p) => {
            if same || sent {
                Some(p.clone())
            } else {
                None
            }
        }
    }
}

fn kept_prints(pick: &ContextPick, same: bool) -> Prints {
    Prints {
        memory: kept_print(same, pick.send.memory, &pick.pending.memory),
        rules: kept_print(same, pick.send.rules, &pick.pending.rules),
        output: kept_print(same, pick.send.output, &pick.pending.output),
    }
}

fn resumed(resume: &Option<String>, thread: &str) -> bool {
    match resume {
        None => false,
        Some(r) => r == thread,
    }
}

// recordCompleted: None = the early return (nothing written); Some = the new sentContext (all None drops the field).
// `bound_thread` is the slot binding's threadId (None without a binding or a thread id).
pub fn record_completed(waiting: &Option<Waiting>, bound_thread: &Option<String>, thread: &str) -> Option<Prints> {
    match waiting {
        None => None,
        Some(w) => match bound_thread {
            None => None,
            Some(t) => {
                if w.compacted || t != thread {
                    None
                } else {
                    Some(kept_prints(&w.pick, resumed(&w.resume, thread)))
                }
            }
        },
    }
}

// markCompacted: the slot binding's sentContext is dropped when it has one
pub fn compact_drops(binding: &Option<Binding>) -> bool {
    match binding {
        None => false,
        Some(b) => match &b.sent {
            None => false,
            Some(_) => true,
        },
    }
}
