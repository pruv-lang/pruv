mod hand;
use hand::{Entry, HistoryDom, Older, paginate};
use std::io::{self, BufRead};

#[derive(PartialEq, Eq, Clone, Copy)]
enum Node {
    Group(usize),
    Older,
}

impl Node {
    fn label(self) -> String {
        match self {
            Self::Group(identity) => identity.to_string(),
            Self::Older => "B".into(),
        }
    }
}

#[derive(Default)]
struct Dom {
    events: Vec<String>,
    children: Vec<Node>,
    action: Option<Older>,
}

impl Dom {
    fn emit_rows(&mut self, event: &str, rows: &[Node]) {
        let ids = rows.iter().map(|node| node.label()).collect::<Vec<_>>().join(",");
        self.events.push(format!("{event},{ids}"));
    }

    fn click(&mut self) {
        if let Some(action) = self.action.take() {
            action.activate(self, &Node::Older);
        }
    }

    fn observe_children(&mut self) {
        let ids = self.children.iter().map(|node| node.label()).collect::<Vec<_>>().join(",");
        self.events.push(format!("C,{ids}"));
    }
}

impl HistoryDom for Dom {
    type Group = Node;
    type Button = Node;

    fn make_group(&mut self, entry: &Entry, current: bool) -> Node {
        self.events.push(format!("G,{},{},{},{}", entry.identity,
                                 encode(&entry.version), encode(&entry.text), u8::from(current)));
        Node::Group(entry.identity)
    }

    fn replace_children(&mut self, groups: Vec<Node>) {
        self.emit_rows("R", &groups);
        self.children = groups;
    }

    fn append_older(&mut self, count: usize, activate: Older) {
        self.events.push(format!("T,settingsPanels.rn.olderVersions,{count}"));
        self.events.push(format!("A,button,sv2-link rn-more rn-older,button,{count}"));
        self.children.push(Node::Older);
        self.action = Some(activate);
    }

    fn replace_older(&mut self, button: &Node, groups: Vec<Node>) {
        self.emit_rows("O", &groups);
        let index = self.children.iter().position(|child| child == button).unwrap();
        self.children.splice(index..=index, groups);
    }
}

fn encode(text: &str) -> String {
    use std::fmt::Write;
    let mut hex = String::from("x");
    for byte in text.bytes() {
        write!(&mut hex, "{byte:02x}").unwrap();
    }
    hex
}

fn decode(hex: &str) -> String {
    let hex = hex.strip_prefix('x').unwrap();
    let bytes = (0..hex.len()).step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn main() {
    for row in io::stdin().lock().lines() {
        let row = row.unwrap();
        let mut fields = row.split_whitespace();
        let version = fields.next().filter(|&field| field != "-").map(decode);
        let click = fields.next().unwrap() == "1";
        let count: usize = fields.next().unwrap().parse().unwrap();
        let history = (0..count).map(|_| Entry {
            identity: fields.next().unwrap().parse().unwrap(),
            version: decode(fields.next().unwrap()),
            text: decode(fields.next().unwrap()),
        }).collect();
        assert!(fields.next().is_none());

        let mut dom = Dom::default();
        paginate(history, version, &mut dom);
        dom.observe_children();
        if click {
            dom.click();
        }
        dom.observe_children();
        println!("{}", dom.events.join(";"));
    }
}
