// Decisions over time-stamped parser outcomes. Probe and inventory results arrive from the caller.
pub struct Apple {
    pub retry: i64,
    pub hardware: i64,
    pub ids: Vec<String>,
}
pub struct Nvidia {
    pub retry: i64,
    pub apps_retry: i64,
    pub ids: Vec<String>,
}
pub struct Windows {
    pub retry: i64,
    pub last: Option<i64>,
    pub ids: Vec<String>,
}
pub struct Node {
    pub card: String,
    pub link: String,
}
pub struct Amd {
    pub expires: i64,
    pub nodes: Vec<Node>,
}
pub struct AppleRead {
    pub probe: bool,
    pub reload: bool,
}
pub struct SmiRead {
    pub probe: bool,
    pub invalidate_count: i64,
    pub inventory: bool,
}
pub struct WindowsRead {
    pub probe: bool,
    pub invalidate_count: i64,
    pub inventory: bool,
}

fn same_ids(a: &[String], b: &[String]) -> bool {
    a == b
}
fn by_id(a: &String, b: &String) -> std::cmp::Ordering {
    a.cmp(b)
}

pub fn apple(s: &mut Apple, at: i64, arm: bool, reset: bool, mut ids: Vec<String>) -> AppleRead {
    if reset {
        s.hardware = 0;
        s.retry = 0;
    }
    if !arm || at < s.retry {
        return AppleRead {
            probe: false,
            reload: false,
        };
    }
    if ids.is_empty() {
        s.retry = at + 15000;
        return AppleRead {
            probe: true,
            reload: false,
        };
    }
    ids.sort_by(by_id);
    let reload = s.hardware <= at - 86400000 || !same_ids(&s.ids, &ids);
    if reload {
        s.hardware = at;
        s.ids = ids;
    }
    AppleRead {
        probe: true,
        reload,
    }
}
pub fn nvidia(
    s: &mut Nvidia,
    at: i64,
    apps: bool,
    reset: bool,
    failure: bool,
    mut ids: Vec<String>,
) -> SmiRead {
    let mut count = 0;
    if reset {
        s.retry = 0;
        count = 1;
    }
    let until = if apps { s.apps_retry } else { s.retry };
    if at < until {
        return SmiRead {
            probe: false,
            invalidate_count: count,
            inventory: false,
        };
    }
    if failure {
        if apps {
            s.apps_retry = at + 60000;
        } else {
            s.retry = at + 60000;
        }
    } else if !apps {
        ids.sort_by(by_id);
        if !same_ids(&s.ids, &ids) {
            s.ids = ids;
            s.retry = 0;
            count += 1;
        }
    }
    SmiRead {
        probe: true,
        invalidate_count: count,
        inventory: !failure && !apps,
    }
}
pub fn windows(
    s: &mut Windows,
    at: i64,
    reset: bool,
    failure: bool,
    mut ids: Vec<String>,
) -> WindowsRead {
    let mut count = 0;
    if reset {
        s.retry = 0;
        s.last = None;
        count = 1;
    }
    if at < s.retry || s.last.is_some_and(|last| last > at - 4000) {
        return WindowsRead {
            probe: false,
            invalidate_count: count,
            inventory: false,
        };
    }
    if !failure {
        ids.sort_by(by_id);
        if !same_ids(&s.ids, &ids) {
            s.ids = ids;
            count += 1;
        }
    }
    if failure || s.ids.is_empty() {
        s.retry = at + 30000;
        s.last = None;
    } else {
        s.last = Some(at);
    }
    WindowsRead {
        probe: true,
        invalidate_count: count,
        inventory: true,
    }
}
fn by_card(a: &Node, b: &Node) -> std::cmp::Ordering {
    a.card.cmp(&b.card)
}
fn same_nodes(a: &[Node], b: &[Node]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(x, y)| x.card == y.card && x.link == y.link)
}
pub fn amd(
    s: &mut Amd,
    at: i64,
    reset: bool,
    system: bool,
    incomplete: bool,
    mut nodes: Vec<Node>,
) -> bool {
    if reset {
        s.expires = 0;
        s.nodes = Vec::new();
    }
    if !system {
        return true;
    }
    nodes.sort_by(by_card);
    if at < s.expires && same_nodes(&s.nodes, &nodes) {
        return false;
    }
    s.nodes = nodes;
    s.expires = at + if incomplete { 30000 } else { 86400000 };
    true
}
