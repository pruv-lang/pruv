#[path = "@SOL@"]
mod sol;
use reqport_host::Input;

fn dispatch(input: Input) -> i64 {
    match input.op.as_str() {
        "sources" => sol::rq_sources_req(),
        "list" => sol::rq_list_req(&input.source, &input.folder),
        "open" => sol::rq_open_req(
            &input.source,
            &input.folder,
            &input.thread,
            input.same,
            input.target.is_some(),
            input.target.as_deref().unwrap_or(""),
        ),
        _ => panic!("unknown request operation"),
    }
}

fn main() {
    reqport_host::run(dispatch);
}
