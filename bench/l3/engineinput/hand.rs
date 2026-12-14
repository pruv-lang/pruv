use std::fmt::Write;
#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Execute,
    Research,
    Plan,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Language {
    Ko,
    En,
}
pub struct Prior {
    pub id: String,
    pub plan: Option<String>,
}
pub struct Session {
    pub turns: Vec<Prior>,
    pub parent: Option<String>,
    pub settings_assistant: bool,
}
pub struct Relocation {
    pub old_path: String,
    pub new_path: String,
}
pub struct Answer {
    pub name: String,
    pub code: String,
    pub changed_from: Option<String>,
}
pub struct Execution {
    pub engine: String,
    pub folders: Vec<String>,
    pub output_folder: Option<String>,
}
pub struct Delivery {
    pub text: Option<String>,
}
pub struct Turn {
    pub id: String,
    pub prompt: String,
    pub plan_of: Option<String>,
    pub revise_of: Option<String>,
    pub answer: Option<Answer>,
    pub no_parent_report: bool,
    pub handoff: Option<String>,
    pub relocated: Option<Relocation>,
    pub delivery: Option<Delivery>,
    pub execution: Option<Execution>,
}
pub struct AppTool {
    pub name: String,
}
pub struct Attachment {
    pub id: String,
}
pub struct Deps {
    pub chat: Option<String>,
    pub source: Option<String>,
    pub memory: Option<String>,
    pub catalog: Option<String>,
    pub stop: Option<String>,
    pub rules: Option<String>,
    pub child_actions: bool,
    pub stop_actions: bool,
    pub restart_long: bool,
    pub pick_memory: bool,
    pub pick_rules: bool,
    pub pick_output: bool,
}
pub struct RequestText {
    pub mode_note: Option<String>,
    pub approved_plan: Option<String>,
    pub prompt: String,
    pub context: Option<String>,
    pub app_tools_context: Option<String>,
}

// ECMAScript whitespace helpers from ../lairlink.
fn space_at(t: &str, k: usize) -> usize {
    let n = t.len();
    let c = t.as_bytes()[k];
    if c == 32 || (9..=13).contains(&c) {
        return 1;
    }
    if c == 194 && k + 1 < n && t.as_bytes()[k + 1] == 160 {
        return 2;
    }
    if k + 2 < n {
        let (d, e) = (t.as_bytes()[k + 1], t.as_bytes()[k + 2]);
        if (c == 225 && d == 154 && e == 128)
            || (c == 226
                && d == 128
                && ((128..=138).contains(&e) || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191)
        {
            return 3;
        }
    }
    0
}

fn space_before(t: &str, lo: usize, hi: usize) -> usize {
    let c = t.as_bytes()[hi - 1];
    if c == 32 || (9..=13).contains(&c) {
        return 1;
    }
    if hi - lo >= 2 && t.as_bytes()[hi - 2] == 194 && c == 160 {
        return 2;
    }
    if hi - lo >= 3 {
        let (a, d) = (t.as_bytes()[hi - 3], t.as_bytes()[hi - 2]);
        if (a == 225 && d == 154 && c == 128)
            || (a == 226
                && d == 128
                && ((128..=138).contains(&c) || c == 168 || c == 169 || c == 175))
            || (a == 226 && d == 129 && c == 159)
            || (a == 227 && d == 128 && c == 128)
            || (a == 239 && d == 187 && c == 191)
        {
            return 3;
        }
    }
    0
}

fn trim_start(t: &str, mut a: usize, b: usize) -> usize {
    while a < b {
        let n = space_at(t, a);
        if n == 0 || a + n > b {
            break;
        }
        a += n;
    }
    a
}

fn trim_end(t: &str, a: usize, mut b: usize) -> usize {
    while b > a {
        let n = space_before(t, a, b);
        if n == 0 {
            break;
        }
        b -= n;
    }
    b
}

fn part(s: &str, lo: usize, hi: usize) -> &str {
    s.get(lo..hi).unwrap_or("")
}
fn trim(s: &str) -> &str {
    let lo: usize = trim_start(s, 0, s.len());
    return part(s, lo, trim_end(s, lo, s.len()));
}

pub fn branch_extra_head(lang: Language) -> &'static str {
    if lang == Language::Ko {
        return "추가 지시:";
    }
    "Additional instructions:"
}

fn engine_text<'a>(lang: Language, ko: &'a str, en: &'a str) -> &'a str {
    if lang == Language::Ko {
        return ko;
    }
    en
}

fn mode_note(mode: Mode, lang: Language) -> Option<String> {
    match mode {
        Mode::Execute => None,
        Mode::Research => Some(engine_text(lang, "이 요청은 읽고 조사만 한다. 파일을 바꾸거나 명령을 실행하지 않는다.", "This request is read-and-investigate only. Do not change files or run commands.").to_owned()),
        Mode::Plan => Some(engine_text(lang, "코드를 읽고 무엇을 어떻게 바꿀지 단계 목록으로 계획만 쓴다. 파일을 바꾸지 않는다. 사용자가 앱에서 승인하면 다음 요청에서 실행한다. 계획은 <plan> 과 </plan> 사이에 쓴다.", "Read the code and write only a plan as a step list of what to change and how. Do not change files. If the user approves in the app, execute it in the next request. Write the plan between <plan> and </plan> (write these tags exactly as shown).").to_owned()),
    }
}

fn plan_extra(s: &str) -> &str {
    let ko = branch_extra_head(Language::Ko);
    let en = branch_extra_head(Language::En);
    for i in 0..s.len() {
        if i != 0 && (i < 2 || &s.as_bytes()[i - 2..i] != b"\n\n") {
            continue;
        }
        let k = i + ko.len();
        if k < s.len() && s.as_bytes()[k] == 10 && part(s, i, k) == ko {
            return trim(part(s, k + 1, s.len()));
        }
        let e = i + en.len();
        if e < s.len() && s.as_bytes()[e] == 10 && part(s, i, e) == en {
            return trim(part(s, e + 1, s.len()));
        }
    }
    &s[..0]
}

fn find_plan(rows: &[Prior], key: &Option<String>) -> Option<usize> {
    if let Some(id) = key {
        if !id.is_empty() {
            for i in 0..rows.len() {
                if rows[i].id == *id {
                    return Some(i);
                }
            }
        }
    }
    None
}

fn approved_plan(rows: &[Prior], turn: &Turn) -> Option<String> {
    if let Some(i) = find_plan(rows, &turn.plan_of) {
        if let Some(text) = &rows[i].plan {
            return Some(text.to_owned());
        }
    }
    None
}

fn has_delivery(turn: &Turn) -> bool {
    turn.delivery.is_some()
}

fn build_prompt(
    rows: &[Prior],
    turn: &Turn,
    mode: Mode,
    lang: Language,
    approved: &Option<String>,
) -> String {
    if let Some(plan) = approved {
        if !plan.is_empty() {
            let extra = plan_extra(&turn.prompt);
            let mut out = engine_text(
                lang,
                "사용자가 승인한 계획이다:\n",
                "This is the plan the user approved:\n",
            )
            .to_owned();
            out.push_str(plan);
            out.push_str(engine_text(
                lang,
                "\n이 계획대로 실행한다.",
                "\nExecute it as written.",
            ));
            if !extra.is_empty() {
                out.push_str(engine_text(
                    lang,
                    "\n\n사용자가 그 요청에 덧붙인 추가 지시:\n",
                    "\n\nAdditional instructions the user added to that request:\n",
                ));
                out.push_str(extra);
            }
            return out;
        }
    }
    if mode == Mode::Plan {
        if let Some(i) = find_plan(rows, &turn.revise_of) {
            if let Some(plan) = &rows[i].plan {
                if !plan.is_empty() {
                    let mut out = engine_text(
                        lang,
                        "사용자가 고쳐 달라는 계획:\n",
                        "The plan the user wants revised:\n",
                    )
                    .to_owned();
                    out.push_str(plan);
                    out.push_str(engine_text(lang, "\n고칠 점:\n", "\nPoints to fix:\n"));
                    out.push_str(&turn.prompt);
                    return out;
                }
            }
        }
    }
    if turn.prompt.is_empty() && has_delivery(turn) {
        return engine_text(
            lang,
            "위 위임 결과를 근거로 이어서 답하세요.",
            "Continue your answer based on the delegation results above.",
        )
        .to_owned();
    }
    turn.prompt.to_owned()
}

fn separator(out: &mut String) {
    if !out.is_empty() {
        out.push_str("\n\n");
    }
}

fn block(out: &mut String, value: &Option<String>) {
    if let Some(text) = value {
        if !text.is_empty() {
            separator(out);
            out.push_str(text);
        }
    }
}

fn relocation_notice(out: &mut String, lang: Language, r: &Relocation) {
    separator(out);
    out.push_str(engine_text(
        lang,
        "[앱 알림] 이 대화의 작업 폴더가 ",
        "[App notice] This conversation's working folder changed from ",
    ));
    out.push_str(&r.old_path);
    out.push_str(engine_text(lang, "에서 ", " to "));
    out.push_str(&r.new_path);
    out.push_str(engine_text(lang, "로 바뀌었다. 앞선 대화에 나온 파일 경로는 옛 폴더 기준일 수 있다. 지금 작업 폴더는 ", ". File paths mentioned earlier in the conversation may refer to the old folder. The current working folder is "));
    out.push_str(&r.new_path);
    out.push_str(engine_text(lang, "이다.", "."));
}

fn folder_lines(out: &mut String, lang: Language, e: &Execution, pick_output: bool) {
    if !e.folders.is_empty() {
        separator(out);
        out.push_str(engine_text(lang, "추가 폴더: ", "Additional folders: "));
        for i in 0..e.folders.len() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(&e.folders[i]);
        }
        out.push_str(engine_text(lang, " — 이 폴더들도 읽고 고칠 수 있다. 이 폴더 안 파일은 항상 전체 경로로 써.", " — you can also read and edit these. Always write files in these folders as full paths."));
    }
    if pick_output {
        if let Some(path) = &e.output_folder {
            if !path.is_empty() {
                separator(out);
                out.push_str(engine_text(lang, "결과 폴더: `", "Results folder: `"));
                out.push_str(path);
                out.push_str(engine_text(lang, "` — 새로 만드는 독립 결과물(소스에 속하지 않는 문서·발표자료·그림 등)은 사용자가 위치를 말하지 않았으면 이 폴더에 만들고, 기존 파일 수정·사용자가 말한 경로·프로젝트에 속하는 파일은 작업 폴더에 둔다. 확장자로 판단하지 않는다. 만든 파일의 전체 경로는 답에 백틱(`)으로 감싸 적어.", "` — create new standalone results (documents, slide decks, images and the like that don't belong to the source) in this folder unless the user named a location; edit existing files, use paths the user gave, and keep files that belong to the project in the working folder. Don't decide by file extension. Write the full path of every file you create in your reply, wrapped in backticks (`)."));
            }
        }
    }
}

fn child_line(out: &mut String, lang: Language, id: &str, from_user: bool) {
    separator(out);
    out.push_str(engine_text(lang, "[앱] 이 대화는 하위 대화다. 부모 대화: @[부모 대화](chat:", "[App] This conversation is a sub-conversation. Parent conversation: @[parent conversation](chat:"));
    out.push_str(id);
    if from_user {
        out.push_str(engine_text(lang, "). 이 요청은 부모가 보낸 것이 아니라(사용자가 직접 보낸 글 등) 답이 부모로 자동 전달되지 않는다. 사용자가 부모에도 알리라고 하면(예: \"부모에도 알려 줘\") run_app_action 으로 request.report-to-parent 를 부른다(인자 없음). 그러면 이 답이 끝날 때 부모에 전달된다.", "). This request did not come from the parent (for example, the user sent it directly), so the answer is not delivered to the parent. If the user asks to tell the parent too (e.g. \"let the parent know\"), call run_app_action with request.report-to-parent (no arguments). The answer is then delivered to the parent when it ends."));
    } else {
        out.push_str(engine_text(lang, "). 이 요청의 답은 끝나면 부모에 '[하위 대화 결과]'로 자동 전달된다(부모가 보낸 요청이나 부모 전달을 켠 예약 실행).", "). The answer to this request is delivered to the parent as '[Sub-conversation result]' when it ends (a request from the parent, or a scheduled run that reports to the parent)."));
    }
}

fn answer_line(out: &mut String, lang: Language, a: &Answer) {
    let changed = match &a.changed_from {
        Some(v) => !v.is_empty(),
        None => false,
    };
    separator(out);
    if changed {
        out.push_str(engine_text(
            lang,
            "[앱] 이 요청부터 답 언어가 ",
            "[App] From this request on, the answer language changed to ",
        ));
    } else {
        out.push_str(engine_text(
            lang,
            "[앱] 이 요청의 답 언어: ",
            "[App] Answer language for this request: ",
        ));
    }
    out.push_str(&a.name);
    out.push_str("(");
    out.push_str(&a.code);
    if changed {
        out.push_str(engine_text(lang, ")로 바뀌었다. 도구 결과·앞선 답이 다른 언어여도 끝까지 이 언어로 쓴다.", "). Keep writing in it until this request ends, even if tool results or earlier replies are in another language."));
    } else {
        out.push_str(engine_text(lang, "). 도구 결과·앞선 답이 다른 언어여도 끝까지 이 언어로 쓴다.", "). Keep writing in it until this request ends, even if tool results or earlier replies are in another language."));
    }
}

fn restart_lines(out: &mut String, lang: Language, tools: &[AppTool], turn: &Turn, long: bool) {
    for tool in tools {
        if tool.name == "restart_and_continue" {
            if long {
                separator(out);
                out.push_str(engine_text(lang, "[앱] 이 대화는 새 일 넘기기 기준보다 길다. 이번 요청이 지금 일과 따로 설 수 있는 새 일이고 지난 일이 끝나 있으면, 새 일을 시작하기 전에 restart_and_continue 를 kind new_work 로 불러 새 대화로 넘긴다. 지금 일과 이어진 질문·확인·작은 고침이면 여기서 한다.", "[App] This conversation is longer than the new-work handoff threshold. If this request is a new task that can stand apart from the current work and the earlier work is finished, call restart_and_continue with kind new_work before starting the new task to hand it to a new conversation. If it is a question, check or small fix connected to the current work, do it here."));
            }
            if has_delivery(turn) && trim(&turn.prompt).is_empty() {
                separator(out);
                out.push_str(engine_text(lang, "[앱] 이 요청은 사용자 글 없이 위임 결과만 전한다. 결과를 반영한 뒤 최신 사용자 지시를 다시 확인한다. 사용자가 명시적으로 맡긴 연속 진행 범위에 할 일이 남아 있고 그 뒤 범위를 줄이거나 멈추라고 하지 않았다면, 중간 묶음을 닫았다거나 다음 일을 예고하는 것만으로 끝내지 않고 할 수 있는 다음 일을 이어 간다. 새로 시작이 필요하면 restart_and_continue 를 부르고 예약이 받아들여지면 이번 답을 끝낸다. 맡긴 범위를 마쳤거나, 사용자 확인·승인이 필요하거나, 할 수 있는 일이 외부 결과를 기다리는 것뿐이면 그 상태를 알리고 끝낸다. 예산이나 1묶음 거절을 받았으면 새 일을 시작하지 않고 답을 끝낸다.", "[App] This request carries only delegation results, with no new user message. After applying the results, re-check the latest user instructions. If the user explicitly entrusted a continuous range of work that still has items left, and has not since narrowed the range or asked you to stop, do not end just because you closed an intermediate batch or announced the next step; continue with the next item you can do. If a fresh start is needed, call restart_and_continue and end this reply once the reservation is accepted. End and report the state when the entrusted range is finished, user confirmation or approval is needed, or the only remaining work is waiting for outside results. If you received a budget or segment refusal, do not start new work and end your reply."));
            }
            break;
        }
    }
}

fn temporary_reattach(out: &mut String, lang: Language, count: usize) {
    separator(out);
    out.push_str(engine_text(lang, "앞 요청에서 받은 첨부 ", "Re-attached "));
    write!(out, "{}", count).unwrap();
    out.push_str(engine_text(lang, "개를 다시 붙였어(이 대화는 엔진이 앞 대화를 기억하지 않아).", " attachments from earlier requests (the engine does not remember earlier turns in this conversation)."));
}

fn is_acp(engine: &str) -> bool {
    engine == "opencode"
        || engine == "kiro"
        || engine == "qwen"
        || engine == "gemini"
        || engine == "copilot"
        || engine == "cursor"
}

pub fn engine_request_text(
    session: &Session,
    turn: &Turn,
    mode: Mode,
    lang: Language,
    participant: bool,
    tools: &[AppTool],
    reattached: &[Attachment],
    deps: &Deps,
) -> RequestText {
    let note = mode_note(mode, lang);
    let approved = approved_plan(&session.turns, turn);
    let prompt = build_prompt(&session.turns, turn, mode, lang, &approved);
    let mut out = String::new();
    let mut app_tools_context = None;
    if !participant {
        block(&mut out, &turn.handoff);
        if let Some(r) = &turn.relocated {
            relocation_notice(&mut out, lang, r);
        }
        let mut acp = false;
        if let Some(e) = &turn.execution {
            folder_lines(&mut out, lang, e, deps.pick_output);
            acp = is_acp(&e.engine);
        }
        if let Some(d) = &turn.delivery {
            block(&mut out, &d.text);
        }
        block(&mut out, &note);
        block(&mut out, &deps.chat);
        block(&mut out, &deps.source);
        if deps.pick_memory {
            block(&mut out, &deps.memory);
        }
        if session.settings_assistant {
            block(&mut out, &deps.catalog);
        }
        restart_lines(&mut out, lang, tools, turn, deps.restart_long);
        if deps.stop_actions {
            block(&mut out, &deps.stop);
        }
        if acp {
            if let Some(rules) = &deps.rules {
                app_tools_context = Some(rules.to_owned());
            }
        } else if deps.pick_rules {
            block(&mut out, &deps.rules);
        }
        if deps.child_actions {
            if let Some(id) = &session.parent {
                child_line(&mut out, lang, id, turn.no_parent_report);
            }
        }
    }
    if let Some(a) = &turn.answer {
        answer_line(&mut out, lang, a);
    }
    if !participant && !reattached.is_empty() {
        temporary_reattach(&mut out, lang, reattached.len());
    }
    let context = if out.is_empty() { None } else { Some(out) };
    RequestText {
        mode_note: note,
        approved_plan: approved,
        prompt,
        context,
        app_tools_context,
    }
}
