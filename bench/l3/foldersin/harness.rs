#![allow(dead_code)]
#[path = "@HAND@"]
mod hand;
#[cfg(pruv)]
#[path = "@SOL@"]
mod compiled;
#[cfg(pruv)]
use compiled as selected;
#[cfg(not(pruv))]
use hand as selected;

use std::io::{self, BufRead, Write};

struct Words<'a>(std::str::SplitWhitespace<'a>);

impl Words<'_> {
    fn number<T: std::str::FromStr>(&mut self) -> T {
        self.0.next().unwrap().parse().ok().unwrap()
    }
    fn flag(&mut self) -> bool {
        self.number::<u8>() != 0
    }
    fn text(&mut self) -> String {
        fn nibble(b: u8) -> u8 {
            match b {
                b'0'..=b'9' => b - b'0',
                b'a'..=b'f' => b - b'a' + 10,
                _ => panic!("bad hex"),
            }
        }
        let token = self.0.next().unwrap().as_bytes();
        if token == b"-" { return String::new(); }
        assert_eq!(token.len() % 2, 0);
        String::from_utf8(token.chunks_exact(2)
            .map(|pair| (nibble(pair[0]) << 4) | nibble(pair[1])).collect()).unwrap()
    }
    fn numbers(&mut self) -> Vec<i64> {
        (0..self.number::<usize>()).map(|_| self.number()).collect()
    }
    fn list(&mut self) -> Vec<String> {
        (0..self.number::<usize>()).map(|_| self.text()).collect()
    }
}

#[cfg(pruv)]
use compiled::NameVerdict;
#[cfg(not(pruv))]
use hand::NameVerdict;

fn reply(out: &mut impl Write, result: NameVerdict) -> io::Result<()> {
    if result.code == 1 {
        writeln!(out, "1 {} {}", result.start, result.end)
    } else {
        writeln!(out, "{}", result.code)
    }
}

fn main() -> io::Result<()> {
    #[cfg(pruv)]
    if std::env::args().nth(1).as_deref() == Some("perf") {
        perf();
        return Ok(());
    }
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut words = Words(line.split_whitespace());
        match words.0.next().unwrap() {
            "create_session_folder_verdict" => {
                let text = words.text();
                let is_string = words.flag();
                let kind = words.number::<i64>();
                let path = words.text();
                let path_string = words.flag();
                let is_absolute = words.flag();
                let trust = words.number::<i64>();
                reply(&mut out, selected::create_session_folder_verdict(&text, is_string, kind, &path, path_string, is_absolute, trust))?
            }
            "set_session_folder_path_verdict" => {
                let id = words.text();
                let kind = words.number::<i64>();
                let path = words.text();
                let is_string = words.flag();
                let is_absolute = words.flag();
                let trust = words.number::<i64>();
                writeln!(out, "{}", selected::set_session_folder_path_verdict(&id, kind, &path, is_string, is_absolute, trust))?
            }
            "rename_session_folder_verdict" => {
                let id = words.text();
                let text = words.text();
                let is_string = words.flag();
                reply(&mut out, selected::rename_session_folder_verdict(&id, &text, is_string))?
            }
            "reorder_session_folders_verdict" => {
                let is_array = words.flag();
                let ids = words.list();
                writeln!(out, "{}", selected::reorder_session_folders_verdict(is_array, &ids))?
            }
            "map_imported_folders_verdict" => {
                let is_array = words.flag();
                let trust_boolean = words.flag();
                let ids = words.list();
                let paths = words.list();
                let facts = words.numbers();
                let absolute = words.numbers();
                writeln!(out, "{}", selected::map_imported_folders_verdict(is_array, trust_boolean, &ids, &paths, &facts, &absolute))?
            }
            "set_project_folders_verdict" => {
                let id = words.text();
                let is_array = words.flag();
                let paths = words.list();
                let facts = words.numbers();
                writeln!(out, "{}", selected::set_project_folders_verdict(&id, is_array, &paths, &facts))?
            }
            "relocate_project_verdict" => {
                let id = words.text();
                let path = words.text();
                let is_string = words.flag();
                let is_absolute = words.flag();
                let expect = words.number::<i64>();
                let plan = words.number::<i64>();
                let trust = words.number::<i64>();
                let broad = words.number::<i64>();
                let dry_run = words.number::<i64>();
                writeln!(out, "{}", selected::relocate_project_verdict(&id, &path, is_string, is_absolute, expect, plan, trust, broad, dry_run))?
            }
            "rename_project_verdict" => {
                let id = words.text();
                let name = words.text();
                let is_string = words.flag();
                let expect = words.number::<i64>();
                let plan = words.number::<i64>();
                let dry_run = words.number::<i64>();
                writeln!(out, "{}", selected::rename_project_verdict(&id, &name, is_string, expect, plan, dry_run))?
            }
            "relocate_session_verdict" => {
                let session = words.text();
                let path_kind = words.number::<i64>();
                let path = words.text();
                let is_absolute = words.flag();
                let no_folder = words.number::<i64>();
                let expect_kind = words.number::<i64>();
                let expect = words.text();
                let expect_absolute = words.flag();
                let project_kind = words.number::<i64>();
                let project = words.text();
                let undo_kind = words.number::<i64>();
                let undo = words.text();
                writeln!(out, "{}", selected::relocate_session_verdict(&session, path_kind, &path, is_absolute, no_folder, expect_kind, &expect, expect_absolute, project_kind, &project, undo_kind, &undo))?
            }
            "move_session_folder_verdict" => {
                let session = words.text();
                let kind = words.number::<i64>();
                let id = words.text();
                writeln!(out, "{}", selected::move_session_folder_verdict(&session, kind, &id))?
            }
            "set_session_project_verdict" => {
                let session = words.text();
                let kind = words.number::<i64>();
                let id = words.text();
                writeln!(out, "{}", selected::set_session_project_verdict(&session, kind, &id))?
            }
            "add_project_verdict" => {
                let path = words.text();
                let is_string = words.flag();
                let is_absolute = words.flag();
                let trust = words.number::<i64>();
                writeln!(out, "{}", selected::add_project_verdict(&path, is_string, is_absolute, trust))?
            }
            "set_folder_root_verdict" => {
                let path = words.text();
                let is_string = words.flag();
                let is_absolute = words.flag();
                writeln!(out, "{}", selected::set_folder_root_verdict(&path, is_string, is_absolute))?
            }
            "inspect_folder_scope_verdict" => {
                let path = words.text();
                let is_string = words.flag();
                let is_absolute = words.flag();
                writeln!(out, "{}", selected::inspect_folder_scope_verdict(&path, is_string, is_absolute))?
            }
            "folder_status_verdict" => {
                let path = words.text();
                let is_string = words.flag();
                let is_absolute = words.flag();
                writeln!(out, "{}", selected::folder_status_verdict(&path, is_string, is_absolute))?
            }
            "set_workspace_verdict" => {
                let path = words.text();
                let is_string = words.flag();
                writeln!(out, "{}", selected::set_workspace_verdict(&path, is_string))?
            }
            "remove_session_folder_verdict" => {
                let id = words.text();
                writeln!(out, "{}", selected::remove_session_folder_verdict(&id))?
            }
            "remove_project_verdict" => {
                let id = words.text();
                writeln!(out, "{}", selected::remove_project_verdict(&id))?
            }
            "inspect_imported_folders_verdict" => {
                writeln!(out, "{}", selected::inspect_imported_folders_verdict())?
            }
            "list_chat_folder_projects_verdict" => {
                writeln!(out, "{}", selected::list_chat_folder_projects_verdict())?
            }
            other => panic!("unknown entry: {other}"),
        }
        assert!(words.0.next().is_none());
    }
    Ok(())
}

#[cfg(pruv)]
fn perf() {
    use std::hint::black_box;
    use std::time::Instant;

    fn measure<T: PartialEq + std::fmt::Debug>(
        label: &str, count: usize, hand: impl Fn() -> T, pruv: impl Fn() -> T,
    ) {
        assert_eq!(hand(), pruv(), "{label}");
        let mut totals = [0.0; 2];
        for round in 0..4 {
            for offset in 0..2 {
                let implementation = (round + offset) % 2;
                let start = Instant::now();
                for _ in 0..count {
                    if implementation == 0 { black_box(hand()); }
                    else { black_box(pruv()); }
                }
                totals[implementation] += start.elapsed().as_secs_f64();
            }
        }
        println!("{label}: {:.2}x hand (smoke only, owed to REMEAS-n)", totals[1] / totals[0]);
    }

    let name = format!("{}😀{}", " ".repeat(4096), "\u{3000}".repeat(4096));
    let path = format!("/{}", "é".repeat(8191));
    let id = "abcdef00-0000-0000-0000-000000000000";
    let ids = vec![id.to_owned(); 1000];
    measure("folder_name_code L", 200,
        || { let r = hand::folder_name_code(black_box(&name), true); (r.code, r.start, r.end) },
        || { let r = selected::folder_name_code(black_box(&name), true); (r.code, r.start, r.end) });
    measure("status_path_ok L", 200,
        || hand::status_path_ok(black_box(&path), true),
        || selected::status_path_ok(black_box(&path), true));
    measure("reorder_session_folders L", 200,
        || hand::reorder_session_folders_verdict(true, black_box(&ids)),
        || selected::reorder_session_folders_verdict(true, black_box(&ids)));
    measure("remove_project tiny", 30_000,
        || hand::remove_project_verdict(black_box(id)),
        || selected::remove_project_verdict(black_box(id)));
}
