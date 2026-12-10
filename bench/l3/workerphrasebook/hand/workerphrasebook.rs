// Worker-facing delegation text from Lair dc75b4738. See README.md for types and units.
#![allow(dead_code)]
use std::fmt::Write;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lang { Ko, En }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ContractItem { GoalHead, ScopeHead, DoneHead, DoneNone, ReturnsHead, ReturnsDefault, FinishHead, FinishAll, FinishNoShell, FinishParallel, FinishPartial, FinishScope, ReportHow, ReportFields, WriteConditions }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ReportItem { Done, Partial, Blocked, FormatIssue, Unstructured, Empty }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ReceiveItem { AllDone, NotDone, DeliveryOnly }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RulesItem { None, Head, DelegateRoles, MainRoles, OffRoles, ReviewRounds, WriteDelegation, Allow, Deny, LairDevRules, DevRules, UserRules, TargetsLimited, ContractHow, Workers, EngineModes }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Role { Research, Design, Implement, Verify, Review, Chores, Debate, Docs, Translate }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Frequency { Low, Normal, High }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AbilityItem { FilesScope, FilesCopy, ShellReadOnly, ShellApproval, ShellCopy, WriteCopy, Web, NoShell, NoWrite, NoWeb, AppTools, PriorResults, Followup, None }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode { Research, Generate, Check, Write }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RefuseItem { BadInput, TargetRemoved, FollowupFixed, FollowupMode, FollowupBusy, WritePending, FollowupNotFound }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToolItem { Done, Returns, Continue, TargetSpeed, Codes, AcceptTail, AcceptTailNoSteer }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FollowupItem { CarryHead, OutcomeDone, OutcomePartial, OutcomeBlocked, SummaryLabel, MissingLabel, EvidenceLabel, BodyLabel, NotFull, NoFormat, Priority }

// REPORT_MARKER (l405)
pub fn report_marker() -> &'static str {
    return "LAIR_REPORT";
}

// REPORT_VERSION (l406)
pub fn report_version() -> &'static str {
    return "v1";
}

// REPORT_END (l407)
pub fn report_end() -> &'static str {
    return "<<<END_LAIR_REPORT>>>";
}

// Count UTF-16 units while retaining a byte offset on a UTF-8 character boundary.
fn prefix_end(text: &str) -> usize {
    let mut units: usize = 0;
    let mut end: usize = 0;
    while end < text.len() {
        let byte = text.as_bytes()[end];
        let mut width: usize = 1;
        if byte >= 240 {
            width = 2;
        }
        if units + width > 8 {
            return end;
        }
        units = units + width;
        end = end + 1;
        while end < text.len() && !text.is_char_boundary(end) {
            end = end + 1;
        }
    }
    return end;
}

// Append into the caller's allocation.
fn push_group_digits(input: String, value: i64) -> String {
    let mut s = input;
    let mut magnitude = value;
    if value < 0 {
        magnitude = -value;
        s.push_str("-");
    }
    let mut divisor = 1;
    let mut groups = 0;
    while groups < 5 && magnitude / divisor >= 1000 {
        divisor = divisor * 1000;
        groups = groups + 1;
    }
    write!(s, "{}", magnitude / divisor).unwrap();
    while groups > 0 {
        magnitude = magnitude % divisor;
        divisor = divisor / 1000;
        groups = groups - 1;
        s.push_str(",");
        write!(s, "{:03}", magnitude / divisor).unwrap();
    }
    return s;
}

pub fn group_digits(value: i64) -> String {
    let mut s = String::with_capacity(24);
    s = push_group_digits(s, value);
    return s;
}

pub fn contract_text(item: ContractItem, lang: Lang) -> &'static str {
    match item {
        ContractItem::GoalHead => {
            if lang == Lang::En {
                return "## Goal";
            }
            return "## 목표";
        }
        ContractItem::ScopeHead => {
            if lang == Lang::En {
                return "## Scope";
            }
            return "## 범위";
        }
        ContractItem::DoneHead => {
            if lang == Lang::En {
                return "## Done conditions";
            }
            return "## 완료 조건";
        }
        ContractItem::DoneNone => {
            if lang == Lang::En {
                return "Finish the goal itself, completely.";
            }
            return "목표 자체를 끝까지 하는 것.";
        }
        ContractItem::ReturnsHead => {
            if lang == Lang::En {
                return "## Format to return";
            }
            return "## 돌려줄 형식";
        }
        ContractItem::ReturnsDefault => {
            if lang == Lang::En {
                return "Markdown body. Give evidence as file:line or an address.";
            }
            return "마크다운 본문. 근거는 파일:줄이나 주소로 적는다.";
        }
        ContractItem::FinishHead => {
            if lang == Lang::En {
                return "## How to finish";
            }
            return "## 끝내는 법";
        }
        ContractItem::FinishAll => {
            if lang == Lang::En {
                return "Do not finish before every done condition is met. Do not count a shortcut (searching only declaration lines, guessing contents from names) as meeting a condition; actually read what you need and verify it.";
            }
            return "완료 조건을 다 채우기 전에는 끝내지 않는다. 지름길(선언 줄만 검색, 이름으로 내용 추정)로 조건을 채운 것으로 치지 않고 필요한 내용을 실제로 읽어 확인한다.";
        }
        ContractItem::FinishNoShell => {
            if lang == Lang::En {
                return "You cannot run shell commands. Find lines with the search tool and read only the range you need with the file-reading tool.";
            }
            return "셸 명령은 쓸 수 없다. 검색 도구로 줄을 찾고 파일 읽기 도구로 필요한 범위만 읽는다.";
        }
        ContractItem::FinishParallel => {
            if lang == Lang::En {
                return "Read several files by calling several tools together at once.";
            }
            return "여러 파일은 한 번에 여러 도구를 함께 불러 읽는다.";
        }
        ContractItem::FinishPartial => {
            if lang == Lang::En {
                return "Only if you truly cannot meet a condition because of time or tool limits, report partial and list each unmet done condition in missing with the reason. Do not fill gaps with guesses.";
            }
            return "시간이나 도구 한계로 끝내 못 채우면 그때만 partial 로 보고하고, 못 채운 완료 조건을 missing 에 이유와 함께 적는다. 추정으로 메우지 않는다.";
        }
        ContractItem::FinishScope => {
            if lang == Lang::En {
                return "Things you did not check because they are out of scope go in summary, not in missing.";
            }
            return "범위 밖이라 확인하지 않은 것은 summary 에 적고 missing 에 넣지 않는다.";
        }
        ContractItem::ReportHow => {
            if lang == Lang::En {
                return "Attach the report block below at the very end, after the body. Write the two marker lines exactly as shown, with one JSON object between them.";
            }
            return "본문 뒤 맨 끝에 아래 보고 블록을 붙인다. 표지 두 줄은 글자 그대로 쓰고 가운데에는 JSON 한 덩어리를 둔다.";
        }
        ContractItem::ReportFields => {
            if lang == Lang::En {
                return "outcome is one of done (every done condition met), partial (only some met), blocked (blocked, could not start). Each missing item has the shape {\"item\":\"unmet done condition\",\"reason\":\"why\"}.";
            }
            return "outcome 은 done(완료 조건을 다 채움)·partial(일부만)·blocked(막혀서 시작하지 못함) 중 하나다. missing 항목은 {\"item\":\"못 채운 완료 조건\",\"reason\":\"이유\"} 모양이다.";
        }
        ContractItem::WriteConditions => {
            if lang == Lang::En {
                return "(For write mode) The done conditions and the format to return are below.";
            }
            return "(쓰기 모드용) 완료 조건과 돌려줄 형식은 아래와 같다.";
        }
    }
}

pub fn report_text(item: ReportItem, lang: Lang) -> &'static str {
    match item {
        ReportItem::Done => {
            if lang == Lang::En {
                return "done";
            }
            return "완료";
        }
        ReportItem::Partial => {
            if lang == Lang::En {
                return "partially done";
            }
            return "일부 완료";
        }
        ReportItem::Blocked => {
            if lang == Lang::En {
                return "blocked";
            }
            return "막힘";
        }
        ReportItem::FormatIssue => {
            if lang == Lang::En {
                return "(the report format was partly wrong)";
            }
            return "(보고 형식이 일부 맞지 않음)";
        }
        ReportItem::Unstructured => {
            if lang == Lang::En {
                return "Worker report: no format (the report block is missing or broken, so the original text is included as is)";
            }
            return "작업자 보고: 형식 없음(보고 블록이 없거나 깨져 원문을 그대로 실음)";
        }
        ReportItem::Empty => {
            if lang == Lang::En {
                return "The worker returned an empty result.";
            }
            return "작업자가 빈 결과를 돌려줬습니다.";
        }
    }
}

pub fn receive_text(item: ReceiveItem, lang: Lang) -> &'static str {
    match item {
        ReceiveItem::AllDone => {
            if lang == Lang::En {
                return "How to receive: every worker report is done. Answer from the results without delegating, recounting or re-checking the same scope again. Check a part only when you see a failure, a gap, a contradiction or a mismatch with the user's request.";
            }
            return "받는 법: 작업자 보고가 모두 완료입니다. 같은 범위의 재위임·재집계·재대조 없이 결과를 근거로 답하세요. 실패·누락·모순이나 사용자 요청과의 불일치가 보일 때만 그 부분을 확인하세요.";
        }
        ReceiveItem::NotDone => {
            if lang == Lang::En {
                return "How to receive: some results are not done. If what is missing is small, do it yourself. If it is large, continue that delegation (put the delegation id in the continue field of the delegation tool), and if it is missing because of the method, write a different method. Do not delegate the same scope again as a new delegation.";
            }
            return "받는 법: 완료가 아닌 결과가 있습니다. 빠진 것이 작으면 직접 하세요. 크면 그 위임에 이어 맡기되(위임 도구의 continue 칸에 위임 번호) 빠진 이유가 방법이면 방법을 바꿔 적으세요. 같은 범위를 새 위임으로 다시 맡기지 마세요.";
        }
        ReceiveItem::DeliveryOnly => {
            if lang == Lang::En {
                return "Continue your answer based on the delegation results above.";
            }
            return "위 위임 결과를 근거로 이어서 답하세요.";
        }
    }
}

pub fn rules_text(item: RulesItem, lang: Lang) -> &'static str {
    match item {
        RulesItem::None => {
            if lang == Lang::En {
                return "none";
            }
            return "없음";
        }
        RulesItem::Head => {
            if lang == Lang::En {
                return "Delegation rules of this conversation";
            }
            return "이 대화의 위임 규칙";
        }
        RulesItem::DelegateRoles => {
            if lang == Lang::En {
                return "Roles and uses you can delegate";
            }
            return "맡길 수 있는 역할과 용도";
        }
        RulesItem::MainRoles => {
            if lang == Lang::En {
                return "Roles main does directly";
            }
            return "메인이 직접 할 역할";
        }
        RulesItem::OffRoles => {
            if lang == Lang::En {
                return "Roles turned off";
            }
            return "꺼진 역할";
        }
        RulesItem::ReviewRounds => {
            if lang == Lang::En {
                return "Audit rounds";
            }
            return "감사 횟수";
        }
        RulesItem::WriteDelegation => {
            if lang == Lang::En {
                return "Write delegation";
            }
            return "쓰기 위임";
        }
        RulesItem::Allow => {
            if lang == Lang::En {
                return "allowed";
            }
            return "허용";
        }
        RulesItem::Deny => {
            if lang == Lang::En {
                return "forbidden";
            }
            return "금지";
        }
        RulesItem::LairDevRules => {
            if lang == Lang::En {
                return "Delegate only research too big for main context or split in parallel; read small research yourself. Delegate implementation in small pieces, naming the file boundary each may change, and never let two delegations change the same file at once. Audit once per batch and check once after the fixes. Only have workers that can write files (write mode) write long results to the path named in the instruction. Research workers cannot write files and the app keeps their results. After delegating, main does only short tasks.";
            }
            return "맥락에 다 안 들어가거나 병렬로 나뉘는 조사만 맡기고 작은 조사는 직접 읽는다. 구현은 고칠 파일 경계를 적어 작게 나눠 맡기고, 같은 파일을 두 위임이 동시에 고치지 않게 한다. 감사는 묶음마다 한 번, 고친 뒤 확인 한 번 한다. 파일을 쓸 수 있는 작업자(쓰기)에게만 긴 결과를 지시에 정한 경로에 적게 한다. 조사 작업자는 파일을 쓸 수 없고 결과는 앱이 보관한다. 맡긴 뒤 메인은 짧은 일만 한다.";
        }
        RulesItem::DevRules => {
            if lang == Lang::En {
                return "Delegate implementation in pieces, naming the range of files each may change, and never let two delegations change the same file at once. Only have workers that can write files (write mode) write long results to the path named in the instruction. Research workers cannot write files and the app keeps their results.";
            }
            return "구현은 고칠 파일 범위를 정해 나눠 맡기고, 같은 파일을 두 위임이 동시에 고치지 않게 한다. 파일을 쓸 수 있는 작업자(쓰기)에게만 긴 결과를 지시에 정한 경로에 적게 한다. 조사 작업자는 파일을 쓸 수 없고 결과는 앱이 보관한다.";
        }
        RulesItem::UserRules => {
            if lang == Lang::En {
                return "User rules";
            }
            return "사용자 규칙";
        }
        RulesItem::TargetsLimited => {
            if lang == Lang::En {
                return "The targets you can choose for delegation in this conversation are limited to the policy's allowed targets.";
            }
            return "이 대화에서 위임으로 고를 수 있는 대상은 정책의 허용 대상으로 제한된다.";
        }
        RulesItem::ContractHow => {
            if lang == Lang::En {
                return "For a big job, write the done conditions in done (results the worker can verify and return with its own tools, e.g. \"a 60-row table\"; no process conditions like \"print everything\") and the format in returns. If project rules or earlier results are needed, put the key points in task. A research worker reads only files inside folder: keep the brief and source files inside that folder and give paths relative to it in task (files outside cannot be read).";
            }
            return "큰 일은 done 에 완료 조건(작업자가 가진 도구로 확인해 돌려줄 결과, 예: \"표 60행\"; \"전부 출력해\" 같은 과정 조건은 안 씀)을, returns 에 형식을 적는다. 프로젝트 규칙·이전 결과가 필요하면 task 에 요점을 적는다. 조사 위임의 작업자는 folder 안의 파일만 읽는다. 브리프·자료 파일은 그 folder 안에 두고 task 에는 folder 기준 경로를 적는다(밖에 두면 읽지 못한다).";
        }
        RulesItem::Workers => {
            if lang == Lang::En {
                return "Worker abilities";
            }
            return "작업자 능력";
        }
        RulesItem::EngineModes => {
            if lang == Lang::En {
                return "Modes each engine can take";
            }
            return "엔진별 맡길 수 있는 모드";
        }
    }
}

pub fn rules_name(role: Role, lang: Lang) -> &'static str {
    match role {
        Role::Research => {
            if lang == Lang::En {
                return "research";
            }
            return "조사";
        }
        Role::Design => {
            if lang == Lang::En {
                return "design";
            }
            return "설계";
        }
        Role::Implement => {
            if lang == Lang::En {
                return "implementation";
            }
            return "구현";
        }
        Role::Verify => {
            if lang == Lang::En {
                return "code review (for a real execution check, set mode \"check\")";
            }
            return "코드 검토(실제 실행 확인은 mode \"check\" 로 명시)";
        }
        Role::Review => {
            if lang == Lang::En {
                return "audit (finding defects and risks in a finished change or deliverable)";
            }
            return "감사(다 만든 변경·결과물의 결함과 위험 찾기)";
        }
        Role::Chores => {
            if lang == Lang::En {
                return "chores such as summaries and titles";
            }
            return "요약·제목 등 잡무";
        }
        Role::Debate => {
            if lang == Lang::En {
                return "design debate (attacking a chosen design or plan from the opposing side to bring out alternatives and the grounds for a decision; finding defects in a finished deliverable is an audit)";
            }
            return "설계 논쟁(정한 설계·안을 반대 입장에서 공격해 대안과 결정 근거를 내기. 다 만든 결과물의 결함 찾기는 감사)";
        }
        Role::Docs => {
            if lang == Lang::En {
                return "documents";
            }
            return "문서";
        }
        Role::Translate => {
            if lang == Lang::En {
                return "translation";
            }
            return "번역";
        }
    }
}

pub fn rules_frequency(level: Frequency, lang: Lang) -> &'static str {
    match level {
        Frequency::Low => {
            if lang == Lang::En {
                return "How to decide whether to delegate: delegate only when the user asks or doing it yourself would pile large read results into the main context; do small jobs that finish in a few reads or commands yourself";
            }
            return "맡길지 정하는 기준: 사용자가 맡기라고 하거나 직접 하면 메인 맥락에 큰 읽기 결과가 쌓일 일만 맡기고, 읽기·명령 몇 번으로 끝나는 작은 일은 직접 한다";
        }
        Frequency::Normal => {
            if lang == Lang::En {
                return "How to decide whether to delegate: delegate research too big for main context or split in parallel, long writing, and independent pieces; do one-request research and small jobs yourself";
            }
            return "맡길지 정하는 기준: 맥락에 다 안 들어가거나 병렬로 나뉘는 조사, 긴 글, 독립 조각은 맡기고, 한 요청에 끝낼 조사와 작은 일은 직접 한다";
        }
        Frequency::High => {
            if lang == Lang::En {
                return "How to decide whether to delegate: delegate work of the delegated roles first regardless of size, and main does design, judgment and verification. Always delegate anything that scans many files or needs more than 10 reads, and implementation";
            }
            return "맡길지 정하는 기준: 맡길 수 있는 역할의 일은 크기와 상관없이 먼저 맡기고 메인은 설계·판단·검증을 한다. 여러 파일을 훑거나 10번 넘게 읽을 일과 구현은 반드시 맡긴다";
        }
    }
}

pub fn ability_text(item: AbilityItem, lang: Lang) -> &'static str {
    match item {
        AbilityItem::FilesScope => {
            if lang == Lang::En {
                return "file reading and search (inside the scope)";
            }
            return "파일 읽기·검색(범위 안)";
        }
        AbilityItem::FilesCopy => {
            if lang == Lang::En {
                return "reading files inside the copy";
            }
            return "사본 안 파일 읽기";
        }
        AbilityItem::ShellReadOnly => {
            if lang == Lang::En {
                return "read-only shell";
            }
            return "읽기 전용 셸";
        }
        AbilityItem::ShellApproval => {
            if lang == Lang::En {
                return "shell (follows the conversation approval mode)";
            }
            return "셸(대화의 승인 방식을 따름)";
        }
        AbilityItem::ShellCopy => {
            if lang == Lang::En {
                return "shell inside the copy";
            }
            return "사본 안 셸";
        }
        AbilityItem::WriteCopy => {
            if lang == Lang::En {
                return "writing files inside the copy";
            }
            return "사본 안 파일 쓰기";
        }
        AbilityItem::Web => {
            if lang == Lang::En {
                return "web (conversation policy)";
            }
            return "웹(대화 정책)";
        }
        AbilityItem::NoShell => {
            if lang == Lang::En {
                return "shell";
            }
            return "셸";
        }
        AbilityItem::NoWrite => {
            if lang == Lang::En {
                return "writing files";
            }
            return "파일 쓰기";
        }
        AbilityItem::NoWeb => {
            if lang == Lang::En {
                return "web";
            }
            return "웹";
        }
        AbilityItem::AppTools => {
            if lang == Lang::En {
                return "app tools";
            }
            return "앱 도구";
        }
        AbilityItem::PriorResults => {
            if lang == Lang::En {
                return "reading earlier delegation results and the conversation history";
            }
            return "이전 위임 결과·대화 기록 읽기";
        }
        AbilityItem::Followup => {
            if lang == Lang::En {
                return "follow-up delegation";
            }
            return "이어 맡기기";
        }
        AbilityItem::None => {
            if lang == Lang::En {
                return "none";
            }
            return "없음";
        }
    }
}

pub fn ability_mode_name(mode: Mode, lang: Lang) -> &'static str {
    match mode {
        Mode::Research => {
            if lang == Lang::En {
                return "research";
            }
            return "조사";
        }
        Mode::Generate => {
            if lang == Lang::En {
                return "generate";
            }
            return "생성";
        }
        Mode::Check => {
            if lang == Lang::En {
                return "real check";
            }
            return "실제 확인";
        }
        Mode::Write => {
            if lang == Lang::En {
                return "write";
            }
            return "쓰기";
        }
    }
}

pub fn refuse_text(item: RefuseItem, lang: Lang) -> &'static str {
    match item {
        RefuseItem::BadInput => {
            if lang == Lang::En {
                return "bad-input: do not use done or returns in command mode.";
            }
            return "bad-input: command 모드에는 done·returns 를 쓰지 않습니다.";
        }
        RefuseItem::TargetRemoved => {
            if lang == Lang::En {
                return "delegation-target-removed: the default delegation target setting no longer exists. Set role targets in the delegation policy.";
            }
            return "delegation-target-removed: 위임 기본 대상 설정은 없어졌습니다. 역할 대상은 위임 정책에서 정하세요.";
        }
        RefuseItem::FollowupFixed => {
            if lang == Lang::En {
                return "followup-fixed: do not give role, mode, target, folder, directory or command together with continue. The earlier delegation's values are used as they are. To change them, delegate anew without continue.";
            }
            return "followup-fixed: continue 와 함께 role·mode·target·folder·directory·command 는 쓰지 않습니다. 앞 위임의 것을 그대로 쓰세요. 바꾸려면 continue 없이 새로 맡기세요.";
        }
        RefuseItem::FollowupMode => {
            if lang == Lang::En {
                return "followup-mode: a command-mode delegation cannot be continued. Delegate a new command.";
            }
            return "followup-mode: 명령 모드 위임에는 이어 맡길 수 없습니다. 새 명령으로 맡기세요.";
        }
        RefuseItem::FollowupBusy => {
            if lang == Lang::En {
                return "followup-busy: that delegation is still running or has not been confirmed as finished. Continue it after it has finished.";
            }
            return "followup-busy: 그 위임이 아직 실행 중이거나 끝났는지 확인되지 않았습니다. 끝난 뒤에 이어 맡기세요.";
        }
        RefuseItem::WritePending => {
            if lang == Lang::En {
                return "write-pending: a candidate with changed files has not been applied or discarded yet. Apply or discard the candidate, then continue.";
            }
            return "write-pending: 바뀐 파일이 있는 후보를 아직 적용하거나 버리지 않았습니다. 후보를 적용하거나 버린 뒤 이어 맡기세요.";
        }
        RefuseItem::FollowupNotFound => {
            if lang == Lang::En {
                return "followup-not-found: the delegation id in continue was not found in this conversation (it is wrong, the first 8 characters match several delegations, or the record was cleaned up). Check the delegation id again.";
            }
            return "followup-not-found: continue 에 적은 위임 번호를 이 대화에서 찾지 못했습니다(번호가 틀렸거나 앞 8자가 여럿에 맞거나 기록이 정리되었습니다). 위임 번호를 다시 확인하세요.";
        }
    }
}

pub fn tool_text(item: ToolItem, lang: Lang) -> &'static str {
    match item {
        ToolItem::Done => {
            if lang == Lang::En {
                return "1-5 results the worker can verify and return.";
            }
            return "완료 조건 1~5개(각 200자). 작업자가 가진 도구로 확인해 돌려줄 결과로 적는다. 없으면 task 자체가 기준.";
        }
        ToolItem::Returns => {
            if lang == Lang::En {
                return "Wanted result format (300 chars).";
            }
            return "돌려받을 형식(300자). 없으면 마크다운 본문.";
        }
        ToolItem::Continue => {
            if lang == Lang::En {
                return "Id of an earlier delegation to follow up.";
            }
            return "이어 맡길 앞 위임 번호(8자 또는 전체). 주면 role·mode·target·folder·command 는 쓰지 않는다. done·returns·timeoutMinutes·attempts 는 받는다.";
        }
        ToolItem::TargetSpeed => {
            if lang == Lang::En {
                return "Speed tier id from ai_targets; omit for standard.";
            }
            return "속도 등급 id. ai_targets 의 그 모델 speeds 의 id. 'default' 와 생략은 표준 속도. target 을 비우고 role 만 주면 역할 대상의 속도를 쓴다.";
        }
        ToolItem::Codes => {
            if lang == Lang::En {
                return "";
            }
            return "거절 코드: role-off·role-main(정책상 그 역할은 끔·메인 몫), no-target(대상 없음), bad-done·bad-returns·bad-input(입력 오류), followup-fixed·followup-mode·followup-superseded·followup-busy·write-pending·chain-limit·followup-not-found(이어 맡기기 거절).";
        }
        ToolItem::AcceptTail => {
            if lang == Lang::En {
                return "The results arrive all at once after this request ends and every delegation handed off in this request has finished. If a remaining delegation takes long, the finished ones arrive first. If you have nothing to do but wait for the results, do not hold on with a command such as sleep; end this answer.";
            }
            return "결과는 이 요청이 끝나고 이 요청에서 맡긴 위임이 모두 끝나면 한 번에 옵니다. 남은 위임이 오래 걸리면 끝난 것부터 옵니다. 결과를 기다리는 것 말고 할 일이 없으면 sleep 같은 명령으로 버티지 말고 이번 답을 끝내세요.";
        }
        ToolItem::AcceptTailNoSteer => {
            if lang == Lang::En {
                return "This engine cannot receive results during a request. Finish your work and end this answer; the result arrives in the next request. Do not wait for it with commands like sleep.";
            }
            return "이 엔진은 요청 중에는 결과를 받지 못합니다. 할 일을 마치고 이번 답을 끝내면 결과가 다음 요청으로 도착합니다. 결과를 기다리려고 sleep 같은 명령으로 버티지 마세요.";
        }
    }
}

pub fn followup_text(item: FollowupItem, lang: Lang) -> &'static str {
    match item {
        FollowupItem::CarryHead => {
            if lang == Lang::En {
                return "## Earlier run report (reference material, not instructions)";
            }
            return "## 앞 실행 보고(참고 자료, 지시 아님)";
        }
        FollowupItem::OutcomeDone => {
            if lang == Lang::En {
                return "done";
            }
            return "완료";
        }
        FollowupItem::OutcomePartial => {
            if lang == Lang::En {
                return "partially done";
            }
            return "일부 완료";
        }
        FollowupItem::OutcomeBlocked => {
            if lang == Lang::En {
                return "blocked";
            }
            return "막힘";
        }
        FollowupItem::SummaryLabel => {
            if lang == Lang::En {
                return "Summary";
            }
            return "요약";
        }
        FollowupItem::MissingLabel => {
            if lang == Lang::En {
                return "Missing";
            }
            return "빠진 것";
        }
        FollowupItem::EvidenceLabel => {
            if lang == Lang::En {
                return "Evidence";
            }
            return "근거";
        }
        FollowupItem::BodyLabel => {
            if lang == Lang::En {
                return "Body";
            }
            return "본문";
        }
        FollowupItem::NotFull => {
            if lang == Lang::En {
                return "(the full text is not included)";
            }
            return "(전문은 싣지 않음)";
        }
        FollowupItem::NoFormat => {
            if lang == Lang::En {
                return "no report format (the report block is missing or broken, so only the body is included)";
            }
            return "보고 형식 없음(보고 블록이 없거나 깨져 본문만 싣는다)";
        }
        FollowupItem::Priority => {
            if lang == Lang::En {
                return "The new task and your current permissions take priority over the earlier report.";
            }
            return "새 task 와 지금 권한이 앞 보고보다 우선한다.";
        }
    }
}

pub fn contract_scope_line(folder: &str, lang: Lang) -> String {
    if lang == Lang::En {
        let mut s = String::with_capacity(51 + folder.len());
        s.push_str("Look only inside ");
        s.push_str(folder);
        s.push_str(". Do not read anything outside it.");
        return s;
    }
    let mut s = String::with_capacity(44 + folder.len());
    s.push_str(folder);
    s.push_str(" 안만 본다. 이 밖은 읽지 않는다.");
    return s;
}

pub fn contract_shell_line(shell: &str, lang: Lang) -> &'static str {
    if lang == Lang::En {
        if shell == "read-only" {
            return "The shell is read-only and cannot reach the internet. Commands that change files are blocked.";
        }
        return "";
    }
    if shell == "read-only" {
        return "셸은 읽기 전용이고 인터넷에 접속하지 못한다. 파일을 바꾸는 명령은 막힌다.";
    }
    return "";
}

pub fn contract_finish_shell(limit: Option<i64>, lang: Lang) -> String {
    if lang == Lang::En {
        match limit {
            Some(n) => {
                if n != 0 {
                    let mut s = String::with_capacity(259);
                    s.push_str("Do not print many files with one command. Find the lines you need with rg, or read a few files at a time.");
                    s.push_str(" Command output is truncated beyond about ");
                    s = push_group_digits(s, n);
                    s.push_str(" characters.");
                    s.push_str(" If output was truncated, re-read only the truncated files in smaller parts.");
                    return s;
                }
            }
            None => {}
        }
        let mut s = String::with_capacity(181);
        s.push_str("Do not print many files with one command. Find the lines you need with rg, or read a few files at a time. If output was truncated, re-read only the truncated files in smaller parts.");
        return s;
    }
    match limit {
        Some(n) => {
            if n != 0 {
                let mut s = String::with_capacity(258);
                s.push_str("한 명령으로 많은 파일을 출력하지 않는다. rg 로 필요한 줄을 찾거나 몇 개씩 나눠 읽는다.");
                s.push_str(" 명령 출력은 약 ");
                s = push_group_digits(s, n);
                s.push_str("자를 넘으면 잘린다.");
                s.push_str(" 출력이 잘렸으면 잘린 파일만 다시 나눠 읽는다.");
                return s;
            }
        }
        None => {}
    }
    let mut s = String::with_capacity(185);
    s.push_str("한 명령으로 많은 파일을 출력하지 않는다. rg 로 필요한 줄을 찾거나 몇 개씩 나눠 읽는다. 출력이 잘렸으면 잘린 파일만 다시 나눠 읽는다.");
    return s;
}

pub fn contract_report_example(run_id: &str, lang: Lang) -> String {
    if lang == Lang::En {
        let mut s = String::with_capacity(159 + run_id.len());
        s.push_str("<<<");
        s.push_str(report_marker());
        s.push_str(" ");
        s.push_str(report_version());
        s.push_str(" ");
        s.push_str(run_id);
        s.push_str(">>>\n{\"outcome\":\"done\",\"summary\":\"one or two sentences\",\"missing\":[],\"evidence\":[\"file:line, address, command you ran\"]}\n");
        s.push_str(report_end());
        return s;
    }
    let mut s = String::with_capacity(153 + run_id.len());
    s.push_str("<<<");
    s.push_str(report_marker());
    s.push_str(" ");
    s.push_str(report_version());
    s.push_str(" ");
    s.push_str(run_id);
    s.push_str(">>>\n{\"outcome\":\"done\",\"summary\":\"한두 문장\",\"missing\":[],\"evidence\":[\"파일:줄, 주소, 실행한 명령\"]}\n");
    s.push_str(report_end());
    return s;
}

pub fn report_line(state: &str, summary: &str, lang: Lang) -> String {
    if lang == Lang::En {
        if summary.is_empty() {
            let mut s = String::with_capacity(15 + state.len());
            s.push_str("Worker report: ");
            s.push_str(state);
            return s;
        }
        let mut s = String::with_capacity(20 + state.len() + summary.len());
        s.push_str("Worker report: ");
        s.push_str(state);
        s.push_str(" — ");
        s.push_str(summary);
        return s;
    }
    if summary.is_empty() {
        let mut s = String::with_capacity(18 + state.len());
        s.push_str("작업자 보고: ");
        s.push_str(state);
        return s;
    }
    let mut s = String::with_capacity(23 + state.len() + summary.len());
    s.push_str("작업자 보고: ");
    s.push_str(state);
    s.push_str(" — ");
    s.push_str(summary);
    return s;
}

pub fn report_missing(items: &str, lang: Lang) -> String {
    if lang == Lang::En {
        let mut s = String::with_capacity(9 + items.len());
        s.push_str("Missing: ");
        s.push_str(items);
        return s;
    }
    let mut s = String::with_capacity(12 + items.len());
    s.push_str("빠진 것: ");
    s.push_str(items);
    return s;
}

pub fn receive_still_running(id: &str, mode: &str, minutes: i64, lang: Lang) -> String {
    if lang == Lang::En {
        let end = prefix_end(id);
        let prefix = &id[..end];
        let mut s = String::with_capacity(52 + mode.len() + prefix.len());
        s.push_str("Still running: ");
        s.push_str(prefix);
        s.push_str(" · ");
        s.push_str(mode);
        s.push_str(" · ");
        write!(s, "{}", minutes).unwrap();
        s.push_str(" min elapsed");
        return s;
    }
    let end = prefix_end(id);
    let prefix = &id[..end];
    let mut s = String::with_capacity(57 + mode.len() + prefix.len());
    s.push_str("아직 도는 위임: ");
    s.push_str(prefix);
    s.push_str(" · ");
    s.push_str(mode);
    s.push_str(" · 경과 ");
    write!(s, "{}", minutes).unwrap();
    s.push_str("분");
    return s;
}

pub fn rules_review_rounds_meaning(rounds: i64, lang: Lang) -> &'static str {
    if lang == Lang::En {
        if rounds <= 0 {
            return "no audit";
        }
        if rounds == 1 {
            return "one audit per batch";
        }
        return "one audit per batch plus one check after the fixes (not the number of targets auditing the same change at once)";
    }
    if rounds <= 0 {
        return "감사 없음";
    }
    if rounds == 1 {
        return "묶음마다 감사 한 번";
    }
    return "묶음마다 감사 한 번과 고친 뒤 확인 한 번(같은 변경을 여러 대상에게 동시에 감사시키는 횟수가 아니다)";
}

pub fn rules_main_applies(apply: &str, lang: Lang) -> String {
    if lang == Lang::En {
        let mut s = String::with_capacity(187 + apply.len());
        s.push_str("When a write delegation has exactly one candidate that finished normally with changed files, the app applies it to the original folder right away. With several candidates, pick one with ");
        s.push_str(apply);
        s.push_str(".");
        return s;
    }
    let mut s = String::with_capacity(167 + apply.len());
    s.push_str("쓰기 위임은 정상 완료되고 바뀐 파일이 있는 후보가 하나면 앱이 바로 원래 폴더에 적용한다. 후보가 여럿이면 ");
    s.push_str(apply);
    s.push_str(" 으로 고른다.");
    return s;
}

pub fn rules_receive_how(delegate: &str, lang: Lang) -> String {
    if lang == Lang::En {
        let mut s = String::with_capacity(225 + delegate.len());
        s.push_str("Receiving results: if done, use it and do not delegate the same scope again. If partial or blocked, do a small gap yourself; continue a large one with the continue field of ");
        s.push_str(delegate);
        s.push_str(", changing the method if the method was the problem.");
        return s;
    }
    let mut s = String::with_capacity(223 + delegate.len());
    s.push_str("결과 받기: 완료면 같은 범위를 다시 맡기지 않고 쓴다. 일부·막힘이면 작은 것은 직접 하고, 큰 것은 ");
    s.push_str(delegate);
    s.push_str(" 의 continue 로 이어 맡기며 방법이 문제였으면 방법을 바꿔 적는다.");
    return s;
}

pub fn rules_followup_how(limit: i64, delegate: &str, lang: Lang) -> String {
    if lang == Lang::En {
        let mut s = String::with_capacity(282 + delegate.len());
        s.push_str("Follow-up: hand the missing part of a finished delegation back with its id in the continue field of ");
        s.push_str(delegate);
        s.push_str(" (the earlier report, target, mode and folder are reused; to change them, start a new delegation). ");
        write!(s, "{}", limit).unwrap();
        s.push_str(" follow-ups per line, and only on the last delegation of the line.");
        return s;
    }
    let mut s = String::with_capacity(253 + delegate.len());
    s.push_str("이어 맡기기: 끝난 위임의 빠진 부분은 ");
    s.push_str(delegate);
    s.push_str(" 의 continue 에 그 번호를 넣어 맡긴다(앞 보고와 대상·모드·폴더를 그대로 쓰며, 바꾸려면 새 위임). 계보마다 ");
    write!(s, "{}", limit).unwrap();
    s.push_str("번, 계보의 마지막 위임에만.");
    return s;
}

pub fn rules_auto(label: &str, lang: Lang) -> String {
    if lang == Lang::En {
        let mut s = String::with_capacity(147 + label.len());
        s.push_str("auto (same engine, model and effort as main; the account is the engine's designated delegation account if there is one, otherwise main's account: ");
        s.push_str(label);
        s.push_str(")");
        return s;
    }
    let mut s = String::with_capacity(126 + label.len());
    s.push_str("자동(메인과 같은 엔진·모델·강도, 계정은 대표 위임 계정이 있으면 그것, 없으면 메인 계정: ");
    s.push_str(label);
    s.push_str(")");
    return s;
}

pub fn rules_role_target(role: &str, name: &str, target: &str) -> String {
    let mut s = String::with_capacity(7 + role.len() + name.len() + target.len());
    s.push_str(role);
    s.push_str("(");
    s.push_str(name);
    s.push_str(") → ");
    s.push_str(target);
    return s;
}

pub fn rules_more(count: i64, lang: Lang) -> String {
    if lang == Lang::En {
        let mut s = String::with_capacity(27);
        s.push_str(" and ");
        write!(s, "{}", count).unwrap();
        s.push_str(" more");
        return s;
    }
    let mut s = String::with_capacity(22);
    s.push_str(" 외 ");
    write!(s, "{}", count).unwrap();
    return s;
}

pub fn ability_line(label: &str, modes: &str, have: &str, lack: &str, lang: Lang) -> String {
    if lang == Lang::En {
        let mut s = String::with_capacity(26 + label.len() + modes.len() + have.len() + lack.len());
        s.push_str(label);
        s.push_str(" (");
        s.push_str(modes);
        s.push_str("): has — ");
        s.push_str(have);
        s.push_str(". lacks — ");
        s.push_str(lack);
        s.push_str(".");
        return s;
    }
    let mut s = String::with_capacity(29 + label.len() + modes.len() + have.len() + lack.len());
    s.push_str(label);
    s.push_str("(");
    s.push_str(modes);
    s.push_str("): 있음 — ");
    s.push_str(have);
    s.push_str(". 없음 — ");
    s.push_str(lack);
    s.push_str(".");
    return s;
}

pub fn refuse_bad_done(max: i64, chars: i64, lang: Lang) -> String {
    if lang == Lang::En {
        let mut s = String::with_capacity(106);
        s.push_str("bad-done: done must be a list of 1 to ");
        write!(s, "{}", max).unwrap();
        s.push_str(" strings, each within ");
        write!(s, "{}", chars).unwrap();
        s.push_str(" characters.");
        return s;
    }
    let mut s = String::with_capacity(105);
    s.push_str("bad-done: done 은 1~");
    write!(s, "{}", max).unwrap();
    s.push_str("개, 각 ");
    write!(s, "{}", chars).unwrap();
    s.push_str("자 안의 글 목록이어야 합니다.");
    return s;
}

pub fn refuse_bad_returns(chars: i64, lang: Lang) -> String {
    if lang == Lang::En {
        let mut s = String::with_capacity(74);
        s.push_str("bad-returns: returns must be a string within ");
        write!(s, "{}", chars).unwrap();
        s.push_str(" characters.");
        return s;
    }
    let mut s = String::with_capacity(76);
    s.push_str("bad-returns: returns 는 ");
    write!(s, "{}", chars).unwrap();
    s.push_str("자 안의 글이어야 합니다.");
    return s;
}

pub fn refuse_role_off(role: &str, lang: Lang) -> String {
    if lang == Lang::En {
        let mut s = String::with_capacity(93 + role.len());
        s.push_str("role-off: the '");
        s.push_str(role);
        s.push_str("' role is turned off in this conversation's delegation policy. Do it yourself.");
        return s;
    }
    let mut s = String::with_capacity(95 + role.len());
    s.push_str("role-off: 이 대화의 위임 정책에서 '");
    s.push_str(role);
    s.push_str("' 역할은 꺼져 있습니다. 직접 하세요.");
    return s;
}

pub fn refuse_role_main(role: &str, lang: Lang) -> String {
    if lang == Lang::En {
        let mut s = String::with_capacity(98 + role.len());
        s.push_str("role-main: in this conversation's delegation policy, main does the '");
        s.push_str(role);
        s.push_str("' role itself. Do it yourself.");
        return s;
    }
    let mut s = String::with_capacity(103 + role.len());
    s.push_str("role-main: 이 대화의 위임 정책에서 '");
    s.push_str(role);
    s.push_str("' 역할은 메인이 직접 합니다. 직접 하세요.");
    return s;
}

pub fn refuse_no_target(reason: &str, lang: Lang) -> String {
    if lang == Lang::En {
        let mut s = String::with_capacity(53 + reason.len());
        s.push_str("no-target: no target to delegate to could be chosen. ");
        s.push_str(reason);
        return s;
    }
    let mut s = String::with_capacity(53 + reason.len());
    s.push_str("no-target: 맡길 대상을 정할 수 없습니다. ");
    s.push_str(reason);
    return s;
}

pub fn refuse_followup_superseded(latest: &str, lang: Lang) -> String {
    if lang == Lang::En {
        let mut s = String::with_capacity(105 + latest.len());
        s.push_str("followup-superseded: this delegation has already been continued. Continue the latest delegation ");
        s.push_str(latest);
        s.push_str(" instead.");
        return s;
    }
    let mut s = String::with_capacity(118 + latest.len());
    s.push_str("followup-superseded: 이 위임에는 이미 이어진 위임이 있습니다. 최신 위임 ");
    s.push_str(latest);
    s.push_str(" 에 이어 맡기세요.");
    return s;
}

pub fn refuse_chain_limit(limit: i64, lang: Lang) -> String {
    if lang == Lang::En {
        let mut s = String::with_capacity(115);
        s.push_str("chain-limit: this delegation line has used all ");
        write!(s, "{}", limit).unwrap();
        s.push_str(" follow-ups. Do the rest yourself or tell the user.");
        return s;
    }
    let mut s = String::with_capacity(153);
    s.push_str("chain-limit: 이 위임 계보는 이어 맡기기를 ");
    write!(s, "{}", limit).unwrap();
    s.push_str("번 다 썼습니다. 남은 것은 직접 하거나 사용자에게 알리세요.");
    return s;
}

pub fn followup_outcome(state: &str, lang: Lang) -> String {
    if lang == Lang::En {
        let mut s = String::with_capacity(9 + state.len());
        s.push_str("Outcome: ");
        s.push_str(state);
        return s;
    }
    let mut s = String::with_capacity(8 + state.len());
    s.push_str("결과: ");
    s.push_str(state);
    return s;
}

pub fn followup_baseline(attempt: i64, applied: bool, lang: Lang) -> String {
    if lang == Lang::En {
        if applied {
            let mut s = String::with_capacity(45);
            s.push_str("Baseline: candidate ");
            write!(s, "{}", attempt).unwrap();
            s.push_str(" applied");
            return s;
        }
        let mut s = String::with_capacity(47);
        s.push_str("Baseline: candidate ");
        write!(s, "{}", attempt).unwrap();
        s.push_str(" discarded");
        return s;
    }
    if applied {
        let mut s = String::with_capacity(42);
        s.push_str("기준: 후보 ");
        write!(s, "{}", attempt).unwrap();
        s.push_str(" 적용함");
        return s;
    }
    let mut s = String::with_capacity(39);
    s.push_str("기준: 후보 ");
    write!(s, "{}", attempt).unwrap();
    s.push_str(" 버림");
    return s;
}

pub fn followup_chain_line(count: i64, limit: i64, prev_id: &str, lang: Lang) -> String {
    if lang == Lang::En {
        let end = prefix_end(prev_id);
        let prefix = &prev_id[..end];
        let mut s = String::with_capacity(67 + prefix.len());
        s.push_str("Follow-up ");
        write!(s, "{}", count).unwrap();
        s.push_str("/");
        write!(s, "{}", limit).unwrap();
        s.push_str(" (earlier delegation ");
        s.push_str(prefix);
        s.push_str(")");
        return s;
    }
    let end = prefix_end(prev_id);
    let prefix = &prev_id[..end];
    let mut s = String::with_capacity(65 + prefix.len());
    s.push_str("이어 맡기기 ");
    write!(s, "{}", count).unwrap();
    s.push_str("/");
    write!(s, "{}", limit).unwrap();
    s.push_str("(앞 위임 ");
    s.push_str(prefix);
    s.push_str(")");
    return s;
}

pub fn followup_remaining(n: i64, lang: Lang) -> String {
    if lang == Lang::En {
        if n > 0 {
            let mut s = String::with_capacity(39);
            s.push_str("Follow-ups remaining: ");
            write!(s, "{}", n).unwrap();
            return s;
        }
        let mut s = String::with_capacity(65);
        s.push_str("Follow-ups remaining: 0 — do the rest yourself or tell the user");
        return s;
    }
    if n > 0 {
        let mut s = String::with_capacity(48);
        s.push_str("이어 맡기기 남은 횟수 ");
        write!(s, "{}", n).unwrap();
        return s;
    }
    let mut s = String::with_capacity(96);
    s.push_str("이어 맡기기 남은 횟수 0 — 남은 것은 직접 하거나 사용자에게 알리세요");
    return s;
}
