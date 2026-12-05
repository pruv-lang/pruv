#[path = "@HAND@"]
mod hand;
@SOLUTION@

use std::{env, fs, hint::black_box, time::Instant};

trait Output {
    fn values(&self) -> &[i64];
}

impl Output for Vec<i64> {
    fn values(&self) -> &[i64] { self }
}

@OUTIMPL@

struct Tree {
    kind: Vec<i64>,
    left: Vec<i64>,
    right: Vec<i64>,
    leaf: Vec<i64>,
    present: Vec<bool>,
    has_session: Vec<bool>,
    gone: Vec<bool>,
    focus: i64,
}

macro_rules! prune {
    ($implementation:ident, $tree:expr) => {
        $implementation::prune(&$tree.kind, &$tree.left, &$tree.right, &$tree.leaf,
            &$tree.present, &$tree.has_session, &$tree.gone, $tree.focus)
    };
}

impl Tree {
    fn canonical(&self, out: &[i64]) -> String {
        let n = self.kind.len();
        let m = self.present.len();
        assert_eq!(out.len(), 4 + 2 * n + m);
        if out[0] == 0 {
            assert_eq!(&out[..4], &[0, 0, self.focus, -1]);
            assert_eq!(&out[4..4 + n], &self.left);
            assert_eq!(&out[4 + n..4 + 2 * n], &self.right);
            assert!(out[4 + 2 * n..].iter().all(|&x| x == 0));
            return "N".into();
        }
        assert_eq!(out[0], 1);
        let mut removed = Vec::new();
        for (pane, &flag) in out[4 + 2 * n..].iter().enumerate() {
            assert!(flag == 0 || flag == 1);
            if flag == 1 { removed.push(pane.to_string()); }
        }
        format!("{}|{}|{}|{}", self.render(out, out[1] as usize), removed.join(","), out[3], out[2])
    }

    fn render(&self, out: &[i64], node: usize) -> String {
        if self.kind[node] == 0 {
            return format!("L{}", self.leaf[node]);
        }
        let a = out[4 + node] as usize;
        let b = out[4 + self.kind.len() + node] as usize;
        assert!(a > node && b > node);
        format!("S{node}({},{})", self.render(out, a), self.render(out, b))
    }

    fn sample(panes: usize, chain: bool) -> Self {
        fn append(tree: &mut Tree, start: usize, count: usize, chain: bool) -> i64 {
            // Reserve the right child slot for a chain and fill it iteratively.
            if chain {
                for pane in start..start + count - 1 {
                    let node = tree.kind.len() as i64;
                    tree.kind.extend([1, 0]);
                    tree.left.extend([node + 1, -1]);
                    tree.right.extend([node + 2, -1]);
                    tree.leaf.extend([-1, pane as i64]);
                }
                tree.kind.push(0);
                tree.left.push(-1);
                tree.right.push(-1);
                tree.leaf.push((start + count - 1) as i64);
                return 0;
            }
            let node = tree.kind.len();
            tree.kind.push(i64::from(count > 1));
            tree.left.push(-1);
            tree.right.push(-1);
            tree.leaf.push(if count == 1 { start as i64 } else { -1 });
            if count > 1 {
                let half = count / 2;
                tree.left[node] = append(tree, start, half, false);
                tree.right[node] = append(tree, start + half, count - half, false);
            }
            node as i64
        }
        let mut tree = Self {
            kind: Vec::new(), left: Vec::new(), right: Vec::new(), leaf: Vec::new(),
            present: vec![true; panes], has_session: vec![true; panes],
            gone: (0..panes).map(|p| p % 2 == 0).collect(), focus: 0,
        };
        append(&mut tree, 0, panes, chain);
        tree
    }
}

fn cases(path: &str) {
    for row in fs::read_to_string(path).unwrap().lines() {
        let mut words = row.split_whitespace();
        let tag = words.next().unwrap();
        let mut nums = words.map(|w| w.parse::<i64>().unwrap());
        let (hand, generated) = match tag {
            "C" => {
                let bits: Vec<_> = nums.by_ref().take(3).map(|x| x != 0).collect();
                (hand::pane_session_code(bits[0], bits[1], bits[2]).to_string(),
                    sol::pane_session_code(bits[0], bits[1], bits[2]).to_string())
            }
            "S" => {
                let n = nums.next().unwrap() as usize;
                let cols: Vec<Vec<bool>> = (0..4).map(|_| nums.by_ref().take(n).map(|x| x != 0).collect()).collect();
                let a = hand::layout_sessions(&cols[0], &cols[1], &cols[2], &cols[3]);
                let b = sol::layout_sessions(&cols[0], &cols[1], &cols[2], &cols[3]);
                (show(&a), show(b.values()))
            }
            "P" => {
                let n = nums.next().unwrap() as usize;
                let m = nums.next().unwrap() as usize;
                let focus = nums.next().unwrap();
                let tree = Tree {
                    kind: nums.by_ref().take(n).collect(),
                    left: nums.by_ref().take(n).collect(),
                    right: nums.by_ref().take(n).collect(),
                    leaf: nums.by_ref().take(n).collect(),
                    present: nums.by_ref().take(m).map(|x| x != 0).collect(),
                    has_session: nums.by_ref().take(m).map(|x| x != 0).collect(),
                    gone: nums.by_ref().take(m).map(|x| x != 0).collect(),
                    focus,
                };
                (tree.canonical(&prune!(hand, tree)), tree.canonical(prune!(sol, tree).values()))
            }
            _ => panic!("unknown case tag {tag}"),
        };
        assert_eq!(nums.next(), None);
        println!("{hand}\t{generated}");
    }
}

fn show(values: &[i64]) -> String {
    let values = values.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    format!("[{values}]")
}

fn perf(rounds: usize) {
    fn time<T: Output>(calls: usize, mut call: impl FnMut() -> T) -> f64 {
        let start = Instant::now();
        for _ in 0..calls {
            let out = call();
            black_box(out.values());
        }
        start.elapsed().as_secs_f64() * 1e9 / calls as f64
    }
    for (cell, tree, calls) in [("M", Tree::sample(16, false), 100_000),
                                ("L", Tree::sample(4096, true), 100)] {
        assert_eq!(prune!(hand, tree).values(), prune!(sol, tree).values());
        let hand = || time(calls, || prune!(hand, black_box(&tree)));
        let pruv = || time(calls, || prune!(sol, black_box(&tree)));
        for round in 0..rounds {
            let (a, b) = if round % 2 == 0 { (hand(), pruv()) } else {
                let b = pruv();
                (hand(), b)
            };
            let order = if round % 2 == 0 { "hand first" } else { "Pruv first" };
            println!("prune {cell} round {} ({order}): hand {a:.1} ns/call, Pruv {b:.1} ns/call", round + 1);
        }
    }
}

fn main() {
    let args: Vec<_> = env::args().collect();
    match args[1].as_str() {
        "cases" => cases(&args[2]),
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("unknown mode"),
    }
}
