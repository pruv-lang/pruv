use super::*;
use sol::pruv_elements as pe;
use sol::pruv_owned::PruvOwned;

fn owned(text: &str) -> PruvOwned<u8> {
    PruvOwned::from_slice(text.as_bytes())
}

fn back(text: &PruvOwned<u8>) -> String {
    String::from_utf8(text.as_slice().to_vec()).unwrap()
}

fn to_drafts(rows: &[Draft]) -> PruvOwned<pe::Draft> {
    let mut out = PruvOwned::with_capacity(rows.len());
    for row in rows {
        out.push(pe::Draft {
            key: owned(&row.key),
            name: owned(&row.name),
            text: owned(&row.text),
            version: owned(&row.version),
        });
    }
    out
}

fn to_lives(rows: &[LiveEd]) -> PruvOwned<pe::LiveEd> {
    let mut out = PruvOwned::with_capacity(rows.len());
    for row in rows {
        out.push(pe::LiveEd {
            abs: owned(&row.abs),
            name: owned(&row.name),
            dirty: row.dirty,
        });
    }
    out
}

pub(super) fn evaluate(case: &Case) -> Output {
    match case {
        Case::Path(a, b, dir, linux) => Output::Bool(sol::path_within(a, b, *dir, *linux)),
        Case::Move(rows, from, to, dir, linux) => {
            let result = sol::move_drafts(to_drafts(rows), from, to, *dir, *linux);
            Output::Drafts(result.as_slice().iter().map(|row| Draft {
                key: back(&row.key), name: back(&row.name), text: back(&row.text), version: back(&row.version),
            }).collect())
        }
        Case::Paths(keys, lives) => Output::Strings(sol::unsaved_paths(keys, &to_lives(lives))),
        Case::Files(rows, lives) => Output::Strings(sol::unsaved_files(&to_drafts(rows), &to_lives(lives))),
        Case::Live(lives, abs, linux) => Output::Bool(sol::live_editor_on(lives, abs, *linux)),
    }
}
