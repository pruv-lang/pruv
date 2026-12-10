// Lair dc75b4738, src/desktop/remote-ai-actions.ts; the InviteState / ServePhase orders are src/remote/shared.ts 328 / 979.
// `listen_state` None = the door is not on (no listen field); Listen::Failed(tailscale, cloudflare) names the failed tunnels.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Tunnel { pub enabled: bool, pub listening: bool }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Listen { Ok, Failed(bool, bool) }
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Device { pub revoked: bool }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum InviteState { Open, Used, Expired, Revoked }
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Invite { pub state: InviteState }
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Revocable { pub devices: usize, pub invites: usize }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RemoteError { DeviceIdInvalid, NameInvalid, DeviceGone }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ServePhase { Missing, Stopped, NeedsLogin, NeedsMachineAuth, Ready, On, Conflict, NeedsApproval, Denied, Error }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Settle { Fields, Rethrow, Partial }

pub fn name_chars() -> usize { 80 }
pub fn os_chars() -> usize { 80 }
pub fn version_chars() -> usize { 40 }
pub fn detail_chars() -> usize { 160 }
pub fn check_rows() -> usize { 8 }
pub fn device_id_max() -> usize { 200 }

pub fn listen_state(door_on: bool, tailscale: Tunnel, cloudflare: Tunnel) -> Option<Listen> {
    if !door_on { return None; }
    let ts = tailscale.enabled && tailscale.listening;
    let cf = cloudflare.enabled && cloudflare.listening;
    if !ts && !cf { return Some(Listen::Ok); }
    Some(Listen::Failed(ts, cf))
}

pub fn revocable(devices: &[Device], invites: &[Invite]) -> Revocable {
    let device_total = devices.len();
    let mut live = 0;
    let mut i = 0;
    while i < device_total {
        let device = devices[i];
        if !device.revoked { live += 1; }
        i += 1;
    }
    let invite_total = invites.len();
    let mut open = 0;
    let mut j = 0;
    while j < invite_total {
        let invite = invites[j];
        if invite.state == InviteState::Open { open += 1; }
        j += 1;
    }
    Revocable { devices: live, invites: open }
}

fn utf16_units(bytes: &[u8], mut i: usize, end: usize, limit: usize) -> usize {
    let mut units = 0;
    while i < end && units <= limit {
        let b = bytes[i];
        if b >= 240 { units += 2; }
        else if b < 128 || b >= 192 { units += 1; }
        i += 1;
    }
    units
}

// Decode just the UTF-8 sequences recognized by JS trim.
fn space_width(bytes: &[u8], i: usize, end: usize) -> usize {
    let a = bytes[i];
    if a == 32 || (a >= 9 && a <= 13) { return 1; }
    if end - i >= 2 && a == 194 && bytes[i + 1] == 160 { return 2; }
    if end - i < 3 { return 0; }
    let b = bytes[i + 1];
    let c = bytes[i + 2];
    if (a == 225 && b == 154 && c == 128)
        || (a == 226 && b == 128 && ((c >= 128 && c <= 138) || c == 168 || c == 169 || c == 175))
        || (a == 226 && b == 129 && c == 159)
        || (a == 227 && b == 128 && c == 128)
        || (a == 239 && b == 187 && c == 191)
    { return 3; }
    0
}

fn trim_bounds(bytes: &[u8]) -> (usize, usize) {
    let mut left = 0;
    let mut right = bytes.len();
    while left < right {
        let width = space_width(bytes, left, right);
        if width == 0 { break; }
        left += width;
    }
    while left < right {
        let mut start = right - 1;
        while start > left && bytes[start] >= 128 && bytes[start] < 192 {
            start -= 1;
        }
        if space_width(bytes, start, right) == 0 { break; }
        right = start;
    }
    (left, right)
}

pub fn device_id_of(is_text: bool, value: &str) -> Result<(), RemoteError> {
    let bytes = value.as_bytes();
    let total = bytes.len();
    if !is_text || total == 0 { return Err(RemoteError::DeviceIdInvalid); }
    if utf16_units(bytes, 0, total, device_id_max()) > device_id_max() {
        return Err(RemoteError::DeviceIdInvalid);
    }
    Ok(())
}

// Returns the trimmed name.
pub fn name_of(is_text: bool, value: &str) -> Result<String, RemoteError> {
    if !is_text { return Err(RemoteError::NameInvalid); }
    let bytes = value.as_bytes();
    let bounds = trim_bounds(bytes);
    if bounds.0 == bounds.1 || utf16_units(bytes, bounds.0, bounds.1, name_chars()) > name_chars() {
        return Err(RemoteError::NameInvalid);
    }
    let mut out = String::new();
    if value.is_char_boundary(bounds.0) && value.is_char_boundary(bounds.1) {
        out.push_str(&value[bounds.0..bounds.1]);
    }
    Ok(out)
}

pub fn needs_human(phase: ServePhase, approval_opened: bool, not_owned_off: bool) -> bool {
    if not_owned_off || approval_opened { return true; }
    match phase {
        ServePhase::NeedsApproval => { true }
        ServePhase::NeedsLogin => { true }
        ServePhase::NeedsMachineAuth => { true }
        ServePhase::Stopped => { true }
        ServePhase::Missing => { true }
        ServePhase::Denied => { true }
        ServePhase::Conflict => { true }
        _ => { false }
    }
}

pub fn live_device(device: Option<Device>) -> Result<(), RemoteError> {
    match device {
        None => { Err(RemoteError::DeviceGone) }
        Some(found) => {
            if found.revoked { return Err(RemoteError::DeviceGone); }
            Ok(())
        }
    }
}

pub fn settle(run_failed: bool, before: bool, reflected_after: bool) -> Settle {
    if !run_failed { return Settle::Fields; }
    if before || !reflected_after { return Settle::Rethrow; }
    Settle::Partial
}
