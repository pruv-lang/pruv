#[cfg(hand)]
include!("hand.rs");
#[cfg(generated)]
include!("work/gen.rs");
#[cfg(native)]
include!("work/llvm.rs");
#[cfg(hand)]
use githist::{Kind, RefKind};
use serde_json::{json, Value as V};
#[cfg(not(hand))]
use {pruv_p_t_2_7_githist_4_Kind as Kind, pruv_p_t_2_7_githist_7_RefKind as RefKind};

fn optional(v: &mut V, k: &str, s: &str) {
    if !s.is_empty() {
        v[k] = json!(s)
    }
}
fn put_issue(v: &mut V, n: &Notice) {
    optional(v, "incomplete", &n.text);
    optional(v, "incompleteI18n", &n.key);
}
fn page_value(r: &Header, commits: Vec<V>, more: bool) -> V {
    if !r.error.is_empty() {
        return json!(r.error);
    }
    let mut v = json!({"git":r.git,"newer":r.newer,"commits":commits,"more":more});
    optional(&mut v, "note", &r.note.text);
    optional(&mut v, "noteI18n", &r.note.key);
    optional(&mut v, "start", &r.start);
    optional(&mut v, "head", &r.head);
    put_issue(&mut v, &r.issue);
    if let Some(moved) = r.moved {
        v["refsMoved"] = json!(moved)
    }
    v
}
fn sync_value(r: &Sync) -> V {
    let mut v = json!({"push":{"remote":r.remote,"branch":r.branch,"source":r.source,"exists":!r.oid.is_empty()}});
    optional(&mut v["push"], "oid", &r.oid);
    if !r.upstream.is_empty() {
        v["upstream"] = json!({"ref":r.upstream,"remote":r.upstream_remote,"exists":!r.upstream_oid.is_empty()});
        optional(&mut v["upstream"], "oid", &r.upstream_oid)
    }
    if let Some(a) = r.ahead {
        v["ahead"] = json!(a)
    }
    if let Some(a) = r.behind {
        v["behind"] = json!(a)
    }
    if let Some(a) = r.unpushed {
        v["unpushed"] = json!(a)
    }
    if r.truncated {
        v["truncated"] = json!(true)
    }
    v
}
fn judge(c: &V) -> V {
    let s = |k: &str| c[k].as_str().unwrap_or_default();
    let b = |k: &str| {
        c[k].as_array()
            .map(|a| {
                a.iter()
                    .map(|x| x.as_u64().unwrap() as u8)
                    .collect::<Vec<u8>>()
            })
            .unwrap_or_else(|| s(k).as_bytes().to_vec())
    };
    let cut = c["cut"] == true;
    let data = b("data");
    let status = Status {
        code: c["code"].as_i64().unwrap_or(0),
        err: s("err").into(),
        overflow: cut,
        timeout: c["timeout"] == true,
    };
    match s("kind") {
        "repo" => {
            let r = repo_state(&data, &status, c["absent"] == true);
            let mut v = json!({"git":r.git});
            if r.note.key.is_empty() {
                v["prefix"] = json!(r.prefix)
            } else {
                v["note"] = json!(r.note.text);
                v["noteI18n"] = json!(r.note.key)
            }
            v
        }
        "line" => V::Array(
            [(false, false), (true, true), (true, false)]
                .iter()
                .map(|&(oid, head)| {
                    let l = git_line(&data, &status, oid, head);
                    if l.is_empty() {
                        V::Null
                    } else {
                        json!(&*l)
                    }
                })
                .collect(),
        ),
        "issue" => {
            let n = read_issue(&status, s("action"));
            json!([n.text, n.key])
        }
        "path" => json!(checked_path(s("path"))),
        "probe" => {
            let repo = repo_state(b"true", &status, false);
            let head = git_line(&b("head"), &status, true, true);
            let prior = c["prior"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|x| x.as_str().unwrap().to_owned())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            let scope = c["prior"].is_array();
            let r = header(
                &repo,
                &head,
                s("start"),
                &prior,
                scope,
                scope,
                &tips(&data, &head),
                c["skip"].as_i64().unwrap(),
                &b("type"),
                true,
                &b("total"),
                true,
            );
            page_value(&r, vec![], false)
        }
        "list" => {
            let r = list(&data, cut);
            let commits:Vec<_>=r.commits.iter().map(|x|{
 let refs:Vec<_>=x.refs.iter().map(|r|{
 let kind=match r.kind{RefKind::Branch=>"branch",RefKind::Head=>"head",RefKind::Tag=>"tag",RefKind::Remote=>"remote"};
 let mut v=json!({"name":r.name,"kind":kind});if r.head{v["head"]=json!(true)}v
 }).collect();
 json!({"oid":x.oid,"short":x.short,"author":x.author,"at":x.at,"subject":x.subject,"parents":x.parents,"refs":refs})
 }).collect();
            let repo = repo_state(b"true", &status, false);
            let mut h = header(
                &repo,
                s("oid"),
                "",
                &vec![],
                false,
                false,
                &vec![],
                0,
                b"commit",
                true,
                b"",
                true,
            );
            h.issue = read_issue(&status, "list");
            page_value(&h, commits, r.more)
        }
        "detail" => {
            let r = detail(
                s("oid"),
                &b("line"),
                s("wanted"),
                &b("meta"),
                &b("changed"),
                c["metaCut"] == true,
                cut,
            );
            if !r.error.is_empty() {
                return json!(r.error);
            }
            let files: Vec<_> = r
                .files
                .iter()
                .map(|f| {
                    let kind = match f.kind {
                        Kind::Added => "added",
                        Kind::Deleted => "deleted",
                        Kind::Modified => "modified",
                        Kind::Renamed => "renamed",
                    };
                    let mut v = json!({"path":f.path,"kind":kind});
                    if let Some(p) = &f.old_path {
                        v["oldPath"] = json!(p)
                    }
                    v
                })
                .collect();
            let mut v = json!({"oid":r.oid,"short":r.short,"parents":r.parents,"author":r.author,"authorAt":r.author_at,"committer":r.committer,"committerAt":r.committer_at,"subject":r.subject,"body":r.body,"files":files});
            put_issue(&mut v, &r.incomplete);
            optional(&mut v, "parent", &r.parent);
            if r.truncated {
                v["bodyTruncated"] = json!(true)
            }
            v
        }
        "follow" => {
            let r = file_history(&data, s("prefix"), s("path"), cut);
            let items:Vec<_>=r.items.iter().map(|x|{
 let mut v=json!({"oid":x.oid,"short":x.short,"author":x.author,"at":x.at,"subject":x.subject,"path":x.path,"kind":x.kind});
 optional(&mut v,"oldPath",&x.old_path);v
 }).collect();
            let mut v = json!({"path":r.path,"items":items,"more":r.more});
            put_issue(&mut v, &read_issue(&status, "follow"));
            v
        }
        "view" => {
            let state = |name: &str| Status {
                code: c[name]["code"].as_i64().unwrap_or(0),
                err: c[name]["err"].as_str().unwrap_or_default().into(),
                overflow: c[name]["cut"] == true,
                timeout: c[name]["timeout"] == true,
            };
            let r = commit_file(
                s("path"),
                s("old"),
                &b("left"),
                &b("before"),
                &b("right"),
                &b("after"),
                &b("line"),
                &state("leftInfo"),
                &state("leftBlob"),
                &state("rightInfo"),
                &state("rightBlob"),
            );
            let mut v = json!({"path":r.path,"kind":r.kind,"before":r.before,"after":r.after,"viewable":r.viewable});
            optional(&mut v, "oldPath", &r.old_path);
            optional(&mut v, "reason", &r.reason);
            optional(&mut v, "reasonI18n", &r.key);
            v
        }
        "rev" => {
            let r = rev_set(&data, &b("total"), c["success"] == true);
            json!({"oids":r.oids,"count":r.count,"cut":r.cut})
        }
        "tips" => V::Array(
            tips(&data, s("oid"))
                .iter()
                .map(|t| json!({"name":t.name,"oid":t.oid}))
                .collect(),
        ),
        "sets" | "summary" | "related" | "badge" => {
            let cached = c["cached"] != false && s("kind") != "badge";
            let refs = if cached {
                read_refs(&data, s("branch"))
            } else {
                fallback_refs(&b("upstream"), &b("push"))
            };
            let rows: Vec<_> = refs
                .remotes
                .iter()
                .map(|r| json!({"ref":r.name,"oid":r.oid,"type":r.kind,"symref":r.sym}))
                .collect();
            let r = summary(
                &refs,
                s("branch"),
                &b("settings"),
                &b("names"),
                &b("total"),
                cached,
                &b("upId"),
                &b("pushId"),
            );
            if s("kind") == "badge" {
                return json!(badge(&r.remote, &b("total"), c["success"] == true, cut));
            }
            if s("kind") == "related" {
                return V::Array(
                    related(s("oid"), &r, s("base"), &b("shown"))
                        .iter()
                        .map(|t| json!({"name":t.name,"oid":t.oid}))
                        .collect(),
                );
            }
            if s("kind") == "sets" {
                let sets = sync_sets(
                    r,
                    &refs,
                    cached,
                    &b("counts"),
                    &b("incoming"),
                    &b("outgoing"),
                    &b("inTotal"),
                    &b("outTotal"),
                    c["inOk"] == true,
                    c["outOk"] == true,
                );
                let mut v = sync_value(&sets.sync);
                v["marks"] = json!({"unpushed":sets.unpushed,"incoming":sets.incoming});
                if sets.truncated {
                    v["marks"]["truncated"] = json!(true)
                }
                return v;
            }
            let v = sync_value(&r);
            json!([{"remoteRefs":rows,"upstream":refs.upstream,"upstreamTrack":refs.tracking,"push":refs.push,"pushTrack":refs.push_track},v])
        }
        _ => panic!(),
    }
}
fn main() {
    if std::env::args().len() > 1 {
        let data = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n".repeat(100);
        let now = std::time::Instant::now();
        for _ in 0..1000 {
            std::hint::black_box(rev_set(std::hint::black_box(data.as_bytes()), b"", true));
        }
        println!("{}", now.elapsed().as_nanos() / 1000);
        return;
    }
    let input: V = serde_json::from_slice(&std::fs::read("work/cases.json").unwrap()).unwrap();
    for c in input.as_array().unwrap() {
        println!("{}", judge(c))
    }
}
