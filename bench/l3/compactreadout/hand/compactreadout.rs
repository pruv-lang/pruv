#[derive(Clone, Copy)]
enum Observed {
    Missing,
    Null,
    Number(f64),
    Other,
}

#[derive(Clone, Copy)]
struct SnapshotFields {
    present: bool,
    modern: Observed,
    legacy: Observed,
}

pub struct Readout {
    pub present: bool,
    pub value: f64,
}

fn legacy_threshold(percent: f64) -> Option<f64> {
    let table = [(50.0, 150_000.0), (70.0, 250_000.0)];
    for entry in table {
        if percent == entry.0 {
            return Some(entry.1);
        }
    }
    None
}

fn global_auto_compact(snapshot: SnapshotFields) -> Option<f64> {
    if !snapshot.present {
        return None;
    }
    match snapshot.modern {
        Observed::Number(value) => Some(value),
        Observed::Missing => match snapshot.legacy {
            Observed::Number(percent) => legacy_threshold(percent),
            _ => None,
        },
        _ => None,
    }
}

fn inherited_auto_compact(
    snapshot: SnapshotFields,
    parent: Observed,
    project: Observed,
) -> Option<f64> {
    match parent {
        Observed::Null => return None,
        Observed::Number(value) => return Some(value),
        _ => {}
    }
    if let Observed::Number(value) = project {
        if value == 0.0 {
            return None;
        }
        if value > 0.0 {
            return Some(value);
        }
    }
    global_auto_compact(snapshot)
}

fn effective_auto_compact(
    snapshot: SnapshotFields,
    own: Observed,
    summary: Observed,
) -> Option<f64> {
    let raw = match own {
        Observed::Missing => summary,
        _ => own,
    };
    match raw {
        Observed::Null => None,
        Observed::Number(value) => Some(value),
        _ => global_auto_compact(snapshot),
    }
}

fn observe(kind: i64, value: f64) -> Observed {
    if kind == 0 {
        return Observed::Missing;
    }
    if kind == 1 {
        return Observed::Null;
    }
    if kind == 2 {
        return Observed::Number(value);
    }
    Observed::Other
}

fn snapshot(present: bool, modern_kind: i64, modern: f64, legacy_kind: i64, legacy: f64) -> SnapshotFields {
    SnapshotFields { present, modern: observe(modern_kind, modern), legacy: observe(legacy_kind, legacy) }
}

fn flatten(result: Option<f64>) -> Readout {
    match result {
        Some(value) => Readout { present: true, value },
        None => Readout { present: false, value: 0.0 },
    }
}

pub fn read_global(present: bool, modern_kind: i64, modern: f64, legacy_kind: i64, legacy: f64) -> Readout {
    flatten(global_auto_compact(snapshot(present, modern_kind, modern, legacy_kind, legacy)))
}

pub fn read_inherited(
    present: bool, modern_kind: i64, modern: f64, legacy_kind: i64, legacy: f64,
    parent_kind: i64, parent: f64, project_kind: i64, project: f64,
) -> Readout {
    flatten(inherited_auto_compact(
        snapshot(present, modern_kind, modern, legacy_kind, legacy),
        observe(parent_kind, parent),
        observe(project_kind, project),
    ))
}

pub fn read_effective(
    present: bool, modern_kind: i64, modern: f64, legacy_kind: i64, legacy: f64,
    own_kind: i64, own: f64, summary_kind: i64, summary: f64,
) -> Readout {
    flatten(effective_auto_compact(
        snapshot(present, modern_kind, modern, legacy_kind, legacy),
        observe(own_kind, own),
        observe(summary_kind, summary),
    ))
}
