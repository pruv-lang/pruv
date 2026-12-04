//! LMAP-DD hand Rust: the participant run rules of Lair src/backend/participant-run.ts at 0db0d8f2
//! (`participantProfile`, `ID_PATTERN` + `checkedId`, `homesRoot`, `participantHomePath`, `insideHomes`,
//! `participantProblem`) with the fixed tables `PARTICIPANT_RUN_ENGINES` / `PARTICIPANT_KEY_PROVIDER` of
//! src/shared/contracts.ts (l1736-1737) as fns. An engine is its `ENGINE_IDS` index code (codex 0, claude 1, agy 2,
//! grok 3, opencode 4, kiro 5, qwen 6, gemini 7, copilot 8, cursor 9); a key provider is anthropic 0 / openai 1.
//! Data dirs are normalized absolute paths (the host's `path.resolve`), so posix `path.join(d, x)` is `d + "/" + x`
//! (`"/x"` for d = "/"). README.md has the structure table and the known differences.

// ---------------------------------------------------------------- participantProfile (l43)
/// The Seatbelt policy text, the template literal of `participantProfile()` byte for byte.
pub fn participant_profile() -> &'static str {
    "(version 1)\n(deny default)\n\n; 엔진과 도구가 자식을 띄운다\n(allow process-fork)\n(allow process-exec)\n; 신호·프로세스 정보는 같은 경계 안만\n(allow signal (target same-sandbox))\n(allow process-info* (target same-sandbox))\n(allow sysctl-read)\n; 이름·크기 같은 정보는 보일 수 있다(내용은 아래 허용 목록 밖에서 못 읽음)\n(allow file-read-metadata)\n(allow pseudo-tty)\n(allow file-ioctl)\n(allow ipc-posix-sem)\n(allow ipc-posix-shm-read-data)\n\n(allow file-read*\n  (literal \"/\")\n  (subpath \"/usr\")\n  (subpath \"/bin\")\n  (subpath \"/sbin\")\n  (subpath \"/System\")\n  (subpath \"/Library/Apple\")\n  (subpath \"/Library/Preferences/Logging\")\n  (subpath \"/private/etc\")\n  (subpath \"/private/var/db/timezone\")\n  (subpath \"/private/var/db/dyld\")\n  (subpath \"/opt/homebrew\")\n  (subpath \"/dev\")\n  (subpath (param \"ENGINE_DIR\"))\n  (subpath (param \"PROJECT\"))\n  (subpath (param \"HOME_ROOT\")))\n\n; 도구 설치 폴더 아래 설정·자료는 거절(뒤 규칙이 앞의 허용을 이긴다)\n(deny file-read*\n  (subpath \"/opt/homebrew/etc\")\n  (subpath \"/opt/homebrew/var\")\n  (subpath \"/usr/local/etc\")\n  (subpath \"/usr/local/var\"))\n\n(allow file-write*\n  (subpath (param \"PROJECT\"))\n  (subpath (param \"HOME_ROOT\"))\n  (literal \"/dev/null\")\n  (literal \"/dev/tty\")\n  (regex #\"^/dev/ttys[0-9]+$\")\n  (regex #\"^/dev/fd/\"))\n\n(allow mach-lookup\n  ; 사용자·그룹 이름 조회(libinfo)\n  (global-name \"com.apple.system.opendirectoryd.libinfo\")\n  ; 시스템 알림(엔진 런타임 초기화)\n  (global-name \"com.apple.system.notification_center\")\n  ; TLS 인증서 신뢰 판정\n  (global-name \"com.apple.trustd\")\n  (global-name \"com.apple.trustd.agent\")\n  ; 인증서 체인 검증(Codex rustls 플랫폼 검증기가 이것 없이는 UnknownIssuer 로 실패, 실측). 주인 키체인 파일은 읽기 허용 밖이라\n  ; 경계 안에서 login 키체인이 열리지 않는다(security dump-keychain·find-generic-password 실측 빈 결과)\n  (global-name \"com.apple.SecurityServer\")\n  ; 네트워크 설정·DNS 설정 조회\n  (global-name \"com.apple.SystemConfiguration.configd\")\n  (global-name \"com.apple.SystemConfiguration.DNSConfiguration\")\n  ; 이름 풀이(DNS-SD)\n  (global-name \"com.apple.dnssd.service\")\n  ; 시스템 로그\n  (global-name \"com.apple.logd\")\n  (global-name \"com.apple.diagnosticd\"))\n\n; 이름 풀이 소켓\n(allow network-outbound (literal \"/private/var/run/mDNSResponder\"))\n; 바깥으로는 443 만, 이 컴퓨터의 다른 서비스(localhost)는 거절\n(allow network-outbound (remote ip \"*:443\"))\n(deny network-outbound (remote ip \"localhost:*\"))\n(allow system-socket)\n"
}

// ---------------------------------------------------------------- contracts.ts l1736-1737
/// `PARTICIPANT_RUN_ENGINES.length`
pub fn participant_run_engine_count() -> i64 {
    2
}

/// `PARTICIPANT_RUN_ENGINES[k]` = ['claude', 'codex'] as engine codes.
pub fn participant_run_engine(k: i64) -> i64 {
    if k == 0 {
        return 1;
    }
    0
}

/// `PARTICIPANT_KEY_PROVIDER[engine]` = { claude: 'anthropic', codex: 'openai' }: anthropic 0, openai 1.
pub fn participant_key_provider(engine: i64) -> i64 {
    if engine == 1 {
        return 0;
    }
    1
}

// ---------------------------------------------------------------- ID_PATTERN (l36) + checkedId (l166)
/// One byte of `[A-Za-z0-9_-]`.
pub fn id_byte(b: i64) -> bool {
    (b >= 48 && b <= 57) || (b >= 65 && b <= 90) || (b >= 97 && b <= 122) || b == 95 || b == 45
}

/// `ID_PATTERN.test(value)`: `/^[A-Za-z0-9_-]+$/` (no `m`, so `$` is the end of the input).
pub fn checked_id(value: &str) -> bool {
    let v = value.as_bytes();
    if v.is_empty() {
        return false;
    }
    let mut i: usize = 0;
    while i < v.len() {
        if !id_byte(v[i] as i64) {
            return false;
        }
        i += 1;
    }
    true
}

// ---------------------------------------------------------------- homesRoot (l162)
/// The bytes of `data_dir` that `path.join(data_dir, ..)` keeps before its `/` (none for "/").
pub fn dir_len(data_dir: &str) -> i64 {
    if data_dir.len() == 1 && data_dir.as_bytes()[0] == b'/' {
        return 0;
    }
    data_dir.len() as i64
}

/// The homes folder name `participant-homes` with its leading `/`.
pub fn homes_name() -> &'static str {
    "/participant-homes"
}

/// `homesRoot(dataDir)` with `extra` bytes of room for the joins after it.
pub fn homes_root(data_dir: &str, extra: i64) -> String {
    let d = dir_len(data_dir);
    let mut s = String::with_capacity((d + 18 + extra) as usize);
    s.push_str(&data_dir[..d as usize]);
    s.push_str(homes_name());
    s
}

// ---------------------------------------------------------------- participantHomePath (l172)
/// The joined suffix of a home part: root 0 "", home 1, tmp 2, claude 3, codex 4.
pub fn part_suffix(part: i64) -> &'static str {
    if part == 1 {
        return "/home";
    }
    if part == 2 {
        return "/tmp";
    }
    if part == 3 {
        return "/claude";
    }
    if part == 4 {
        return "/codex";
    }
    ""
}

/// `path.join(homesRoot(dataDir), personId, projectId)` for checked ids, with `extra` bytes of room.
pub fn root_path(data_dir: &str, person: &str, project: &str, extra: i64) -> String {
    let mut s = homes_root(data_dir, 2 + person.len() as i64 + project.len() as i64 + extra);
    s.push('/');
    s.push_str(person);
    s.push('/');
    s.push_str(project);
    s
}

/// `participantHomePath(..)` root: Err 1 person id invalid, Err 2 project id invalid (person first).
pub fn home_root(data_dir: &str, person: &str, project: &str, extra: i64) -> Result<String, i64> {
    if !checked_id(person) {
        return Err(1);
    }
    if !checked_id(project) {
        return Err(2);
    }
    Ok(root_path(data_dir, person, project, extra))
}

/// One field of `participantHomePath(dataDir, personId, projectId)`: part 0 root, 1 home, 2 tmp, 3 claude, 4 codex.
pub fn participant_home(data_dir: &str, person: &str, project: &str, part: i64) -> Result<String, i64> {
    let suffix = part_suffix(part);
    match home_root(data_dir, person, project, suffix.len() as i64) {
        Ok(mut s) => {
            s.push_str(suffix);
            Ok(s)
        }
        Err(e) => Err(e),
    }
}

/// `ParticipantHome` (l32).
pub struct ParticipantHome {
    pub root: String,
    pub home: String,
    pub tmp: String,
    pub claude: String,
    pub codex: String,
}

/// root + suffix, a new String.
pub fn joined(root: &str, suffix: &str) -> String {
    let mut s = String::with_capacity(root.len() + suffix.len());
    s.push_str(root);
    s.push_str(suffix);
    s
}

/// `participantHomePath(dataDir, personId, projectId)` as the whole record (the TS throw is `Err`).
pub fn participant_home_path(data_dir: &str, person: &str, project: &str) -> Result<ParticipantHome, i64> {
    if !checked_id(person) {
        return Err(1);
    }
    if !checked_id(project) {
        return Err(2);
    }
    let root = root_path(data_dir, person, project, 0);
    let home = joined(&root, part_suffix(1));
    let tmp = joined(&root, part_suffix(2));
    let claude = joined(&root, part_suffix(3));
    let codex = joined(&root, part_suffix(4));
    Ok(ParticipantHome { root, home, tmp, claude, codex })
}

// ---------------------------------------------------------------- insideHomes (l499)
/// `target.startsWith(homesRoot(dataDir) + path.sep) && target !== root`, compared in place (no join).
pub fn inside_homes(data_dir: &str, target: &str) -> bool {
    let d = dir_len(data_dir) as usize;
    let (t, dd, name) = (target.as_bytes(), data_dir.as_bytes(), homes_name().as_bytes());
    if t.len() <= d + 19 {
        return false;
    }
    let mut i: usize = 0;
    while i < d {
        if t[i] != dd[i] {
            return false;
        }
        i += 1;
    }
    let mut k: usize = 0;
    while k < 18 {
        if t[d + k] != name[k] {
            return false;
        }
        k += 1;
    }
    t[d + 18] == b'/'
}

// ---------------------------------------------------------------- participantProblem (l567)
/// `PARTICIPANT_RUN_ENGINES.includes(engine)`
pub fn run_engine(engine: i64) -> bool {
    let mut k: i64 = 0;
    while k < participant_run_engine_count() {
        if participant_run_engine(k) == engine {
            return true;
        }
        k += 1;
    }
    false
}

/// `list.includes(engine)` over engine codes.
pub fn has_engine(list: &[i64], engine: i64) -> bool {
    let mut i: usize = 0;
    while i < list.len() {
        if list[i] == engine {
            return true;
        }
        i += 1;
    }
    false
}

/// `grant.projectIds.includes(projectId)`
pub fn has_text(list: &[String], text: &str) -> bool {
    let mut i: usize = 0;
    while i < list.len() {
        if list[i] == text {
            return true;
        }
        i += 1;
    }
    false
}

/// `!text`: None or ''.
pub fn empty_text(text: &Option<String>) -> bool {
    match text {
        Some(s) => s.is_empty(),
        None => true,
    }
}

/// `grant && projectId && grant.projectIds.includes(projectId) && deps.hasProject(projectId)`
pub fn permitted(project_id: &Option<String>, grant: bool, grant_projects: &[String], has_project: bool) -> bool {
    if !grant {
        return false;
    }
    match project_id {
        Some(p) => !p.is_empty() && has_text(grant_projects, p) && has_project,
        None => false,
    }
}

/// `participantProblem(engine, projectId, deps)`: 0 ready, else the TS branch in order: 1 engineUnsupported,
/// 2 policyOff, 3 policyEngine, 4 boundaryChecking, 5 boundary reasonI18n, 6 noBoundary, 7 plain boundary reason,
/// 8 noPermission, 9 cleaning, 10 needsKey, 11 installingError, 12 engineMissing. boundary: 0 none, 1 available,
/// 2 unavailable.
#[allow(clippy::too_many_arguments)]
pub fn participant_problem(engine: i64, project_id: &Option<String>, allowed: bool, policy_engines: &[i64], boundary: i64,
                           reason_i18n: bool, reason: &Option<String>, grant: bool, grant_projects: &[String],
                           has_project: bool, cleaning: bool, key_anthropic: bool, key_openai: bool, installing: bool,
                           engine_missing: bool) -> i64 {
    if !run_engine(engine) {
        return 1;
    }
    if !allowed {
        return 2;
    }
    if !has_engine(policy_engines, engine) {
        return 3;
    }
    if boundary == 0 {
        return 4;
    }
    if boundary == 2 {
        if reason_i18n {
            return 5;
        }
        if empty_text(reason) {
            return 6;
        }
        return 7;
    }
    if !permitted(project_id, grant, grant_projects, has_project) {
        return 8;
    }
    if cleaning {
        return 9;
    }
    let key = if participant_key_provider(engine) == 0 { key_anthropic } else { key_openai };
    if !key {
        return 10;
    }
    if installing {
        return 11;
    }
    if engine_missing {
        return 12;
    }
    0
}
