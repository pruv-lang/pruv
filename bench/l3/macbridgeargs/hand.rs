pub fn mac_args_run_bridge_host(args: &str, install: &str, exe: &str) -> bool {
    let install_len = install.len();
    let contents_end = install_len + "/Contents/MacOS/".len();
    if exe.len() < contents_end
        || exe.as_bytes()[..install_len] != *install.as_bytes()
        || exe.as_bytes()[install_len..contents_end] != *b"/Contents/MacOS/"
    {
        return false;
    }

    let install_start = exe.len() + 1;
    let script_start = install_start + install_len;
    let script = b"/Contents/Resources/app/dist/desktop/browser-bridge-host.cjs";
    let end = script_start + script.len();
    args.len() >= end
        && args.as_bytes()[..exe.len()] == *exe.as_bytes()
        && args.as_bytes()[exe.len()] == b' '
        && args.as_bytes()[install_start..script_start] == *install.as_bytes()
        && args.as_bytes()[script_start..end] == *script
        && (args.len() == end || args.as_bytes()[end] == b' ')
}
