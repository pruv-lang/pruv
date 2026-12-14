#[path = "notices.rs"]
mod hand;
#[path = "work/notices.rs"]
mod sol;
include!("codec.rs");
macro_rules! lane {
    ($name:ident,$m:ident) => {
        mod $name {
            use super::{Input,quote,$m::*};
            pub fn decode(line:&str)->Vec<Event> {
                Input(line.split(' ')).rows(|r| {
                    let method=match r.0.next().unwrap() {
                        "plan"=>Method::Plan,"retry"=>Method::Retry,"rerouted"=>Method::Rerouted,
                        "close"=>Method::Close,_=>panic!()
                    };
                    Event{method,now:r.number(),steps:r.rows(|s|Step{status:s.string(),text:s.string()}),
                        explanation:r.string(),retry:r.flag(),message:r.string(),old_model:r.string(),
                        new_model:r.string(),reason:r.string()}
                })
            }
            pub fn process(events:&Vec<Event>)->Vec<Row>{notices(events)}
            pub fn run(line:&str)->String {
                dump(process(&decode(line)))
            }
            pub fn measure(events:&Vec<Event>) {
                std::hint::black_box(process(events));
            }
            pub fn dump(rows:Vec<Row>)->String {
                let mut output=Vec::new();
                for row in rows {
                    if row.dropped {output.push(r#"{"kind":"activity-dropped"}"#.to_string());continue;}
                    let args=row.args.iter().map(|a|format!("{}:{}",quote(&a.name),a.number.map(|n|n.to_string()).unwrap_or_else(||quote(&a.value)))).collect::<Vec<_>>().join(",");
                    let detail=if row.detail.is_empty(){String::new()}else{format!(",\"detail\":{}",quote(&row.detail))};
                    let cut=if row.truncated {",\"truncated\":true"} else {""};
                    output.push(format!(r#"{{"kind":"activity","activity":{{"id":{},"kind":{},"status":"completed","startedAt":{},"completedAt":{},"title":{},"titleI18n":{{"key":{},"args":{{{}}}}}{}{}}}}}"#,
                        quote(&row.id),quote(&row.kind),row.start,row.end,quote(&row.title),quote(&row.key),args,detail,cut));
                }
                format!("[{}]",output.join(","))
            }
        }
    }
}
lane!(reference, hand);
lane!(compiled, sol);
include!("timing.rs");
