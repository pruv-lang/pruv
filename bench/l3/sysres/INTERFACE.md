# Independent shadow kernels

Each directory contains root.pruv (standalone, public typed API), hand.rs (standalone, same public API), judge.rs (included privately AFTER each implementation inside its module, test-only), cases.mjs. No crate dependency in product. Test-only Rust entry:

```rust
pub fn judge(v: &serde_json::Value) -> serde_json::Value {
    use serde_json::json;
    // decode input fields into product types, call, serialize fields only
    json!(example(v["input"].as_str().unwrap()))
}
```

Use this Node interface in cases.mjs:

```js
export default async function cases(load, add) {
  for (const input of [...]) {
    const {readSomething} = load('gpu-mac', {platform:'darwin',arch:'arm64',now:1790000000000, stubs:{
      './exec':{runCommand:async(file,args)=>input.output}, // any imports by original specifier
    }, expose:['privateFunctionName']});
    add('unique-name',input,await readSomething());
  }
}
```

load(name, options={}) evaluates a fresh archived TS file by basename without extension, with imports from stubs. Other imports are empty objects (no real side effects). Inject globals via options.globals (process etc), or options.process fields merged into synthetic process (default pid=9000, ppid=1, env={}, platform='linux', arch='x64', availableMemory=()=>0). Date.now uses options.now or above default. TZ UTC. add(name,input,expected) records JSON serializable synthetic case. English only. Each case must test actual TS against hand and Pruv. Do not put transformations or decisions in judge.rs, including result shaping. Split component tests at typed seams. Do not use a flat packet, or put blocked work in host. Write a minimal separate repro.pruv if a feature blocks you. Focus on compiling correct Pruv. Test borrow syntax from existing examples. No need for pruv.json. No shell builds, no commands that execute the original, no Git actions by workers.
