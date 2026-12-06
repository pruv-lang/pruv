#[path = "hand/mcpin.rs"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod pruv;

struct Wire<'a>(std::str::SplitWhitespace<'a>);

impl Wire<'_> {
    fn string(&mut self) -> String {
        let word = self.0.next().unwrap();
        if word == "-" {
            return String::new();
        }
        let bytes = (0..word.len()).step_by(2)
            .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }

    fn int(&mut self) -> i64 {
        self.0.next().unwrap().parse().unwrap()
    }

    fn flag(&mut self) -> bool {
        self.int() == 1
    }
}

macro_rules! decide {
    ($lane:ident, $op:expr, $wire:ident) => {{
        match $op {
            "set-claude-user-mcp" => {
                let enabled = $wire.flag();
                $lane::set_claude_user_mcp_verdict(enabled)
            }
            "set-codex-user-mcp" => {
                let enabled = $wire.flag();
                $lane::set_codex_user_mcp_verdict(enabled)
            }
            "mcp-save" => {
                let server_is_object = $wire.flag();
                $lane::mcp_save_verdict(server_is_object)
            }
            "set-session-mcp" => {
                let session = $wire.string();
                let server = $wire.string();
                let off = $wire.flag();
                $lane::set_session_mcp_verdict(&session, &server, off)
            }
            "mcp-calls" => {
                let id = $wire.string();
                let limit_type = $wire.int();
                let is_int = $wire.flag();
                let limit = $wire.int();
                $lane::mcp_calls_verdict(&id, limit_type, is_int, limit)
            }
            "mcp-login-finish" => {
                let id = $wire.string();
                let url = $wire.string();
                $lane::mcp_login_finish_verdict(&id, &url)
            }
            "mcp-oauth-port" => {
                let change = $wire.int();
                $lane::mcp_oauth_port_verdict(change)
            }
            "mcp-delete" => {
                let id = $wire.string();
                $lane::mcp_delete_verdict(&id)
            }
            "mcp-get" => {
                let id = $wire.string();
                $lane::mcp_get_verdict(&id)
            }
            "mcp-mentionable" => {
                let session = $wire.string();
                let engine_ok = $wire.flag();
                let mode = $wire.int();
                let project_type = $wire.int();
                let project = $wire.string();
                $lane::mcp_mentionable_verdict(&session, engine_ok, mode, project_type, &project)
            }
            "mcp-test" => {
                let id = $wire.string();
                $lane::mcp_test_verdict(&id)
            }
            "mcp-login" => {
                let id = $wire.string();
                let language = $wire.int();
                $lane::mcp_login_verdict(&id, language)
            }
            "mcp-login-cancel" => {
                let id = $wire.string();
                $lane::mcp_login_cancel_verdict(&id)
            }
            "mcp-logout" => {
                let id = $wire.string();
                $lane::mcp_logout_verdict(&id)
            }
            "issue-source-save" => {
                let source = $wire.int();
                let jira_kind_ok = $wire.flag();
                let site_type = $wire.flag();
                let site = $wire.string();
                let email_type = $wire.int();
                let email = $wire.string();
                $lane::issue_source_save_verdict(source, jira_kind_ok, site_type, &site, email_type, &email)
            }
            "issue-source-remove" => {
                let source = $wire.int();
                $lane::issue_source_remove_verdict(source)
            }
            "mcp-set-enabled" => {
                let id = $wire.string();
                let enabled = $wire.flag();
                $lane::mcp_set_enabled_verdict(&id, enabled)
            }
            "mcp-set-policy" => {
                let id = $wire.string();
                let default_type = $wire.int();
                let default_policy = $wire.string();
                let tool_type = $wire.int();
                let tool = $wire.string();
                let policy_type = $wire.int();
                let policy = $wire.string();
                $lane::mcp_set_policy_verdict(&id, default_type, &default_policy, tool_type, &tool, policy_type, &policy)
            }
            "mcp-import-scan" => {
                let project_type = $wire.int();
                let project = $wire.string();
                $lane::mcp_import_scan_verdict(project_type, &project)
            }
            "mcp-import" => {
                let strings_only = $wire.flag();
                let original_len = $wire.int();
                let count = $wire.int();
                let keys: Vec<_> = (0..count).map(|_| $wire.string()).collect();
                let rows = $lane::key_rows_new(keys);
                let keys_ok = strings_only && $lane::import_keys_ok(&rows, original_len);
                let project_type = $wire.int();
                let project = $wire.string();
                $lane::mcp_import_verdict(keys_ok, project_type, &project)
            }
            _ => panic!("unknown reader: {}", $op),
        }
    }};
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    #[cfg(not(hand_only))]
    if args[1] == "perf" {
        perf(args[2].parse().unwrap());
        return;
    }
    let content = std::fs::read_to_string(&args[2]).unwrap();
    for line in content.lines() {
        let mut wire = Wire(line.split_whitespace());
        let op = wire.0.next().unwrap();
        let (code, keep) = if args[1] == "hand" {
            let v = decide!(hand, op, wire);
            (v.code, v.keep)
        } else {
            #[cfg(not(hand_only))]
            {
                let v = decide!(pruv, op, wire);
                (v.code, v.keep)
            }
            #[cfg(hand_only)]
            panic!("Pruv backend unavailable");
        };
        assert!(wire.0.next().is_none());
        println!("[{code},{keep}]");
    }
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    use std::{hint::black_box, time::Instant};

    let medium = vec!["😀".repeat(100); 16];
    let large = vec!["😀".repeat(600); 64];
    let url = "😀".repeat(4096);

    macro_rules! cell {
        ($label:expr, $count:expr, |$lane:ident, $i:ident| $body:expr) => {
            cell!($label, $count, _rows = (), (), |$lane, $i| $body)
        };
        ($label:expr, $count:expr, $rows:ident = $hand_rows:expr, $pruv_rows:expr, |$lane:ident, $i:ident| $body:expr) => {{
            fn time(count: usize, mut f: impl FnMut(usize) -> i64) -> f64 {
                let start = Instant::now();
                let mut sum = 0;
                for i in 0..count {
                    sum += black_box(f(black_box(i)));
                }
                black_box(sum);
                start.elapsed().as_secs_f64()
            }
            for round in 0..rounds {
                let hand = |$i| { use crate::hand as $lane; let $rows = &$hand_rows; $body };
                let pruv = |$i| { use crate::pruv as $lane; let $rows = &$pruv_rows; $body };
                let (h, p) = if round % 2 == 0 {
                    let h = time($count, hand);
                    (h, time($count, pruv))
                } else {
                    let p = time($count, pruv);
                    (time($count, hand), p)
                };
                println!("{} round {}: hand {:.6}s Pruv {:.6}s {:.2}x", $label, round + 1, h, p, p / h);
            }
        }};
    }
    // The validated record is built once at the boundary, outside the timed calls.
    let (hand_medium, pruv_medium) = (hand::key_rows_new(medium.clone()), pruv::key_rows_new(medium.clone()));
    let (hand_large, pruv_large) = (hand::key_rows_new(large.clone()), pruv::key_rows_new(large.clone()));
    cell!("import_keys_ok M", 800_000, rows = hand_medium, pruv_medium, |lane, _i|
          i64::from(lane::import_keys_ok(black_box(rows), 16)));
    cell!("import_keys_ok L", 800, rows = hand_large, pruv_large, |lane, _i|
          i64::from(lane::import_keys_ok(black_box(rows), 64)));
    cell!("key_rows_new L", 800, |lane, _i| {
        let rows = lane::key_rows_new(black_box(&large).clone());
        i64::from(lane::import_keys_ok(black_box(&rows), 64))
    });
    cell!("url_ok L", 10_000, |lane, _i| i64::from(lane::url_ok(black_box(&url))));
    cell!("mcp_oauth_port tiny", 2_000_000, |lane, i| lane::mcp_oauth_port_verdict(black_box((i % 3) as i64)).code);
}
