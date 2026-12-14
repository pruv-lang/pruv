use super::*;
use pruv_sqlite::*;
use std::fmt::Write;

// The output owns the only document buffer. Normalize LF runs in place at the end.
pub struct Output(String);
pub fn output(n: i64) -> Output {
    Output(String::with_capacity(
        1024 + 4096 * n.clamp(0, 100_000) as usize,
    ))
}
pub fn finish_text(mut out: Output) -> String {
    let mut run = 0usize;
    if out.0.contains("\n\n\n") {
        out.0.retain(|c| {
            run = if c == '\n' { run + 1 } else { 0 };
            run <= 2
        });
    }
    out.0.truncate(out.0.trim_end_matches(display::space).len());
    out.0.push('\n');
    out.0
}
pub fn add(o: &mut Output, s: &str) {
    o.0.push_str(s)
}
pub fn num(o: &mut Output, n: i64) {
    write!(o.0, "{n}").unwrap()
}
pub fn grouped(o: &mut Output, n: i64) {
    if n < 0 {
        o.0.push('-')
    }
    fn digits(s: &mut String, n: u64) {
        if n < 1000 {
            write!(s, "{n}").unwrap()
        } else {
            digits(s, n / 1000);
            write!(s, ",{:03}", n % 1000).unwrap()
        }
    }
    digits(&mut o.0, n.unsigned_abs())
}
pub fn stamp(o: &mut Output, s: &str) {
    use chrono::{DateTime, Datelike, Local, Timelike};
    if let Ok(date) = DateTime::parse_from_rfc3339(s) {
        let d = date.with_timezone(&Local);
        write!(
            o.0,
            "{}-{:02}-{:02} {:02}:{:02}",
            d.year(),
            d.month(),
            d.day(),
            d.hour(),
            d.minute()
        )
        .unwrap();
    }
}
pub fn label(o: &mut Output, en: bool, ko: &str, english: &str) {
    add(o, if en { english } else { ko })
}
pub fn origin(o: &mut Output, en: bool, id: &str) {
    add(
        o,
        match id {
            "codex" => "Codex",
            "claude" => "Claude",
            "grok" => "Grok",
            "agy" => "Antigravity",
            "opencode" => "OpenCode",
            "kiro" => "Kiro",
            "qwen" => "Qwen Code",
            "gemini" => "Gemini CLI",
            "copilot" => "GitHub Copilot",
            "cursor" => "Cursor",
            "lair" => {
                if en {
                    "Lair (production)"
                } else {
                    "운영 Lair"
                }
            }
            other => other,
        },
    )
}
pub fn nonblank(s: &str) -> bool {
    !s.trim_matches(display::space).is_empty()
}
pub fn first(o: &mut Output, s: &str, max: i64) {
    let line = s
        .split('\n')
        .map(|x| x.trim_matches(display::space))
        .find(|x| !x.is_empty())
        .unwrap_or("");
    let mut left = max;
    for (i, c) in line.char_indices() {
        left -= c.len_utf16() as i64;
        if left < 0 {
            add(o, &line[..i]);
            if left == -1 && c.len_utf16() == 2 {
                o.0.push('�')
            }
            o.0.push('…');
            return;
        }
    }
    add(o, line)
}
pub fn code(o: &mut Output, s: &str, limit: i64) {
    let mut tmp = Output(String::new());
    let value = if limit > 0 {
        first(&mut tmp, s, limit);
        &tmp.0
    } else {
        s
    };
    let double = value.contains('`');
    add(o, if double { "`` " } else { "`" });
    if value.contains('\n') {
        add(o, &value.replace('\n', " "))
    } else {
        add(o, value)
    }
    add(o, if double { " ``" } else { "`" });
}
fn block(o: &mut Output, s: &str) {
    let body = s.trim_end_matches(display::space);
    add(o, body);
    if (body.contains("```") || body.contains("~~~"))
        && body
            .split('\n')
            .filter(|line| {
                let line = line.trim_start_matches(display::space);
                line.starts_with("```") || line.starts_with("~~~")
            })
            .count()
            % 2
            == 1
    {
        add(o, "\n```")
    }
    add(o, "\n\n")
}
pub fn prompt_block(o: &mut Output, s: &str, en: bool) {
    block(o, &display::prompt(s, en))
}
pub fn steer_line(o: &mut Output, s: &str, en: bool) {
    first(o, &display::prompt(s, en), 2000)
}
pub fn reply_block(o: &mut Output, s: &str, streaming: bool) {
    let body = display::reply::<false>(s, streaming);
    if nonblank(&body) {
        block(o, &body)
    }
}
pub type Paths<'a> = std::collections::HashSet<&'a str>;
pub fn paths<'a>(t: &'a Turn) -> Paths<'a> {
    if t.result_files.is_empty() {
        return Paths::new();
    }
    t.changes.iter().map(|c| c.path.as_str()).collect()
}
pub fn changed(paths: &Paths, path: &str) -> bool {
    paths.contains(path)
}

fn heading(o: &mut Output, s: &Session, en: bool) {
    add(o, "# ");
    if nonblank(title(s)) {
        first(o, title(s), 300);
    } else {
        label(o, en, "제목 없음", "Untitled");
    }
    add(o, "\n\n");
    if no_folder(s) {
        label(o, en, "- 작업 폴더 없음", "- No work folder");
    } else {
        label(o, en, "- 작업 폴더: ", "- Working folder: ");
        code(o, folder(s), 0);
    }
    label(o, en, "\n- 대화 시작 ", "\n- Chat started ");
    stamp(o, created(s));
    label(o, en, " · 마지막 변경 ", " · last changed ");
    stamp(o, updated(s));
    label(o, en, " · 요청 ", " · requests: ");
    grouped(o, count(s));
    label(o, en, "개\n- 내보낸 시각: ", "\n- Exported: ");
    stamp(o, now(s));
    add(o, " · Lair\n");
    label(o,en,"- 담은 것: 요청과 답, 첨부 이름과 경로, 실행 중 추가 지시, 승인과 질문, 작업 결과 보고, 바꾼 파일과 결과 파일 경로, 위임 지시, 엔진 인계와 문맥 압축 표시, 사용량\n","- Included: requests and replies, attachment names and paths, steering added while running, approvals and questions, agent reports, changed and result file paths, delegation instructions, engine handoff and context compaction marks, usage\n");
    label(o,en,"- 담지 않은 것: 첨부·결과 파일의 내용, 진행 기록(도구 출력), 위임 결과 전문, 인계 글과 압축 요약 전문","- Not included: contents of attached and result files, progress log (tool output), full delegation results, full handoff text and compaction summaries");
    if pending(s) > 0 {
        label(o, en, ", 보내지 않은 대기 ", ", queued requests not sent: ");
        num(o, pending(s));
        if !en {
            add(o, "개");
        }
    }
    add(o, "\n\n");
}

fn memories(o: &mut Output, s: &Session, en: bool) {
    if memory_count(s) > 0 {
        label(
            o,
            en,
            "---\n\n## 이 대화 기억\n\n",
            "---\n\n## Memories of this chat\n\n",
        );
        for i in 0..memory_count(s) {
            add(o, "- ");
            first(o, memory(s, i), 1000);
            add(o, "\n");
        }
    }
}

fn state(o: &mut Output, en: bool, x: &str) {
    if x == "running" {
        label(o, en, "진행 중", "Running");
    } else if x == "waiting-approval" {
        label(
            o,
            en,
            "진행 중(확인 대기)",
            "Running (waiting for approval)",
        );
    } else if x == "stopping" {
        label(o, en, "멈추는 중", "Stopping");
    } else if x == "completed" {
        label(o, en, "완료", "Completed");
    } else if x == "failed" {
        label(o, en, "실패", "Failed");
    } else if x == "interrupted" {
        label(o, en, "중단됨", "Interrupted");
    } else if x == "unknown" {
        label(o, en, "결과 불명", "Result unknown");
    } else {
        add(o, x);
    }
}

fn request(o: &mut Output, s: &Session, t: &Turn, en: bool, i: i64) {
    label(o, en, "---\n\n## 요청 ", "---\n\n## Request ");
    num(o, i + 1);
    add(o, " · ");
    stamp(o, started(t));
    if has_engine(t) {
        if turn_engine(t) != "" {
            add(o, " · ");
            origin(o, en, turn_engine(t));
            if model(t) != "" {
                add(o, " ");
                add(o, model(t));
            }
        }
    } else if engine(s) != "" {
        add(o, " · ");
        origin(o, en, engine(s));
        if model(t) != "" {
            add(o, " ");
            add(o, model(t));
        }
    }
    add(o, "\n\n");
    if handoff_chars(t) >= 0 {
        label(o, en, "> ", "> Continued from the ");
        for j in 0..from_count(t) {
            if j > 0 {
                add(o, "·");
            }
            origin(o, en, source_engine(t, j));
        }
        label(
            o,
            en,
            " 기록을 이어받아 인계 글(",
            " history; a handoff text (",
        );
        grouped(o, handoff_chars(t));
        label(
            o,
            en,
            "자)을 이 요청 앞에 붙여 보냈습니다.\n\n",
            " characters) was sent ahead of this request.\n\n",
        );
    }
    if delivery_count(t) >= 0 {
        label(
            o,
            en,
            "> 위임 결과 ",
            "> Delegation results sent ahead of this request: ",
        );
        num(o, delivery_count(t));
        label(o, en, "건을 이 요청 앞에 실어 보냈습니다.\n\n", ".\n\n");
    }
    if nonblank(prompt(t)) {
        prompt_block(o, prompt(t), en);
    }
    if attachment_count(t) > 0 {
        label(o, en, "첨부:\n", "Attachments:\n");
        for j in 0..attachment_count(t) {
            add(o, "- ");
            add(o, attachment_name(t, j));
            add(o, " (");
            code(o, attachment_path(t, j), 0);
            if attachment_mode(t, j) == "copy" {
                label(o, en, ", 앱이 보관한 사본", ", copy kept by the app");
            }
            add(o, ")\n");
        }
        add(o, "\n");
    }
    if steer_count(t) > 0 {
        label(
            o,
            en,
            "실행 중 추가 지시:\n",
            "Steering added while running:\n",
        );
        for j in 0..steer_count(t) {
            add(o, "- ");
            stamp(o, steer_created(t, j));
            add(o, " · ");
            steer_line(o, steer_text(t, j), en);
            add(o, "\n");
        }
        add(o, "\n");
    }
}

fn decisions(o: &mut Output, t: &Turn, en: bool) {
    let mut shown = false;
    for i in 0..approval_count(t) {
        let kind = approval_kind(t, i);
        let x = approval_status(t, i);
        if kind != "question" || question_count(t, i) > 0 {
            if !shown {
                label(o, en, "승인과 질문:\n", "Approvals and questions:\n");
                shown = true;
            }
            if kind == "question" {
                for j in 0..question_count(t, i) {
                    label(o, en, "- 질문 \"", "- Question \"");
                    first(o, question(t, i, j), 300);
                    add(o, "\" → ");
                    if answered(t, i, j) {
                        first(o, answer(t, i, j), 500);
                    } else if x == "declined" {
                        label(o, en, "답하지 않음", "Not answered");
                    } else if x == "pending" {
                        label(o, en, "답 기다리는 중", "Waiting for an answer");
                    } else {
                        label(o, en, "답하기 전에 끝남", "Ended before an answer");
                    }
                    add(o, "\n");
                }
            } else {
                if kind == "command" {
                    label(o, en, "- 명령 실행 ", "- Command run ");
                } else {
                    label(o, en, "- 파일 변경 ", "- File change ");
                }
                if x == "accepted" {
                    label(o, en, "허용함", "allowed");
                } else if x == "pending" {
                    label(o, en, "기다리는 중", "waiting");
                } else if x == "declined" {
                    label(o, en, "거절함", "declined");
                } else {
                    label(o, en, "만료", "expired");
                }
                if approval_command(t, i) != "" {
                    add(o, ": ");
                    code(o, approval_command(t, i), 300);
                }
                add(o, "\n");
            }
        }
    }
    if shown {
        add(o, "\n");
    }
}

fn response(o: &mut Output, t: &Turn, en: bool) {
    let x = status(t);
    label(o, en, "### 답 · ", "### Reply · ");
    state(o, en, x);
    if ended(t) != "" {
        add(o, " · ");
        stamp(o, ended(t));
    }
    add(o, "\n\n");
    reply_block(
        o,
        reply(t),
        x == "running" || x == "waiting-approval" || x == "stopping",
    );
    if error_text(t) != "" {
        if x == "interrupted" {
            label(o, en, "> 중단 이유: ", "> Why it was interrupted: ");
        } else if x == "unknown" {
            label(o, en, "> 결과 불명 이유: ", "> Why the result is unknown: ");
        } else {
            label(o, en, "> 실패 이유: ", "> Why it failed: ");
        }
        first(o, error_text(t), 1000);
        add(o, "\n\n");
    }
    if report_count(t, 0) > 0 || report_count(t, 1) > 0 || report_count(t, 2) > 0 {
        label(o, en, "작업 결과 보고:\n", "Agent report:\n");
        for i in 0..3 {
            for j in 0..report_count(t, i) {
                if i == 0 {
                    label(o, en, "- 확인한 것: ", "- Checked: ");
                } else if i == 1 {
                    label(o, en, "- 확인하지 못한 것: ", "- Not checked: ");
                } else {
                    label(o, en, "- 남은 일: ", "- Remaining: ");
                }
                first(o, report_line(t, i, j), 1000);
                add(o, "\n");
            }
        }
        add(o, "\n");
    }
}

fn files(o: &mut Output, t: &Turn, en: bool) {
    if change_count(t) > 0 {
        label(o, en, "바꾼 파일:\n", "Changed files:\n");
        for i in 0..change_count(t) {
            add(o, "- ");
            code(o, change_path(t, i), 0);
            add(o, " · ");
            let kind = change_kind(t, i);
            if kind == "added" {
                label(o, en, "추가", "added");
            } else if kind == "deleted" {
                label(o, en, "삭제", "deleted");
            } else if kind == "renamed" {
                label(o, en, "이름 바꿈", "renamed");
            } else if kind == "modified" {
                label(o, en, "수정", "modified");
            } else {
                add(o, kind);
            }
            add(o, " (+");
            num(o, change_added(t, i));
            add(o, " −");
            num(o, change_removed(t, i));
            add(o, ")\n");
        }
        if dropped(t) > 0 {
            label(o, en, "- 그 밖에 ", "- ");
            num(o, dropped(t));
            label(o, en, "개\n", " more\n");
        }
        add(o, "\n");
    }
    let mut shown = false;
    let seen = paths(t);
    for j in 0..file_count(t) {
        if !changed(&seen, file_path(t, j)) {
            if !shown {
                label(o, en, "결과 파일:\n", "Result files:\n");
                shown = true;
            }
            add(o, "- ");
            code(o, file_path(t, j), 0);
            if file_source(t, j) == "changed" {
                label(o, en, " · 바꾼 파일", " · changed file");
            }
            add(o, "\n");
        }
    }
    if shown {
        add(o, "\n");
    }
}

fn history(o: &mut Output, s: &Session, t: &Turn, en: bool, i: i64) {
    if delegation_count(s, i) > 0 {
        label(o, en, "위임:\n", "Delegations:\n");
        for j in 0..delegation_count(s, i) {
            add(o, "- ");
            origin(o, en, delegation_engine(s, i, j));
            add(o, " ");
            add(o, delegation_model(s, i, j));
            add(o, " · ");
            let mode = delegation_mode(s, i, j);
            if mode == "research" {
                label(o, en, "조사", "Research");
            } else if mode == "generate" {
                label(o, en, "생성", "Generate");
            } else if mode == "command" {
                label(o, en, "명령", "Command");
            } else if mode == "write" {
                label(o, en, "쓰기", "Write");
            } else {
                label(o, en, "실제 확인", "Real check");
            }
            add(o, " · ");
            let x = delegation_status(s, i, j);
            if x == "timeout" {
                label(o, en, "시간 초과", "Timed out");
            } else if x == "stopped" {
                label(o, en, "중지", "Stopped");
            } else if x == "interrupted" {
                label(o, en, "앱 종료로 중단", "Interrupted by app exit");
            } else {
                state(o, en, x);
            }
            add(o, ": ");
            first(
                o,
                full_task(s, i, j).unwrap_or_else(|| delegation_task(s, i, j)),
                300,
            );
            add(o, "\n");
        }
        add(o, "\n");
    }
    if input_tokens(t) >= 0 {
        label(o, en, "사용량: 입력 ", "Usage: input ");
        grouped(o, input_tokens(t));
        label(o, en, " · 출력 ", " · output ");
        grouped(o, output_tokens(t));
        label(o, en, " 토큰\n\n", " tokens\n\n");
    }
    for j in 0..compaction_count(s, i) {
        add(o, "> ");
        stamp(o, compaction_created_at(s, i, j));
        label(
            o,
            en,
            " 여기서 문맥을 줄였습니다(",
            " Context was compacted here (",
        );
        if compaction_trigger(s, i, j) == "auto" {
            label(o, en, "자동", "automatic");
        } else {
            label(o, en, "수동", "manual");
        }
        add(o, ", ");
        state(o, en, compaction_status(s, i, j));
        label(
            o,
            en,
            "). 요약 글은 담지 않았습니다.\n\n",
            "). The summary text is not included.\n\n",
        );
    }
}

fn section(row: &Row, s: &Session, i: i64, o: &mut Output) -> Option<()> {
    let pos = integer(row, 0)?;
    let id = text(row, 1)?;
    if pos != i || id != expected(s, i) {
        return None;
    }
    let t = decode(row)?;
    if key(&t) != id {
        return None;
    }
    let en = english(s);
    request(o, s, &t, en, i);
    decisions(o, &t, en);
    response(o, &t, en);
    files(o, &t, en);
    history(o, s, &t, en, i);
    Some(())
}

fn export_rows(db: &Connection, s: &Session, o: &mut Output) -> Option<()> {
    let sql="SELECT t.position,t.id,t.record,d.record FROM turns t JOIN turn_details d ON d.session_id=t.session_id AND d.position=t.position AND d.id=t.id WHERE t.session_id=? AND t.position BETWEEN 0 AND ? ORDER BY t.position";
    let n = count(s);
    if n < 0 {
        return None;
    }
    let mut q = prepare(db, sql)?;
    if !bind_text(&mut q, 1, sid(s)) || !bind_int(&mut q, 2, n - 1) {
        return None;
    }
    let mut rows = query(&mut q);
    heading(o, s, english(s));
    for i in 0..n {
        let row = step(&mut rows)?;
        section(&row, s, i, o)?;
    }
    if !at_end(&mut rows) {
        return None;
    }
    drop(rows);
    drop(q);
    memories(o, s, english(s));
    Some(())
}

pub fn parsed(path: &str, json: &str) -> Option<Vec<u8>> {
    let s = session(json)?;
    let db = open_read(path)?;
    let mut o = output(count(&s));
    let ok = export_rows(&db, &s, &mut o);
    let closed = close(db);
    drop(s);
    let doc = finish_text(o);
    ok?;
    closed.then(|| doc.into_bytes())
}
