/// Build a Markdown fence wider than every run of backticks in the body.
pub fn fenced(body: &str, language: &str) -> String {
    let mut longest = 0;
    let mut run = 0;
    let mut index = 0;
    while index < body.len() {
        if body.as_bytes()[index] == b'`' {
            run += 1;
            if run > longest {
                longest = run;
            }
        } else {
            run = 0;
        }
        index += 1;
    }

    let mut width = longest + 1;
    if width < 3 {
        width = 3;
    }
    let mut fence = String::with_capacity(width);
    let mut written = 0;
    while written < width {
        fence.push('`');
        written += 1;
    }

    let mut output = String::with_capacity(2 * width + body.len() + language.len() + 2);
    output.push_str(&fence);
    output.push_str(language);
    output.push_str("\n");
    output.push_str(body);
    output.push_str("\n");
    output.push_str(&fence);
    output
}
