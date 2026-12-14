# Independent shadow kernels

Each suite has a typed Pruv kernel in `root.pruv`, its Rust reference in
`hand.rs`, a test-only `judge.rs` included after each implementation and
a synthetic generator in `cases.mjs`. The driver assembles dependencies
before compiling. Detail and cleanup share process, gate shares policy,
disks reuses the sibling mountlist, and snapshot combines commands,
summary, gpu and windows. The wire reference uses sha2 for Pruv's built-in
SHA-256 operation.

A test-only Rust entry looks like this.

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

Each call to `load` evaluates a fresh instance of the archived file.
The first argument is the basename without its extension. Supply imports
under their original specifiers in `stubs`. Missing imports resolve to
empty objects. Supply globals through `globals` or override individual
synthetic process properties with `process`. The defaults are Linux x64,
PID 9000, PPID 1, an empty environment and zero available memory.
The default UTC clock reads 1790000000000 milliseconds since the epoch.

Use `add(name, input, expected)` for each JSON-serializable case. Names
must be unique in a suite. Obtain the expected observation from archived
TS. Keep parsing, policy, unit conversion, clipping, ordering and response
decisions inside both kernels. The adapter only decodes fixtures, invokes
the implementation and serializes typed fields or event observations.
