// LMAP-E hand Rust, piece 2: src/cli/lair.ts parseArgs at Lair 657ef63e.
// Tokens are UTF-8 and read as bytes; every split point is an ASCII byte, so byte offsets equal the TS UTF-16
// offsets at those points.
// Shape notes (kept the same in cli.pruv):
//   - Parsed values and error payloads are token indices into argv (Val { tok, lo, hi } = argv[tok][lo..hi]), not
//     &str, because Pruv cannot keep a view of a Vec<String> element in a field (LMAPE-G6).
//   - Insertion order of options is a Vec<Opt> (`seen`), because TS reports the first inserted option that the command
//     does not take.

// ------------------------------------------------------------------ cli/lair.ts parseArgs
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    Open,
    New,
    Send,
    Status,
    List,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Opt {
    DataDir,
    Engine,
    Model,
    Folder,
    Limit,
    Json,
    NoWait,
    Help,
    Version,
}

// A value: argv[tok][lo..hi] (hi = the token length).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Val {
    pub tok: usize,
    pub lo: usize,
    pub hi: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UsageError {
    // argv[tok][..end] is not a known option (also a flag given an inline value: end = whole token).
    UnknownOption { tok: usize, end: usize },
    // A known option the command does not take (TS: the same unknownOption message with the option name).
    NotForCommand(Opt),
    OptionDuplicate(Opt),
    OptionValue(Opt),
    NoCommand,
    UnknownCommand { tok: usize },
    DataDirEmpty,
    NeedSession,
    NeedText,
    ExtraArgument { tok: usize },
}

#[derive(Debug, PartialEq, Eq)]
pub struct Parsed {
    pub command: Command,
    pub json: bool,
    pub no_wait: bool,
    pub data_dir: Option<Val>,
    pub engine: Option<Val>,
    pub model: Option<Val>,
    pub folder: Option<Val>,
    pub limit: Option<Val>,
    // Token indices of the positionals after the command name.
    pub positionals: Vec<usize>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Help,
    Version,
    Run(Parsed),
    Usage(UsageError),
}

fn eq_at(t: &[u8], lo: usize, hi: usize, s: &str) -> bool {
    hi - lo == s.len() && &t[lo..hi] == s.as_bytes()
}

// The option named t[0..end], if any.
pub fn option_of(t: &str, end: usize) -> Option<Opt> {
    let b = t.as_bytes();
    if eq_at(b, 0, end, "--data-dir") {
        Some(Opt::DataDir)
    } else if eq_at(b, 0, end, "--engine") {
        Some(Opt::Engine)
    } else if eq_at(b, 0, end, "--model") {
        Some(Opt::Model)
    } else if eq_at(b, 0, end, "--folder") {
        Some(Opt::Folder)
    } else if eq_at(b, 0, end, "--limit") {
        Some(Opt::Limit)
    } else if eq_at(b, 0, end, "--json") {
        Some(Opt::Json)
    } else if eq_at(b, 0, end, "--no-wait") {
        Some(Opt::NoWait)
    } else if eq_at(b, 0, end, "--help") {
        Some(Opt::Help)
    } else if eq_at(b, 0, end, "--version") {
        Some(Opt::Version)
    } else {
        None
    }
}

pub fn starts_dashdash(t: &str) -> bool {
    let b = t.as_bytes();
    b.len() >= 2 && b[0] == 45 && b[1] == 45
}

// End of the option name: the first '=' when there is one (TS: equals > 0 on a "--" token), else the whole token.
pub fn equals_at(t: &str) -> usize {
    let b = t.as_bytes();
    let mut e = 0;
    while e < b.len() && b[e] != 61 {
        e += 1;
    }
    e
}

pub fn takes_value(o: Opt) -> bool {
    o == Opt::DataDir || o == Opt::Engine || o == Opt::Model || o == Opt::Folder || o == Opt::Limit
}

pub fn command_of(t: &str) -> Option<Command> {
    match t {
        "open" => Some(Command::Open),
        "new" => Some(Command::New),
        "send" => Some(Command::Send),
        "status" => Some(Command::Status),
        "list" => Some(Command::List),
        _ => None,
    }
}

// COMMAND_OPTIONS plus the common --json and --data-dir (--help and --version never get here).
pub fn command_takes(c: Command, o: Opt) -> bool {
    if o == Opt::Json || o == Opt::DataDir {
        return true;
    }
    match c {
        Command::New => o == Opt::Engine || o == Opt::Model || o == Opt::Folder || o == Opt::NoWait,
        Command::Send => o == Opt::NoWait,
        Command::List => o == Opt::Limit,
        _ => false,
    }
}

pub fn parse_args(argv: &[String]) -> Outcome {
    let mut seen: Vec<Opt> = Vec::with_capacity(9);
    let mut data_dir: Option<Val> = None;
    let mut engine: Option<Val> = None;
    let mut model: Option<Val> = None;
    let mut folder: Option<Val> = None;
    let mut limit: Option<Val> = None;
    let mut name: Option<usize> = None;
    let mut pos: Vec<usize> = Vec::with_capacity(argv.len());
    let mut literal = false;
    let mut i = 0;
    while i < argv.len() {
        let t = argv[i].as_bytes();
        let n = t.len();
        if literal || n == 0 || t[0] != 45 || n == 1 {
            if name.is_none() {
                name = Some(i);
            } else {
                pos.push(i);
            }
            i += 1;
            continue;
        }
        let long = t[1] == 45;
        if long && n == 2 {
            literal = true;
            i += 1;
            continue;
        }
        let mut end = n;
        if long {
            end = equals_at(&argv[i]);
        }
        let mut found = None;
        if long {
            found = option_of(&argv[i], end);
        }
        let o = match found {
            Some(o) => o,
            None => return Outcome::Usage(UsageError::UnknownOption { tok: i, end }),
        };
        if seen.contains(&o) {
            return Outcome::Usage(UsageError::OptionDuplicate(o));
        }
        if takes_value(o) {
            let v = if end < n {
                Val { tok: i, lo: end + 1, hi: n }
            } else {
                if i + 1 >= argv.len() {
                    return Outcome::Usage(UsageError::OptionValue(o));
                }
                if starts_dashdash(&argv[i + 1]) {
                    return Outcome::Usage(UsageError::OptionValue(o));
                }
                i += 1;
                Val { tok: i, lo: 0, hi: argv[i].len() }
            };
            match o {
                Opt::DataDir => data_dir = Some(v),
                Opt::Engine => engine = Some(v),
                Opt::Model => model = Some(v),
                Opt::Folder => folder = Some(v),
                _ => limit = Some(v),
            }
        } else if end < n {
            return Outcome::Usage(UsageError::UnknownOption { tok: i, end: n });
        }
        seen.push(o);
        i += 1;
    }
    if seen.contains(&Opt::Help) {
        return Outcome::Help;
    }
    if seen.contains(&Opt::Version) {
        return Outcome::Version;
    }
    let name = match name {
        Some(n) => n,
        None => return Outcome::Usage(UsageError::NoCommand),
    };
    let command = match command_of(&argv[name]) {
        Some(c) => c,
        None => return Outcome::Usage(UsageError::UnknownCommand { tok: name }),
    };
    let mut k = 0;
    while k < seen.len() {
        if !command_takes(command, seen[k]) {
            return Outcome::Usage(UsageError::NotForCommand(seen[k]));
        }
        k += 1;
    }
    if let Some(d) = data_dir {
        if d.lo == d.hi {
            return Outcome::Usage(UsageError::DataDirEmpty);
        }
    }
    let wanted = match command {
        Command::Send => 2,
        Command::New => 1,
        _ => 0,
    };
    let allowed = if command == Command::Open { 1 } else { wanted };
    if command == Command::Send && pos.is_empty() {
        return Outcome::Usage(UsageError::NeedSession);
    }
    if wanted > pos.len() {
        return Outcome::Usage(UsageError::NeedText);
    }
    if pos.len() > allowed {
        return Outcome::Usage(UsageError::ExtraArgument { tok: pos[allowed] });
    }
    Outcome::Run(Parsed {
        command,
        json: seen.contains(&Opt::Json),
        no_wait: seen.contains(&Opt::NoWait),
        data_dir,
        engine,
        model,
        folder,
        limit,
        positionals: pos,
    })
}
// ------------------------------------------------------------------ test drivers (same shape as the Pruv drivers)
// argv[k] = joined[ends[k-1]..ends[k]]; None when the offsets are not ordered char boundaries.
fn argv_of(joined: &str, ends: &[i64]) -> Option<Vec<String>> {
    let mut argv: Vec<String> = Vec::with_capacity(ends.len());
    let mut a = 0usize;
    let mut k = 0;
    while k < ends.len() {
        let b = ends[k];
        if b < a as i64 || b > joined.len() as i64 || !joined.is_char_boundary(b as usize) {
            return None;
        }
        let b = b as usize;
        argv.push(String::from(&joined[a..b]));
        a = b;
        k += 1;
    }
    Some(argv)
}

fn opt_code(o: Opt) -> i64 {
    match o {
        Opt::DataDir => 0,
        Opt::Engine => 1,
        Opt::Model => 2,
        Opt::Folder => 3,
        Opt::Limit => 4,
        Opt::Json => 5,
        Opt::NoWait => 6,
        Opt::Help => 7,
        Opt::Version => 8,
    }
}

fn put_val(out: &mut [i64], at: usize, v: Option<Val>) {
    match v {
        Some(x) => {
            out[at] = x.tok as i64;
            out[at + 1] = x.lo as i64;
        }
        None => {
            out[at] = -1;
            out[at + 1] = -1;
        }
    }
}

// Returns 0 help, 1 version, 2 run, 3 usage, -1 bad offsets or a short out (layout in cli.pruv).
pub fn parse_args_test(joined: &str, ends: &[i64], out: &mut [i64]) -> i64 {
    if out.len() < 14 + ends.len() {
        return -1;
    }
    let argv = match argv_of(joined, ends) {
        Some(a) => a,
        None => return -1,
    };
    match parse_args(&argv) {
        Outcome::Help => 0,
        Outcome::Version => 1,
        Outcome::Run(p) => {
            out[0] = match p.command {
                Command::Open => 0,
                Command::New => 1,
                Command::Send => 2,
                Command::Status => 3,
                Command::List => 4,
            };
            out[1] = p.json as i64;
            out[2] = p.no_wait as i64;
            put_val(out, 3, p.data_dir);
            put_val(out, 5, p.engine);
            put_val(out, 7, p.model);
            put_val(out, 9, p.folder);
            put_val(out, 11, p.limit);
            let n = p.positionals.len();
            if 14 + n > out.len() {
                return -1;
            }
            out[13] = n as i64;
            let mut k = 0;
            while k < n {
                out[14 + k] = p.positionals[k] as i64;
                k += 1;
            }
            2
        }
        Outcome::Usage(e) => {
            out[1] = -1;
            out[2] = -1;
            match e {
                UsageError::UnknownOption { tok, end } => {
                    out[0] = 0;
                    out[1] = tok as i64;
                    out[2] = end as i64;
                }
                UsageError::NotForCommand(o) => {
                    out[0] = 1;
                    out[1] = opt_code(o);
                }
                UsageError::OptionDuplicate(o) => {
                    out[0] = 2;
                    out[1] = opt_code(o);
                }
                UsageError::OptionValue(o) => {
                    out[0] = 3;
                    out[1] = opt_code(o);
                }
                UsageError::NoCommand => out[0] = 4,
                UsageError::UnknownCommand { tok } => {
                    out[0] = 5;
                    out[1] = tok as i64;
                }
                UsageError::DataDirEmpty => out[0] = 6,
                UsageError::NeedSession => out[0] = 7,
                UsageError::NeedText => out[0] = 8,
                UsageError::ExtraArgument { tok } => {
                    out[0] = 9;
                    out[1] = tok as i64;
                }
            }
            3
        }
    }
}
