fn main() {
    println!("{:?} {}", sol::build(1).ok(), sol::build(0).is_err());
    for s in ["", "..", "acct"] {
        match sol::account_folder(s) { Ok(t) => println!("ok {t}"), Err(e) => println!("err {:?}", e) }
    }
    println!("{:?} {:?}", sol::copied(1).ok(), sol::copied(0).err());
}
