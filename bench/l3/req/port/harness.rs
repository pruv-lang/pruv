#![allow(dead_code,unused_variables)]
#[path="@SOL@"] mod sol;
// reqport_host includes @REQ@ so both lanes use identical Rust value types.
use reqport_host::{req::*,*};
use std::{hint::black_box,time::Instant};
struct FakeHost{w:&'static World,timer:u32}
impl FakeHost{fn index(&self,s:&Source)->usize{self.w.sources.as_ref().unwrap().iter().position(|x|x==s).unwrap()}}
impl Host for FakeHost{fn import_sources(&mut self) -> Result<Vec<Source>, String> {log(||"import_sources".into());self.w.sources.clone()}
fn session_list(&mut self) -> &[Session] {log(||"session_list".into());&self.w.sessions}
fn is_temporary(&mut self, id: &str) -> bool {log(||format!("is_temporary {id:?}"));self.w.temp.contains(id)}
fn check_folder(&mut self, path: &str) -> Result<String, Option<String>> {log(||format!("check_folder {path:?}"));self.w.folder.clone()}
fn grok_accounts(&mut self) -> Vec<String> {log(||"grok_accounts".into());self.w.grok.clone()}
fn default_account(&self) -> &str {log(||"default_account".into());&self.w.default}
fn from_app_action(&mut self) -> bool {unreachable!()}
fn model_for(&mut self, engine: Engine, account: Option<&str>, wanted: Option<&str>) -> String {unreachable!()}
fn create_imported(&mut self, seed: Seed) -> Result<String, String> {unreachable!()}
fn now_iso(&mut self) -> String {unreachable!()}
fn uuid(&mut self) -> String {unreachable!()}
fn rm(&mut self, path: &str) {unreachable!()}
fn timer_start(&mut self, ms: u32) -> u32 {log(||format!("timer_start {ms}"));self.timer+=1;self.timer}
fn timer_clear(&mut self, t: u32) {log(||format!("timer_clear {t}"))}
fn cancelled(&self) -> Option<String> {unreachable!()}
fn codex_run_deps(&mut self, src: &Source) -> Result<(), ImportError> {let i=self.index(src);log(||format!("codex_run_deps {i}"));self.w.deps[i].clone()}
fn locate_opencode(&mut self) -> Result<Option<String>, ImportError> {unreachable!()}
fn temp_root(&mut self) -> Result<String, ImportError> {unreachable!()}
fn list_external(&mut self, src: &Source, folder: &str, opts: &ReadOptions) -> Result<Vec<ListItem>, ImportError> {let i=self.index(src);log(||format!("list_external {i} {folder:?} {} {}",opts.codex,opts.opencode.is_some()));self.w.items.clone()}
fn read_external(&mut self, src: &Source, folder: &str, thread: &str, opts: &ReadOptions) -> Result<External, ImportError> {unreachable!()}
fn grok_home_for(&mut self, account: Option<&str>) -> Result<GrokTarget, Option<String>> {unreachable!()}
fn copy_grok_session(
        &mut self,
        src: &Source,
        folder: &str,
        thread: &str,
        home: &str,
        verify: &mut dyn FnMut(&mut Self, &str) -> Result<(), ImportError>,
    ) -> Result<String, ImportError>
    where
        Self: Sized {unreachable!()}
fn grok_load_check(&mut self, target: &GrokTarget, home: &str, folder: &str, thread: &str) -> Result<(), ImportError> {unreachable!()}}
#[derive(Clone,Copy,Debug)]
enum Handler{Sources,List,Account}
use Handler::*;
fn hand(h:Handler,w:&'static World,id:&str,target:Option<&str>)->Result<Value,Fail>{
let mut f=FakeHost{w,timer:0};let r=Requests::default();
match h{Sources=>r.sources(&mut f).map(Value::Sources),List=>r.list(&mut f,id,"/input").map(Value::List),
Account=>{let sources=f.import_sources().map_err(Fail::Passthrough)?;
let src=source_of(&sources,id).ok_or_else(||Fail::Wire(WireError{key:"wireWork.engineImport.sourceUnknown",message:"고를 수 없는 출처야.".into()}))?;
folder_of(&mut f,"/input")?;account_of(&mut f,src,target).map(Value::Account)}}}
fn pruv(h:Handler,id:&str,target:Option<&str>)->Result<Value,Fail>{
let rc=match h{Sources=>sol::rq_sources_req(),List=>sol::rq_list_req(id,"/input"),Account=>sol::rq_account_req(id,"/input",target.is_some(),target.unwrap_or(""))};
let o=output();if let Some(e)=o.fail{assert_eq!(rc,-1);return Err(e)}
Ok(match h{Sources=>{assert_eq!(rc,o.sources.len() as i64);Value::Sources(o.sources)},List=>{assert_eq!(rc,o.rows.len() as i64);Value::List(o.rows)},Account=>{assert_eq!(rc,0);Value::Account(o.account.unwrap())}})}
fn source(i:usize,engine:Engine)->Source{Source{source:format!("src{i}"),engine,account:None,kind:SourceKind::Home,account_name:None}}
fn base()->World{World{sources:Ok(vec![source(0,Engine::Claude)]),folder:Ok("/real".into()),deps:vec![Ok(())],items:Ok(vec![]),sessions:vec![],temp:Default::default(),default:"default".into(),grok:vec!["known".into()]}}
fn item(i:usize)->ListItem{ListItem{thread:format!("t{i}"),title:format!("item{i}"),updated_at:match i%3{0=>Field::Missing,1=>Field::Val(Stamp::Text("date".into())),_=>Field::Val(Stamp::Num(0.0))},size:Field::Null,messages:Field::Val(i as f64),path:Field::Val(String::new()),maybe_open:i%2==0}}
fn session(i:usize,e:&str)->Session{Session{id:format!("s{i}"),title:format!("title{i}"),temporary:false,external:Some(ExternalBound{engine:e.into(),thread:format!("ext{i}"),forks:(0..3).map(|k|format!("fork{i}-{k}")).collect()}),terminal_cli:Some((Some(e.into()),format!("cli{i}"))),engine_threads:(0..3).map(|k|(format!("{e}:{k}"),format!("slot{i}-{k}"))).collect()}}
struct Rng(u64);
impl Rng{fn n(&mut self,n:usize)->usize{self.0^=self.0<<13;self.0^=self.0>>7;self.0^=self.0<<17;self.0 as usize%n}}
fn error(n:usize)->ImportError{use ImportError::*;match n{0=>NotFound,1=>CodexUnsupported,2=>GrokExists,3=>GrokLoadFailed,4=>Timeout,5=>EngineMissing(None),6=>ReadFailed,7=>Abort,_=>Other("external error".into())}}
fn random(r:&mut Rng)->World{
let mut w=base();let engines=[Engine::Claude,Engine::Codex,Engine::Grok,Engine::Opencode,Engine::Qwen];
let sources:Vec<_>=(0..r.n(5)).map(|i|{let mut s=source(i,engines[r.n(5)]);s.kind=if r.n(2)==0{SourceKind::Home}else{SourceKind::Account};s.account=[None,Some(""),Some("acct")][r.n(3)].map(String::from);s.account_name=[None,Some("label")][r.n(2)].map(String::from);s}).collect();
w.deps=sources.iter().map(|_|if r.n(5)==0{Err(error(r.n(9)))}else{Ok(())}).collect();
let e=sources.first().map_or("claude",|s|s.engine.name());
for i in 0..r.n(9){let mut s=session(i,if r.n(4)==0{"qwen"}else{e});s.id=["","A","B","C"][r.n(4)].into();if r.n(3)==0{s.title.clear()}
s.temporary=r.n(7)==0;if r.n(8)==0{w.temp.insert(s.id.clone());}
let target=format!("t{}",r.n(6));match r.n(5){0=>s.external.as_mut().unwrap().thread=target,1=>s.external.as_mut().unwrap().forks[1]=target,2=>s.terminal_cli.as_mut().unwrap().1=target,3=>s.engine_threads[2].1=target,_=>{}}
if r.n(4)==0{s.external=None}if r.n(4)==0{s.terminal_cli=None}else if r.n(3)==0{s.terminal_cli.as_mut().unwrap().0=None}w.sessions.push(s)}
w.sources=if r.n(12)==0{Err("source error".into())}else{Ok(sources)};
w.folder=match r.n(12){0=>Err(None),1=>Err(Some("folder error".into())),_=>w.folder};
w.items=if r.n(5)==0{Err(error(r.n(9)))}else{Ok((0..r.n(7)).map(item).collect())};w}
fn gates(){const SEED:u64=0xabcde53;let mut r=Rng(SEED);
for n in 0..2500{let w=Box::leak(Box::new(random(&mut r)));let id=if r.n(8)==0{"missing"}else if r.n(5)==0{"src1"}else{"src0"};
let target=[None,Some(""),Some("default"),Some("unknown"),Some("known")][r.n(5)];
for h in [Sources,List,Account]{install(w);let a=hand(h,w,id,target);let ta=take_trace();let b=pruv(h,id,target);let tb=take_trace();
if a!=b||ta!=tb{panic!("seed={SEED} world={n} {h:?} source={id} target={target:?}\nhand={a:?} {ta:?}\npruv={b:?} {tb:?}")}}}
for h in ["sources","list","account"]{println!("{h}: 2500 worlds ok")}
text_gates()}
// group 2: title_of / basename / thread_slot on random text (spaces of every ECMAScript kind, multi-byte, pairs).
fn text(r:&mut Rng)->String{const P:[&str;22]=["a","b"," ","  ","\t","\n","\r\n","\u{a0}","\u{1680}","\u{2000}","\u{200a}","\u{2028}","\u{2029}","\u{202f}","\u{205f}","\u{3000}","\u{feff}","\u{200b}","é","한","😀","/"];
let n=match r.n(4){0=>r.n(4),1=>r.n(40),2=>70+r.n(20),_=>r.n(200)};(0..n).map(|_|P[r.n(22)]).collect()}
fn text_gates(){const SEED:u64=0x7e57;let mut r=Rng(SEED);let engines=[Engine::Claude,Engine::Codex,Engine::Grok,Engine::Opencode,Engine::Qwen];
for n in 0..20000{let title=if r.n(3)==0{String::new()}else{text(&mut r)};let has_turn=r.n(3)!=0;let prompt=text(&mut r);
let folder=match r.n(4){0=>String::new(),1=>"/".repeat(r.n(3)),_=>text(&mut r)};
let ext=External{title:title.clone(),model:None,turns:if has_turn{vec![ExternalTurn{prompt:prompt.clone(),reply:String::new(),created_at:None,completed_at:Field::Missing,tools:0.0,clipped:false}]}else{vec![]},omitted_before:false,last_plan:None};
let a:Vec<i64>=title_of(&ext,&folder).into_iter().map(|u|u as i64).collect();let b=sol::rq_title_req(&title,has_turn,&prompt,&folder);
if a!=b{panic!("seed={SEED} case={n} title_of title={title:?} has_turn={has_turn} prompt={prompt:?} folder={folder:?}\nhand={a:?}\npruv={b:?}")}
let (a,b)=(basename(&folder).to_string(),sol::rq_basename_req(&folder));if a!=b{panic!("seed={SEED} case={n} basename {folder:?}: hand={a:?} pruv={b:?}")}
let e=r.n(5);let acct=[None,Some(""),Some("acct"),Some(prompt.as_str())][r.n(4)];
let (a,b)=(thread_slot(engines[e],acct),sol::rq_slot_req(e as i64,acct.unwrap_or("")));if a!=b{panic!("seed={SEED} case={n} thread_slot {e} {acct:?}: hand={a:?} pruv={b:?}")}}
println!("title_of / basename / thread_slot: 20000 cases ok")}
fn median(v:&mut [u128])->u128{v.sort_unstable();let n=v.len();(v[(n-1)/2]+v[n/2])/2}
fn cell(h:Handler,w:World,name:String,s:usize,rounds:usize)->String{
let w=Box::leak(Box::new(w));install(w);let target=w.grok.last().map(String::as_str);
let mut a=vec![];let mut b=vec![];
for _ in 0..rounds{let t=Instant::now();drop(black_box(hand(h,w,"src0",target).unwrap()));a.push(t.elapsed().as_nanos());
let t=Instant::now();drop(black_box(pruv(h,"src0",target).unwrap()));b.push(t.elapsed().as_nanos())}
let hand=median(&mut a);let pruv=median(&mut b);let size=if s<=1000||hand.min(pruv)<1000000{"S"}else if s==5000{"M"}else{"L"};
let kind=if matches!(h,List){"proportional"}else{"fixed"};
let line=format!(r#"{{"name":"{name}","axis":"time","size":"{size}","kind":"{kind}","pruv":{pruv},"hand":{hand},"unit":"ns","runs":{rounds}}}"#);println!("{line}");line}
fn perf(rounds:usize,out:&str){set_trace(false);let mut cells=vec![];
for s in [1000,5000,20000]{for m in [1,10,50]{for p in ["none","first","last"]{
let mut w=base();w.sessions=(0..s).map(|i|session(i,"claude")).collect();
if p!="none"{let base=if p=="first"{0}else{s-m};for j in 0..m{w.sessions[base+j].engine_threads[2].1=format!("t{j}")}}
w.items=Ok((0..m).map(item).collect());cells.push(cell(List,w,format!("list/{s}/{m}/{p}"),s,rounds));}}}
let mut w=base();w.sources=Ok((0..1000).map(|i|source(i,Engine::Claude)).collect());cells.push(cell(Sources,w,"sources/1000".into(),1000,rounds));
let mut w=base();w.sources=Ok(vec![source(0,Engine::Grok)]);w.grok=(0..1000).map(|i|format!("account{i}")).collect();cells.push(cell(Account,w,"account/1000".into(),1000,rounds));
std::fs::write(out,format!("{{\"source\":\"bench/l3/req/port\",\"cells\":[{}]}}\n",cells.join(",\n"))).unwrap()}
fn main(){let a:Vec<_>=std::env::args().collect();match a[1].as_str(){"gates"=>gates(),"perf"=>perf(a[2].parse().unwrap(),&a[3]),_=>panic!("unknown mode")}}
