pub struct Projection {
    pub projects: Vec<String>,
    pub person: Option<String>,
    pub run: Option<i64>,
}

fn identifier(text: &str) -> bool {
    if text.len() != 36 { return false; }
    let bytes = text.as_bytes();
    let mut i: usize = 0;
    while i < 36 {
        let byte = bytes[i];
        if i == 8 || i == 13 || i == 18 || i == 23 {
            if byte != 45 { return false; }
        } else if !((byte >= 48 && byte <= 57) || (byte >= 65 && byte <= 70) || (byte >= 97 && byte <= 102)) {
            return false;
        }
        i = i + 1;
    }
    return true;
}

pub fn participant_projection(
    root_kind: u8, projects_kind: u8, element_kinds: &[u8], candidates: &[String],
    person_kind: u8, person_text: &str, run_kind: u8, run_handle: i64,
) -> Projection {
    assert_eq!(element_kinds.len(), candidates.len());
    let mut projects: Vec<String> = Vec::new();
    let mut person: Option<String> = None;
    let mut run: Option<i64> = None;
    if root_kind == 3 || root_kind == 4 {
        if projects_kind == 4 {
            let mut i: usize = 0;
            while i < element_kinds.len() {
                if element_kinds[i] == 2 {
                    let candidate = candidates[i].as_str();
                    if identifier(candidate) {
                        projects.push(candidate.to_owned());
                    }
                }
                i = i + 1;
            }
        }
        if person_kind == 2 && person_text.len() != 0 {
            person = Some(person_text.to_owned());
        }
        if run_kind == 3 || run_kind == 4 {
            run = Some(run_handle);
        }
    }
    return Projection { projects, person, run };
}
