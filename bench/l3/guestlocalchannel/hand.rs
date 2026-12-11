pub fn guest_local_channel(channel: &str) -> bool {
    channel.starts_with("door:device.") || channel == "remote:pick"
}
