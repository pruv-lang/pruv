use super::*;

fn to_drafts(rows: &[Draft]) -> Vec<sol::Draft> {
    rows.iter().map(|row| sol::Draft {
        key: row.key.clone(),
        name: row.name.clone(),
        text: row.text.clone(),
        version: row.version.clone(),
    }).collect()
}

fn to_lives(rows: &[LiveEd]) -> Vec<sol::LiveEd> {
    rows.iter().map(|row| sol::LiveEd {
        abs: row.abs.clone(),
        name: row.name.clone(),
        dirty: row.dirty,
    }).collect()
}

pub(super) fn evaluate(case: &Case) -> Output {
    match case {
        Case::Path(a, b, dir, linux) => Output::Bool(sol::path_within(a, b, *dir, *linux)),
        Case::Move(rows, from, to, dir, linux) => {
            let result = sol::move_drafts(to_drafts(rows), from, to, *dir, *linux);
            Output::Drafts(result.into_iter().map(|row| Draft {
                key: row.key, name: row.name, text: row.text, version: row.version,
            }).collect())
        }
        Case::Paths(keys, lives) => Output::Strings(sol::unsaved_paths(keys, &to_lives(lives))),
        Case::Files(rows, lives) => Output::Strings(sol::unsaved_files(&to_drafts(rows), &to_lives(lives))),
        Case::Live(lives, abs, linux) => Output::Bool(sol::live_editor_on(lives, abs, *linux)),
    }
}
