//! Slug before the retention caller folds or compares paths.
pub fn transform(path: &str) -> String {
    let mut slug = String::with_capacity(path.len());
    for unit in path.encode_utf16() {
        if (65 <= unit && unit <= 90)
            || (97 <= unit && unit <= 122)
            || (48 <= unit && unit <= 57)
        {
            slug.push(unit as u8 as char);
        } else {
            slug.push('-');
        }
    }
    slug
}
