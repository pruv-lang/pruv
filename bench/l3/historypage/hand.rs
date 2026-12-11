use std::vec::IntoIter;

const HISTORY_FIRST: usize = 5;

pub struct Entry {
    pub identity: usize,
    pub version: String,
    pub text: String,
}

pub trait HistoryDom {
    type Group;
    type Button;

    fn make_group(&mut self, entry: &Entry, current: bool) -> Self::Group;
    fn replace_children(&mut self, groups: Vec<Self::Group>);
    fn append_older(&mut self, count: usize, activate: Older);
    fn replace_older(&mut self, button: &Self::Button, groups: Vec<Self::Group>);
}

pub struct Older {
    entries: IntoIter<Entry>,
    version: Option<String>,
}

fn render_group<D: HistoryDom>(dom: &mut D, entry: &Entry, version: Option<&str>) -> D::Group {
    dom.make_group(entry, version == Some(entry.version.as_str()))
}

impl Older {
    /// Render the retained suffix in its original order, using the captured version.
    pub fn activate<D: HistoryDom>(&self, dom: &mut D, button: &D::Button) {
        let groups = self.entries.as_slice().iter()
            .map(|entry| render_group(dom, entry, self.version.as_deref()))
            .collect();
        dom.replace_older(button, groups);
    }
}

/// Replace the initial children exactly once with min(5, n) groups.
/// Attach a deferred action exactly when there are n - min(5, n) rows left.
pub fn paginate<D: HistoryDom>(history: Vec<Entry>, version: Option<String>, dom: &mut D) {
    let mut entries = history.into_iter();
    let groups = entries.by_ref().take(HISTORY_FIRST)
        .map(|entry| render_group(dom, &entry, version.as_deref()))
        .collect();
    dom.replace_children(groups);
    if entries.len() != 0 {
        dom.append_older(entries.len(), Older { entries, version });
    }
}
