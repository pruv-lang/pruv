@SOLUTION@

use std::{env, fs, hint::black_box, time::Instant};

type Column = @COLUMN@;

fn column(values: Vec<i64>) -> Column {
    @CONVERT@
}

fn moved(cols: [Column; 6], source: i64, target: i64, edge: i64) -> Result<sol::Tree, i64> {
    let [kind, dir, size_a, a, b, pane] = cols;
    sol::move_leaf(kind, dir, size_a, a, b, pane, source, target, edge)
}

fn canonical(t: &sol::Tree) -> (String, Vec<i64>) {
    fn visit(t: &sol::Tree, node: usize, ids: &mut Vec<i64>) -> String {
        if t.kind[node] == 0 {
            assert_eq!((t.dir[node], t.size_a[node], t.a[node], t.b[node]), (0, 0, -1, -1));
            ids.push(t.pane[node]);
            return format!("L{}", t.pane[node]);
        }
        assert_eq!((t.kind[node], t.pane[node]), (1, -1));
        let a = t.a[node] as usize;
        let b = t.b[node] as usize;
        assert!(a < node && b < node);
        format!("S{}:{}({},{})", t.dir[node], t.size_a[node], visit(t, a, ids), visit(t, b, ids))
    }
    let n = t.kind.len();
    assert_eq!([t.dir.len(), t.size_a.len(), t.a.len(), t.b.len(), t.pane.len()], [n; 5]);
    let mut ids = Vec::new();
    let tree = visit(t, n - 1, &mut ids);
    ids.sort_unstable();
    (tree, ids)
}

fn cases(path: &str) {
    for line in fs::read_to_string(path).unwrap().lines() {
        let mut words = line.split_whitespace();
        let tag = words.next().unwrap();
        let mut values = words.map(|word| word.parse::<i64>().unwrap());
        if tag == "E" {
            let args: Vec<i64> = values.collect();
            println!("{}", sol::edge_at(args[0], args[1], args[2], args[3]));
            continue;
        }
        let n = values.next().unwrap() as usize;
        let source = values.next().unwrap();
        let target = values.next().unwrap();
        let edge = values.next().unwrap();
        let cols: [Vec<i64>; 6] = std::array::from_fn(|_| values.by_ref().take(n).collect());
        if tag == "M" {
            let mut ids: Vec<_> = (0..n).filter(|&i| cols[0][i] == 0).map(|i| cols[5][i]).collect();
            ids.sort_unstable();
            match moved(cols.map(column), source, target, edge) {
                Ok(tree) => {
                    let (shape, moved_ids) = canonical(&tree);
                    assert_eq!(ids, moved_ids, "leaf multiset for {line}");
                    println!("{shape}");
                }
                Err(code) => println!("E{code}"),
            }
        } else {
            assert_eq!(tag, "D");
            let [kind, dir, size_a, a, b, pane] = cols.map(column);
            let has_box = values.next().unwrap() != 0;
            let width = values.next().unwrap();
            let height = values.next().unwrap();
            let divider = values.next().unwrap();
            println!("{}", i64::from(sol::dock_fits(kind, dir, size_a, a, b, pane,
                source, target, edge, has_box, width, height, divider)));
        }
        assert_eq!(values.next(), None);
    }
}

fn sample(leaves: i64) -> [Vec<i64>; 6] {
    fn append(cols: &mut [Vec<i64>; 6], first: i64, count: i64) -> i64 {
        let row = if count == 1 {
            [0, 0, 0, -1, -1, first]
        } else {
            let half = count / 2;
            let a = append(cols, first, half);
            let b = append(cols, first + half, count - half);
            [1, 1 + count % 2, 500000, a, b, -1]
        };
        let node = cols[0].len() as i64;
        for (col, value) in cols.iter_mut().zip(row) {
            col.push(value);
        }
        node
    }
    let mut cols = std::array::from_fn(|_| Vec::new());
    append(&mut cols, 0, leaves);
    cols
}

fn perf() {
    for (label, leaves, count) in [("M", 8, 20000), ("L", 64, 4000)] {
        let template = sample(leaves);
        let inputs: Vec<_> = (0..count).map(|_| template.clone().map(column)).collect();
        let start = Instant::now();
        for cols in inputs {
            let result = moved(black_box(cols), black_box(0), black_box(leaves - 1), black_box(3));
            assert!(black_box(result).is_ok());
        }
        println!("move_leaf {label} {:.1} ns/call", start.elapsed().as_secs_f64() * 1e9 / count as f64);
    }
    let count = 200000;
    let start = Instant::now();
    for i in 0..count {
        black_box(sol::edge_at(black_box(i % 600), black_box(17), black_box(600), black_box(400)));
    }
    println!("edge_at M {:.1} ns/call", start.elapsed().as_secs_f64() * 1e9 / count as f64);
}

fn main() {
    let args: Vec<_> = env::args().collect();
    match args[1].as_str() {
        "cases" => cases(&args[2]),
        "perf" => perf(),
        _ => panic!("unknown mode"),
    }
}
