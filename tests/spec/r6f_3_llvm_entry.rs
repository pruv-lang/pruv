fn main() {
    let reply = sol::call(7);
    println!("{} {} {}", reply.status, reply.effects[0].tag, reply.effects[0].argument);
}
