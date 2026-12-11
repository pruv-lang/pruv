mod hand;

use hand::{reconcile, Children};
use std::cell::Cell;
use std::io::{self, BufRead, BufWriter, Write};
use std::ptr;

struct Node(u8);

struct LiveList<'node> {
    rows: Vec<&'node Node>,
    focus: Option<&'node Node>,
    hidden: bool,
    effects: Vec<String>,
    reads: Cell<usize>,
}

impl<'node> Children<'node> for LiveList<'node> {
    type Node = Node;

    fn child(&self, index: usize) -> Option<&'node Node> {
        assert_eq!(index, self.reads.get());
        self.reads.set(index + 1);
        self.rows.get(index).copied()
    }

    fn insert_at(&mut self, index: usize, node: &'node Node) {
        let anchor = self.rows.get(index).copied();
        self.effects.push(format!("M{} >{}", node.0, label(anchor)));
        if let Some(position) = self.rows.iter().position(|row| ptr::eq(*row, node)) {
            self.rows.remove(position);
            if self.focus.is_some_and(|focused| ptr::eq(focused, node)) {
                self.focus = None;
            }
        }
        let destination = anchor.map_or(self.rows.len(), |before| {
            self.rows.iter().position(|row| ptr::eq(*row, before)).unwrap()
        });
        self.rows.insert(destination, node);
    }

    fn len(&self) -> usize {
        self.rows.len()
    }

    fn remove_last(&mut self) {
        let removed = self.rows.pop().unwrap();
        self.effects.push(format!("R{}", removed.0));
        if self.focus.is_some_and(|focused| ptr::eq(focused, removed)) {
            self.focus = None;
        }
    }

    fn close_context_menu(&mut self) {
        self.effects.push("C".into());
    }

    fn set_hidden(&mut self, hidden: bool) {
        self.effects.push(format!("H{}", u8::from(hidden)));
        self.hidden = hidden;
    }
}

fn label(node: Option<&Node>) -> String {
    node.map_or_else(|| "-".into(), |node| node.0.to_string())
}

fn main() -> io::Result<()> {
    let nodes: [Node; 32] = std::array::from_fn(|id| Node(id as u8));
    let mut out = BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut fields = line.split('|');
        let decode = |field: &str| -> Vec<&Node> {
            field.split_whitespace().map(|id| &nodes[id.parse::<usize>().unwrap()]).collect()
        };
        let mut list = LiveList {
            rows: decode(fields.next().unwrap()),
            focus: fields.next().unwrap().parse::<usize>().ok().map(|id| &nodes[id]),
            hidden: fields.next().unwrap() == "1",
            effects: Vec::new(),
            reads: Cell::new(0),
        };
        let desired = decode(fields.next().unwrap());
        reconcile(&mut list, &desired);
        assert_eq!(list.reads.get(), desired.len());
        let rows = list.rows.iter().map(|node| node.0.to_string()).collect::<Vec<_>>();
        writeln!(out, "{}|{}|{}|{}", rows.join(" "), label(list.focus),
                 u8::from(list.hidden), list.effects.join(";"))?;
    }
    out.flush()
}
