// Hand Rust form of root.pruv, function by function (src/backend/sync-owner.ts at Lair dc75b4738).

#[derive(Clone, Copy)]
pub struct Candidate { pub path_len: usize, pub within: bool }
#[derive(Clone, Copy)]
pub enum Owner { Unsynced, Device(bool), Previous, Other }
#[derive(Clone, Copy)]
pub struct Row { pub temporary: bool, pub terminal: bool, pub owner: Owner }
#[derive(Clone, Copy)]
pub enum Stamp { Skip, Write }

// The longest containing project, the first of equal lengths.
pub fn home_pick(projects: &[Candidate]) -> Option<usize> {
    let n = projects.len();
    let mut best: Option<usize> = None;
    let mut best_len = 0;
    let mut i = 0;
    while i < n {
        let c = &projects[i];
        if c.within {
            match best {
                None => { best = Some(i); best_len = c.path_len; }
                Some(_) => { if c.path_len > best_len { best = Some(i); best_len = c.path_len; } }
            }
        }
        i += 1;
    }
    best
}

// One session: write the owner stamp or leave the session alone.
pub fn stamp(temporary: bool, terminal: bool, owner: Owner) -> Stamp {
    if temporary || terminal { return Stamp::Skip; }
    match owner {
        Owner::Unsynced => Stamp::Write,
        Owner::Device(name_same) => {
            if name_same { return Stamp::Skip; }
            Stamp::Write
        }
        Owner::Previous => Stamp::Write,
        Owner::Other => Stamp::Skip,
    }
}

// The verdicts of every session of one call.
pub fn stamp_batch(rows: &[Row]) -> Vec<Stamp> {
    let n = rows.len();
    let mut out: Vec<Stamp> = Vec::with_capacity(n);
    let mut k = 0;
    while k < n {
        let r = &rows[k];
        out.push(stamp(r.temporary, r.terminal, r.owner));
        k += 1;
    }
    out
}
