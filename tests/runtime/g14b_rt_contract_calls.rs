fn main() {
    println!("{}", sol::ctrl_code("CtRl"));
    println!("{}", sol::head_is("prefix-rest", "prefix"));
    println!("{}", sol::capped(2, 150));
    println!("{}", sol::tail_sep("a/b/"));
    println!("{}", sol::jong(44033));
    // GAPFIX-14b3: a violated requires stops the process on the llvm back end (no unwind), so the last call ends the
    // run with exit 101 on both back ends
    println!("{}", sol::ctrl_code("alt"));
}
