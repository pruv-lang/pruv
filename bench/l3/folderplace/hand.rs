#[path="hand/form.rs"] mod form;
#[path="hand/winroot.rs"] mod winroot;
#[path="hand/wsfolder.rs"] mod wsfolder;
#[path="hand/broadscope.rs"] mod broadscope;

#[derive(PartialEq)]
pub enum Kind { New, Existing }
pub struct FolderPlace { pub kind: Kind, pub path: String, pub trust: Option<bool>, pub broad: Option<bool> }
pub struct Project { pub id: String }
pub struct Owner { pub path: String, pub id: Option<String> }
pub struct Stat {
    pub canonical: String, pub errno: String, pub directory: bool,
    pub link_errno: String, pub linked: bool, pub secret: bool
}
pub enum WireValue { Text(String), Number(i64) }
pub struct Arg { pub name: String, pub value: WireValue }
pub struct Fault { pub code: String, pub key: String, pub message: String, pub args: Vec<Arg> }
pub struct PlaceDeps {
    pub root: Option<String>, pub data: String, pub home: String, pub platform: i64, pub systems: Vec<String>,
    pub workspace: Stat, pub target: Stat, pub inherited: Stat,
    pub owner: Option<Owner>, pub project: Option<Project>, pub created_path: String,
    pub outside_error: Option<Fault>, pub lookup_error: Option<Fault>,
    pub create_error: Option<Fault>, pub verify_error: Option<Fault>
}
pub enum Action { Create, Outside, Lookup, Verify }
pub struct Call { pub action: Action, pub arg: String, pub project: Option<String> }
pub enum Outcome { Placed(String, bool, Option<String>), Failed(Fault) }
pub struct Reply { pub outcome: Outcome, pub calls: Vec<Call> }

fn root_path(d: &PlaceDeps) -> &str {
    match &d.root {
        Some(path) => { return path; },
        None => { return ""; },
    }
}

fn errno_code(s: &str) -> i64 {
    if s == "" { return 0; }
    if s == "ENOENT" { return 1; }
    if s == "ENOTDIR" { return 2; }
    if s == "EACCES" { return 3; }
    if s == "EPERM" { return 4; }
    return 5;
}

// Real paths in a snapshot are already absolute and resolved.
fn inside_key(path: &str, platform: i64) -> String {
    if platform != 0 { return path.to_owned(); }
    let form: Option<String> = form::windows_form(path);
    match &form {
        Some(s) => { return s.to_lowercase(); }
        None => { return String::new(); }
    }
}

fn session(path: &str, d: &PlaceDeps, w: &Stat, t: &Stat) -> i64 {
    let mut is_root: bool = w.canonical == "/";
    if d.platform == 0 { is_root = winroot::win32_root(w.canonical.as_bytes()) == w.canonical.len(); }
    let root_key: String = inside_key(&w.canonical, d.platform);
    let home_key: String = inside_key(&d.home, d.platform);
    let target_key: String = inside_key(&t.canonical, d.platform);
    return wsfolder::session_path_code(root_path(d), &w.canonical, errno_code(&w.errno), w.directory, is_root,
        &root_key, &home_key, errno_code(&w.link_errno), w.linked, path, &t.canonical, d.platform,
        errno_code(&t.errno), t.directory, errno_code(&t.link_errno), t.linked, &target_key);
}

#[derive(PartialEq)]
enum Consent { Absent, Human, Inherited }
fn check(t: &Stat, d: &PlaceDeps, consent: Consent) -> i64 {
    let mut mode: i64 = 0;
    if consent == Consent::Human { mode = 1; }
    if consent == Consent::Inherited { mode = 2; }
    let code: i64 = broadscope::check_broad_code(&t.canonical, &d.data, &d.home, &d.systems, t.secret, mode, d.platform);
    if code < 0 { return code; }
    return 0;
}
fn outside(path: &str, t: &Stat, d: &PlaceDeps, consent: Consent) -> i64 {
    let code: i64 = wsfolder::outside_code(path, d.platform, errno_code(&t.errno), t.directory, true);
    if code != 0 { return code; }
    return check(t, d, consent);
}

// 0 selects the canonical path. -4 and -5 extend the two reused verdict sets.
fn project_folder(p: &FolderPlace, d: &PlaceDeps) -> i64 {
    if root_path(d).is_empty() { return -4; }
    let mut consent: Consent = Consent::Absent;
    if p.broad == Some(true) { consent = Consent::Human; }
    let code: i64 = session(&p.path, d, &d.workspace, &d.target);
    if code == 0 { return check(&d.target, d, consent); }
    if !wsfolder::outside_problem(code) { return code; }
    if p.trust == Some(true) { return outside(&p.path, &d.target, d, consent); }
    if outside(&p.path, &d.target, d, Consent::Absent) == -3 {
        if p.broad != Some(true) { return -3; }
        return outside(&p.path, &d.target, d, consent);
    }
    return -5;
}

fn join3(a: &str, b: &str, c: &str) -> String {
    let mut s: String = a.to_owned();
    s.push_str(b);
    s.push_str(c);
    return s;
}
fn join5(a: &str, b: &str, c: &str, d: &str, e: &str) -> String {
    let mut s: String = join3(a, b, c);
    s.push_str(d);
    s.push_str(e);
    return s;
}
fn arg(name: &str, value: &str) -> Arg {
    return Arg { name: name.to_owned(), value: WireValue::Text(value.to_owned()) };
}
fn fault(code: &str, key: &str, message: String, args: Vec<Arg>) -> Fault {
    return Fault { code: code.to_owned(), key: key.to_owned(), message: message, args: args };
}
fn simple(code: &str, key: &str, message: &str) -> Fault {
    return fault(code, key, message.to_owned(), Vec::new());
}
fn no_workspace_error() -> Fault {
    return simple("no-workspace", "wireWork.workspace.noneChosen", "먼저 앱에서 사용할 작업 폴더를 선택하고 확인해 줘.");
}
fn copy_fault(f: &Fault) -> Fault {
    let mut args: Vec<Arg> = Vec::new();
    for item in &f.args {
        match &item.value {
            WireValue::Text(text) => { args.push(arg(&item.name, text)); },
            WireValue::Number(n) => {
                args.push(Arg { name: item.name.to_owned(), value: WireValue::Number(*n) });
            }
        }
    }
    return fault(&f.code, &f.key, f.message.to_owned(), args);
}

fn problem(code: i64, path: &str, t: &Stat) -> Fault {
    let root: bool = code >= 21;
    let kind: i64 = code % 10;
    let label: &str = if root { "앱 작업 폴더" } else { "프로젝트 폴더" };
    let prefix: &str = if root { "wireWork.folder.rootFix." } else if code >= 11 { "wireWork.folder.project." } else { "wireWork.folder.generic." };
    let tag: &str = if code == 1 || code == 2 { "folder-missing" } else { "" };
    let suffix: &str = if kind == 1 || (root && kind == 2) { "missing" } else if kind == 2 { "notDir" } else if kind == 3 { "denied" } else { "other" };
    let fix: &str = if kind == 3 { "이 앱이 그 폴더를 열 수 있게 허용하거나" } else if kind == 4 { "폴더를 확인하거나" } else { "폴더를 같은 경로에 되돌리거나" };
    let mut extra: String = String::new();
    let mut msg: String = String::new();
    if kind == 1 {
        msg = join5(label, "를 찾을 수 없어(", path, "). ", "지워졌거나 옮겨졌거나 이름이 바뀌었을 수 있고, 외장 디스크라면 연결이 끊겼을 수 있어.");
    } else if kind == 2 {
        msg = join5(label, " 자리에 폴더가 아닌 파일이 있어(", path, ").", "");
    } else if kind == 3 {
        msg = join5(label, "에 접근할 권한이 없어(", path, ").", "");
    } else {
        if !t.errno.is_empty() { extra = join3(", ", &t.errno, ""); }
        else if !t.link_errno.is_empty() { extra = join3(", ", &t.link_errno, ""); }
        msg = join5(label, "를 확인하지 못했어(", path, &extra, ").");
    }
    let mut args: Vec<Arg> = Vec::new();
    if root {
        let mut ko: String = String::new();
        let mut en: String = String::new();
        if kind == 1 {
            ko = join3("앱 작업 폴더를 찾을 수 없습니다(", path, "). 지워졌거나 옮겨졌거나 이름이 바뀌었을 수 있고, 외장 디스크라면 연결이 끊겼을 수 있습니다.");
            en = join3("The app work folder was not found (", path, "). It may have been deleted, moved, or renamed, or an external disk may have been disconnected.");
        } else if kind == 2 {
            ko = join3("앱 작업 폴더 자리에 폴더가 아닌 파일이 있습니다(", path, ").");
            en = join3("A file, not a folder, is where the app work folder should be (", path, ").");
        } else if kind == 3 {
            ko = join3("앱 작업 폴더에 접근할 권한이 없습니다(", path, ").");
            en = join3("No permission to access the app work folder (", path, ").");
        } else {
            ko = join5("앱 작업 폴더를 확인하지 못했습니다(", path, &extra, ").", "");
            en = join5("Could not check the app work folder (", path, &extra, ").", "");
        }
        args.push(arg("reason", &ko));
        args.push(arg("reasonEn", &en));
        msg.push_str(" ");
        msg.push_str(fix);
        msg.push_str(" 설정에서 앱 작업 폴더를 다시 골라 줘.");
    } else {
        args.push(arg("path", path));
        if kind == 4 { args.push(arg("code", &extra)); }
    }
    let key: String = join3(prefix, suffix, "");
    return fault(tag, &key, msg, args);
}

fn error_for(code: i64, path: &str, d: &PlaceDeps) -> Fault {
    if code == -4 { return no_workspace_error(); }
    if code == -5 { return simple("", "wireWork.folder.trustRequired", "앱 작업 폴더 밖 폴더는 믿고 등록한다고 확인해야 등록할 수 있어."); }
    if code == -3 { return simple("broad-scope-consent", "wireWork.folder.broadConsent", "이 폴더는 넓은 범위라 확인 창에서 동의해야 등록하거나 묶을 수 있습니다. 사람에게 확인 창에서 직접 묶어 달라고 하세요."); }
    if code == 31 { return simple("", "wireWork.folder.absoluteRequired", "작업 폴더는 전체 경로로 선택해 줘."); }
    if code == 32 { return simple("", "wireWork.folder.homeNotAllowed", "홈 폴더 전체나 그 상위 폴더는 앱 작업 폴더로 사용할 수 없어. 작업 전용 폴더를 선택해 줘."); }
    if code == 6 { return simple("", "wireRequests.folder.caseOnly", "경로의 대소문자가 실제 이름과 달라 열지 않았어."); }
    if code == 26 { return simple("", "wireWork.folder.rootCaseMismatch", "경로의 대소문자가 실제 이름과 달라 열지 않았어. 원래 폴더를 같은 경로에 되돌리거나 설정에서 앱 작업 폴더를 다시 골라 줘."); }
    let mut args: Vec<Arg> = Vec::new();
    if code == -1 {
        args.push(arg("path", &d.target.canonical));
        return fault("", "wireWork.folder.project.pseudo", join3("시스템이 가상으로 만든 파일 체계라 프로젝트로 등록할 수 없습니다(", &d.target.canonical, ")."), args);
    }
    if code == -2 {
        args.push(arg("path", &d.data));
        return fault("", "wireWork.folder.project.dataFolder", join3("앱이 기록을 두는 데이터 폴더(", &d.data, ")와 겹치는 폴더는 프로젝트로 등록할 수 없어."), args);
    }
    if code == 5 {
        args.push(arg("path", path));
        args.push(arg("canonical", &d.target.canonical));
        return fault("", "wireRequests.folder.moved", join5("프로젝트 폴더 경로가 다른 폴더를 가리키게 바뀌었어(", path, " → ", &d.target.canonical, ")."), args);
    }
    if code == 25 {
        args.push(arg("root", root_path(d)));
        args.push(arg("canonical", &d.workspace.canonical));
        return fault("", "wireWork.folder.rootChanged", join5("앱 작업 폴더 경로가 다른 폴더를 가리키게 바뀌었어(", root_path(d), " → ", &d.workspace.canonical, "). 원래 폴더를 같은 경로에 되돌리거나 설정에서 앱 작업 폴더를 다시 골라 줘."), args);
    }
    if code >= 21 { return problem(code, root_path(d), &d.workspace); }
    return problem(code, path, &d.target);
}

// Only errors inside the post-creation try block are localized twice.
fn wire_reason(f: &Fault, en: bool) -> String {
    if f.key == "wireWork.workspace.noneChosen" {
        if en { return "First choose and confirm the work folder for the app.".to_owned(); }
        return "먼저 앱에서 사용할 작업 폴더를 선택하고 확인하세요.".to_owned();
    }
    if f.key == "wireWork.folder.broadConsent" {
        if en { return "This folder is wide in scope, so it can only be registered or bundled after you agree in the confirmation dialog. Ask the person to bundle it themselves in that dialog.".to_owned(); }
        return "이 폴더는 넓은 범위라 확인 창에서 동의해야 등록하거나 묶을 수 있습니다. 사람에게 확인 창에서 직접 묶어 달라고 하세요.".to_owned();
    }
    if f.key == "wireWork.folder.absoluteRequired" {
        if en { return "Choose the work folder by its full path.".to_owned(); }
        return "작업 폴더는 전체 경로로 선택해야 합니다.".to_owned();
    }
    if f.key == "wireWork.folder.homeNotAllowed" {
        if en { return "The whole home folder or a folder above it cannot be used as the app work folder. Choose a folder dedicated to work.".to_owned(); }
        return "홈 폴더 전체나 그 상위 폴더는 앱 작업 폴더로 사용할 수 없습니다. 작업 전용 폴더를 선택해 주세요.".to_owned();
    }
    if f.key == "wireWork.folder.rootCaseMismatch" {
        if en { return "The letter case of the path differs from the real name, so it was not opened. Put the folder back where it was, or choose the app work folder again in Settings.".to_owned(); }
        return "경로의 대소문자가 실제 이름과 달라 열지 않았습니다. 폴더를 원래 자리로 되돌리거나 설정에서 앱 작업 폴더를 다시 고르십시오.".to_owned();
    }
    if f.key == "wireWork.folder.trustRequired" {
        if en { return "To register a folder outside the app work folder, confirm that you trust it.".to_owned(); }
        return "앱 작업 폴더 밖 폴더는 믿고 등록한다고 확인해야 등록할 수 있습니다.".to_owned();
    }
    if f.key == "wireRequests.folder.caseOnly" {
        if en { return "The letter case of the path differs from the real name, so it was not opened.".to_owned(); }
        return "경로의 대소문자가 실제 이름과 달라 열지 않았습니다.".to_owned();
    }
    for item in &f.args {
        match &item.value {
            WireValue::Number(_) => { continue; },
            WireValue::Text(value) => {
                if item.name == "path" {
                    if f.key == "wireWork.folder.project.missing" {
                        if en { return join3("The project folder was not found (", value, "). It may have been deleted, moved, or renamed, or an external disk may have been disconnected."); }
                        return join3("프로젝트 폴더를 찾을 수 없습니다(", value, "). 지워졌거나 옮겨졌거나 이름이 바뀌었을 수 있고, 외장 디스크라면 연결이 끊겼을 수 있습니다.");
                    }
                    if f.key == "wireWork.folder.project.notDir" {
                        if en { return join3("A file, not a folder, is where the project folder should be (", value, ")."); }
                        return join3("프로젝트 폴더 자리에 폴더가 아닌 파일이 있습니다(", value, ").");
                    }
                    if f.key == "wireWork.folder.project.denied" {
                        if en { return join3("No permission to access the project folder (", value, ")."); }
                        return join3("프로젝트 폴더에 접근할 권한이 없습니다(", value, ").");
                    }
                    if f.key == "wireWork.folder.project.dataFolder" {
                        if en { return join3("A folder that overlaps the app data folder (", value, ") can't be registered as a project."); }
                        return join3("앱이 기록을 두는 데이터 폴더(", value, ")와 겹치는 폴더는 프로젝트로 등록할 수 없습니다.");
                    }
                    if f.key == "wireWork.folder.project.pseudo" {
                        if en { return join3("This is a virtual file system made by the system and cannot be registered as a project (", value, ")."); }
                        return join3("시스템이 가상으로 만든 파일 체계라 프로젝트로 등록할 수 없습니다(", value, ").");
                    }
                    if f.key == "wireWork.folder.generic.missing" {
                        if en { return join3("The folder was not found (", value, "). It may have been deleted, moved, or renamed, or an external disk may have been disconnected."); }
                        return join3("폴더를 찾을 수 없습니다(", value, "). 지워졌거나 옮겨졌거나 이름이 바뀌었을 수 있고, 외장 디스크라면 연결이 끊겼을 수 있습니다.");
                    }
                    if f.key == "wireWork.folder.generic.notDir" {
                        if en { return join3("A file, not a folder, is where the folder should be (", value, ")."); }
                        return join3("폴더 자리에 폴더가 아닌 파일이 있습니다(", value, ").");
                    }
                    if f.key == "wireWork.folder.generic.denied" {
                        if en { return join3("No permission to access the folder (", value, ")."); }
                        return join3("폴더에 접근할 권한이 없습니다(", value, ").");
                    }
                    if f.key == "wireRequests.folder.outside" {
                        if en { return join3("The folder is outside the allowed area (", value, ")."); }
                        return join3("폴더가 허용된 범위 밖에 있습니다(", value, ").");
                    }
                }
                if item.name == "path" {
                    for second in &f.args {
                        match &second.value {
                            WireValue::Number(_) => { continue; },
                            WireValue::Text(other) => {
                                if second.name != "code" { continue; }
                                if f.key == "wireWork.folder.project.other" {
                                    if en { return join5("Could not check the project folder (", value, "", other, ")."); }
                                    return join5("프로젝트 폴더를 확인하지 못했습니다(", value, "", other, ").");
                                }
                                if f.key == "wireWork.folder.generic.other" {
                                    if en { return join5("Could not check the folder (", value, "", other, ")."); }
                                    return join5("폴더를 확인하지 못했습니다(", value, "", other, ").");
                                }
                            }
                        }
                    }
                }
                let reason_key: &str = if en { "reasonEn" } else { "reason" };
                if item.name == reason_key {
                    if f.key == "wireWork.folder.rootFix.missing" {
                        if en { return join3("", value, " Put the folder back at the same path, or choose the app work folder again in Settings."); }
                        return join3("", value, " 폴더를 같은 경로에 되돌리거나 설정에서 앱 작업 폴더를 다시 고르세요.");
                    }
                    if f.key == "wireWork.folder.rootFix.denied" {
                        if en { return join3("", value, " Allow this app to open that folder, or choose the app work folder again in Settings."); }
                        return join3("", value, " 이 앱이 그 폴더를 열 수 있게 허용하거나 설정에서 앱 작업 폴더를 다시 고르세요.");
                    }
                    if f.key == "wireWork.folder.rootFix.other" {
                        if en { return join3("", value, " Check the folder, or choose the app work folder again in Settings."); }
                        return join3("", value, " 폴더를 확인하거나 설정에서 앱 작업 폴더를 다시 고르세요.");
                    }
                }
                if item.name == "root" {
                    for second in &f.args {
                        match &second.value {
                            WireValue::Number(_) => { continue; },
                            WireValue::Text(other) => {
                                if second.name != "canonical" { continue; }
                                if f.key == "wireWork.folder.rootChanged" {
                                    if en { return join5("The app work folder path now points to a different folder (", value, " → ", other, "). Put the original folder back at the same path, or choose the app work folder again in Settings."); }
                                    return join5("앱 작업 폴더 경로가 다른 폴더를 가리키게 바뀌었습니다(", value, " → ", other, "). 원래 폴더를 같은 경로에 되돌리거나 설정에서 앱 작업 폴더를 다시 고르세요.");
                                }
                            }
                        }
                    }
                }
                if item.name == "path" {
                    for second in &f.args {
                        match &second.value {
                            WireValue::Number(_) => { continue; },
                            WireValue::Text(other) => {
                                if second.name != "canonical" { continue; }
                                if f.key == "wireRequests.folder.moved" {
                                    if en { return join5("The folder path now points to a different folder (", value, " → ", other, ")."); }
                                    return join5("폴더 경로가 다른 폴더를 가리키게 바뀌었습니다(", value, " → ", other, ").");
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    return f.message.to_owned();
}

fn kept(path: &str, f: &Fault) -> Fault {
    let mut args: Vec<Arg> = Vec::new();
    args.push(arg("path", path));
    args.push(Arg { name: "reason".to_owned(), value: WireValue::Text(wire_reason(f, false)) });
    args.push(Arg { name: "reasonEn".to_owned(), value: WireValue::Text(wire_reason(f, true)) });
    return fault("", "wireRequests.service.folderSaveFailedKept", join5(&f.message, " 만든 실제 폴더(", path, ")는 그대로 남아 있어.", ""), args);
}

fn allowed(owner: &Option<Owner>, inherited: bool) -> bool {
    match owner {
        None => { return false; }
        Some(o) => {
            if !inherited { return true; }
            match &o.id {
                None => { return false; }
                Some(id) => { return !id.is_empty(); }
            }
        }
    }
}
fn project_id(project: &Option<Project>) -> Option<String> {
    match project {
        None => { return None; }
        Some(p) => { return Some(p.id.to_owned()); }
    }
}
fn call(action: Action, arg: &str) -> Call {
    return Call { action: action, arg: arg.to_owned(), project: None };
}
fn place_folder(p: &FolderPlace, name: &str, d: &PlaceDeps, calls: &mut Vec<Call>) -> Outcome {
    if root_path(d).is_empty() { return Outcome::Failed(no_workspace_error()); }
    if p.kind == Kind::New {
        calls.push(call(Action::Create, name));
        match &d.create_error {
            Some(err) => { return Outcome::Failed(copy_fault(err)); }
            None => {}
        }
        let path: &str = &d.created_path;
        let root_key: String = inside_key(root_path(d), d.platform);
        let path_key: String = inside_key(path, d.platform);
        if !wsfolder::within(&root_key, &path_key, d.platform) {
            let code: i64 = outside(path, &d.target, d, Consent::Absent);
            if code != 0 {
                let err: Fault = error_for(code, path, d);
                return Outcome::Failed(kept(path, &err));
            }
        }
        calls.push(call(Action::Verify, path));
        match &d.verify_error {
            Some(err) => { return Outcome::Failed(kept(path, err)); }
            None => { return Outcome::Placed(path.to_owned(), true, None); }
        }
    }
    let first: i64 = project_folder(p, d);
    let mut inherited: bool = false;
    if first != 0 {
        if p.trust == Some(true) || p.broad == Some(true) { return Outcome::Failed(error_for(first, &p.path, d)); }
        let inner: i64 = outside(&p.path, &d.target, d, Consent::Absent);
        if inner != 0 {
            if inner != -3 || outside(&p.path, &d.inherited, d, Consent::Inherited) != 0 {
                return Outcome::Failed(error_for(first, &p.path, d));
            }
            inherited = true;
        }
    }
    let target: &str = if inherited { &d.inherited.canonical } else { &d.target.canonical };
    if first != 0 {
        calls.push(call(Action::Outside, target));
        match &d.outside_error {
            Some(err) => { return Outcome::Failed(copy_fault(err)); },
            None => {},
        }
        if !allowed(&d.owner, inherited) { return Outcome::Failed(error_for(first, &p.path, d)); }
    }
    calls.push(call(Action::Lookup, target));
    match &d.lookup_error {
        Some(err) => { return Outcome::Failed(copy_fault(err)); },
        None => {},
    }
    calls.push(Call { action: Action::Verify, arg: target.to_owned(), project: project_id(&d.project) });
    match &d.verify_error {
        Some(err) => { return Outcome::Failed(copy_fault(err)); }
        None => { return Outcome::Placed(target.to_owned(), false, project_id(&d.project)); }
    }
}
pub fn judge(direct: bool, p: &FolderPlace, name: &str, d: &PlaceDeps) -> Reply {
    let mut calls: Vec<Call> = Vec::new();
    if direct {
        let code: i64 = project_folder(p, d);
        if code != 0 { return Reply { outcome: Outcome::Failed(error_for(code, &p.path, d)), calls: calls }; }
        return Reply { outcome: Outcome::Placed(d.target.canonical.to_owned(), false, None), calls: calls };
    }
    let result: Outcome = place_folder(p, name, d, &mut calls);
    return Reply { outcome: result, calls: calls };
}
