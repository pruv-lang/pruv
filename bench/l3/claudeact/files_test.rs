// Typed transport for file events, callbacks and snapshot requests.
#[path = "files.rs"]
mod hand;
#[path = "work/files.rs"]
mod sol;
include!("../codexact/codec.rs");
macro_rules! lane {
    ($name:ident,$m:ident)=>{
        fn $name(line:&str)->String {
            use $m::*;
            fn header(r:&mut Input)->Header {
                Header{number:match r.0.next().unwrap(){"-"=>None,v=>Some(v.parse().unwrap())},text:r.opt()}
            }
            let mut input=Input(line.split('\t'));
            let win=input.flag();
            let plan=input.string();
            let cwd=input.string();
            let events=input.rows(|r| Event {
                method:match r.0.next().unwrap() {
                    "toolStart"=>Method::Start,"toolUse"=>Method::Use,"toolResult"=>Method::Result,
                    "changes"=>Method::Changes,"close"=>Method::Close,_=>panic!(),
                },
                now:r.number(),id:r.string(),name:r.string(),note:r.string(),file:r.opt(),notebook:r.opt(),
                path:r.string(),content:r.string(),failed:r.flag(),declined:r.flag(),output:r.opt(),
                parts:r.rows(|r|Part{text:r.opt(),ty:r.opt()}),
                has_result:r.flag(),ty:r.string(),original_null:r.flag(),result_path:r.opt(),result_content:r.opt(),
                hunks:r.rows(|r|Patch{old_start:header(r),old_lines:header(r),new_start:header(r),new_lines:header(r),lines:r.rows(|r|r.string())}),
            });
            assert!(input.0.next().is_none());
            let mut rows=Vec::new();
            for f in files_stream(&events,&plan,&cwd,win) {
                if !f.file.is_empty(){rows.push(format!(r#"{{"kind":"file","path":{}}}"#,quote(&f.file)));}
                if f.dropped {rows.push(r#"{"kind":"activity-dropped"}"#.to_owned());}
                if let Some(a)=f.row {
                    let mut fields=vec![format!(r#""id":{},"kind":"file-change","asksUser":false,"title":{},"status":{},"startedAt":{}"#,
                        quote(&a.id),quote(&a.title),quote(&a.status),a.start)];
                    if let Some(ms)=a.end {fields.push(format!(r#""completedAt":{},"durationMs":{}"#,ms,a.duration));}
                    if !a.note.is_empty(){fields.push(format!(r#""noteId":{}"#,quote(&a.note)));}
                    if !a.detail.is_empty(){fields.push(format!(r#""detail":{}"#,quote(&a.detail)));}
                    if a.truncated {fields.push(r#""truncated":true"#.into());}
                    if let Some(s)=a.stat {fields.push(format!(r#""diffStat":{{"added":{},"removed":{}}}"#,s.added,s.removed));}
                    if let Some(w)=a.wire {
                        let args=if w.kind.is_empty(){String::new()}else{format!(r#","args":{{"kind":{},"kindEn":{}}}"#,quote(&w.kind),quote(&w.kind_en))};
                        fields.push(format!(r#""titleI18n":{{"key":{}{}}}"#,quote(&w.key),args));
                    }
                    rows.push(format!(r#"{{"kind":"activity","activity":{{{}}}}}"#,fields.join(",")));
                }
                if let Some(report)=f.report {
                    let changes=report.changes.iter().map(|f|format!(r#"{{"path":{},"kind":"{}","added":{},"removed":{}}}"#,
                        quote(&f.path),if f.created {"added"}else{"modified"},f.added,f.removed)).collect::<Vec<_>>();
                    rows.push(format!(r#"{{"kind":"changes","changes":[{}],"dropped":{}}}"#,changes.join(","),report.dropped));
                }
            }
            format!("[{}]",rows.join(","))
        }
    }
}
lane!(baseline, hand);
lane!(actual, sol);
fn main() {
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        println!("{}\t{}", baseline(&line), actual(&line));
    }
}
