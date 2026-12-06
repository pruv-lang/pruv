#[path = "@SOL@"]
mod sol;
#[path = "@HAND@"]
mod hand;

use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

type Reserve = fn(bool, &[i64], i64) -> i64;
type Take = fn(bool, bool, bool) -> i64;
type Recheck = fn(bool, bool, bool, bool, bool, bool, i64, bool) -> i64;

struct Lane {
    reserve: Reserve,
    take: Take,
    recheck: Recheck,
}

const HAND: Lane = Lane {
    reserve: hand::reserve_verdict,
    take: hand::take_verdict,
    recheck: hand::recheck_verdict,
};
const PRUV: Lane = Lane {
    reserve: sol::reserve_verdict,
    take: sol::take_verdict,
    recheck: sol::recheck_verdict,
};

const PREFIX: &str = "wireWork.relocate.";
const ALREADY: &str = "이 프로젝트의 폴더 위치·이름 바꾸기가 이미 요청이 끝난 뒤 하도록 예약되어 있습니다.";

#[derive(Default)]
struct Reservations(Vec<(i64, i64)>);

impl Reservations {
    fn position(&self, session: i64) -> Option<usize> {
        self.0.iter().position(|&(id, _)| id == session)
    }

    fn reserve(&mut self, lane: &Lane, session: i64, project: i64) -> bool {
        let ids: Vec<_> = self.0.iter().map(|&(_, id)| id).collect();
        match (lane.reserve)(self.position(session).is_some(), &ids, project) {
            0 => {
                self.0.push((session, project));
                true
            }
            1 | 2 => false,
            code => panic!("invalid reserve verdict {code}"),
        }
    }
}

fn reserve_trace(
    reservations: &mut Reservations, lane: &Lane, session: i64, project: i64,
    trace: &mut Vec<String>,
) {
    trace.push(if reservations.reserve(lane, session, project) {
        "reserve:ok".into()
    } else {
        format!("reserve:{PREFIX}alreadyScheduled:{ALREADY}")
    });
}

struct Script {
    found: bool,
    expect_present: bool,
    same: bool,
    rename: bool,
    target_ok: bool,
    inside_ok: bool,
    blocks: i64,
    id_equal: bool,
    commit_mode: i64,
}

fn recheck(lane: &Lane, script: &Script, project: i64, trace: &mut Vec<String>) -> i64 {
    let mut same_path = false;
    trace.push(format!("project:{project}"));
    if script.found && script.expect_present {
        let expected = if script.same { "/from" } else { "/other" };
        trace.push(format!("samePath:/from:{expected}"));
        same_path = expected == "/from";
    }
    let verdict = |target_ok, inside_ok, blocks, id_equal| {
        (lane.recheck)(script.found, script.expect_present, same_path, script.rename,
                       target_ok, inside_ok, blocks, id_equal)
    };

    let code = verdict(true, true, 0, true);
    if code != 0 {
        return code;
    }

    trace.extend(["workspaceRoot", "dataDirectory", "projects"].map(String::from));
    let (target, to, kind, from_name, to_name) = if script.rename {
        ("planRenameTarget", "/renamed", "rename", "old", "new")
    } else {
        ("validateRelocateTarget", "/to", "relocate", "-", "-")
    };
    trace.push(target.into());
    let code = verdict(script.target_ok, true, 0, true);
    if code != 0 {
        return code;
    }

    trace.push(format!("relocateScope:{project}:{to}"));
    let inside_ok = if script.rename {
        true
    } else {
        trace.extend(["dataDirectory", "checkRelocateInside"].map(String::from));
        script.inside_ok
    };
    let code = verdict(script.target_ok, inside_ok, 0, true);
    if code != 0 {
        return code;
    }

    trace.push(format!("relocateBlocks:/top:{kind}"));
    let code = verdict(script.target_ok, inside_ok, script.blocks, true);
    if code != 0 {
        return code;
    }

    trace.push(format!("planIdOf:/from:{to}:s,child:2:/git:1:{from_name}:{to_name}"));
    let code = verdict(script.target_ok, inside_ok, script.blocks, script.id_equal);
    if code == 0 {
        let rename = u8::from(script.rename);
        trace.push(format!(
            "commit:{project}:original:/from:{to}:1:2:s,child:{}:/git:1:{from_name}:{to_name}:{rename}",
            script.blocks
        ));
    }
    code
}

fn notify(code: i64, trace: &mut Vec<String>) {
    let (key, reason) = match code {
        1 => ("noProject", "폴더 위치를 바꿀 프로젝트를 찾을 수 없습니다."),
        2 => ("changed", "미리보기 뒤에 프로젝트 폴더 경로가 바뀌어서 위치를 바꾸지 않았습니다. 다시 미리보기를 해 주세요."),
        3 => ("targetError", "targetError"),
        4 => ("insideError", "insideError"),
        5 => ("blocked", "지금은 폴더 위치를 바꿀 수 없는 일이 진행 중입니다. 끝난 뒤 다시 시도해 주세요."),
        6 => ("planChanged", "미리보기 뒤에 바뀔 내용이 달라져서 위치를 바꾸지 않았습니다. 다시 미리보기를 해 주세요."),
        7 => ("commitError", "commitError"),
        _ => panic!("invalid recheck verdict {code}"),
    };
    trace.push(format!("notify:ko:{reason}:{PREFIX}scheduledFailed:Session:{PREFIX}{key}"));
}

fn case(lane: &Lane, line: &str) -> String {
    let mut words = line.split_whitespace();
    let mut trace = Vec::new();
    let mut reservations = Reservations::default();
    match words.next().unwrap() {
        "R" => {
            for word in words {
                let (session, project) = word.split_once(':').unwrap();
                reserve_trace(&mut reservations, lane, session.parse().unwrap(),
                              project.parse().unwrap(), &mut trace);
            }
        }
        "T" | "K" => {
            let fields: Vec<i64> = words.map(|word| word.parse().unwrap()).collect();
            assert_eq!(fields.len(), 12);
            let flag = |i: usize| fields[i] == 1;
            if flag(0) {
                reservations.0.push((0, 17));
            }
            let script = Script {
                found: flag(3), expect_present: flag(4), same: flag(5), rename: flag(6),
                target_ok: flag(7), inside_ok: flag(8), blocks: fields[9],
                id_equal: flag(10), commit_mode: fields[11],
            };
            let position = reservations.position(0);
            let mut rejected = false;
            match (lane.take)(position.is_some(), flag(1), flag(2)) {
                0 => {}
                1 => { reservations.0.remove(position.expect("drop requires a reservation")); }
                2 => {
                    let (_, project) = reservations.0.remove(position.expect("recheck requires a reservation"));
                    let code = recheck(lane, &script, project, &mut trace);
                    if code != 0 {
                        notify(code, &mut trace);
                    } else if script.commit_mode == 1 {
                        notify(7, &mut trace);
                    } else {
                        rejected = script.commit_mode == 2;
                    }
                }
                code => panic!("invalid take verdict {code}"),
            }
            trace.push("returned".into());
            reserve_trace(&mut reservations, lane, 0, 99, &mut trace);
            if rejected {
                notify(7, &mut trace);
            }
        }
        kind => panic!("unknown fixture kind: {kind}"),
    }
    trace.join("|")
}

fn measure(name: &str, rounds: usize, calls: usize, call: impl Fn() -> i64) -> i64 {
    let mut samples = Vec::with_capacity(rounds);
    let mut sum = 0;
    black_box(call());
    for _ in 0..rounds {
        sum = 0;
        let start = Instant::now();
        for _ in 0..calls {
            sum += black_box(call());
        }
        samples.push(start.elapsed().as_nanos());
    }
    samples.sort_unstable();
    println!("smoke {name} calls={calls} median_ns={} check={sum}", samples[rounds / 2]);
    sum
}

fn perf(rounds: usize) {
    assert!(rounds > 0);
    let ids: Vec<i64> = (0..200).collect();
    let run = |label: &str, lane: Lane| {
        [
            measure(&format!("{label} reserve_M"), rounds, 100_000,
                    || (lane.reserve)(black_box(false), black_box(&ids), black_box(199))),
            measure(&format!("{label} recheck_tiny"), rounds, 1_000_000,
                    || (lane.recheck)(black_box(true), true, true, false, true, true,
                                      black_box(1), false)),
            measure(&format!("{label} take_tiny"), rounds, 1_000_000,
                    || (lane.take)(black_box(true), true, black_box(true))),
        ]
    };
    assert_eq!(run("hand", HAND), run("pruv", PRUV));
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args[1].as_str() {
        "hand" | "pruv" => {
            let lane = if args[1] == "hand" { &HAND } else { &PRUV };
            for line in io::stdin().lock().lines() {
                println!("{}", case(lane, &line.unwrap()));
            }
        }
        "perf" => perf(args[2].parse().unwrap()),
        _ => panic!("usage: runner hand|pruv|perf <rounds>"),
    }
}
