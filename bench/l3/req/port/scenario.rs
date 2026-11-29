// Exactly one request thread or the script driver has the baton. Only the
// driver touches Leaf, including its non-Send deferred continuations.
use serde_json::{json, Value};
use std::{cell::RefCell, collections::{HashMap, HashSet, VecDeque}, io::BufRead,
          sync::{mpsc, Arc, Condvar, Mutex}, thread};

#[allow(dead_code)]
mod types { include!(concat!(env!("REQ_SCENARIO_DIR"), "/port/host.rs")); }
pub use types::{req, SeedRec, TurnRec};

enum Event {
    Fact { id: usize, name: &'static str, args: Value, awaited: bool },
    Finished { id: usize, result: Result<i64, String> },
}
#[derive(Default)]
struct Mailbox {
    replies: HashMap<usize, Option<Value>>,
    shutdown: bool,
}
type Baton = Arc<(Mutex<Mailbox>, Condvar)>;
struct Context { id: usize, events: mpsc::Sender<Event>, baton: Baton }
thread_local! { static CONTEXT: RefCell<Option<Context>> = RefCell::default(); }
struct Stop;

fn fact(name: &'static str, args: Value, awaited: bool) -> Value {
    CONTEXT.with_borrow(|slot| {
        let ctx = slot.as_ref().expect("scenario request context");
        ctx.events.send(Event::Fact { id:ctx.id, name, args, awaited }).expect("scenario driver");
        let (lock, cv) = &*ctx.baton;
        let mailbox = lock.lock().unwrap();
        let mut mailbox = cv.wait_while(mailbox, |m| !m.shutdown && !m.replies.contains_key(&ctx.id)).unwrap();
        match mailbox.replies.remove(&ctx.id).flatten() {
            Some(value) => value,
            None => { drop(mailbox); std::panic::resume_unwind(Box::new(Stop)) }
        }
    })
}

pub struct Input {
    pub op: String, pub source: String, pub folder: String, pub thread: String,
    pub same: bool, pub target: Option<String>,
}
fn string(v: &Value) -> String { v.as_str().unwrap_or_default().to_owned() }

struct Driver {
    world: effects::Scenario,
    tx: mpsc::Sender<Event>,
    events: mpsc::Receiver<Event>,
    baton: Baton,
    threads: Vec<thread::JoinHandle<()>>,
}
impl Drop for Driver {
    fn drop(&mut self) {
        self.baton.0.lock().unwrap().shutdown = true;
        self.baton.1.notify_all();
        for t in self.threads.drain(..) { let _ = t.join(); }
    }
}
impl Driver {
    fn start(&mut self, input: Input, dispatch: fn(Input)->i64) {
        let id = self.threads.len();
        let ctx = Context {id, events:self.tx.clone(), baton:self.baton.clone()};
        let tx=self.tx.clone();
        self.threads.push(thread::spawn(move || {
            CONTEXT.replace(Some(ctx));
            let result=std::panic::catch_unwind(||dispatch(input));
            let result=match result {
                Ok(rc)=>Ok(rc),
                Err(e) if e.is::<Stop>()=>return,
                Err(_)=>Err("product request panicked".into()),
            };
            let _=tx.send(Event::Finished{id,result});
        }));
    }
    fn resume(&self, id:usize, value:Option<Value>) {
        self.baton.0.lock().unwrap().replies.insert(id,value);
        self.baton.1.notify_all();
    }
    // Serve synchronous facts without rotating the runnable queue. An await
    // ends this turn even if its result was immediately ready.
    fn turn(&mut self) -> Result<(),String> {
        loop { match self.events.recv().map_err(|e|e.to_string())? {
            Event::Finished{id,result}=>{
                let rc=result?;
                self.world.finish(id,rc)?;
                return Ok(());
            }
            Event::Fact{id,name,args,awaited}=>{
                let value=self.world.serve(id,name,&args)?;
                self.world.flush();
                if awaited {
                    if let Some(v)=value { self.world.ready.push_back((id,v)); }
                    return Ok(())
                }
                self.resume(id,Some(value.ok_or("unexpected suspension of a synchronous fact")?));
            }
        }}
    }
    fn drain(&mut self)->Result<(),String>{
        while let Some((id,value))=self.world.ready.pop_front(){
            self.resume(id,Some(value));
            self.turn()?;
        }
        Ok(())
    }
    fn play(&mut self,dispatch:fn(Input)->i64)->Result<(),String>{
        for index in 0..self.world.len(){
            let start=self.world.step(index)?;
            if let Some(op)=start["op"].as_str(){
                self.start(Input{op:op.into(),source:string(&start["source"]),folder:string(&start["folder"]),
                    thread:string(&start["thread"]),same:start["same"]==true,target:start["target"].as_str().map(str::to_owned)},dispatch);
                self.turn()?;
            }
            self.drain()?;
            while self.world.tick()?==true { self.drain()?; }
        }
        Ok(())
    }
}
fn run_case(line:&str,dispatch:fn(Input)->i64)->Result<Value,String>{
    let (tx, events)=mpsc::channel();
    let mut d=Driver{world:effects::Scenario::new(line)?,events,tx,baton:Default::default(),threads:vec![]};
    if let Err(e)=d.play(dispatch){d.world.errors.push(e)}
    Ok(d.world.observation())
}
pub fn run(dispatch:fn(Input)->i64){
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        if line.trim().is_empty(){continue}
        let result=std::panic::catch_unwind(||run_case(&line,dispatch)).unwrap_or_else(|_|Err("scenario host panicked".into()));
        let obs=result.unwrap_or_else(|e|{
            let id=serde_json::from_str::<Value>(&line).ok().and_then(|v|v.get("id").cloned());
            json!({"id":id,"driver":{"violations":[e]},"trace":[],"requests":[],"createdSessions":[],
                   "openingEvents":[],"activeTimers":[],"activeListeners":{},"finalOpening":{}})
        });
        println!("{obs}");
    }
}
fn view(v:Value)-> &'static str {use std::sync::OnceLock;static INTERN:OnceLock<Mutex<HashSet<&'static str>>>=OnceLock::new();let mut pool=INTERN.get_or_init(Default::default).lock().unwrap();let s=v.as_str().unwrap_or_default();if let Some(old)=pool.get(s){return *old}let s:&'static str=Box::leak(s.to_owned().into_boxed_str());pool.insert(s);s}
pub fn rq_sources()->i64{fact("sources",json!([]),false).as_i64().unwrap()}
pub fn rq_check_folder(path:&str)->i64{fact("check_folder",json!([path]),true).as_i64().unwrap()}
pub fn rq_timer_start(ms:i64)->i64{fact("timer_start",json!([ms]),false).as_i64().unwrap()}
pub fn rq_timer_clear(t:i64){fact("timer_clear",json!([t]),false);}
pub fn rq_codex_deps(i:i64)->i64{fact("codex_deps",json!([i]),true).as_i64().unwrap()}
pub fn rq_list_external(i:i64,f:&str,c:bool,oc:bool)->i64{fact("list_external",json!([i,f,c,oc]),true).as_i64().unwrap()}
pub fn rq_cancelled()->bool{fact("cancelled",json!([]),false).as_bool().unwrap()}
pub fn rq_locate_opencode()->i64{fact("locate_opencode",json!([]),true).as_i64().unwrap()}
pub fn rq_take_oc_binary()->String{string(&fact("take_oc_binary",json!([]),false))}
pub fn rq_temp_root()->i64{fact("temp_root",json!([]),true).as_i64().unwrap()}
pub fn rq_take_temp_root()->String{string(&fact("take_temp_root",json!([]),false))}
pub fn rq_default_account()->&'static str{view(fact("default_account",json!([]),false))}
pub fn rq_grok_accounts()->i64{fact("grok_accounts",json!([]),false).as_i64().unwrap()}
pub fn rq_observe()->i64{fact("observe",json!([]),false).as_i64().unwrap()}
pub fn rq_s_flags(i:i64)->i64{fact("s_flags",json!([i]),false).as_i64().unwrap()}
pub fn rq_is_temporary(i:i64)->bool{fact("is_temporary",json!([i]),false).as_bool().unwrap()}
pub fn rq_out_source(i:i64,acct:bool,label:bool){fact("out_source",json!([i,acct,label]),false);}
pub fn rq_out_row(j:i64,i:i64,item_title:bool,title:&str){fact("out_row",json!([j,i,item_title,title]),false);}
pub fn rq_out_account(kind:i64,i:i64,target:&str){fact("out_account",json!([kind,i,target]),false);}
pub fn rq_fail_pass(){fact("fail_pass",json!([]),false);}
pub fn rq_fail_wire_host(key:&str){fact("fail_wire_host",json!([key]),false);}
pub fn rq_fail_wire(key:&str,msg:&str){fact("fail_wire",json!([key,msg]),false);}
pub fn rq_src_id(i:i64)->&'static str{view(fact("src_id",json!([i]),false))}
pub fn rq_src_engine(i:i64)->i64{fact("src_engine",json!([i]),false).as_i64().unwrap()}
pub fn rq_src_home(i:i64)->bool{fact("src_home",json!([i]),false).as_bool().unwrap()}
pub fn rq_src_has_acct(i:i64)->bool{fact("src_has_acct",json!([i]),false).as_bool().unwrap()}
pub fn rq_src_acct(i:i64)->&'static str{view(fact("src_acct",json!([i]),false))}
pub fn rq_folder()->&'static str{view(fact("folder",json!([]),false))}
pub fn rq_item_thread(i:i64)->&'static str{view(fact("item_thread",json!([i]),false))}
pub fn rq_item_title(i:i64)->&'static str{view(fact("item_title",json!([i]),false))}
pub fn rq_grok_account(i:i64)->&'static str{view(fact("grok_account",json!([i]),false))}
pub fn rq_s_id(i:i64)->&'static str{view(fact("s_id",json!([i]),false))}
pub fn rq_s_title(i:i64)->&'static str{view(fact("s_title",json!([i]),false))}
pub fn rq_ext_engine(i:i64)->&'static str{view(fact("ext_engine",json!([i]),false))}
pub fn rq_ext_thread(i:i64)->&'static str{view(fact("ext_thread",json!([i]),false))}
pub fn rq_fork_count(i:i64)->i64{fact("fork_count",json!([i]),false).as_i64().unwrap()}
pub fn rq_fork(i:i64,k:i64)->&'static str{view(fact("fork",json!([i,k]),false))}
pub fn rq_cli_engine(i:i64)->&'static str{view(fact("cli_engine",json!([i]),false))}
pub fn rq_cli_thread(i:i64)->&'static str{view(fact("cli_thread",json!([i]),false))}
pub fn rq_slot_count(i:i64)->i64{fact("slot_count",json!([i]),false).as_i64().unwrap()}
pub fn rq_slot_key(i:i64,k:i64)->&'static str{view(fact("slot_key",json!([i,k]),false))}
pub fn rq_slot_thread(i:i64,k:i64)->&'static str{view(fact("slot_thread",json!([i,k]),false))}
pub fn rq_from_app_action()->bool{fact("from_app_action",json!([]),false).as_bool().unwrap()}
pub fn rq_read_external(i:i64,f:&str,t:&str,c:bool,oc:bool,bin:&str,tmp:&str)->i64{fact("read_external",json!([i,f,t,c,oc,bin,tmp]),true).as_i64().unwrap()}
pub fn rq_ext_title()->&'static str{view(fact("ext_title",json!([]),false))}
pub fn rq_ext_omitted()->bool{fact("ext_omitted",json!([]),false).as_bool().unwrap()}
pub fn rq_ext_plan()->i64{fact("ext_plan",json!([]),false).as_i64().unwrap()}
pub fn rq_ext_plan_text()->&'static str{view(fact("ext_plan_text",json!([]),false))}
pub fn rq_ext_prompt(k:i64)->&'static str{view(fact("ext_prompt",json!([k]),false))}
pub fn rq_ext_reply(k:i64)->&'static str{view(fact("ext_reply",json!([k]),false))}
pub fn rq_ext_has_created(k:i64)->bool{fact("ext_has_created",json!([k]),false).as_bool().unwrap()}
pub fn rq_ext_created(k:i64)->&'static str{view(fact("ext_created",json!([k]),false))}
pub fn rq_ext_tools_pos(k:i64)->bool{fact("ext_tools_pos",json!([k]),false).as_bool().unwrap()}
pub fn rq_ext_clipped(k:i64)->bool{fact("ext_clipped",json!([k]),false).as_bool().unwrap()}
pub fn rq_grok_home_for(has:bool,acct:&str)->i64{fact("grok_home_for",json!([has,acct]),true).as_i64().unwrap()}
// G4: the verify callback (hand `timed(true, grok_load_check)`) is Pruv code; the copy side calls it with its home,
// and the load check refuses any other home (the callback must pass the home through unchanged).
pub fn rq_grok_load_check(home:&str,folder:&str,thread:&str)->i64{fact("load_check",json!([folder,thread,home]),true).as_i64().unwrap()}
pub fn rq_copy_grok(i:i64,folder:&str,thread:&str,verify:&mut dyn FnMut(&str,&str,&str)->i64)->i64{
    let stage = fact("copy_stage", json!([i,folder,thread]), true).as_i64().unwrap();
    if stage < 0 { return stage; }
    let mut status = 0;
    if stage == 1 {
        let home = string(&fact("copy_verify", json!([]), false));
        status = verify(&home, folder, thread);
    }
    fact("copy_finish", json!([status]), true).as_i64().unwrap()
}
pub fn rq_take_copied()->String{string(&fact("take_copied",json!([]),false))}
pub fn rq_rm(path:&str){fact("rm",json!([path]),true);}
pub fn rq_now_iso()->String{string(&fact("now_iso",json!([]),false))}
pub fn rq_uuid()->String{string(&fact("uuid",json!([]),false))}
pub fn rq_model_for(e:i64,has:bool,acct:&str)->String{string(&fact("model_for",json!([e,has,acct]),false))}
pub fn rq_push_turn(k:i64,t:TurnRec){fact("push_turn",json!([k,{"id":t.id,"prompt":t.prompt,"reply":t.reply,"created_at":t.created_at,"engine":t.engine,"tools":t.tools,"clipped":t.clipped}]),false);}
pub fn rq_turn_id(k:i64)->&'static str{view(fact("turn_id",json!([k]),false))}
pub fn rq_create(s:SeedRec,title:&[i64])->i64{fact("create",json!([{"engine":s.engine,"has_account":s.has_account,"account":s.account,"model":s.model,"folder":s.folder,"source":s.source,"thread":s.thread,"same":s.same,"imported_at":s.imported_at,"omitted_before":s.omitted_before,"plan":s.plan,"slot":s.slot,"bound_thread":s.bound_thread,"has_last":s.has_last,"last_turn_id":s.last_turn_id,"fork":s.fork},title]),true).as_i64().unwrap()}
pub fn rq_out_existing(i:i64){fact("out_existing",json!([i]),false);}
pub fn rq_out_created(){fact("out_created",json!([]),false);}
pub fn rq_opening_insert(key:&str)->bool{fact("opening_insert",json!([key]),false).as_bool().unwrap()}
pub fn rq_opening_remove(key:&str){fact("opening_remove",json!([key]),false);}
pub fn rq_fail_cancel(){fact("fail_cancel",json!([]),false);}

#[allow(dead_code)]
mod effects {
use serde_json::json;
use std::collections::VecDeque;
include!(concat!(env!("REQ_SCENARIO_DIR"),"/../entry/host.rs"));
include!(concat!(env!("REQ_SCENARIO_DIR"),"/leaf.rs"));
    struct LazyPool<'a> {
        sec: &'a [i64],
        cell: std::cell::OnceCell<Result<Pool<'a>, String>>,
    }

    impl<'a> LazyPool<'a> {
        fn new(sec: &'a [i64]) -> Self {
            LazyPool { sec, cell: std::cell::OnceCell::new() }
        }
    }

    fn units_at(pool: &LazyPool<'_>, off: i64, len: i64) -> Result<Vec<u16>, String> {
        match pool.cell.get_or_init(|| decode_pool(pool.sec).map_err(he)) {
            Ok(p) => p.string_units(off, len).map_err(he),
            Err(e) => Err(e.clone()),
        }
    }


type Checked<T> = Result<T,String>;
fn parse(s:&str)->Value{serde_json::from_str(s).expect("leaf JSON")}
// The trace stores ordered JV objects. A numeric JS property key precedes
// ordinary keys, even when the input listed that property later.
fn encoded(o:&Oj)->Checked<Value>{
    match o {
        Oj::Arr(items)=>Ok(arr(items.iter().map(encoded).collect::<Checked<_>>()?)),
        Oj::Obj(entries)=>{
            let mut pairs:Vec<(Value,Value)>=vec![];
            match entries.as_slice(){
                [(k,items)] if k=="arr"=>return encoded(items),
                [(k,Oj::Arr(items))] if k=="obj"=>{
                    for item in items{
                        let Oj::Arr(pair)=item else{return Err("bad JV object pair".into())};
                        let [key,value]=pair.as_slice() else{return Err("bad JV object pair".into())};
                        if !is_absent(value){
                            let key=encoded(key)?;let value=encoded(value)?;
                            if let Some(old)=pairs.iter_mut().find(|p|p.0==key){old.1=value}else{pairs.push((key,value))}
                        }
                    }
                }
                [(k,_)] if matches!(k.as_str(),"undef"|"absent"|"u16"|"ref"|"num")=>return Ok(parse(&render_oj(o)?)),
                _=>for(k,v) in entries{if !is_absent(v){pairs.push((json!(k),encoded(v)?))}}
            }
            pairs.sort_by_key(|(key,_)|key.as_str().and_then(|s|s.parse::<u32>().ok().filter(|n|*n<u32::MAX && n.to_string()==s)).unwrap_or(u32::MAX));
            Ok(json!({"obj":pairs}))
        }
        Oj::Scalar(_)=>Ok(parse(&render_oj(o)?))
    }
}
fn undef()->Value{json!({"undef":1})}
fn field<'a>(v:&'a Value,k:&str)->Option<&'a Value>{
 if let Some(p)=v.get("obj").and_then(Value::as_array){p.iter().find(|e|e[0]==k).map(|e|&e[1])}else{v.get(k)}
}
fn prop(v:&Value,k:&str)->Value{field(v,k).cloned().unwrap_or_else(undef)}
fn elems(v:&Value)->&[Value]{v.as_array().or_else(||v["arr"].as_array()).map(Vec::as_slice).unwrap_or_default()}
fn units(v:&Value)->Vec<u16>{if let Some(s)=v.as_str(){u16s(s)}else{elems(&v["u16"]).iter().filter_map(|x|x.as_u64().map(|n|n as u16)).collect()}}
fn textv(v:&Value)->String{String::from_utf16_lossy(&units(v))}
fn absent(v:&Value)->bool{v.is_null()||v.get("undef").is_some()||v.get("absent").is_some()}
fn obj(p:Vec<(&str,Value)>)->Value{json!({"obj":p})}
fn putprop(o:&mut Value,k:&str,v:Value){
 let p=o["obj"].as_array_mut().expect("object value");
 if let Some(old)=p.iter_mut().find(|e|e[0]==k){old[1]=v}else{p.push(json!([k,v]))}
}
fn arr(a:Vec<Value>)->Value{json!({"arr":a})}
fn message(e:&Value)->Value{
 let m=e.get("message").cloned().unwrap_or(json!(""));
 if e["class"]=="EngineImportError"{let mut u=units(&e["code"]);let detail=units(&m);if !detail.is_empty(){u.extend(u16s(": "));u.extend(detail)}parse(&json_units(&u))}else{m}
}
fn code(e:&Value,reader:bool)->i64{
 if e["name"]=="AbortError"{return -8}
 if e["class"]=="EngineImportError"{
 return match e["code"].as_str(){Some("not-found")=>-1,Some("codex-unsupported")=>-2,Some("grok-exists")=>-3,Some("grok-load-failed")=>-4,Some("timeout")=>-5,Some("engine-missing")=>-6,Some("read-failed")=>-7,_=>-9}
 }
 if reader{-7}else{-9}
}
#[derive(Default)]
struct Request{
 id:String,instance:String,op:String,terminal:String,value:Value,rows:Vec<Value>,sources:Vec<Value>,
 folder:Value,error:Value,failure:Option<Value>,codex:Value,bin:Value,temp:Value,items:Vec<Value>,external:Value,
 copy_pid:i64,copy_verify:bool,copy_value:Value,copy_error:Value,verify_home:String,
 accounts:Vec<Value>,snapshot:Vec<Value>,cursor:Option<usize>,list_call:i64,iterator_throw:Option<(Value,Option<i64>)>,bound:bool,
 slots:Vec<(Value,Value)>,window:Option<usize>,turns:Vec<Value>,created:Value
}
enum AbortHook { Window(usize), Copy(String) }
struct Pending{kind:String,normal:Result<Value,Value>,abort:Value}
#[derive(Default)]
struct Opening {held:HashSet<String>,order:Vec<String>}
pub(super) struct Scenario{
 leaf:Leaf,steps:Vec<Oj>,id:Value,instances:Vec<String>,requests:Vec<Request>,trace:Vec<Value>,pids:Vec<(usize,i64)>,
 sessions:Vec<Value>,registry:HashMap<String,Opening>,abort_hooks:Vec<(String,AbortHook)>,target:Option<i64>,pub(super) ready:VecDeque<(usize,Value)>,pending:HashMap<i64,Pending>,creating:HashMap<i64,(Value,Value,Value,i64)>,pub(super) errors:Vec<String>
}
impl Scenario{
 pub(super) fn len(&self)->usize{self.steps.len()}
 pub(super) fn finish(&mut self,id:usize,rc:i64)->Checked<()>{
     let q=&self.requests[id];
     let expected=if q.failure.is_some(){-1}else if q.op=="open"{i64::from(prop(&q.value,"existing")==true)}else{q.rows.len() as i64};
     if rc!=expected{return Err(format!("{} returned {rc}, output requires {expected}",q.id))}
     self.serve(id,"done",&Value::Null)?;self.flush();Ok(())
 }

 pub(super) fn new(line:&str)->Checked<Self>{
 let root=(OjP{b:line.as_bytes(),at:0}).val()?;
 let empty=Oj::Obj(vec![]);let world=oj_get(&root,"world").unwrap_or(&empty);
 // Keep Leaf's ordered input, including raw object member order.
 let raw:HashMap<String,Box<serde_json::value::RawValue>>=serde_json::from_str(line).map_err(|e|e.to_string())?;
 let mut leaf=Leaf::new(&oj_value(world),raw.get("world").map_or("{}",|w|w.get()))?;
 let sessions=match oj_get(world,"sessions"){Some(Oj::Arr(a))=>a.iter().map(encoded).collect::<Checked<_>>()?,_=>vec![]};
 let steps=match oj_get(&root,"script"){Some(Oj::Arr(a))=>a.clone(),_=>vec![]};
 for step in &steps{
 let v=oj_value(step);if v["ev"]=="settle"{
 if let Some(k)=["ok","reject"].into_iter().find(|k|v.get(*k).is_some()){
 let label=v["label"].as_str().ok_or("settle without label")?;
 leaf.ovr.insert(label.into(),Oj::Obj(vec![(k.into(),oj_get(step,k).unwrap().clone())]));
 }}}
 let instances=oj_get(&root,"instances").map(oj_value).and_then(|v|v.as_array().cloned()).unwrap_or_else(||vec![json!("A")]).iter().map(textv).collect();
 Ok(Self{leaf,steps,id:oj_get(&root,"id").map(oj_value).unwrap_or_default(),instances,requests:vec![],trace:vec![],pids:vec![],sessions,registry:HashMap::new(),abort_hooks:vec![],target:None,ready:VecDeque::new(),pending:HashMap::new(),creating:HashMap::new(),errors:vec![]})
 }
 fn event(&mut self,who:i64,c:&str,a:Value,o:Option<Value>){
 let q=who.checked_sub(1).and_then(|k|self.requests.get(k as usize));
 let mut v=json!({"c":c,"i":q.map(|r|&r.instance),"r":q.map(|r|&r.id),"a":a});
 if let Some(o)=o{v["o"]=o}self.trace.push(v);
 }
 pub(super) fn flush(&mut self){
 let cur=self.leaf.cur;
 for line in self.leaf.take_trace(){self.event(cur,"prim",parse(&line),None)}
 for e in self.leaf.take_events(){
 if e.pid!=0{self.pids.push((self.trace.len(),e.pid))}
 self.event(if e.who==0{cur}else{e.who},&e.c,parse(&e.a),e.o.as_deref().map(parse))
 }}
 pub(super) fn step(&mut self,n:usize)->Checked<Value>{
 let raw=&self.steps[n];let v=oj_value(raw);
 self.leaf.cur=-1;
 match v["ev"].as_str(){
 Some("start")=>{
 let instance=v["i"].as_str().unwrap_or("A");let inst=self.instances.iter().position(|i|i==instance).ok_or("unknown instance")?;
 let id=v["req"].as_str().ok_or("missing req")?;let op=v["op"].as_str().ok_or("missing op")?;
 let cur=self.requests.len() as i64+1;self.leaf.cur=cur;
 self.leaf.set_req(cur,id,instance,inst as i64+1,v.get("fromAppAction").cloned(),if op=="open"{v["cancel"].as_str().map(str::to_owned)}else{None});
 self.leaf.opens.insert(cur,OpenSt{win:None,engine:String::new(),source:vec![],codex:None,opencode:None,ghome:None,copied:None});
 self.requests.push(Request{id:id.into(),op:op.into(),instance:instance.into(),terminal:"pending".into(),..Default::default()});
 let mut a=json!({"op":op});let input=oj_get(raw,"input").map(encoded).transpose()?.unwrap_or_default();if v.get("input").is_some(){a["input"]=input.clone()}
 self.event(cur,"request.start",a,None);let target=prop(&input,"targetAccount");
 return Ok(json!({"op":op,"instance":instance,"source":textv(&prop(&input,"source")),"thread":textv(&prop(&input,"thread")),"folder":textv(&prop(&input,"folder")),"same":prop(&input,"mode")=="same","target":(!absent(&target)).then(||textv(&target))}))
 }
 Some("settle")=>{let rs=self.leaf.settle_label(v["label"].as_str().ok_or("missing label")?)?;self.wake(rs)?}
 Some("handle")=>self.leaf.handle_new(v["name"].as_str().ok_or("missing handle")?),
 Some("cancel")=>self.cancel(v["handle"].as_str().ok_or("missing handle")?,v["reason"]["ref"].as_str())?,
 Some("advance")=>{let ms=v["ms"].as_i64().ok_or("missing ms")?;self.target=Some(self.leaf.now+ms);self.event(-1,"advance",json!({"ms":ms}),None)}
 Some("mutate")=>{
 let session=oj_get(raw,"session").map(encoded).transpose()?.unwrap_or_default();
 match v["op"].as_str(){Some("add")=>self.sessions.push(session),Some("remove")=>self.sessions.retain(|s|prop(s,"id")!=v["id"]),Some("replace")=>{for s in &mut self.sessions{if prop(s,"id")==v["id"]{*s=session.clone()}}},_=>return Err("bad mutate".into())}
 self.event(-1,"mutate",json!({"op":v["op"],"id":v["id"]}),None)
 }
 Some("quiesce")=>{},_=>return Err("unknown script operation".into())}
 self.flush();Ok(Value::Null)
 }
 pub(super) fn tick(&mut self)->Checked<Value>{if let Some(target)=self.target{
 if let Some(rs)=self.leaf.fire_next(target)?{self.wake(rs)?;return Ok(json!(true))}
 self.leaf.now=target;self.target=None;}Ok(json!(false))}
 pub(super) fn observation(&mut self)->Value{
 self.flush();for &(at,pid) in &self.pids{self.trace[at]["o"]=self.leaf.patches.get(&pid).map(|p|parse(p)).unwrap_or(json!({"pending":true}))}
 let mut obs=parse(&format!("{{{}}}",self.leaf.observation_tail(&self.instances)));
 for i in &self.instances{obs["finalOpening"][i]=json!(self.registry.get(i).map(|s|&s.order).into_iter().flatten().collect::<Vec<_>>())}
 obs["id"]=self.id.clone();obs["trace"]=json!(self.trace);obs["requests"]=self.requests.iter().map(|q|json!({"id":q.id,"terminal":q.terminal,"value":q.value})).collect();
 obs["driver"]=if self.errors.is_empty(){Value::Null}else{json!({"violations":self.errors})};obs
 }
 fn sources(&mut self,id:usize)->Checked<Value>{
 let l=&mut self.leaf;l.h.rows.clear();let args=json!({"dataDir":l.world.get("dataDir").cloned().unwrap_or(json!("/data")),"env":l.world.get("env").cloned().unwrap_or(json!({}))});
 let e=encode_input(&mut l.h.refs,1,&args).map_err(he)?;
 let mut packet=entry_effect::entry_begin(&mk_packet(0,1,0,1,&e));
 loop{
 let p=parse_pkt(&packet).map_err(he)?;read_rows(&mut l.h,&p).map_err(he)?;
 if p.kind==3{let out=decode_done(&mut l.h,&p,1).map_err(he)?;let value=parse(&out.value);if out.terminal=="ok"{self.requests[id].sources=value.as_array().ok_or("source rows")?.clone();return Ok(json!(self.requests[id].sources.len()))}
 self.requests[id].error=value;return Ok(json!(-1))}
 if p.kind!=1{return Err("unexpected source effect packet".into())}
 let comp=l.serve_child(&packet)?;packet=entry_effect::entry_step(&packet,&comp)
 }}
 fn queue(&mut self,path:&str,default:Value)->Checked<Value>{
 match self.leaf.world_entry(path){Some(o)=>encoded(&o),None=>Ok(default)}
 }
 fn ok(&mut self,c:&str,a:Value,v:Value)->Value{self.event(self.leaf.cur,c,a,Some(json!({"ok":v})));v}
 fn thrown(&mut self,c:&str,a:Value,spec:&Value){
 self.event(self.leaf.cur,c,a,Some(json!({"throw":{"ref":prop(spec,"ref")}})))
 }
 fn finish_effect(&mut self,id:usize,kind:&str,res:Result<Value,Value>)->Checked<Value>{
 let q=&mut self.requests[id];let v=match res{
 Err(e)=>{
 if kind=="checkFolder"{q.error=message(&e);return Ok(json!(if matches!(e["class"].as_str(),None|Some("Error"|"TypeError"|"EngineImportError")){1}else{2}))}
 q.error=json!({"ref":e["ref"]});
 if kind=="copy"{self.leaf.patch(q.copy_pid,json!({"throw":q.error}).to_string())}
 if kind=="loadCheck"{q.copy_error=q.error.clone();return Ok(json!(if e["name"]=="AbortError"{-8}else{-4}))}
 return Ok(json!(if kind=="grokHomeFor"{-6}else{code(&e,kind=="read"||kind=="list")}))},Ok(v)=>v};
 Ok(match kind{
 "checkFolder"=>{q.folder=v;json!(0)}
 "copy"=>{q.copy_value=if v==undef(){obj(vec![("path",json!("/grok/home/sessions/copy")),("skipped",json!(0))])}else{v};json!(i64::from(q.copy_verify))}
 "loadCheck"=>json!(0),
 "list"=>{q.items=elems(&v).to_vec();for it in &mut q.items{let t=units(&prop(it,"title"));if t.len()>200{putprop(it,"title",parse(&json_units(&t[..200])))}}json!(q.items.len())}
 "read"=>{q.external=v;json!(elems(&prop(&q.external,"turns")).len())}
 "locateAcp"=>{q.bin=prop(&v,"binary");json!(i64::from(!absent(&q.bin)))}
 "tempRoot"=>{q.temp=v;json!(0)}
 "makeCodexRunDeps"=>{q.codex=v;json!(0)}
 "grokHomeFor"=>{self.leaf.opens.get_mut(&(id as i64+1)).unwrap().ghome=Some((units(&prop(&v,"home")),prop(&v,"binary").to_string(),prop(&v,"env").to_string()));json!(0)}
 _=>return Err(format!("unknown settled effect {kind}"))})
 }
 fn effect(&mut self,id:usize,kind:&str,path:&str,c:&str,args:Value,default:&str)->Checked<Option<Value>>{
 let entry=self.leaf.dep_entry(path,default)?;
 self.script_effect(id,kind,path,c,args,entry)
 }
 fn script_effect(&mut self,id:usize,kind:&str,path:&str,c:&str,args:Value,entry:Oj)->Checked<Option<Value>>{
 if kind=="copy"{
     self.requests[id].copy_verify=oj_get(&entry,"verify").map(oj_value)==Some(json!(true));
 }
 let mut outcome=Leaf::entry_outcome(&entry);if let Some(e)=oj_get(&entry,"sync_throw").or_else(||oj_get(&entry,"throw")){outcome=Err(oj_value(e))}
 let o=match &outcome{Ok(v)=>json!({"ok":encoded(v)?}).to_string(),Err(e)=>json!({"throw":{"ref":e["ref"]}}).to_string()};
 let result=match outcome{Ok(v)=>Ok(encoded(&v)?),Err(e)=>Err(e)};
 let label=Leaf::entry_defer(&entry)?;
 let pid=if label.is_some()||kind=="copy"{self.leaf.emit_p(c,args.to_string())}else{0};
 if kind=="copy"{self.requests[id].copy_pid=pid}
 if let Some(label)=label{
 let lab=self.leaf.new_label(&label);
 let call=if c=="reader"{format!("reader:{}",path.strip_prefix("readers.").unwrap())}else{c.to_string()};
 let mut hold=self.leaf.make_hold(lab.clone(),&call,pid);hold.rej=result.is_err();hold.norm_o=(kind!="copy").then_some(o);
 let abort=oj_get(&entry,"onAbort").map(oj_value).unwrap_or_default();
 let win=self.requests[id].window;
 if !abort.is_null() && (c=="reader"||c=="loadCheck"||c=="copy"){
 if c=="copy"{if let Some(handle)=self.leaf.info()?.cancel{self.abort_hooks.push((handle,AbortHook::Copy(lab.clone())));}}else{hold.win=win;}hold.abort_o=Some(json!({"throw":{"ref":abort["ref"]}}).to_string());hold.abort_pre=Some((vec![],vec![1],vec![]))}
 hold.pre=(vec![],vec![0],vec![]);
 self.pending.insert(id as i64+1,Pending{kind:kind.into(),normal:result,abort});
 self.leaf.register(hold);
 if (c=="copy" && self.leaf.cancel_fact().0!=0 && self.leaf.holds.last().is_some_and(|h|h.abort_pre.is_some())) || win.is_some_and(|w|self.leaf.wins[w].aborted && self.leaf.wins[w].hold.as_deref()==Some(lab.as_str())){
 let h=self.leaf.holds.pop().unwrap();let rs=self.leaf.resolve(h,true,id as i64+1)?;self.wake(rs)?;
 }
 Ok(None)
 }else{if kind!="copy"{self.event(id as i64+1,c,args,Some(parse(&o)));}self.finish_effect(id,kind,result).map(Some)}
 }
 // The handle's own abort is first, followed by its live listeners in
 // registration order. A copy gate listens directly without a timed window.
 fn cancel(&mut self,name:&str,reason:Option<&str>)->Checked<()> {
     self.leaf.handle_new(name);
     let handle=self.leaf.handles.iter_mut().find(|h|h.name==name).unwrap();
     if handle.aborted{return Ok(())}
     handle.aborted=true;
     self.leaf.reasons.insert(name.into(),reason.map(str::to_owned));
     let value=parse(&self.leaf.cancel_value(&format!("$cancel:{name}")).unwrap());
     self.event(-1,"abort",json!({"signal":name,"reason":value}),None);
     let mut ready=vec![];
     for (owner,hook) in &self.abort_hooks {
         if owner!=name{continue}
         match hook {
             AbortHook::Window(w) if self.leaf.wins[*w].lis_active=>{
                 self.leaf.wins[*w].lis_active=false;
                 self.leaf.handles.iter_mut().find(|h|h.name==name).unwrap().active-=1;
                 ready.extend(self.leaf.win_abort(*w,-1)?);
             }
             AbortHook::Copy(label)=>{
                 if let Some(i)=self.leaf.holds.iter().position(|h|&h.label==label){
                     let h=self.leaf.holds.remove(i);ready.extend(self.leaf.resolve(h,true,-1)?)
                 }
             }
             _=>{}
         }
     }
     self.wake(ready)
 }
 fn wake(&mut self,rs:Vec<(i64,Reply)>)->Checked<()>{
 self.flush();for(owner,r) in rs{let id=owner as usize-1;
 if let Some((b,title,entry,pid))=self.creating.remove(&owner){
     let value=self.creation(id,&b,&title,entry,Some(pid))?;
     self.ready.push_back((id,value));continue
 }
 let v=match self.pending.remove(&owner){
 
 Some(p) if p.kind=="rm"=>Value::Null,
 Some(p)=>self.finish_effect(id,&p.kind,if r.1==[1]{Err(p.abort)}else{p.normal})?,
 None=>return Err("woke request without effect".into())};self.ready.push_back((id,v))}Ok(())
 }

 fn close_iter(&mut self,id:usize,matched:bool){
 let q=&mut self.requests[id];let Some(pos)=q.cursor.take() else{return};
 let call=q.list_call;if matched{self.event(id as i64+1,"sessionList.return",json!({"call":call,"consumed":pos}),None)}
 else if let Some((e,Some(n)))=&q.iterator_throw{if *n==pos as i64{let e=e.clone();self.thrown("sessionList.next",json!({"call":call,"index":pos}),&e);return}self.event(id as i64+1,"sessionList.done",json!({"call":call,"consumed":pos}),None)}
 else{self.event(id as i64+1,"sessionList.done",json!({"call":call,"consumed":pos}),None)}
 }
 fn next_iter(&mut self,id:usize,i:usize){
 let q=&mut self.requests[id];if q.cursor!=Some(i){return}
 let call=q.list_call;
 if let Some((e,Some(n)))=&q.iterator_throw{if *n==i as i64{let e=e.clone();q.cursor=None;q.snapshot.truncate(i);self.thrown("sessionList.next",json!({"call":call,"index":i}),&e);return}}
 let sid=prop(&q.snapshot[i],"id");q.cursor=Some(i+1);
 self.event(id as i64+1,"sessionList.next",json!({"call":call,"index":i,"id":sid}),None)
 }
 fn create(&mut self,id:usize,b:&Value,title:&Value)->Checked<Option<Value>>{
 let entry=self.leaf.world_entry("createImported").unwrap_or_else(||Oj::Obj(vec![]));
 let event=encoded(&entry)?;
 if let Some(label)=Leaf::entry_defer(&entry)?{
     let (_,a)=Self::seed_args(b);
     let pid=self.leaf.emit_p("createImported",a.to_string());
     let label=self.leaf.new_label(&label);
     let mut h=self.leaf.make_hold(label,"createImported",pid);
     h.rej=field(&event,"reject").is_some()||matches!(prop(&event,"mode").as_str(),Some("fail-before-fill"|"fail-after-fill"));
     self.leaf.register(h);
     self.creating.insert(id as i64+1,(b.clone(),title.clone(),event,pid));
     return Ok(None)
 }
 self.creation(id,b,title,event,None).map(Some)
 }
 fn seed_args(b:&Value)->(Value,Value){
 let engine=engine_name(&b["engine"]);let mut keys=vec!["engine"];let mut seed=json!({"engine":engine,"model":b["model"],"folder":b["folder"]});
 if b["has_account"]==true{keys.push("account");seed["account"]=b["account"].clone()}keys.extend(["model","folder","fill"]);
 let mut a=seed.clone();a["seedKeys"]=json!(keys);
 (seed,a)
 }
 fn creation(&mut self,id:usize,b:&Value,title:&Value,event:Value,pid:Option<i64>)->Checked<Value>{
 let (seed,a)=Self::seed_args(b);let keys=&a["seedKeys"];let engine=engine_name(&b["engine"]);
 let rejection=field(&event,"reject");
 let mode=if rejection.is_some(){"fail-before-fill"}else{field(&event,"mode").and_then(Value::as_str).unwrap_or("ok")};
 let spec=rejection.cloned().unwrap_or_else(||prop(&event,"throw"));let fail=mode!="ok";
 if mode!="fail-before-fill"{
 self.leaf.created_seq+=1;let new_id=field(&event,"ok").or_else(||field(&event,"id")).cloned().unwrap_or_else(||json!(format!("new-{}",self.leaf.created_seq)));
 let base=field(&event,"session").cloned().or_else(||oj_get(&self.leaf.raw,"newSession").and_then(|s|encoded(s).ok())).unwrap_or_else(||obj(vec![("title",json!("")),("turns",arr(vec![]))]));
 let mut after=base;putprop(&mut after,"id",new_id.clone());let before=after.clone();
 let q=&mut self.requests[id];let mut origin=obj(vec![("engine",engine.clone()),("source",b["source"].clone()),("thread",b["thread"].clone()),("mode",json!(if b["same"]==true{"same"}else{"fork"})),("importedAt",b["imported_at"].clone())]);
 if b["omitted_before"]==true{putprop(&mut origin,"omittedBefore",json!(true))}if b["plan"]!=0{putprop(&mut origin,"lastPlan",prop(&q.external,"lastPlan"))}
 let mut bound=obj(vec![("threadId",b["bound_thread"].clone())]);if b["has_last"]==true{putprop(&mut bound,"lastTurnId",b["last_turn_id"].clone())}if b["fork"]==true{putprop(&mut bound,"fork",json!(true))}
 let mut slots=prop(&after,"engineThreads");if slots.get("obj").is_none(){slots=obj(vec![])}putprop(&mut slots,b["slot"].as_str().unwrap(),bound);
 putprop(&mut after,"title",parse(&json_units(&elems(title).iter().map(|u|u.as_i64().unwrap() as u16).collect::<Vec<_>>())));
 putprop(&mut after,"turns",arr(std::mem::take(&mut q.turns)));putprop(&mut after,"externalThread",origin);putprop(&mut after,"engineThreads",slots);
 self.leaf.created.push(json!({"id":new_id,"seedKeys":keys,"seed":seed,"before":before,"after":after,"outcome":mode}).to_string());
 if !fail{q.created=new_id.clone();self.sessions.push(after);self.create_outcome(id,a,json!({"ok":new_id}),pid);return Ok(json!(0))}
 }
 self.requests[id].error=json!({"ref":prop(&spec,"ref")});self.create_outcome(id,a,json!({"throw":{"ref":prop(&spec,"ref")}}),pid);Ok(json!(-9))
 }
 fn create_outcome(&mut self,id:usize,a:Value,outcome:Value,pid:Option<i64>){
 if let Some(pid)=pid{self.leaf.patch(pid,outcome.to_string())}else{self.event(id as i64+1,"createImported",a,Some(outcome))}
 }
 pub(super) fn serve(&mut self,id:usize,name:&str,a:&Value)->Checked<Option<Value>>{
 let cur=id as i64+1;self.leaf.cur=cur;
 if !matches!(name,"s_flags"|"s_id"|"s_title"|"is_temporary"|"ext_engine"|"ext_thread"|"fork_count"|"fork"|"cli_engine"|"cli_thread"|"slot_count"|"slot_key"|"slot_thread"){self.close_iter(id,false)}
 let i=a[0].as_u64().unwrap_or_default() as usize;
 let k=a[1].as_u64().unwrap_or_default() as usize;
 if matches!(name,"s_flags"|"s_id"){self.next_iter(id,i)}
 let q=&mut self.requests[id];
 let source=q.sources.get(i).unwrap_or(&Value::Null);
 let item=q.items.get(i).unwrap_or(&Value::Null);
 let row=q.snapshot.get(i).unwrap_or(&Value::Null);
 let origin=prop(row,"externalThread");let external=&q.external;
 let turn=field(external,"turns").and_then(|v|elems(v).get(i)).unwrap_or(&Value::Null);
 let v=match name{
 "sources"=>self.sources(id)?,
 "src_id"=>source["source"].clone(),"src_engine"=>json!(ENGINES.iter().position(|x|source["engine"]==*x).ok_or("unknown source engine")?),
 "src_home"=>json!(source["kind"]=="home"),"src_has_acct"=>json!(source.get("account").is_some()&&!absent(&source["account"])),"src_acct"=>json!(textv(&source["account"])),
 "out_source"=>{let mut r=obj(vec![("source",source["source"].clone()),("engine",source["engine"].clone())]);if a[1]==true{putprop(&mut r,"account",source["account"].clone())}
 let label=&source["accountName"];putprop(&mut r,"label",if a[2]==true&&!absent(label){label.clone()}else{json!("")});q.rows.push(r);Value::Null}
 "check_folder"=>{
 let path=textv(&a[0]);
 let table=oj_get(&self.leaf.raw,"checkFolder");
 let queue=table.and_then(|t|oj_get(t,&path).or_else(||oj_get(t,"*")));
 let count=self.leaf.used.entry(format!("checkFolder:{path}")).or_default();
 let entry=queue.and_then(|q|oj_nth(q,*count)).cloned().unwrap_or_else(||Oj::Obj(vec![("ok".into(),Oj::Scalar(a[0].clone()))]));
 *count+=1;
 let entry=self.leaf.ov(entry);
 return self.script_effect(id,"checkFolder","checkFolder","checkFolder",json!([path]),entry)
 }
 "folder"=>json!(textv(&q.folder)),
 "timer_start"=>{let win=self.leaf.win_open()?;q.window=Some(win);if let Some((h,_))=&self.leaf.wins[win].lis{self.abort_hooks.push((h.clone(),AbortHook::Window(win)))}
 // Leaf opens a 20s window. Respect the duration supplied by the product.
 let ms=a[0].as_i64().unwrap();let tid=self.leaf.wins[win].tid;let due=self.leaf.now+ms;
 self.leaf.active_timers.last_mut().unwrap().1=due;self.leaf.events.last_mut().unwrap().a=json!({"id":tid,"delay":ms,"due":due}).to_string();json!(tid)}
 "timer_clear"=>{let win=q.window.take().ok_or("clear without timer")?;if self.leaf.wins[win].tid!=a[0].as_i64().unwrap(){return Err("wrong timer id".into())}self.leaf.win_close(win);Value::Null}
 "cancelled"=>json!(self.leaf.cancel_fact().0!=0||q.window.is_some_and(|w|self.leaf.wins[w].aborted)),
 "codex_deps"=>{let args=json!({"source":source["source"],"dataDir":self.leaf.world.get("dataDir").cloned().unwrap_or(json!("/data"))});return self.effect(id,"makeCodexRunDeps","makeCodexRunDeps","makeCodexRunDeps",args,r#"{"ref":"codexRun"}"#)}
 "locate_opencode"=>return self.effect(id,"locateAcp","locateAcp","locateAcp",json!(["opencode"]),r#"{"binary":"/bin/opencode"}"#),
 "temp_root"=>return self.effect(id,"tempRoot","tempRoot","tempRoot",json!([]),r#""/tmp/lair-root""#),
 "take_oc_binary"=>json!(textv(&q.bin)),"take_temp_root"=>json!(textv(&q.temp)),
 "read_external"|"list_external"=>{
 let read=name=="read_external";let op=if read{"read"}else{"list"};let engine=source["engine"].as_str().unwrap();
 let win=q.window.ok_or("reader without timer")?;let sig=self.leaf.win_sig(win);
 let mut keys=vec!["signal","env"];let mut opts=json!({"signal":format!("sig{sig}"),"aborted":self.leaf.wins[win].aborted,"env":"deps.env"});
 if a[if read{3}else{2}]==true{keys.push("codex");opts["codex"]=q.codex.clone()}
 if a[if read{4}else{3}]==true{keys.push("opencode");opts["opencode"]=obj(vec![("binary",a[5].clone()),("tempRoot",a[6].clone())])}opts["keys"]=json!(keys);
 let mut args=json!({"source":source["source"],"engine":engine,"op":op,"folder":a[1],"options":opts});if read{args["thread"]=a[2].clone()}
 let path=format!("readers.{engine}.{op}");if self.leaf.lookup(&path).is_none(){return Err(format!("unscripted call: reader {engine}.{op}"))}
 return self.effect(id,op,&path,"reader",args,"null")
 }
 "item_thread"=>json!(textv(&prop(item,"thread"))),"item_title"=>json!(textv(&prop(item,"title"))),
 "default_account"=>self.leaf.world.get("defaultAccount").cloned().unwrap_or(json!("default")),
 "grok_accounts"=>{let v=oj_get(&self.leaf.raw,"grokAccounts").map(encoded).transpose()?.unwrap_or_else(||arr(vec![]));
 if let Some(e)=field(&v,"throw"){self.thrown("grokAccounts",json!([]),e);json!(0)}else{q.accounts=elems(&v).to_vec();let n=q.accounts.len();self.ok("grokAccounts",json!([]),v);json!(n)}}
 "grok_account"=>json!(textv(&prop(&q.accounts[i],"id"))),
 "observe"=>{self.leaf.sl_calls+=1;let call=self.leaf.sl_calls;q.list_call=call;q.bound=false;q.snapshot=self.sessions.clone();q.cursor=Some(0);q.iterator_throw=self.leaf.sl_script(call);
 if let Some((sp,None))=&q.iterator_throw{let sp=sp.clone();q.snapshot.clear();q.cursor=None;self.thrown("sessionList",json!({"call":call}),&sp);json!(0)}else{
 let n=q.snapshot.len();self.event(cur,"sessionList",json!({"call":call,"size":n}),None);if n==0{self.close_iter(id,false)}json!(n)}}
 "s_flags"=>{q.bound=true;let cli=prop(&prop(row,"terminal"),"cliSession");json!(i64::from(row.is_null()||prop(row,"temporary")==true)+2*i64::from(!absent(&origin))+4*i64::from(val_truthy(&cli))+8*i64::from(val_truthy(&cli)&&!absent(&prop(row,"engine"))))}
 "s_id"=>{let v=json!(textv(&prop(row,"id")));if q.bound{self.close_iter(id,true)}v}
 "s_title"=>json!(textv(&prop(row,"title"))),
 "is_temporary"=>{let sid=prop(row,"id");let val=self.leaf.world["isTemporary"].get(textv(&sid)).cloned().unwrap_or(json!(false));
 if let Some(e)=val.get("throw"){self.thrown("isTemporary",json!([sid]),e);json!(false)}else{self.ok("isTemporary",json!([sid]),val.clone());json!(val_truthy(&val))}}
 "ext_engine"=>json!(textv(&prop(&origin,"engine"))),"ext_thread"=>json!(textv(&prop(&origin,"thread"))),
 "fork_count"=>json!(elems(&prop(&origin,"forks")).len()),"fork"=>json!(textv(&elems(&prop(&origin,"forks"))[k])),
 "cli_engine"=>prop(row,"engine"),"cli_thread"=>json!(textv(&prop(&prop(row,"terminal"),"cliSession"))),
 "slot_count"=>{q.slots=elems(&prop(row,"engineThreads")["obj"]).iter().filter_map(|p|{let t=prop(&p[1],"threadId");val_truthy(&t).then(||(p[0].clone(),t))}).collect();json!(q.slots.len())}
 "slot_key"=>json!(textv(&q.slots[k].0)),"slot_thread"=>json!(textv(&q.slots[k].1)),
 "out_row"=>{let mut r=obj(vec![("thread",prop(item,"thread")),("title",if a[2]==true{prop(item,"title")}else{a[3].clone()})]);
 for key in ["updatedAt","size","messages","path"]{if let Some(v)=field(item,key){if v.get("undef").is_none(){putprop(&mut r,key,v.clone())}}}
 if a[1].as_i64().unwrap()>=0{putprop(&mut r,"boundSessionId",prop(&q.snapshot[k],"id"))}
 if val_truthy(&prop(item,"maybeOpen")){putprop(&mut r,"maybeOpen",json!(true))}q.rows.push(r);Value::Null}
 "out_account"=>Value::Null,
 "fail_wire_host"=>{q.failure=Some(json!({"wire":{"key":a[0],"message":q.error}}));Value::Null}
 "fail_wire"=>{q.failure=Some(json!({"wire":{"key":a[0],"message":a[1]}}));Value::Null}
 "fail_pass"=>{q.failure=Some(q.error.clone());Value::Null}
 "fail_cancel"=>{q.failure=Some(self.leaf.info()?.cancel.and_then(|h|self.leaf.cancel_value(&format!("$cancel:{h}"))).map(|s|parse(&s)).unwrap_or(json!({"domAbort":1})));Value::Null}
 "from_app_action"=>{let v=self.leaf.info()?.from_app.or_else(||self.leaf.world.get("fromAppAction").cloned()).unwrap_or(json!(false));if let Some(e)=v.get("throw"){self.thrown("fromAppAction",json!([]),e);json!(false)}else{self.ok("fromAppAction",json!([]),v.clone());json!(val_truthy(&v))}}
 "ext_title"=>json!(textv(&prop(external,"title"))),"ext_omitted"=>json!(val_truthy(&prop(external,"omittedBefore"))),
 "ext_plan"=>{let plan=prop(external,"lastPlan");json!(if !val_truthy(&plan){0}else if plan.is_string()||plan.get("u16").is_some(){1}else{2})}
 "ext_plan_text"=>json!(textv(&prop(external,"lastPlan"))),
 "ext_prompt"=>json!(textv(&prop(turn,"prompt"))),"ext_reply"=>json!(textv(&prop(turn,"reply"))),
 "ext_has_created"=>json!(!absent(&prop(turn,"createdAt"))),"ext_created"=>json!(textv(&prop(turn,"createdAt"))),
 "ext_tools_pos"=>json!(prop(turn,"tools").as_f64().unwrap_or_default()>0.0),"ext_clipped"=>json!(val_truthy(&prop(turn,"clipped"))),
 "grok_home_for"=>return self.effect(id,"grokHomeFor","grokHomeFor","grokHomeFor",json!([if a[0]==true{a[1].clone()}else{undef()}]),r#"{"home":"/grok/home","binary":"/grok/bin","env":{"ref":"grokEnv"}}"#),
 "copy_stage"=>{
 let (home,_,_)=self.leaf.opens[&cur].ghome.as_ref().ok_or("copy without target")?;
 let handle=self.leaf.info()?.cancel;
 let args=json!({"source":source["source"],"folder":a[1],"thread":a[2],"targetHome":parse(&json_units(home)),"verify":"function","signal":handle,"aborted":self.leaf.cancel_fact().0!=0});
 let entry=self.leaf.world_entry("copy").ok_or("unscripted copy")?;
 return self.script_effect(id,"copy","copy","copy",args,entry)
 }
 "copy_verify"=>{let home=self.leaf.opens[&cur].ghome.as_ref().unwrap().0.clone();self.event(cur,"copy.verify",json!({"home":parse(&json_units(&home))}),None);
 let q=&mut self.requests[id];q.verify_home=format!("{}/verify",String::from_utf16_lossy(&home));json!(q.verify_home)}
 "load_check"=>{
 if a[2].as_str()!=Some(q.verify_home.as_str()){return Err(format!("loadCheck home {} is not the copy side's {:?}",a[2],q.verify_home))}
 let (home,bin,env)=self.leaf.opens[&cur].ghome.as_ref().unwrap();
 let mut args=json!({"checkKeys":["binary","env"],"binary":parse(bin),"env":parse(env),"home":parse(&json_units(home)),"folder":a[0],"thread":a[1]});
 let win=q.window.ok_or("loadCheck without timer")?;args["signal"]=json!(format!("sig{}",self.leaf.win_sig(win)));args["aborted"]=json!(self.leaf.wins[win].aborted);
 return self.effect(id,"loadCheck","loadCheck","loadCheck",args,r#"{"undef":1}"#)
 }
 "copy_finish"=>{
 let status=a[0].as_i64().unwrap();
 let outcome=match status{
 0=>{self.leaf.opens.get_mut(&cur).unwrap().copied=Some(units(&prop(&q.copy_value,"path")));json!({"ok":q.copy_value})}
 -8=>json!({"throw":q.copy_error}),
 _=>json!({"throw":{"eie":{"code":"grok-load-failed","message":"grok-load-failed","hasCause":true,"cause":q.copy_error}}})
 };
 self.leaf.patch(q.copy_pid,outcome.to_string());json!(status)
 }
 "take_copied"=>json!(String::from_utf16_lossy(self.leaf.opens[&cur].copied.as_deref().unwrap_or_default())),
 "rm"=>{self.leaf.opens.get_mut(&cur).unwrap().copied=Some(units(&a[0]));let (r,h)=self.leaf.grok_rm()?;if let Some(mut h)=h{h.pre=r;self.leaf.register(h);self.pending.insert(cur,Pending{kind:"rm".into(),normal:Ok(Value::Null),abort:Value::Null});return Ok(None)}Value::Null}
 "now_iso"=>{if let Some(e)=self.leaf.world["clock"].get("throw").cloned(){self.thrown("now",json!([]),&e);json!("")}else{self.ok("now",json!([]),json!(iso_from_ms(self.leaf.world["clockStart"].as_i64().unwrap_or(1_700_000_000_000)+self.leaf.now)))}}
 "uuid"=>json!(self.leaf.next_uuid()?.unwrap_or_default()),
 "model_for"=>{let wanted=prop(external,"model");let args=json!({"engine":engine_name(&a[0]),"account":if a[1]==true{a[2].clone()}else{undef()},"wanted":wanted});
 let e=self.queue("modelFor",Value::Null)?;if let Some(sp)=field(&e,"throw"){self.thrown("modelFor",args,sp);json!("")}else{let v=field(&e,"ok").cloned().unwrap_or_else(||if val_truthy(&wanted){wanted}else{json!("default-model")});self.ok("modelFor",args,v.clone());json!(textv(&v))}}
 "push_turn"=>{let b=&a[1];let mut t=obj(vec![("id",b["id"].clone()),("prompt",b["prompt"].clone()),("reply",b["reply"].clone()),("progress",json!("")),("status",json!("completed")),("usage",Value::Null),("createdAt",b["created_at"].clone())]);
 let completed=prop(turn,"completedAt");if completed.get("undef").is_none(){putprop(&mut t,"completedAt",completed)}
 let mut imp=obj(vec![("engine",engine_name(&b["engine"]))]);if b["tools"]==true{putprop(&mut imp,"tools",prop(turn,"tools"))}if b["clipped"]==true{putprop(&mut imp,"clipped",json!(true))}putprop(&mut t,"imported",imp);q.turns.push(t);Value::Null}
 "turn_id"=>prop(&q.turns[i],"id"),
 "create"=>return self.create(id,&a[0],&a[1]),
 "out_existing"=>{q.value=obj(vec![("sessionId",prop(row,"id")),("existing",json!(true))]);Value::Null}
 "out_created"=>{q.value=obj(vec![("sessionId",q.created.clone())]);Value::Null}
 "opening_insert"|"opening_remove"=>{let key=textv(&a[0]);let set=self.registry.entry(q.instance.clone()).or_default();
 let changed=if name=="opening_insert"{set.held.insert(key.clone())}else{set.held.remove(&key)};
 if name=="opening_insert"{self.leaf.op_event("has",&u16s(&key),!changed)?;if changed{self.leaf.op_event("add",&u16s(&key),true)?;set.order.push(key)}json!(changed)}
 else{self.leaf.op_event("delete",&u16s(&key),changed)?;set.order.retain(|k|k!=&key);Value::Null}}
 "done"=>{if let Some(f)=q.failure.take(){q.terminal=if f.get("wire").is_some(){"wire"}else if f.get("eie").is_some(){"eie"}else if f.get("domAbort").is_some()||f.get("native").is_some(){"native"}else{"thrown"}.into();q.value=f}
 else{q.terminal="ok".into();if q.op!="open"{q.value=obj(vec![(if q.op=="sources"{"sources"}else{"items"},arr(std::mem::take(&mut q.rows)))])}}
 let terminal=q.terminal.clone();self.event(cur,"request.done",json!({"terminal":terminal}),None);Value::Null}
 _=>return Err(format!("unknown fact {name}"))
 };Ok(Some(v))
 }
}
const ENGINES:[&str;5]=["claude","codex","grok","opencode","qwen"];
fn engine_name(e:&Value)->Value{json!(ENGINES[e.as_u64().unwrap() as usize])}
}
