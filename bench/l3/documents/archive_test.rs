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
            for i in 0..n{
                let dir=format!("/base/{i}");
                for index in [true,false]{
                    let path=format!("{dir}/{}",if index{"index.json"}else{"chunks.json"});
                    assert!(matches!(cache_access(&mut state,&dir,&path,1,index,false,b'/'),Access::Miss));
                    assert!(matches!(cache_access(&mut state,&dir,&path,1,index,true,b'/'),Access::Fill(..)));
                    assert!(matches!(cache_access(&mut state,&dir,&path,1,index,false,b'/'),Access::Hit(_)));
                    assert!(matches!(cache_access(&mut state,&dir,&path,2,index,false,b'/'),Access::Miss));
                    assert!(matches!(cache_access(&mut state,&dir,&path,2,index,true,b'/'),Access::Fill(_,false)));
                }
                result.push(sizes(&state));
            }
            set_ended(&mut state,"/base",true);
            let rejected=matches!(cache_access(&mut state,"/base/0","/base/0/index.json",1,true,false,b'/'),Access::Ended);
            assert!(matches!(cache_access(&mut state,"/base/0","/base/0/index.json",1,true,true,b'/'),Access::Ended));
            set_ended(&mut state,"/base",false);
            let drops=(0..n).map(|i|drop_caches(&mut state,&format!("/base/{i}"),b'/')).collect::<Vec<_>>();
            json!([result,rejected,drops,sizes(&state)])
        }
        "evict"=>{
            let entries=c["entries"].as_array().unwrap().iter().map(|e|Entry{name:s(&e["name"]),is_dir:yes(&e["is_dir"]),mtime:num(&e["mtime"]),v:num(&e["v"]),status_present:yes(&e["status"]),bytes:e["bytes"].as_u64().unwrap()}).collect::<Vec<_>>();
            let plan=evict_plan(&entries,num(&c["now"]),c["limit"].as_u64().unwrap(),&strings(&c["pinned"]),&s(&c["keep"]));
            let erased=entries.iter().enumerate().filter(|(i,_)|matches!(plan.acts[*i].act,Act::RemoveStale)||plan.remove.contains(i)).map(|(_,e)|&e.name).collect::<Vec<_>>();
            let valid=entries.iter().map(|e|is_version(&e.name)).collect::<Vec<_>>();
            json!([plan.remove.len(),erased,valid])
        }
        "doc"=>{
            let d=&c["data"];
            let loc=|l:&Value|match l["kind"].as_str().unwrap(){
                "page"=>Loc::Page(num(&l["page"])),
                "block"=>Loc::Block(num(&l["from"]),num(&l["to"])),
                "lines"=>Loc::Lines(num(&l["from"]),num(&l["to"])),
                "image"=>Loc::Image,
                "cells"=>Loc::Cells(s(&l["sheet"]),s(&l["range"]),num(&l["row1"]),num(&l["row2"]),num(&l["col1"]),num(&l["col2"])),
                _=>panic!(),
            };
            let ocr=|o:&Value|(!o.is_null()).then(||Ocr{confidence:o["confidence"].as_f64().unwrap(),blurry:yes(&o["blurry"])});
            let chunks=d["chunks"].as_array().unwrap().iter().map(|x|Chunk{loc:loc(&x["loc"]),text:s(&x["text"]),ocr:ocr(&x["ocr"])}).collect::<Vec<_>>();
            let bin=binary(&chunks);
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
