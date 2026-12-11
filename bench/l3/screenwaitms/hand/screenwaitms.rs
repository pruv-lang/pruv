const SCREEN_COMMAND_WAIT_MS: i64 = 10_000;
const SCREEN_COMMAND_VIDEO_WAIT_MS: i64 = 110_000;
const STRING: i64 = 4;

pub fn screen_command_wait_ms(
    command: &str, media_kind: i64, media: &str, asset_kind: i64, asset_id: &str,
) -> i64 {
    if command == "theme-background" && media_kind == STRING && media == "video"
        && asset_kind == STRING && !asset_id.is_empty()
    {
        SCREEN_COMMAND_VIDEO_WAIT_MS
    } else {
        SCREEN_COMMAND_WAIT_MS
    }
}
