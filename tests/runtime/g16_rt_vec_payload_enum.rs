fn main() {
    let p = |id: &str, a: sol::Answer, h: sol::Hint| sol::Peer { client_id: String::from(id), participant: true, answer: a, hint: h };
    let peers = vec![
        p("a", sol::Answer::Has(sol::Role::Editor), sol::Hint::Rank(2)),
        p("b", sol::Answer::Stale, sol::Hint::Unset),
        p("c", sol::Answer::Has(sol::Role::Viewer), sol::Hint::Rank(5)),
        p("d", sol::Answer::Gone, sol::Hint::Unset),
    ];
    let o = sol::promote(&peers);
    let rank = |h: &sol::Hint| match h { sol::Hint::Rank(r) => *r, sol::Hint::Unset => -1 };
    let ed = |a: &sol::Answer| matches!(a, sol::Answer::Has(sol::Role::Editor));
    println!("{} {} {} {} {} {} {}", sol::editors(&peers), o.len(), o[0].client_id, rank(&o[0].hint), o[1].client_id, rank(&o[1].hint), ed(&o[1].answer));
    let c = sol::change(peers);
    let viewer = matches!(c[3].answer, sol::Answer::Has(sol::Role::Viewer));
    println!("{} {} {} {}", c.len(), viewer, rank(&c[3].hint), c[3].client_id);
}
