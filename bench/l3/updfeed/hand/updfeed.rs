// LMAP-EH hand Rust: the decision half of Lair src/desktop/update/feed.ts at 654d6c67 (README.md). The host parses
// the URL and the JSON, verifies the signature and passes per-field values and flags; refusal codes are 0 = pass, else
// the first failing check in the TS order (README "Codes"). Lengths are UTF-16 units counted from UTF-8 bytes.
#![allow(dead_code)]

// ---------------------------------------------------------------- constant tables (cited, not pieces)
// DESKTOP_ASSET_KEYS (asset-keys.ts:5): key codes 0 darwin-arm64, 1 win32-x64, 2 linux-x64, 3 linux-arm64.
pub fn desktop_key_count() -> i64 {
    4
}
// LINK_ASSET_KEYS (asset-keys.ts:8): key codes 4 linux-x64-deb, 5 linux-arm64-deb.
pub fn link_key_count() -> i64 {
    2
}
// SERVER_ASSET_KEYS (types.ts:17): key codes 6 server-linux-x64, 7 server-linux-arm64, 8 server-darwin-arm64.
pub fn server_key_count() -> i64 {
    3
}
// RELEASE_NOTE_KIND_ORDER (shared/release-notes.ts:26): kind codes 0 notice, 1 new, 2 improved, 3 fixed.
pub fn note_kind_count() -> i64 {
    4
}
// CHANGES_MAX_ITEMS (feed.ts:100)
pub fn changes_max_items() -> i64 {
    30
}
// CHANGES_MAX_TEXT (feed.ts:101)
pub fn changes_max_text() -> i64 {
    300
}

// ---------------------------------------------------------------- text
fn width(c: u8) -> i64 {
    if c >= 128 && c < 192 {
        return 0;
    }
    if c >= 240 {
        return 2;
    }
    1
}

/// `.length`: UTF-16 units of a UTF-8 text.
pub fn units(s: &str) -> i64 {
    let b = s.as_bytes();
    let mut n = 0;
    let mut k = 0;
    while k < b.len() {
        n += width(b[k]);
        k += 1;
    }
    n
}

// ---------------------------------------------------------------- allowedUrl (l14)
/// `protocol` 1 `https:`, 2 `http:`, 0 other or unparsable; `host` is the parsed `hostname`.
pub fn allowed_url(protocol: i64, has_user: bool, has_pass: bool, host: &str) -> bool {
    if has_user || has_pass {
        return false;
    }
    if protocol == 1 {
        return true;
    }
    protocol == 2 && (host == "127.0.0.1" || host == "localhost")
}

// ---------------------------------------------------------------- checkAsset (l66)
/// `/^[0-9a-f]{64}$/`
pub fn sha_ok(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 64 {
        return false;
    }
    let mut k = 0;
    while k < 64 {
        let c = b[k];
        if !((c >= 48 && c <= 57) || (c >= 97 && c <= 102)) {
            return false;
        }
        k += 1;
    }
    true
}

/// Codes: 0 ok, 1 assetShape, 2 assetUrl, 3 assetSha, 4 assetSize, 5 assetBuild, 6 assetBundleId, 7 assetExecutable.
/// `url_ok` = the url is a string and `allowed_url`; a non-string sha256 / build is passed as "".
/// `bundle_kind` / `exec_kind`: 0 absent, 1 string, 2 other.
pub fn asset_code(is_obj: bool, url_ok: bool, sha256: &str, size: i64, size_ok: bool, build: &str, bundle_kind: i64,
                  exec_kind: i64) -> i64 {
    if !is_obj {
        return 1;
    }
    if !url_ok {
        return 2;
    }
    if !sha_ok(sha256) {
        return 3;
    }
    if !size_ok || size <= 0 {
        return 4;
    }
    if build.is_empty() {
        return 5;
    }
    if bundle_kind == 2 {
        return 6;
    }
    if exec_kind == 2 {
        return 7;
    }
    0
}

// ---------------------------------------------------------------- checkInfo (l78)
/// Codes: 0 ok, 11 feedFormat, 12 feedChannel, 13 feedRelease, 14 feedFields, 15 feedStoreVersion, 16 feedNoAssets,
/// 17 feedServerAssets, `100 * (key + 1) + asset code` for the first failing asset in key order. `asset_codes` holds
/// the `asset_code` of the desktop + link keys (0..5, 0 when absent), `server_codes` of the server keys (6..8);
/// `server_kind` 0 absent, 1 object, 2 other.
pub fn info_code(is_obj: bool, format_one: bool, channel: &str, release: i64, release_ok: bool, version_str: bool,
                 published_str: bool, notes_str: bool, store: i64, store_ok: bool, assets_obj: bool,
                 asset_codes: &[i64], server_kind: i64, server_codes: &[i64]) -> i64 {
    if !is_obj || !format_one {
        return 11;
    }
    if channel.is_empty() {
        return 12;
    }
    if !release_ok || release <= 0 {
        return 13;
    }
    if !version_str || !published_str || !notes_str {
        return 14;
    }
    if !store_ok || store < 0 {
        return 15;
    }
    if !assets_obj {
        return 16;
    }
    let n = (desktop_key_count() + link_key_count()) as usize;
    let mut i = 0;
    while i < n {
        let c = asset_codes[i];
        if c != 0 {
            return 100 * (i as i64 + 1) + c;
        }
        i += 1;
    }
    if server_kind == 2 {
        return 17;
    }
    let mut j = 0;
    while j < server_key_count() as usize {
        let c = server_codes[j];
        if c != 0 {
            return 100 * (n as i64 + j as i64 + 1) + c;
        }
        j += 1;
    }
    0
}

// ---------------------------------------------------------------- checkChanges (l103, l108)
/// `changeText`: 1..300 UTF-16 units (a non-string is passed as "").
pub fn change_text_ok(text: &str) -> bool {
    let u = units(text);
    u >= 1 && u <= changes_max_text()
}

/// `version_same` = `changes` is an object, its `version` equals the info version and `items` is an array. `kinds` per
/// item: the kind code, -1 for a non-object item or a kind outside the table; a non-string ko / en is passed as "".
pub fn changes_ok(version_same: bool, kinds: &[i64], ko: &[String], en: &[String]) -> bool {
    if !version_same {
        return false;
    }
    let n = kinds.len();
    if n < 1 || n > changes_max_items() as usize {
        return false;
    }
    let mut i = 0;
    while i < n {
        let k = kinds[i];
        if k < 0 || k >= note_kind_count() {
            return false;
        }
        if !change_text_ok(&ko[i]) || !change_text_ok(&en[i]) {
            return false;
        }
        i += 1;
    }
    true
}

// ---------------------------------------------------------------- parseSignedFeed (l121)
/// `Object.prototype.hasOwnProperty.call(UPDATE_PUBLIC_KEYS, keyId)` (keys.ts:3, one key `preview-1`).
pub fn key_known(key_id: &str) -> bool {
    if key_id.len() != 9 {
        return false;
    }
    key_id == "preview-1"
}

/// Codes: 0 go on to `info_code`, 1 feedUnreadable, 2 feedOuter, 3 feedKeyUnknown, 4 feedSignature, 5 feedPayload.
/// The host parses the outer JSON (`json_ok`), checks its shape (`outer_ok`), verifies the signature with the key of
/// `key_id` (`sig_good`) and parses the payload (`payload_ok`).
pub fn feed_code(json_ok: bool, outer_ok: bool, key_id: &str, sig_good: bool, payload_ok: bool) -> i64 {
    if !json_ok {
        return 1;
    }
    if !outer_ok {
        return 2;
    }
    if !key_known(key_id) {
        return 3;
    }
    if !sig_good {
        return 4;
    }
    if !payload_ok {
        return 5;
    }
    0
}

// ---------------------------------------------------------------- platform keys (l141, l150, l164)
// platform 0 darwin, 1 win32, 2 linux, -1 other; arch 0 arm64, 1 x64, -1 other; result a key code, -1 for null.
pub fn platform_key(platform: i64, arch: i64) -> i64 {
    if platform == 0 && arch == 0 {
        return 0;
    }
    if platform == 1 && arch == 1 {
        return 1;
    }
    if platform == 2 && arch == 1 {
        return 2;
    }
    if platform == 2 && arch == 0 {
        return 3;
    }
    -1
}

pub fn link_key(platform: i64, arch: i64) -> i64 {
    if platform == 2 && arch == 1 {
        return 4;
    }
    if platform == 2 && arch == 0 {
        return 5;
    }
    -1
}

pub fn server_asset_key(platform: i64, arch: i64) -> i64 {
    if platform == 2 && arch == 1 {
        return 6;
    }
    if platform == 2 && arch == 0 {
        return 7;
    }
    if platform == 0 && arch == 0 {
        return 8;
    }
    -1
}

// ---------------------------------------------------------------- pickUpdate (l157) / pickServerUpdate (l172)
/// `info.channel === UPDATE_CHANNEL` (types.ts:7).
pub fn is_update_channel(channel: &str) -> bool {
    if channel.len() != 7 {
        return false;
    }
    channel == "preview"
}

/// `has_asset`: the info holds the asset of the key; `current_known`: `typeof current.release === 'number'`, `current`
/// its floor (NaN / +Infinity as i64::MAX, -Infinity as i64::MIN). True when the asset is returned.
pub fn pick_update(channel: &str, has_asset: bool, current_known: bool, current: i64, release: i64) -> bool {
    if !is_update_channel(channel) {
        return false;
    }
    if !has_asset || !current_known {
        return false;
    }
    release > current
}
