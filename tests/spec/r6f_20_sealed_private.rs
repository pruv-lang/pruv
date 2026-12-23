mod sol {
    include!(env!("PRUV_SEALED_BINDINGS"));
}

fn main() {
    let _ = sol::Positive { n: 0 };
}
