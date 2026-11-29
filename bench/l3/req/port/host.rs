#[path="../hand/req.rs"] pub mod req;
use req::*;
use std::cell::{Cell,RefCell};
use std::collections::HashSet;

#[derive(Clone,Debug)]
pub struct World {
pub sources:Result<Vec<Source>,String>, pub folder:Result<String,Option<String>>,
pub deps:Vec<Result<(),ImportError>>, pub items:Result<Vec<ListItem>,ImportError>,
pub sessions:Vec<Session>, pub temp:HashSet<String>, pub default:String,pub grok:Vec<String>,
}
#[derive(Debug,PartialEq)]
pub enum Value { Sources(Vec<PublicSource>), List(Vec<ListRow>), Account(Option<String>) }
#[derive(Default)]
pub struct Output {pub sources:Vec<PublicSource>,pub rows:Vec<ListRow>,pub account:Option<Option<String>>,pub fail:Option<Fail>}
thread_local!{
static WORLD:Cell<Option<&'static World>>=const{Cell::new(None)};
static TRACE:RefCell<Vec<String>>=const{RefCell::new(Vec::new())};
static ENABLED:Cell<bool>=const{Cell::new(true)};
static OUT:RefCell<Output>=RefCell::default();
static MESSAGE:RefCell<String>=const{RefCell::new(String::new())};
static TIMER:Cell<u32>=const{Cell::new(0)};
}
pub fn install(w:&'static World){WORLD.set(Some(w)); TIMER.set(0);}
fn w()->&'static World{WORLD.get().unwrap()}
pub fn set_trace(on:bool){ENABLED.set(on)}
pub fn log(f:impl FnOnce()->String){if ENABLED.get(){TRACE.with_borrow_mut(|t|t.push(f()))}}
pub fn take_trace()->Vec<String>{TRACE.take()}
pub fn output()->Output{OUT.take()}
fn src(i:i64)->&'static Source{&w().sources.as_ref().unwrap()[i as usize]}
fn sess(i:i64)->&'static Session{&w().sessions[i as usize]}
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
pub fn rq_cancelled()->bool{log(||"cancelled".into());false}
pub fn rq_locate_opencode()->i64{log(||"locate_opencode".into());0}
pub fn rq_oc_binary()->&'static str{""}
pub fn rq_temp_root()->i64{log(||"temp_root".into());0}
pub fn rq_default_account()->&'static str{log(||"default_account".into());&w().default}
pub fn rq_grok_accounts()->i64{log(||"grok_accounts".into());w().grok.len() as i64}
pub fn rq_observe()->i64{log(||"session_list".into());w().sessions.len() as i64}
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
