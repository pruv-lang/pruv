pub fn engine_code(engine: &str) -> i64 {
    if engine == "codex" { return 0; }
    if engine == "claude" { return 1; }
    if engine == "grok" { return 2; }
    if engine == "kiro" { return 3; }
    if engine == "opencode" { return 4; }
    if engine == "agy" { return 5; }
    if engine == "qwen" { return 6; }
    if engine == "gemini" { return 7; }
    if engine == "copilot" { return 8; }
    if engine == "cursor" { return 9; }
    return -1;
}

pub fn digits(size: i64) -> usize {
    if size < 10 { return 1; }
    if size < 100 { return 2; }
    if size < 1000 { return 3; }
    if size < 10000 { return 4; }
    if size < 100000 { return 5; }
    if size < 1000000 { return 6; }
    return 7;
}

pub fn brand_len(code: i64, dual: bool, light: &str, dark: &str, size: i64) -> usize {
    let width = digits(size);
    if code < 0 { return 321 + 2 * width; }
    if dual { return 227 + light.len() + dark.len() + 4 * width; }
    return 100 + light.len() + 2 * width;
}

pub fn color_len(engine: &str) -> usize {
    if engine == "codex" { return 18; }
    return 14 + engine.len();
}

fn push_img(out0: String, uri: &str, theme: &str, size: i64) -> String {
    let mut out = out0;
    out.push_str("<img class=\"lair-engine-icon");
    out.push_str(theme);
    out.push_str("\" src=\"");
    out.push_str(uri);
    out.push_str("\" width=\"");
    out.push_str(itoa::Buffer::new().format(size));
    out.push_str("\" height=\"");
    out.push_str(itoa::Buffer::new().format(size));
    out.push_str("\" alt=\"\" aria-hidden=\"true\" draggable=\"false\">");
    return out;
}

fn push_brand(out0: String, code: i64, dual: bool, light: &str, dark: &str, size: i64) -> String {
    let mut out = out0;
    if code < 0 {
        out.push_str("<svg viewBox=\"0 0 24 24\" fill=\"currentColor\" fill-rule=\"evenodd\" width=\"");
        out.push_str(itoa::Buffer::new().format(size));
        out.push_str("\" height=\"");
        out.push_str(itoa::Buffer::new().format(size));
        out.push_str("\" aria-hidden=\"true\" focusable=\"false\"><circle cx=\"12\" cy=\"12\" r=\"10\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.5\"/><text x=\"12\" y=\"16\" text-anchor=\"middle\" font-family=\"sans-serif\" font-size=\"12\" fill=\"currentColor\">G</text></svg>");
        return out;
    }
    if dual {
        out = push_img(out, light, " is-light-only", size);
        return push_img(out, dark, " is-dark-only", size);
    }
    return push_img(out, light, "", size);
}

fn push_color(out0: String, engine: &str) -> String {
    let mut out = out0;
    if engine == "codex" {
        out.push_str("var(--brand-codex)");
        return out;
    }
    out.push_str("var(--engine-");
    out.push_str(engine);
    out.push_str(")");
    return out;
}

pub fn engine_brand(engine: &str, light: &str, dark: &str, size: i64) -> String {
    let code = engine_code(engine);
    let dual = code >= 0 && light != dark;
    let out = String::with_capacity(brand_len(code, dual, light, dark, size));
    return push_brand(out, code, dual, light, dark, size);
}

pub fn engine_mark_color(engine: &str) -> String {
    let out = String::with_capacity(color_len(engine));
    return push_color(out, engine);
}

pub fn engine_label_html(engine: &str, light: &str, dark: &str, label: &str, size: i64) -> String {
    let code = engine_code(engine);
    let dual = code >= 0 && light != dark;
    let mut out = String::with_capacity(107 + label.len() + color_len(engine) + brand_len(code, dual, light, dark, size));
    out.push_str("<span class=\"sp-engine-mark\" style=\"color: ");
    out = push_color(out, engine);
    out.push_str("\" aria-hidden=\"true\">");
    out = push_brand(out, code, dual, light, dark, size);
    out.push_str("</span><span class=\"sp-engine-name\">");
    out.push_str(label);
    out.push_str("</span>");
    return out;
}
