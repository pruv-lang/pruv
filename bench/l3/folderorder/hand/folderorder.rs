// LMAP-ACH hand Rust: `sortedFolders` and the check and plan half of `reorderSessionFolders` of
// src/backend/session-folder-order.ts at Lair dc75b4738. root.pruv follows it fn by fn. Folders come in Map iteration
// order; results are folder indices; the host keeps the records, the WireError texts and the save / set / changed side
// effects. Texts compare by bytes (ICU localeCompare is KD-1).
use std::cmp::Ordering;
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct Folder {
    pub id: String,
    pub created_at: String,
    pub order: Option<i64>,
}

#[derive(Clone, Copy, Debug)]
pub enum Reject {
    NotFound(usize),
    Duplicate(usize),
}

// Planned(order, changed): the new order (position = the new `order`) and the folders the save loop writes, in save
// order. NotFound / Duplicate carry the position in `folder_ids` that throws.
#[derive(Clone, Debug)]
pub enum Reorder {
    Planned(Vec<usize>, Vec<usize>),
    NotFound(usize),
    Duplicate(usize),
}

fn order_key(o: Option<i64>) -> i64 {
    match o {
        Some(v) => v,
        None => 0,
    }
}

// the sortedFolders comparator is > 0: folders with an order first, by order, then createdAt, then id
fn sorts_after(folders: &[Folder], a: usize, b: usize) -> bool {
    let fa = &folders[a];
    let fb = &folders[b];
    let has_a = fa.order.is_some();
    let has_b = fb.order.is_some();
    if has_a != has_b {
        return !has_a;
    }
    let oa = order_key(fa.order);
    let ob = order_key(fb.order);
    if oa != ob {
        return oa > ob;
    }
    let c = fa.created_at.as_bytes().cmp(fb.created_at.as_bytes());
    if c != Ordering::Equal {
        return c == Ordering::Greater;
    }
    fa.id.as_bytes().cmp(fb.id.as_bytes()) == Ordering::Greater
}

// Array.prototype.sort is stable: a bottom-up merge sort of folder indices, the left run first on ties
fn stable_order(order_in: Vec<usize>, folders: &[Folder]) -> Vec<usize> {
    let n = order_in.len();
    let mut src = order_in;
    let mut width = 1;
    while width < n {
        let mut dst: Vec<usize> = Vec::with_capacity(n);
        let mut lo = 0;
        while lo < n {
            let mut mid = n;
            if width < n - lo {
                mid = lo + width;
            }
            let mut hi = n;
            if width < n - mid {
                hi = mid + width;
            }
            let mut i = lo;
            let mut j = mid;
            while i < mid || j < hi {
                if j >= hi || (i < mid && !sorts_after(folders, src[i], src[j])) {
                    dst.push(src[i]);
                    i += 1;
                } else {
                    dst.push(src[j]);
                    j += 1;
                }
            }
            lo = hi;
        }
        src = dst;
        width *= 2;
    }
    src
}

// sortedFolders: folder indices in sorted order
pub fn sorted_folders(folders: &[Folder]) -> Vec<usize> {
    let n = folders.len();
    let mut all: Vec<usize> = Vec::with_capacity(n);
    let mut i = 0;
    while i < n {
        all.push(i);
        i += 1;
    }
    stable_order(all, folders)
}

// the reorderSessionFolders check loop: Ok with the picked folder indices in `picked` (and marked in `seen`), or the
// first throwing position
fn check(folders: &[Folder], folder_ids: &[String], seen: &mut [bool], picked: &mut Vec<usize>) -> Result<(), Reject> {
    let n = folders.len();
    let mut index: HashMap<&str, usize> = HashMap::new();
    let mut i = 0;
    while i < n {
        index.insert(folders[i].id.as_str(), i);
        i += 1;
    }
    picked.reserve(n);
    let mut p = 0;
    while p < folder_ids.len() {
        match index.get(folder_ids[p].as_str()) {
            None => return Err(Reject::NotFound(p)),
            Some(&f) => {
                if seen[f] {
                    return Err(Reject::Duplicate(p));
                }
                seen[f] = true;
                picked.push(f);
            }
        }
        p += 1;
    }
    Ok(())
}

// the picked folders, then the rest in sorted order; a folder is saved unless its stored order is its new position
pub fn reorder_plan(folders: &[Folder], folder_ids: &[String]) -> Reorder {
    let n = folders.len();
    let mut seen = vec![false; n];
    let mut next: Vec<usize> = Vec::new();
    match check(folders, folder_ids, &mut seen, &mut next) {
        Ok(()) => {}
        Err(e) => match e {
            Reject::NotFound(at) => return Reorder::NotFound(at),
            Reject::Duplicate(at) => return Reorder::Duplicate(at),
        },
    }
    let sorted = sorted_folders(folders);
    let mut q = 0;
    while q < sorted.len() {
        let f = sorted[q];
        if !seen[f] {
            next.push(f);
        }
        q += 1;
    }
    let mut changed: Vec<usize> = Vec::new();
    let mut p = 0;
    while p < next.len() {
        let f = next[p];
        let folder = &folders[f];
        let same = match folder.order {
            Some(v) => v >= 0 && v as usize == p,
            None => false,
        };
        if !same {
            changed.push(f);
        }
        p += 1;
    }
    Reorder::Planned(next, changed)
}
