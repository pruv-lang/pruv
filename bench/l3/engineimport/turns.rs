// Matches pkgs/engineimport/turns.pruv, including reuse of both buffers after eviction.
use crate::Limits;
use std::collections::VecDeque;
pub struct Draft {
    pub prompt: Vec<u8>,
    pub reply: Vec<u8>,
    pub used: usize,
    pub tools: i64,
    pub created: Option<String>,
    pub completed: Option<String>,
    pub clipped: bool,
}
pub struct Collector {
    drafts: VecDeque<Draft>,
    begun: usize,
    active: bool,
    lost: bool,
    pub lim: Limits,
}
pub fn new_collector(lim: Limits) -> Collector {
    Collector {
        drafts: VecDeque::new(),
        begun: 0,
        active: false,
        lost: false,
        lim,
    }
}
fn clip(s: &str, limit: usize) -> &[u8] {
    &s.as_bytes()[..s.floor_char_boundary(limit.min(s.len()))]
}
pub fn begin(c: &mut Collector, prompt: &str, created: Option<String>) {
    let (mut p, mut r) = if c.drafts.len() == c.lim.turns as usize {
        let d = c.drafts.pop_front().unwrap();
        (d.prompt, d.reply)
    } else {
        (vec![], vec![])
    };
    p.clear();
    r.clear();
    p.extend_from_slice(clip(prompt, c.lim.reply as usize));
    c.drafts.push_back(Draft {
        prompt: p,
        reply: r,
        used: 0,
        tools: 0,
        created,
        completed: None,
        clipped: prompt.len() > c.lim.reply as usize || c.lost,
    });
    c.begun += 1;
    c.active = true;
    c.lost = false;
}
pub fn skip_user(c: &mut Collector) {
    c.active = false;
    c.lost = true
}
pub fn tool(c: &mut Collector, n: i64) {
    if c.active {
        c.drafts.back_mut().unwrap().tools += n
    }
}
pub fn answer(c: &mut Collector, text: &str, at: Option<String>) {
    if !c.active {
        return;
    }
    let cap = c.lim.reply as usize;
    let t = c.drafts.back_mut().unwrap();
    if at.is_some() {
        t.completed = at
    }
    if text.is_empty() || t.used >= cap {
        return;
    }
    let room = cap - t.used;
    let sep = if t.reply.is_empty() { 0 } else { 2 };
    t.reply.extend_from_slice(&b"\n\n"[..sep.min(room)]);
    t.reply
        .extend_from_slice(clip(text, room.saturating_sub(sep)));
    t.used += sep + text.len();
    if t.used > cap {
        t.used = cap;
        t.clipped = true
    }
}
pub fn finish(mut c: Collector) -> (Vec<Draft>, bool) {
    let mut bytes = 0;
    let mut kept = 0;
    for d in c.drafts.iter().rev() {
        bytes += d.prompt.len() + d.reply.len();
        if bytes > c.lim.total as usize {
            break;
        }
        kept += 1
    }
    c.drafts.drain(..c.drafts.len() - kept);
    (c.drafts.into(), kept < c.begun)
}
