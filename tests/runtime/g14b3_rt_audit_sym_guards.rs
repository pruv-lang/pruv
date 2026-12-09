fn main() {
    println!("{}", sol::h(5));
    println!("{}", sol::hg(3));
    println!("{}", sol::he(5));
    println!("{}", sol::gp(3));
    // a violated requires stops the process on the llvm back end (no unwind), so the last call ends the run
    println!("{}", sol::he(1));
}
