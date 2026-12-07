use std::fmt::Write;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Service { Github, GithubEnterprise, Gitlab, Bitbucket, Azure, Other }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Helper { Osxkeychain, Manager, Libsecret, Wincred, Store, Cache, Nothing, Other }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CheckResult { HostKey, Other }

pub struct TerminalFacts {
    pub participant: bool,
    pub has_folder: bool,
    pub pane_has_folder: bool,
    pub showing_new: bool,
    pub has_terminal: bool,
    pub has_tree: bool,
    pub narrow: bool,
    pub pane_count: u32,
    pub max_leaves: u32,
}

pub fn service_of(text: &str) -> Service {
    match text {
        "github" => Service::Github,
        "github-enterprise" => Service::GithubEnterprise,
        "gitlab" => Service::Gitlab,
        "bitbucket" => Service::Bitbucket,
        "azure" => Service::Azure,
        _ => Service::Other,
    }
}

pub fn helper_of(text: &str) -> Helper {
    match text {
        "osxkeychain" => Helper::Osxkeychain,
        "manager" => Helper::Manager,
        "libsecret" => Helper::Libsecret,
        "wincred" => Helper::Wincred,
        "store" => Helper::Store,
        "cache" => Helper::Cache,
        "none" => Helper::Nothing,
        _ => Helper::Other,
    }
}

fn allowed_byte(byte: u8, user: bool) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'-' || (user && byte == b'_')
}

fn text_ok(text: &str, user: bool) -> bool {
    if text.is_empty() || (user && text.len() > 64) {
        return false;
    }
    text.bytes().all(|byte| allowed_byte(byte, user))
}

fn login_prefix() -> &'static str { "gh auth login --hostname " }
fn web_prefix() -> &'static str { "https://" }
fn azure_ssh_host() -> &'static str { "ssh.dev.azure.com" }
fn azure_web_host() -> &'static str { "dev.azure.com" }
fn github_keys() -> &'static str { "/settings/keys" }
fn gitlab_keys() -> &'static str { "/-/user_settings/ssh_keys" }
fn bitbucket_keys() -> &'static str { "https://bitbucket.org/account/settings/ssh-keys/" }

fn github_fingerprint() -> &'static str {
    "https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/githubs-ssh-key-fingerprints"
}
fn gitlab_fingerprint() -> &'static str { "https://docs.gitlab.com/user/gitlab_com/" }
fn bitbucket_fingerprint() -> &'static str {
    "https://support.atlassian.com/bitbucket-cloud/docs/configure-ssh-and-two-step-verification/"
}

pub fn login_command(host: &str) -> Option<String> {
    if !text_ok(host, false) {
        return None;
    }
    let mut s = String::with_capacity(login_prefix().len() + host.len());
    s.push_str(login_prefix());
    s.push_str(host);
    Some(s)
}

pub fn web_url(host: &str) -> String {
    let target = if host == azure_ssh_host() { azure_web_host() } else { host };
    let mut s = String::with_capacity(web_prefix().len() + target.len());
    s.push_str(web_prefix());
    s.push_str(target);
    s
}

pub fn ssh_page_url(service: Service, host: &str) -> Option<String> {
    if !text_ok(host, false) {
        return None;
    }
    let suffix = match service {
        Service::Github | Service::GithubEnterprise => github_keys(),
        Service::Gitlab => gitlab_keys(),
        Service::Bitbucket => return Some(bitbucket_keys().to_owned()),
        _ => return None,
    };
    let mut s = String::with_capacity(web_prefix().len() + host.len() + suffix.len());
    s.push_str(web_prefix());
    s.push_str(host);
    s.push_str(suffix);
    Some(s)
}

pub fn fingerprint_url(service: Service) -> Option<String> {
    let url = match service {
        Service::Github => github_fingerprint(),
        Service::Gitlab => gitlab_fingerprint(),
        Service::Bitbucket => bitbucket_fingerprint(),
        _ => return None,
    };
    Some(url.to_owned())
}

pub fn host_key_command(
    result: CheckResult, host: &str, user: Option<String>, port: Option<i64>,
) -> Option<String> {
    if result != CheckResult::HostKey || !text_ok(host, false) {
        return None;
    }
    let user = match user.as_deref() {
        Some(value) if text_ok(value, true) => value,
        _ => "git",
    };
    Some(append_host_key(host, user, port))
}

fn append_host_key(host: &str, user: &str, port: Option<i64>) -> String {
    let mut s = String::with_capacity(17 + user.len() + host.len());
    s.push_str("ssh -T ");
    if let Some(p @ 1..=65535) = port {
        write!(s, "-p {p} ").unwrap();
    }
    s.push_str(user);
    s.push_str("@");
    s.push_str(host);
    s
}

pub fn terminal_openable(f: TerminalFacts) -> bool {
    if f.participant {
        return false;
    }
    if !f.has_folder && !f.pane_has_folder {
        return false;
    }
    if f.showing_new && !f.has_terminal {
        return true;
    }
    f.has_tree && !f.narrow && f.pane_count < f.max_leaves
}
