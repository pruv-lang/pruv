#[path="../hand/req.rs"] pub mod req;
use req::*;
use std::cell::{Cell,RefCell};
use std::collections::HashSet;

#[derive(Clone,Debug)]
pub struct World {
pub sources:Result<Vec<Source>,String>, pub folder:Result<String,Option<String>>,
pub deps:Vec<Result<(),ImportError>>, pub items:Result<Vec<ListItem>,ImportError>,
pub sessions:Vec<Session>, pub temp:HashSet<String>, pub default:String,pub grok:Vec<String>,
// open (REQ-PORT-2). `raced`: the session list every observation sees after read_external (None = unchanged).
// `cancel_at`: cancelled() answers Some(reason) from its n-th call on (1-based). `copy_verify`: the copy side calls
// verify with home + "/verify". `uuid_empty`: uuid() answers "".
pub from_app:bool, pub cancel_at:Option<u32>, pub locate:Result<Option<String>,ImportError>,
pub temp_root:Result<String,ImportError>, pub external:Result<External,ImportError>, pub raced:Option<Vec<Session>>,
pub grok_home:Result<GrokTarget,Option<String>>, pub copy:Result<String,ImportError>, pub copy_verify:bool,
pub load_check:Result<(),ImportError>, pub create:Result<String,String>, pub uuid_empty:bool,
}
#[derive(Debug,PartialEq)]
pub enum Value { Sources(Vec<PublicSource>), List(Vec<ListRow>), Account(Option<String>), Open(OpenResult) }
#[derive(Default)]
pub struct Output {pub sources:Vec<PublicSource>,pub rows:Vec<ListRow>,pub account:Option<Option<String>>,pub fail:Option<Fail>,pub open:Option<OpenResult>}
thread_local!{
static WORLD:Cell<Option<&'static World>>=const{Cell::new(None)};
static TRACE:RefCell<Vec<String>>=const{RefCell::new(Vec::new())};
static ENABLED:Cell<bool>=const{Cell::new(true)};
static OUT:RefCell<Output>=RefCell::default();
static MESSAGE:RefCell<String>=const{RefCell::new(String::new())};
static TIMER:Cell<u32>=const{Cell::new(0)};
static CANCELS:Cell<u32>=const{Cell::new(0)};
static READ:Cell<bool>=const{Cell::new(false)};
static UUIDS:Cell<u32>=const{Cell::new(0)};
static REASON:RefCell<String>=const{RefCell::new(String::new())};
static BIN:RefCell<String>=const{RefCell::new(String::new())};
static TEMP:RefCell<String>=const{RefCell::new(String::new())};
static TARGET:RefCell<Option<GrokTarget>>=const{RefCell::new(None)};
static COPIED:RefCell<String>=const{RefCell::new(String::new())};
static TURNS:RefCell<Vec<Turn>>=const{RefCell::new(Vec::new())};
static CREATED:RefCell<String>=const{RefCell::new(String::new())};
}
pub fn install(w:&'static World){WORLD.set(Some(w)); TIMER.set(0); CANCELS.set(0); READ.set(false); UUIDS.set(0);}
// World state shared by both lanes (the harness FakeHost calls these too).
pub fn cancel_now()->Option<String>{CANCELS.set(CANCELS.get()+1);w().cancel_at.filter(|k|CANCELS.get()>=*k).map(|_|"cancel reason".to_string())}
pub fn sessions_now()->&'static [Session]{match (&w().raced,READ.get()){(Some(r),true)=>r,_=>&w().sessions}}
pub fn mark_read(){READ.set(true)}
pub fn next_uuid()->String{UUIDS.set(UUIDS.get()+1);if w().uuid_empty{String::new()}else{format!("uuid{}",UUIDS.get())}}
pub const NOW:&str="2026-01-01T00:00:00.000Z";
pub fn model_of(engine:Engine,account:Option<&str>,wanted:Option<&str>)->String{log(||format!("model_for {} {account:?} {wanted:?}",engine as i64));format!("model-{}",wanted.unwrap_or("default"))}
pub fn create_of(seed:Seed)->Result<String,String>{log(||format!("create_imported {seed:?}"));w().create.clone()}
pub fn ext_now()->&'static External{w().external.as_ref().unwrap()}
pub fn engine_of(e:i64)->Engine{[Engine::Claude,Engine::Codex,Engine::Grok,Engine::Opencode,Engine::Qwen][e as usize]}
fn w()->&'static World{WORLD.get().unwrap()}
pub fn set_trace(on:bool){ENABLED.set(on)}
pub fn log(f:impl FnOnce()->String){if ENABLED.get(){TRACE.with_borrow_mut(|t|t.push(f()))}}
pub fn take_trace()->Vec<String>{TRACE.take()}
pub fn output()->Output{OUT.take()}
fn src(i:i64)->&'static Source{&w().sources.as_ref().unwrap()[i as usize]}
fn sess(i:i64)->&'static Session{&sessions_now()[i as usize]}
fn item(i:i64)->&'static ListItem{&w().items.as_ref().unwrap()[i as usize]}
fn ext(i:i64)->&'static ExternalBound{sess(i).external.as_ref().unwrap()}
fn status(e:&ImportError)->i64{match e{
ImportError::NotFound=>-1, ImportError::CodexUnsupported=>-2,ImportError::GrokExists=>-3,
ImportError::GrokLoadFailed=>-4,ImportError::Timeout=>-5,ImportError::EngineMissing(_)=>-6,
ImportError::ReadFailed=>-7,ImportError::Abort=>-8,ImportError::Other(s)=>{MESSAGE.replace(s.clone());-9}
}}
pub fn rq_sources()->i64{log(||"import_sources".into());match &w().sources{Ok(v)=>v.len() as i64,Err(s)=>{MESSAGE.replace(s.clone());-1}}}
pub fn rq_check_folder(path:&str)->i64{log(||format!("check_folder {path:?}"));match &w().folder{Ok(_)=>0,Err(Some(s))=>{MESSAGE.replace(s.clone());1},Err(None)=>2}}
pub fn rq_timer_start(ms:i64)->i64{log(||format!("timer_start {ms}"));TIMER.set(TIMER.get()+1);TIMER.get() as i64}
pub fn rq_timer_clear(t:i64){log(||format!("timer_clear {t}"))}
pub fn rq_codex_deps(i:i64)->i64{log(||format!("codex_run_deps {i}"));w().deps[i as usize].as_ref().err().map_or(0,status)}
pub fn rq_list_external(i:i64,f:&str,c:bool,oc:bool)->i64{log(||format!("list_external {i} {f:?} {c} {oc}"));match &w().items{Ok(v)=>v.len() as i64,Err(e)=>status(e)}}
pub fn rq_cancelled()->bool{log(||"cancelled".into());match cancel_now(){Some(r)=>{REASON.replace(r);true},None=>false}}
pub fn rq_locate_opencode()->i64{log(||"locate_opencode".into());match &w().locate{Ok(None)=>0,Ok(Some(b))=>{BIN.replace(b.clone());1},Err(e)=>status(e)}}
pub fn rq_take_oc_binary()->String{BIN.take()}
pub fn rq_temp_root()->i64{log(||"temp_root".into());match &w().temp_root{Ok(t)=>{TEMP.replace(t.clone());0},Err(e)=>status(e)}}
pub fn rq_take_temp_root()->String{TEMP.take()}
pub fn rq_default_account()->&'static str{log(||"default_account".into());&w().default}
pub fn rq_grok_accounts()->i64{log(||"grok_accounts".into());w().grok.len() as i64}
pub fn rq_observe()->i64{log(||"session_list".into());sessions_now().len() as i64}
pub fn rq_s_flags(i:i64)->i64{let s=sess(i);s.temporary as i64+2*i64::from(s.external.is_some())+4*i64::from(s.terminal_cli.is_some())+8*i64::from(matches!(&s.terminal_cli,Some((Some(_),_))))}
pub fn rq_is_temporary(i:i64)->bool{let id=&sess(i).id;log(||format!("is_temporary {id:?}"));w().temp.contains(id)}
pub fn rq_out_source(i:i64,acct:bool,label:bool){let s=src(i); OUT.with_borrow_mut(|o|o.sources.push(PublicSource{source:s.source.clone(),engine:s.engine,account:acct.then(||rq_src_acct(i).into()),label:if label{s.account_name.clone().unwrap_or_default()}else{String::new()}}))}
pub fn rq_out_row(j:i64,i:i64,item_title:bool,title:&str){let x=item(j);OUT.with_borrow_mut(|o|o.rows.push(ListRow{thread:x.thread.clone(),title:if item_title{x.title.clone()}else{title.into()},updated_at:x.updated_at.clone(),size:x.size.clone(),messages:x.messages.clone(),path:x.path.clone(),maybe_open:x.maybe_open,bound_session_id:(i>=0).then(||sess(i).id.clone())}))}
pub fn rq_out_account(kind:i64,i:i64,target:&str){OUT.with_borrow_mut(|o|o.account=Some(match kind{0=>None,1=>src(i).account.clone(),2=>Some(target.into()),_=>unreachable!()}))}
pub fn rq_fail_pass(){OUT.with_borrow_mut(|o|o.fail=Some(Fail::Passthrough(MESSAGE.take())))}
pub fn rq_fail_wire_host(key:&str){rq_fail_wire(key,&MESSAGE.take())}
pub fn rq_fail_wire(key:&str,msg:&str){
thread_local!{static KEYS:RefCell<HashSet<&'static str>>=RefCell::default();}
let key=KEYS.with_borrow_mut(|keys|{if let Some(k)=keys.get(key){*k}else{let k:&'static str=Box::leak(key.to_owned().into_boxed_str());keys.insert(k);k}});
OUT.with_borrow_mut(|o|o.fail=Some(Fail::Wire(WireError{key,message:msg.into()})))}
pub fn rq_src_id(i:i64)->&'static str{&src(i).source}
pub fn rq_src_engine(i:i64)->i64{src(i).engine as i64}
pub fn rq_src_home(i:i64)->bool{src(i).kind==SourceKind::Home}
pub fn rq_src_has_acct(i:i64)->bool{src(i).account.is_some()}
pub fn rq_src_acct(i:i64)->&'static str{src(i).account.as_deref().unwrap_or("")}
pub fn rq_folder()->&'static str{w().folder.as_deref().unwrap()}
pub fn rq_item_thread(i:i64)->&'static str{&item(i).thread}
pub fn rq_item_title(i:i64)->&'static str{&item(i).title}
pub fn rq_grok_account(i:i64)->&'static str{&w().grok[i as usize]}
pub fn rq_s_id(i:i64)->&'static str{&sess(i).id}
pub fn rq_s_title(i:i64)->&'static str{&sess(i).title}
pub fn rq_ext_engine(i:i64)->&'static str{&ext(i).engine}
pub fn rq_ext_thread(i:i64)->&'static str{&ext(i).thread}
pub fn rq_fork_count(i:i64)->i64{ext(i).forks.len() as i64}
pub fn rq_fork(i:i64,k:i64)->&'static str{&ext(i).forks[k as usize]}
pub fn rq_cli_engine(i:i64)->&'static str{sess(i).terminal_cli.as_ref().unwrap().0.as_deref().unwrap_or("codex")}
pub fn rq_cli_thread(i:i64)->&'static str{&sess(i).terminal_cli.as_ref().unwrap().1}
pub fn rq_slot_count(i:i64)->i64{sess(i).engine_threads.len() as i64}
pub fn rq_slot_key(i:i64,k:i64)->&'static str{&sess(i).engine_threads[k as usize].0}
pub fn rq_slot_thread(i:i64,k:i64)->&'static str{&sess(i).engine_threads[k as usize].1}
// ---------------------------------------------------------------- open (REQ-PORT-2)
#[derive(Clone,Debug,PartialEq)]
pub struct TurnRec{pub id:String,pub prompt:String,pub reply:String,pub created_at:String,pub engine:i64,pub tools:bool,pub clipped:bool}
#[derive(Clone,Debug,PartialEq)]
pub struct SeedRec{pub engine:i64,pub has_account:bool,pub account:String,pub model:String,pub folder:String,
pub source:String,pub thread:String,pub same:bool,pub imported_at:String,pub omitted_before:bool,pub plan:i64,pub slot:String,
pub bound_thread:String,pub has_last:bool,pub last_turn_id:String,pub fork:bool}
pub fn rq_from_app_action()->bool{log(||"from_app_action".into());w().from_app}
pub fn rq_read_external(i:i64,f:&str,t:&str,c:bool,oc:bool,bin:&str,tmp:&str)->i64{
let opencode=oc.then(||(bin,tmp));log(||format!("read_external {i} {f:?} {t:?} {c} {opencode:?}"));mark_read();
match &w().external{Ok(e)=>e.turns.len() as i64,Err(e)=>status(e)}}
pub fn rq_ext_title()->&'static str{&ext_now().title}
pub fn rq_ext_omitted()->bool{ext_now().omitted_before}
pub fn rq_ext_plan()->i64{match &ext_now().last_plan{None=>0,Some(Plan::Text(_))=>1,Some(Plan::Object(_))=>2}}
pub fn rq_ext_plan_text()->&'static str{match &ext_now().last_plan{Some(Plan::Text(t))=>t,_=>""}}
fn turn(k:i64)->&'static ExternalTurn{&ext_now().turns[k as usize]}
pub fn rq_ext_prompt(k:i64)->&'static str{&turn(k).prompt}
pub fn rq_ext_reply(k:i64)->&'static str{&turn(k).reply}
pub fn rq_ext_has_created(k:i64)->bool{turn(k).created_at.is_some()}
pub fn rq_ext_created(k:i64)->&'static str{turn(k).created_at.as_deref().unwrap_or("")}
pub fn rq_ext_tools_pos(k:i64)->bool{turn(k).tools>0.0}
pub fn rq_ext_clipped(k:i64)->bool{turn(k).clipped}
pub fn rq_grok_home_for(has:bool,acct:&str)->i64{let account=has.then_some(acct);log(||format!("grok_home_for {account:?}"));
match &w().grok_home{Ok(t)=>{TARGET.replace(Some(t.clone()));0},Err(_)=>-6}}
// hand `copy_grok` 610 with the copy side of the world: the copy side calls the Pruv verify callback
// `timed(true, grok_load_check)` (G4) with home + "/verify".
pub fn rq_grok_load_check(home:&str,folder:&str,thread:&str)->i64{let target=TARGET.with_borrow(|t|t.clone().unwrap());
log(||format!("grok_load_check {:?} {home:?} {folder:?} {thread:?}",target.binary));w().load_check.as_ref().err().map_or(0,status)}
pub fn rq_copy_grok(i:i64,folder:&str,thread:&str,verify:&mut dyn FnMut(&str,&str,&str)->i64)->i64{
let home=TARGET.with_borrow(|t|t.as_ref().unwrap().home.clone());
log(||format!("copy_grok_session {i} {folder:?} {thread:?} {home:?}"));
match &w().copy{Err(e)=>status(e),Ok(p)=>{
let v=if w().copy_verify{verify(&format!("{home}/verify"),folder,thread)}else{0};
if v==0{COPIED.replace(p.clone());}v}}}
pub fn rq_take_copied()->String{COPIED.take()}
pub fn rq_rm(path:&str){log(||format!("rm {path:?}"))}
pub fn rq_now_iso()->String{log(||"now_iso".into());NOW.to_string()}
pub fn rq_uuid()->String{log(||"uuid".into());next_uuid()}
pub fn rq_model_for(e:i64,has:bool,acct:&str)->String{model_of(engine_of(e),has.then_some(acct),ext_now().model.as_deref())}
pub fn rq_push_turn(k:i64,t:TurnRec){let x=turn(k);TURNS.with_borrow_mut(|v|v.push(Turn{id:t.id,prompt:t.prompt,reply:t.reply,created_at:t.created_at,
completed_at:x.completed_at.clone(),imported_engine:engine_of(t.engine),imported_tools:t.tools.then_some(x.tools),imported_clipped:t.clipped}))}
pub fn rq_turn_id(k:i64)->&'static str{TURNS.with_borrow(|v|{let s:&str=&v[k as usize].id;unsafe{&*(s as *const str)}})}
pub fn rq_create(s:SeedRec,title:&[i64])->i64{let engine=engine_of(s.engine);let e=ext_now();
let seed=Seed{engine,account:s.has_account.then_some(s.account),model:s.model,folder:s.folder,title:title.iter().map(|&u|u as u16).collect(),
turns:TURNS.take(),origin:ExternalThread{engine,source:s.source,thread:s.thread,mode:if s.same{Mode::Same}else{Mode::Fork},imported_at:s.imported_at,
omitted_before:s.omitted_before,last_plan:if s.plan==0{None}else{e.last_plan.clone()}},slot:s.slot,
bound:EngineThread{thread_id:s.bound_thread,last_turn_id:s.has_last.then_some(s.last_turn_id),fork:s.fork}};
match create_of(seed){Ok(id)=>{CREATED.replace(id);0},Err(m)=>{MESSAGE.replace(m);-9}}}
pub fn rq_out_existing(i:i64){OUT.with_borrow_mut(|o|o.open=Some(OpenResult{session_id:sess(i).id.clone(),existing:true}))}
pub fn rq_out_created(){OUT.with_borrow_mut(|o|o.open=Some(OpenResult{session_id:CREATED.take(),existing:false}))}
// hand `Requests.opening`: the gate registry (untraced: the hand registry is private). `hold` seeds a held key.
thread_local!{static OPENING:RefCell<HashSet<String>>=RefCell::default();}
pub fn opening_reset(hold:Option<&str>){OPENING.with_borrow_mut(|o|{o.clear();if let Some(h)=hold{o.insert(h.to_string());}})}
pub fn opening_len()->usize{OPENING.with_borrow(|o|o.len())}
pub fn rq_opening_insert(key:&str)->bool{OPENING.with_borrow_mut(|o|o.insert(key.to_string()))}
pub fn rq_opening_remove(key:&str){OPENING.with_borrow_mut(|o|{o.remove(key);})}
pub fn rq_fail_cancel(){OUT.with_borrow_mut(|o|o.fail=Some(Fail::Cancel(REASON.take())))}
