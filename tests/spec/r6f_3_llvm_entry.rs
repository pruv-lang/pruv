fn main() {
    let reply = sol::call(7);
    println!("{} {} {}", reply.status, reply.effects.as_slice()[0].tag, reply.effects.as_slice()[0].argument);
}
