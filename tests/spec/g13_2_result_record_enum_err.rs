fn show(r: Result<sol::Config, sol::Refusal>) -> String {
    match r {
        Ok(c) => format!("ok:{}:{}:{}:{}", c.base_url.unwrap_or_default(), c.models.join("+"), c.needs_key,
            matches!(c.kind, sol::Kind::Custom) && matches!(c.auth, Some(sol::Auth::XApiKey))),
        Err(e) => format!("err:{}", match e { sol::Refusal::Shape => "shape", sol::Refusal::Models => "models", sol::Refusal::Address => "address" }),
    }
}
fn main() {
    let h = sol::build_head(0).ok().unwrap();
    let r = sol::read_config(0).unwrap();
    println!("{} {} {} {} {} {} {}", show(sol::build_config(0, "u")), show(sol::build_config(1, "u")), show(sol::build_config(2, "u")),
        matches!(h.kind, sol::Kind::Local) && h.base_url.is_none(), sol::build_head(3).is_err(),
        r.models.len(), sol::read_config(1).is_none());
}
