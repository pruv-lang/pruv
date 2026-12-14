use std::collections::HashSet;
use std::fmt::Write;

enum Spec {
    New,
    Pane(f64),
    Group(bool, Vec<Item>),
}
// Keep an item two words wide as its sibling vector grows.
struct Item {
    share: f64,
    node: Box<Spec>,
}
enum Tree {
    Leaf(String),
    Split(bool, Box<Tree>, Box<Tree>, f64),
}
enum Parse {
    Syntax,
    Panes,
    Max,
    Ratio,
    Parsed(Item),
}

fn space_at(t: &str, k: usize) -> usize {
    let n = t.len();
    let c = t.as_bytes()[k];
    if c == 32 || (9..=13).contains(&c) {
        return 1;
    }
    if c == 194 && k + 1 < n && t.as_bytes()[k + 1] == 160 {
        return 2;
    }
    if k + 2 < n {
        let (d, e) = (t.as_bytes()[k + 1], t.as_bytes()[k + 2]);
        if (c == 225 && d == 154 && e == 128)
            || (c == 226
                && d == 128
                && ((128..=138).contains(&e) || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191)
        {
            return 3;
        }
    }
    0
}

fn skip(t: &str, at: &mut usize) {
    while *at < t.len() {
        let width = space_at(t, *at);
        if width == 0 {
            break;
        }
        *at += width;
    }
}

fn eat(t: &str, at: &mut usize, c: i64) -> bool {
    skip(t, at);
    if *at == t.len() || t.as_bytes()[*at] as i64 != c {
        return false;
    }
    *at += 1;
    true
}

fn number(t: &str, at: &mut usize) -> Option<f64> {
    let start = *at;
    while *at < t.len() && t.as_bytes()[*at].is_ascii_digit() {
        *at += 1;
    }
    if *at == start {
        return None;
    }
    t.get(start..*at)?.parse().ok()
}

fn node(t: &str, at: &mut usize, weight: f64) -> Parse {
    if eat(t, at, i64::from(b'+')) {
        return Parse::Parsed(Item {
            share: weight,
            node: Box::new(Spec::New),
        });
    }
    if *at == t.len() {
        return Parse::Syntax;
    }
    let vertical = t.as_bytes()[*at] == b'v';
    if !vertical && t.as_bytes()[*at] != b'h' {
        return match number(t, at) {
            Some(n) => Parse::Parsed(Item {
                share: weight,
                node: Box::new(Spec::Pane(n)),
            }),
            None => Parse::Syntax,
        };
    }
    *at += 1;
    if !eat(t, at, i64::from(b'[')) {
        return Parse::Syntax;
    }
    let mut items = Vec::new();
    let mut given = false;
    loop {
        skip(t, at);
        let mark = *at;
        let mut explicit = false;
        let mut share = 1.0;
        if let Some(q) = number(t, at) {
            if eat(t, at, i64::from(b':')) {
                if q <= 0.0 || q > 9007199254740991.0 {
                    return Parse::Syntax;
                }
                explicit = true;
                share = q;
            } else {
                *at = mark;
            }
        }
        if !items.is_empty() && explicit != given {
            return Parse::Syntax;
        }
        given = explicit;
        match node(t, at, share) {
            Parse::Parsed(child) => items.push(child),
            _ => return Parse::Syntax,
        }
        if !eat(t, at, i64::from(b',')) {
            break;
        }
    }
    if items.len() < 2 || !eat(t, at, i64::from(b']')) {
        return Parse::Syntax;
    }
    Parse::Parsed(Item {
        share: weight,
        node: Box::new(Spec::Group(vertical, items)),
    })
}

const MAX_LEAVES: usize = 16;
const SIZE_A_MIN: f64 = 0.05;
const SIZE_A_MAX: f64 = 0.95;
const RANGE_SLACK: f64 = 1e-4;
const RATIO_EPS: f64 = 1e-9;

fn ratio_at(items: &[Item], index: usize) -> f64 {
    let mut sum = 0.0;
    for item in &items[index..] {
        sum += item.share;
    }
    items[index].share / sum
}

fn fits(ratio: f64) -> bool {
    (SIZE_A_MIN - RANGE_SLACK..=SIZE_A_MAX + RANGE_SLACK).contains(&ratio)
}

fn ratios_fit(spec: &Spec) -> bool {
    if let Spec::Group(_, items) = spec {
        for (i, item) in items.iter().enumerate() {
            if i + 1 < items.len() && !fits(ratio_at(items, i)) {
                return false;
            }
            if !ratios_fit(&item.node) {
                return false;
            }
        }
    }
    true
}

fn slots(spec: &Spec, count: usize, seen: &mut HashSet<i64>, leaves: &mut usize) -> bool {
    if let Spec::Group(_, items) = spec {
        for item in items {
            if !slots(&item.node, count, seen, leaves) {
                return false;
            }
        }
        return true;
    }
    if *leaves <= MAX_LEAVES {
        *leaves += 1;
    }
    if let Spec::Pane(n) = spec {
        if seen.len() >= count || !(*n >= 1.0 && *n <= count as f64) {
            return false;
        }
        return seen.insert(*n as i64);
    }
    true
}

fn parse_layout_spec(t: &str, count: usize) -> Parse {
    let mut at = 0;
    let parsed = node(t, &mut at, 1.0);
    skip(t, &mut at);
    if at != t.len() {
        return Parse::Syntax;
    }
    if let Parse::Parsed(item) = &parsed {
        let mut seen = HashSet::new();
        let mut leaves = 0;
        if !slots(&item.node, count, &mut seen, &mut leaves) || seen.len() != count {
            return Parse::Panes;
        }
        if leaves > MAX_LEAVES {
            return Parse::Max;
        }
        if !ratios_fit(&item.node) {
            return Parse::Ratio;
        }
    }
    parsed
}

fn create_leaf(ids: &[String], i: usize) -> Tree {
    if i >= ids.len() {
        return Tree::Leaf(String::new());
    }
    Tree::Leaf(ids[i].clone())
}

fn tree_from_spec(
    spec: &Spec,
    index: usize,
    ids: &[String],
    fresh: &[String],
    next: &mut usize,
) -> Tree {
    match spec {
        Spec::New => {
            let i = *next;
            if i < fresh.len() {
                *next += 1;
            }
            create_leaf(fresh, i)
        }
        Spec::Pane(n) => create_leaf(ids, (n - 1.0) as usize),
        Spec::Group(vertical, items) => {
            if index >= items.len() {
                return Tree::Leaf(String::new());
            }
            let a = tree_from_spec(&items[index].node, 0, ids, fresh, next);
            if index + 1 == items.len() {
                return a;
            }
            let b = tree_from_spec(spec, index + 1, ids, fresh, next);
            Tree::Split(
                *vertical,
                Box::new(a),
                Box::new(b),
                ratio_at(items, index).clamp(SIZE_A_MIN, SIZE_A_MAX),
            )
        }
    }
}

fn flatten(tree: &Tree, vertical: bool, share: f64, shares: &mut Vec<f64>) {
    if let Tree::Split(dir, _, b, size_a) = tree {
        if *dir == vertical {
            shares.push(share * size_a);
            flatten(b, vertical, share * (1.0 - size_a), shares);
            return;
        }
    }
    shares.push(share);
}

#[derive(Clone, Copy)]
struct Remainder {
    index: usize,
    rest: f64,
}

fn compare(a: Remainder, b: Remainder) -> i64 {
    if a.rest > b.rest {
        return -1;
    }
    if a.rest < b.rest {
        return 1;
    }
    0
}

fn rounded(shares: &[f64], total: f64) -> Vec<f64> {
    let mut numbers = Vec::with_capacity(shares.len());
    let mut order = Vec::with_capacity(shares.len());
    let mut sum = 0.0;
    for (index, share) in shares.iter().enumerate() {
        let exact = share * total;
        let base = (exact + RATIO_EPS).floor();
        numbers.push(base);
        order.push(Remainder {
            index,
            rest: exact - base,
        });
        sum += base;
    }
    order.sort_by(|a, b| compare(*a, *b).cmp(&0));
    let mut left = total - sum;
    for item in &order {
        if left <= 0.0 {
            break;
        }
        numbers[item.index] += 1.0;
        left -= 1.0;
    }
    for n in &mut numbers {
        if *n < 1.0 {
            *n = 1.0;
        }
    }
    numbers
}

fn numbers_fit(numbers: &[f64], total: f64) -> bool {
    let mut sum = 0.0;
    for n in numbers {
        sum += n;
    }
    if sum != total {
        return false;
    }
    for (i, n) in numbers.iter().enumerate() {
        if i + 1 < numbers.len() {
            if !fits(n / sum) {
                return false;
            }
            sum -= n;
        }
    }
    true
}

fn share_numbers(shares: &[f64]) -> Vec<f64> {
    let small = rounded(shares, 100.0);
    if numbers_fit(&small, 100.0) {
        return small;
    }
    let medium = rounded(shares, 10000.0);
    if numbers_fit(&medium, 10000.0) {
        return medium;
    }
    rounded(shares, 1000000.0)
}

fn write_chain(
    tree: &Tree,
    vertical: bool,
    numbers: &[f64],
    index: usize,
    ids: &[String],
    out: &mut String,
) {
    if index >= numbers.len() {
        return;
    }
    if index > 0 {
        out.push_str(",");
    }
    write!(out, "{}:", numbers[index] as i64).unwrap();
    if let Tree::Split(dir, a, b, _) = tree {
        if *dir == vertical {
            write_layout(a, ids, out);
            write_chain(b, vertical, numbers, index + 1, ids, out);
            return;
        }
    }
    write_layout(tree, ids, out);
}

fn write_layout(tree: &Tree, ids: &[String], out: &mut String) {
    match tree {
        Tree::Leaf(id) => {
            for (i, key) in ids.iter().enumerate() {
                if key == id {
                    write!(out, "{}", i + 1).unwrap();
                    return;
                }
            }
            out.push_str("0");
        }
        Tree::Split(vertical, a, b, size_a) => {
            out.push_str(if *vertical { "v[" } else { "h[" });
            let mut shares = Vec::new();
            shares.push(*size_a);
            flatten(b, *vertical, 1.0 - size_a, &mut shares);
            let numbers = share_numbers(&shares);
            write!(out, "{}:", numbers[0] as i64).unwrap();
            write_layout(a, ids, out);
            write_chain(b, *vertical, &numbers, 1, ids, out);
            out.push_str("]");
        }
    }
}

fn format_layout(tree: &Tree, ids: &[String]) -> String {
    let mut out = String::new();
    write_layout(tree, ids, &mut out);
    out
}

// Test adapters.
fn dump_item(item: &Item, out: &mut String) {
    write!(out, "{}:", item.share as i64).unwrap();
    match &*item.node {
        Spec::New => out.push('+'),
        Spec::Pane(n) => write!(out, "{}", *n as i64).unwrap(),
        Spec::Group(vertical, items) => {
            out.push_str(if *vertical { "v[" } else { "h[" });
            for (i, child) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                dump_item(child, out);
            }
            out.push(']');
        }
    }
}

fn dump_tree(tree: &Tree, out: &mut String) {
    match tree {
        Tree::Leaf(id) => write!(out, "L{}:{}", id.len(), id).unwrap(),
        Tree::Split(vertical, a, b, size_a) => {
            write!(
                out,
                "{}{}[",
                if *vertical { "V" } else { "H" },
                size_a.to_bits()
            )
            .unwrap();
            dump_tree(a, out);
            dump_tree(b, out);
            out.push(']');
        }
    }
}

pub fn judge(
    t: &str,
    count: usize,
    ids: &[String],
    fresh: &[String],
    lookup: &[String],
    trace: bool,
) -> String {
    match parse_layout_spec(t, count) {
        Parse::Syntax => "syntax".to_owned(),
        Parse::Panes => "panes".to_owned(),
        Parse::Max => "max".to_owned(),
        Parse::Ratio => "ratio".to_owned(),
        Parse::Parsed(item) => {
            let mut next = 0;
            let tree = tree_from_spec(&item.node, 0, ids, fresh, &mut next);
            let formatted = format_layout(&tree, lookup);
            if !trace {
                return formatted;
            }
            let mut out = String::new();
            dump_item(&item, &mut out);
            out.push('|');
            dump_tree(&tree, &mut out);
            out.push('|');
            out.push_str(&formatted);
            out
        }
    }
}
