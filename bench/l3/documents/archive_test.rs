macro_rules! archive_decoders {
    ($m:ident,$loc:ident,$ocr:ident) => {
        let s = |v: &Value| v.as_str().unwrap().to_owned();
        let num = |v: &Value| v.as_i64().unwrap();
        let yes = |v: &Value| v.as_bool().unwrap();
        let $loc = |l: &Value| match l["kind"].as_str().unwrap() {
            "page" => Loc::Page(num(&l["page"])),
            "block" => Loc::Block(num(&l["from"]), num(&l["to"])),
            "lines" => Loc::Lines(num(&l["from"]), num(&l["to"])),
            "image" => Loc::Image,
            "cells" => Loc::Cells(
                s(&l["sheet"]),
                s(&l["range"]),
                num(&l["row1"]),
                num(&l["row2"]),
                num(&l["col1"]),
                num(&l["col2"]),
            ),
            _ => panic!(),
        };
        let $ocr = |o: &Value| {
            (!o.is_null()).then(|| Ocr {
                confidence: o["confidence"].as_f64().unwrap(),
                blurry: yes(&o["blurry"]),
            })
        };
    };
}
macro_rules! archive_chunks {
    ($m:ident,$d:expr) => {{
        use $m::*;
        let d = $d;
        let s = |v: &Value| v.as_str().unwrap().to_owned();
        archive_decoders!($m, loc, ocr);
        d["chunks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| Chunk {
                loc: loc(&x["loc"]),
                text: s(&x["text"]),
                ocr: ocr(&x["ocr"]),
            })
            .collect::<Vec<_>>()
    }};
}
// Test-only JSON <-> typed records, and synthetic IO around the pure functions.
macro_rules! archive_run {
    ($m:ident,$c:expr,$big:expr) => {{
        use $m::*;
        let c=&$c;
        let s=|v:&Value|v.as_str().unwrap().to_owned();
        let num=|v:&Value|v.as_i64().unwrap();
        let yes=|v:&Value|v.as_bool().unwrap();
        let strings=|v:&Value|serde_json::from_value::<Vec<String>>(v.clone()).unwrap();
        let mut state=Caches{ended:vec![],tables:Cache{rows:vec![]},indexes:Cache{rows:vec![]}};
        match c["op"].as_str().unwrap(){
        "roots"=>{
            let root=s(&c["root"]);let paths=strings(&c["paths"]);
            let matched=paths.iter().map(|p|under(p,&root,b'/')).collect::<Vec<_>>();
            set_ended(&mut state,&root,true);
            set_ended(&mut state,&root,true);
            let ended=paths.iter().map(|p|root_ended(p,&state.ended,b'/')).collect::<Vec<_>>();
            set_ended(&mut state,&root,false);
            let reopened=paths.iter().map(|p|root_ended(p,&state.ended,b'/')).collect::<Vec<_>>();
            json!([matched,ended,reopened])
        }
        "cache"=>{
            let n=num(&c["n"]);
            let sizes=|st:&Caches|{let(t,i)=cache_sizes(st);json!({"tables":t,"indexes":i})};
            let mut result=vec![];
            for item in c["reads"].as_array().unwrap(){
                let i=num(&item[0]);
                let stamp=item[1].as_f64().unwrap();
                let dir=format!("/base/{i}");
                let mut ops=vec![];
                for index in [true,false]{
                    let name=if index{"index.json"}else{"chunks.json"};
                    let path=format!("{dir}/{name}");
                    match cache_access(&mut state,&dir,&path,stamp,index,false,b'/'){
                        Access::Miss=>{
                            ops.push(json!(["readFile",format!("{i}/{name}")]));
                            assert!(matches!(cache_access(&mut state,&dir,&path,stamp,index,true,b'/'),Access::Fill(..)));
                        }
                        Access::Hit(_)=>{}
                        _=>panic!()
                    }
                }
                result.push(json!([sizes(&state),ops]));
            }
            set_ended(&mut state,"/base",true);
            let rejected=matches!(cache_access(&mut state,"/base/0","/base/0/index.json",1.0,true,false,b'/'),Access::Ended);
            assert!(matches!(cache_access(&mut state,"/base/0","/base/0/index.json",1.0,true,true,b'/'),Access::Ended));
            set_ended(&mut state,"/base",false);
            let drops=(0..n).map(|i|drop_caches(&mut state,&format!("/base/{i}"),b'/')).collect::<Vec<_>>();
            json!([result,rejected,drops,sizes(&state)])
        }
        "evict"=>{
            let entries=c["entries"].as_array().unwrap().iter().map(|e|Entry{name:s(&e["name"]),is_dir:yes(&e["is_dir"]),mtime:e["mtime"].as_f64().unwrap(),v:num(&e["v"]),status_present:yes(&e["status"]),bytes:e["bytes"].as_f64().unwrap()}).collect::<Vec<_>>();
            let plan=evict_plan(&entries,num(&c["now"]),c["limit"].as_f64().unwrap(),&strings(&c["pinned"]),&s(&c["keep"]));
            let erased=entries.iter().enumerate().filter(|(i,_)|matches!(plan.acts[*i].act,Act::RemoveStale)||plan.remove.contains(i)).map(|(_,e)|&e.name).collect::<Vec<_>>();
            let valid=entries.iter().map(|e|is_version(&e.name)).collect::<Vec<_>>();
            json!([plan.remove.len(),erased,valid])
        }
        "doc"=>{
            let d=&c["data"];
            archive_decoders!($m,loc,ocr);
            let chunks=archive_chunks!($m,d);
            macro_rules! assemble {
                (hand) => { hand::binary(&chunks) };
                (sol) => { sol::pruv_bind_binary(&chunks)() };
            }
            let bin=assemble!($m);
            let table=chunk_table(&chunks);
            let blocks=d["blocks"].as_array().map(|items|block_table(&items.iter().map(|b|Block{n:num(&b["n"]),kind:s(&b["kind"]),chars:num(&b["chars"])}).collect::<Vec<_>>()));
            let index=s(&d["index"]);
            let bytes=archive_bytes(&bin,&table,&index,&blocks,&d["previewHtml"].as_str().map(str::to_owned));
            let parsed:Vec<Value>=serde_json::from_str(&table).unwrap();
            let rows=parsed.iter().map(|r|Row{n:num(&r["n"]),loc:loc(&r["loc"]),chars:num(&r["chars"]),ocr:ocr(&r["ocr"]),o:num(&r["o"]),b:num(&r["b"])}).collect::<Vec<_>>();
            let first=num(&c["first"]);let last=num(&c["last"]);
            let show=|reads:Vec<Read>|reads.into_iter().map(|r|{
                let location=match r.loc{
                    Loc::Page(page)=>json!({"kind":"page","page":page}),
                    Loc::Image=>json!({"kind":"image"}),
                    Loc::Block(a,b)=>json!({"kind":"block","from":a,"to":b}),
                    Loc::Lines(a,b)=>json!({"kind":"lines","from":a,"to":b}),
                    Loc::Cells(sheet,range,a,b,x,y)=>json!({"kind":"cells","sheet":sheet,"range":range,"row1":a,"row2":b,"col1":x,"col2":y}),
                };
                let mut v=json!({"n":r.n,"chars":r.chars,"loc":location});
                if let Some(o)=r.ocr{v["ocr"]=json!({"confidence":o.confidence,"blurry":o.blurry})}
                if let Some(t)=r.text{v["text"]=json!(t)}
                v
            }).collect::<Vec<_>>();
            let heads=show(read_chunks(&rows,first,last,0,&[],true));
            let selected=if let Some(span)=read_span(&rows,first,last){
                show(read_chunks(&rows,first,last,span.start,&bin[span.start as usize..span.end as usize],false))
            }else{vec![]};
            let meta=&c["metadata"];
            let (v,st)=(num(&meta["v"]),yes(&meta["status"]));
            let repaired=repair_index(&index,v,st,yes(&meta["current"]),&rows,&bin);
            let plan=write_plan(".tmp-test",&s(&d["version"]),blocks.is_some(),d["previewHtml"].is_string(),yes(&c["replacing"]));
            let ops=plan.into_iter().map(|a|match a{
                Action::Remove(p)=>json!(["rm",p]),Action::Make(p)=>json!(["mkdir",p]),
                Action::Write(dir,name)=>json!(["writeFile",format!("{dir}/{name}")]),
                Action::Rename(src,dst)=>json!(["rename",src,dst]),
            }).collect::<Vec<_>>();
            json!([bytes,hex(&bin),table,blocks,heads,selected,repaired,valid_meta(v,st),ops])
        }
        _=>panic!(),
        }
    }};
}

use serde_json::Value;

// The optional vector fields block DOC-3. Never substitute this result for a Pruv value.
pub fn hand_meta(c: &Value, bytes: i64) -> String {
    use crate::hand::*;
    let d = &c["data"];
    let s = &d["status"];
    let text = |v: &Value| v.as_str().unwrap().to_owned();
    let opt = |v: &Value| v.as_str().map(str::to_owned);
    let n = |v: &Value| v.as_i64().unwrap();
    let strings = |v: &Value| v.as_array().unwrap().iter().map(text).collect();
    let msg = |v: &Value| {
        if v.is_null() {
            return Wire::Null;
        }
        let args = v["args"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(k, a)| {
                if let Some(n) = a.as_f64() {
                    Arg::Number(k.clone(), n)
                } else {
                    Arg::Text(k.clone(), text(a))
                }
            })
            .collect();
        Wire::Msg(text(&v["key"]), args)
    };
    let wires = |v: &Value| v.as_array().map(|a| a.iter().map(msg).collect());
    let status = Status {
        kind: text(&s["kind"]),
        state: text(&s["state"]),
        source: opt(&s["sourceVersion"]),
        version: opt(&s["version"]),
        doc: s["ref"].as_object().map(|r| DocRef {
            version: text(&r["version"]),
            root: opt(&r["root"]),
        }),
        chunks: s["chunkCount"].as_i64(),
        chars: s["charCount"].as_i64(),
        loc_kind: opt(&s["locKind"]),
        missing: strings(&s["missing"]),
        notes: strings(&s["notes"]),
        missing_i18n: wires(&s["missingI18n"]),
        notes_i18n: wires(&s["notesI18n"]),
        reason: opt(&s["reason"]),
        reason_i18n: msg(&s["reasonI18n"]),
        pages: s["pages"].as_i64(),
        blocks: s["blocks"].as_i64(),
        lines: s["lines"].as_i64(),
        sheets: s["sheets"].as_array().map(|a| {
            a.iter()
                .map(|x| Sheet {
                    name: text(&x["name"]),
                    rows: n(&x["rows"]),
                    cols: n(&x["cols"]),
                })
                .collect()
        }),
        ocr: s["ocr"].as_object().map(|o| Summary {
            units: n(&o["units"]),
            confidence: o["confidence"].as_f64().unwrap(),
            blurry: n(&o["blurry"]),
        }),
        size: s["size"].as_i64(),
    };
    meta_json(
        d["extractor"].as_str().unwrap(),
        n(&c["now"]),
        bytes,
        &status,
    )
}
