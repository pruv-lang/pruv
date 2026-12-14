#[derive(Clone, Copy)]
pub struct Usage {
    pub input: f64,
    pub cached: Option<f64>,
    pub output: f64,
    pub written: Option<f64>,
}
#[derive(Clone)]
pub struct Account {
    pub id: String,
    pub name: String,
}
pub struct Execution {
    pub engine: Option<String>,
    pub account: Option<Account>,
    pub usage: Option<Usage>,
    pub usd: Option<f64>,
}
pub struct Attempt {
    pub status: String,
    pub started: bool,
    pub default_account: bool,
    pub models: Vec<String>,
    pub prior: Vec<Execution>,
    pub current: Execution,
}
pub struct Delegation {
    pub mode: String,
    pub status: String,
    pub role: Option<String>,
    pub current: Execution,
    pub prior: Vec<Execution>,
    pub attempts: Vec<Attempt>,
}
pub struct Turn {
    pub engine: Option<String>,
    pub copied: bool,
    pub imported: bool,
    pub dispatch: Option<String>,
    pub interruption: Option<String>,
    pub status: String,
    pub usage: Option<Usage>,
    pub usd: Option<f64>,
}
pub struct Compaction {
    pub kind: Option<String>,
    pub status: String,
    pub reused: Option<String>,
    pub new_work: bool,
    pub usage: Option<Usage>,
    pub usd: Option<f64>,
}
pub struct Session {
    pub turns: Vec<Turn>,
    pub saved: Vec<Row>,
    pub items: Vec<Delegation>,
    pub compactions: Vec<Compaction>,
}

#[derive(Clone, Copy, Default)]
pub struct Tally {
    pub runs: f64,
    pub known: f64,
    pub input: f64,
    pub cached: f64,
    pub output: f64,
    pub written: Option<f64>,
    pub usd: Option<f64>,
    pub priced: Option<f64>,
}
#[derive(Clone)]
pub struct Row {
    pub key: String,
    pub tally: Tally,
}
pub struct AccountRow {
    pub engine: String,
    pub account: Option<Account>,
    pub tally: Tally,
}
#[derive(Default)]
pub struct Groups {
    pub engines: Vec<Row>,
    pub roles: Vec<Row>,
    pub accounts: Vec<AccountRow>,
}
pub struct SessionUsage {
    pub direct: Vec<Row>,
    pub groups: Groups,
    pub summaries: Tally,
    pub compactions: f64,
}
pub struct Detail {
    pub runs: f64,
    pub known: f64,
    pub input: f64,
    pub cached: Option<f64>,
    pub output: f64,
    pub written: Option<f64>,
}

fn rounded(usd: f64) -> f64 {
    let x = usd * 1e6;
    let f = x.floor();
    (if x - f >= 0.5 { f + 1.0 } else { f }).copysign(x) / 1e6
}
fn add_usage(t: &mut Tally, u: Option<Usage>, usd: Option<f64>, write: bool) {
    t.runs += 1.;
    if let Some(u) = u {
        t.known += 1.;
        t.input += u.input;
        t.cached += u.cached.unwrap_or_default();
        t.output += u.output;
        if write {
            if let Some(n) = u.written {
                t.written = Some(t.written.unwrap_or_default() + n)
            }
        }
    }
    if let Some(c) = usd {
        t.usd = Some(rounded(t.usd.unwrap_or_default() + c));
        t.priced = Some(t.priced.unwrap_or_default() + 1.)
    }
}

fn copied_turn(t: &Turn) -> bool {
    t.copied || t.imported
}
fn running(s: &str) -> bool {
    matches!(s, "running" | "waiting-approval" | "stopping")
}
fn usage_row_of(t: &Turn, rows: &mut Vec<Row>) -> Option<usize> {
    let key = t.engine.as_deref()?;
    if copied_turn(t)
        || key.is_empty()
        || t.dispatch.as_deref() == Some("pending")
        || t.interruption.as_deref() == Some("app-exit")
        || running(&t.status)
    {
        return None;
    }
    let i = rows.iter().position(|r| r.key == key).unwrap_or_else(|| {
        rows.push(Row {
            key: key.into(),
            tally: Tally::default(),
        });
        rows.len() - 1
    });
    let row = &mut rows[i].tally;
    add_usage(row, t.usage, None, false);
    if let Some(c) = t.usd {
        let usd = rounded(c);
        row.usd = Some(match row.usd {
            Some(prev) => rounded(prev + usd),
            None => usd,
        });
        row.priced = Some(row.priced.unwrap_or_default() + 1.);
    }
    Some(i)
}
fn add_usage_row(rows: &mut Vec<Row>, line: &Row) {
    if let Some(r) = rows.iter_mut().find(|r| r.key == line.key) {
        let t = &mut r.tally;
        let l = &line.tally;
        t.runs += l.runs;
        t.known += l.known;
        t.input += l.input;
        t.cached += l.cached;
        t.output += l.output;
        if let Some(c) = l.usd {
            t.usd = Some(rounded(t.usd.unwrap_or_default() + c))
        }
        if let Some(n) = l.priced {
            t.priced = Some(t.priced.unwrap_or_default() + n)
        }
    } else {
        rows.push(line.clone())
    }
}
pub fn direct_usage_of(s: &Session) -> Vec<Row> {
    let mut rows: Vec<Row> = vec![];
    for line in &s.saved {
        if let Some(r) = rows.iter_mut().find(|r| r.key == line.key) {
            r.tally = line.tally
        } else {
            rows.push(line.clone())
        }
    }
    for t in &s.turns {
        usage_row_of(t, &mut rows);
    }
    rows
}
trait Visitor {
    fn visit(&mut self, e: &Execution, a: &Option<Account>, role: &Option<String>);
}
impl Visitor for Tally {
    fn visit(&mut self, e: &Execution, _: &Option<Account>, _: &Option<String>) {
        add_usage(self, e.usage, e.usd, true)
    }
}
fn complete(a: Option<f64>, b: Option<f64>) -> Option<f64> {
    Some(a? + b?)
}
impl Visitor for Detail {
    fn visit(&mut self, e: &Execution, _: &Option<Account>, _: &Option<String>) {
        self.runs += 1.;
        if let Some(u) = e.usage {
            self.known += 1.;
            self.input += u.input;
            self.output += u.output;
            self.cached = complete(self.cached, u.cached);
            self.written = complete(self.written, u.written);
        }
    }
}
fn record(rows: &mut Vec<Row>, key: &str, e: &Execution) {
    if let Some(r) = rows.iter_mut().find(|r| r.key == key) {
        add_usage(&mut r.tally, e.usage, e.usd, false);
        return;
    }
    let mut tally = Tally::default();
    add_usage(&mut tally, e.usage, e.usd, false);
    rows.push(Row {
        key: key.into(),
        tally,
    })
}
fn same_id(a: &Option<Account>, b: &Option<Account>) -> bool {
    a.as_ref().map_or("", |x| &x.id) == b.as_ref().map_or("", |x| &x.id)
}
fn record_account(rows: &mut Vec<AccountRow>, key: &str, a: &Option<Account>, e: &Execution) {
    if let Some(r) = rows
        .iter_mut()
        .find(|r| r.engine == key && same_id(&r.account, a))
    {
        add_usage(&mut r.tally, e.usage, e.usd, false);
        return;
    }
    let mut tally = Tally::default();
    add_usage(&mut tally, e.usage, e.usd, false);
    rows.push(AccountRow {
        engine: key.into(),
        account: a.clone(),
        tally,
    })
}
impl Visitor for Groups {
    fn visit(&mut self, e: &Execution, a: &Option<Account>, role: &Option<String>) {
        if let Some(key) = e.engine.as_deref().filter(|s| !s.is_empty()) {
            record(&mut self.engines, key, e);
            record(&mut self.roles, role.as_deref().unwrap_or("none"), e);
            record_account(&mut self.accounts, key, a, e);
        }
    }
}
fn attempt_live(a: &Attempt) -> bool {
    matches!(a.status.as_str(), "preparing" | "running")
}
fn inherit_account(a: &Attempt) -> bool {
    a.current.account.is_none() && !a.default_account && a.prior.is_empty()
}
fn usage_executions<V: Visitor>(d: &Delegation, v: &mut V) -> f64 {
    if d.mode == "command" {
        return 0.;
    }
    if d.mode != "write" {
        for e in &d.prior {
            v.visit(e, &e.account, &d.role)
        }
        if d.status == "running" {
            return 1.;
        }
        v.visit(&d.current, &d.current.account, &d.role);
        return 0.;
    }
    let mut live = 0.;
    for a in &d.attempts {
        for e in &a.prior {
            v.visit(e, &e.account, &d.role)
        }
        let e = &a.current;
        if attempt_live(a) {
            if a.started {
                live += 1.
            }
        } else if a.started
            || e.usage.is_some()
            || e.usd.is_some()
            || !a.models.is_empty()
            || a.status == "completed"
        {
            v.visit(
                e,
                if inherit_account(a) {
                    &d.current.account
                } else {
                    &e.account
                },
                &d.role,
            );
        }
    }
    live
}
pub fn delegation_usage_total(d: &Delegation) -> Option<Tally> {
    if d.mode == "command" {
        return None;
    }
    let mut t = Tally::default();
    usage_executions(d, &mut t);
    Some(t)
}
pub fn delegation_row_usage(d: &Delegation) -> Option<Detail> {
    let mut t = Detail {
        runs: 0.,
        known: 0.,
        input: 0.,
        output: 0.,
        cached: Some(0.),
        written: Some(0.),
    };
    let live = usage_executions(d, &mut t);
    if t.known == 0. {
        return None;
    }
    t.runs += live;
    Some(t)
}
pub fn usage_of(s: &Session) -> SessionUsage {
    let direct = direct_usage_of(s);
    let mut groups = Groups::default();
    for d in &s.items {
        usage_executions(d, &mut groups);
    }
    finish(s, direct, groups)
}
fn finish(s: &Session, direct: Vec<Row>, groups: Groups) -> SessionUsage {
    let mut summaries = Tally::default();
    let mut compactions = 0.;
    for c in &s.compactions {
        if c.status != "completed" {
            continue;
        }
        if c.kind.as_deref() != Some("summary") {
            compactions += 1.;
        } else if c.reused.as_deref().unwrap_or("").is_empty() && !c.new_work {
            add_usage(&mut summaries, c.usage, c.usd, false)
        }
    }
    SessionUsage {
        direct,
        groups,
        summaries,
        compactions,
    }
}

// Judge access to internal functions.
pub fn observe_turn(t: &Turn) -> Vec<Row> {
    let mut rows = vec![];
    usage_row_of(t, &mut rows);
    rows
}
pub fn observe_merged(s: &Session) -> Vec<Row> {
    let mut rows = vec![];
    for r in &s.saved {
        add_usage_row(&mut rows, r);
    }
    rows
}
pub fn observe_account(d: &Delegation, a: &Attempt) -> Option<Account> {
    if inherit_account(a) {
        d.current.account.clone()
    } else {
        a.current.account.clone()
    }
}
