import assert from "node:assert/strict";
import {createHash} from "node:crypto";
import {readFileSync} from "node:fs";
import {join} from "node:path";
import {stripTypeScriptTypes} from "node:module";

const [copy, seedText = "90", randomText = "3000"] = process.argv.slice(2);
function pinned(path, digest) {
    const source = readFileSync(join(copy, "src", path), "utf8");
    assert.equal(createHash("sha256").update(source).digest("hex"), digest, path);
    return source.split("\n");
}
const logic = pinned("logic/theme-package.ts", "eb5d136a25cb47947d37320d3f64a4dd529df0067ee948bd66690e3221c660ea");
const catalog = pinned("shared/theme-catalog.ts", "34d8b8819ff3da825d90a59c211ec220076b52a4da201b6f2cee0ce47476d467");
const icons = pinned("shared/icon-names.ts", "34fd2830cc2630b582646cfd1976ed6e68aaeaae0eed99e7daa15418c422488d");
const lines = (source, first, last) => source.slice(first - 1, last).join("\n");
const source = [
    "const MiB = 1024 * 1024;",
    ...[130, 158, 198, 200].map(n => lines(catalog, n, n)),
    "const THEME_LIMITS = {", lines(catalog, 183, 183), "};",
    lines(catalog, 373, 377),
    lines(icons, 3, 157),
    lines(logic, 7, 224),
    lines(logic, 268, 278),
].join("\n");
const oracle = await import("data:text/javascript;base64," + Buffer.from(stripTypeScriptTypes(source)).toString("base64"));
assert.equal(oracle.maxThemePackageEntries, 175);

const inputLimit = 160 * 1024 ** 2;
const unpackedLimit = 200 * 1024 ** 2;
const hex = value => Buffer.from(value).toString("hex");
const field = value => hex(value) || "-";
const roleNames = {manifest:"Manifest", image:"Image", font:"Font", "font-notice":"FontNotice",
    icons:"Icons", "icon-notice":"IconNotice", signature:"Signature"};
const failNames = {"bad-zip":"BadZip", "bad-path":"BadPath", "too-large":"TooLarge",
    "bad-manifest":"Bad", "format-old":"Old", "format-newer":"Newer"};
const id = "0123456789abcdef";
const sha = id.repeat(4);
const baseTheme = {themeFormatVersion:1, name:"", values:{}, light:{}, dark:{}, backgrounds:{}, fonts:{}};
const manifest = (rows, pkg = 1, theme = 1) => oracle.readThemePackageManifest(
    {format:"lair-theme-package", formatVersion:pkg, theme:{...baseTheme, themeFormatVersion:theme}, files:rows});
const verdict = result => result.ok ? "Fine" : failNames[result.code];
function emit(label, input, expected, oracleExpected = expected) {
    console.log(JSON.stringify({label, input, expected, oracleExpected}));
}
function role(path, label = "role") { emit(label, "role " + field(path), roleNames[oracle.themePackageRole(path)] ?? "None"); }
function crc(bytes, previous) { emit("crc", `crc ${previous} ${field(bytes)}`, String(oracle.themePackageCrc32(bytes, previous))); }
function build(items, label = "build") {
    const result = oracle.buildThemeZip(items);
    emit(label, ["build", ...items.flatMap(x => [field(x.path), x.bytes, x.crc])].join(" "),
        result.ok ? ["Ok", ...result.value.local.map(hex), hex(result.value.tail)].join(",") : failNames[result.code]);
}
function files(rows, label = "files") {
    emit(label, ["files", ...rows.flatMap(x => [field(x.path), x.bytes, field(x.sha256)])].join(" "), verdict(manifest(rows)));
}
function version(pkg, theme) { emit("version", `version ${pkg} ${theme}`, verdict(manifest([], pkg, theme))); }
function notice(kind, id) {
    const theme = kind === "font" ? {fonts:{[id]:{notice:"yes"}}} : {fonts:{}, icons:{sources:[{notice:id}]}};
    emit("notice", `notice ${kind} ${field(id)}`, field(oracle.rebuildThemePackageLicenses(theme)[0].notice ?? ""));
}
async function read(bytes, label = "read", expected) {
    const result = await oracle.readThemeZip(bytes.length, async (at, length) => {
        if (at < 0 || at + length > bytes.length) throw Error("read out of range");
        return bytes.subarray(at, at + length);
    });
    const actual = result.ok ? ["Ok", ...result.value.map(e =>
        [hex(e.path), roleNames[e.role], e.method === 0 ? "Stored" : "Deflate", e.offset, e.compressedBytes, e.bytes, e.crc].join(":"))].join(",")
        : failNames[result.code];
    emit(label, "read " + field(bytes), expected ?? actual, actual);
}

// Independent metadata fixture. Bodies may be embedded in another entry to test overlap.
function zip(items, comment = Buffer.alloc(0)) {
    const locals = [], centrals = [], offsets = [];
    let payload = 0, central = 0;
    for (const item of items) {
        const name = Buffer.from(item.path);
        const extra = item.extra ?? Buffer.alloc(0);
        const localExtra = item.localExtra ?? Buffer.alloc(0);
        const body = item.body ?? Buffer.alloc(0);
        const bytes = item.bytes ?? body.length;
        const head = Buffer.alloc(30 + name.length + localExtra.length);
        const entry = Buffer.alloc(46 + name.length + extra.length);
        head.writeUInt32LE(0x04034b50);
        head.writeUInt16LE(item.method ?? 0, 8);
        head.writeUInt32LE(body.length, 18);
        head.writeUInt32LE(bytes, 22);
        head.writeUInt16LE(name.length, 26);
        head.writeUInt16LE(localExtra.length, 28);
        name.copy(head, 30);
        localExtra.copy(head, 30 + name.length);
        entry.writeUInt32LE(0x02014b50);
        entry.writeUInt16LE(item.method ?? 0, 10);
        entry.writeUInt32LE(body.length, 20);
        entry.writeUInt32LE(bytes, 24);
        entry.writeUInt16LE(name.length, 28);
        entry.writeUInt16LE(extra.length, 30);
        entry.writeUInt32LE(item.from ?? payload, 42);
        name.copy(entry, 46);
        extra.copy(entry, 46 + name.length);
        offsets.push(payload);
        locals.push(head, body);
        centrals.push(entry);
        payload += head.length + body.length;
        central += entry.length;
    }
    const end = Buffer.alloc(22);
    end.writeUInt32LE(0x06054b50);
    end.writeUInt16LE(items.length, 8);
    end.writeUInt16LE(items.length, 10);
    end.writeUInt32LE(central, 12);
    end.writeUInt32LE(payload, 16);
    end.writeUInt16LE(comment.length, 20);
    return {bytes:Buffer.concat([...locals, ...centrals, end, comment]), locals, centrals, end, offsets, payload};
}
const item = (path, bytes = 0, crc = 0) => ({path, bytes, crc});
const paths = [
    "lairtheme.json", "theme/images/a.jpg", "theme/images/0-.png", `theme/images/${"a".repeat(64)}.png`,
    `theme/fonts/${id}.ttf`, `theme/fonts/${id}.otf`, `theme/fonts/${id}.woff2`,
    `theme/fonts/${id}.license.txt`, `theme/icons/${id}.json`,
    `theme/icons-notices/${id}.txt`, `theme/icons-notices/${sha}.txt`, "signatures/A.b/_C-1",
];
for (const path of [...paths, "", "LAIRTHEME.JSON", "x", "theme/images/.jpg", "theme/images/A.jpg",
    `theme/images/${"a".repeat(65)}.png`, "theme/images/a.jpeg", "theme/images/a.jpg\n",
    `theme/fonts/${id.slice(1)}.ttf`, `theme/fonts/${id.toUpperCase()}.ttf`,
    `theme/icons-notices/${sha}a.txt`, "signatures/.hidden", "signatures/a//b", "signatures/a/", "signatures/K"]) role(path);
for (const previous of [0, 1, 0xffffffff]) { crc([], previous); crc(Buffer.from("123456789"), previous); }
crc([0], 0);
crc([254], 0);
crc(Buffer.from("456789"), oracle.themePackageCrc32(Buffer.from("123")));
for (const pair of [[1,1],[2,0],[1,2],[0,2],[-1,1],[1,-1]]) version(...pair);
notice("font", id);
notice("icon", id + ".txt");
notice("font", "한");
notice("icon", "");
const row = (path, bytes = 0, sha256 = sha) => ({path, bytes, sha256});
const images = n => Array.from({length:n}, (_, i) => `theme/images/a${i}.png`);
const signatures = n => Array.from({length:n}, (_, i) => `signatures/a${i}`);
for (const rows of [[], [row(paths[1], 9007199254740991)], [row(paths[0])], [row("bad")],
    [row("signatures/a"),row("signatures/A")], [row(paths[1], -1)], [row(paths[1], 9007199254740992)],
    [row(paths[1],0,sha.slice(1))], [row(paths[1],0,sha.toUpperCase())], images(174).map(p => row(p)), images(175).map(p => row(p))]) files(rows);
const overhead = 98 + 2 * paths[0].length;
for (const items of [[], [item(paths[0], 5, 0xffffffff)], paths.map(p => item(p)),
    images(175).map(p => item(p)), images(176).map(p => item(p)), [item("bad")], [item("signatures/" + "a".repeat(65525))],
    [item("signatures/" + "a".repeat(65524))], [item("signatures/a"),item("signatures/A")],
    signatures(9).map(p => item(p)), [item(paths[0], inputLimit + 1)], [item(paths[0], inputLimit - overhead)],
    [item(paths[0], inputLimit - overhead + 1)]]) build(items);
for (const [label, bytes] of [
    ["short", Buffer.alloc(21)], ["no-end", Buffer.alloc(22)], ["empty", zip([]).bytes],
    ["comment-max", zip([], Buffer.alloc(65535)).bytes], ["stored", zip([{path:paths[0],body:Buffer.from([1])}]).bytes],
    ["deflate", zip([{path:paths[0],method:8,bytes:8}]).bytes],
    ["directory", zip([{path:"A/a.b/"}, {path:"A/"}, {path:paths[0]}]).bytes],
    ["directory-hidden", zip([{path:"A/.b/"}]).bytes],
    ["directory-with-data", zip([{path:"A/", body:Buffer.from([1])}]).bytes],
    ["duplicate", zip([{path:"signatures/a"}, {path:"signatures/A"}]).bytes],
    ["invalid-utf8", zip([{path:Buffer.from([255])}]).bytes],
    ["bad-role", zip([{path:"invalid"}]).bytes],
    ["non-ascii-single", zip([{path:"K/"}]).bytes],
    ["extra-valid", zip([{path:paths[0], extra:Buffer.from([2,0,1,0,42]), localExtra:Buffer.from([3,0,0,0])}]).bytes],
    ["extra-id", zip([{path:paths[0], extra:Buffer.from([1,0,0,0])}]).bytes],
    ["extra-short", zip([{path:paths[0], extra:Buffer.from([2,0,0])}]).bytes],
    ["extra-overrun", zip([{path:paths[0], extra:Buffer.from([2,0,1,0])}]).bytes],
    ["local-extra-id", zip([{path:paths[0], localExtra:Buffer.from([1,0,0,0])}]).bytes],
    ["local-extra-short", zip([{path:paths[0], localExtra:Buffer.from([2,0,0])}]).bytes],
    ["unpacked-edge", zip([{path:paths[0], method:8, bytes:unpackedLimit}]).bytes],
    ["unpacked-limit", zip([{path:paths[0], method:8, bytes:unpackedLimit + 1}]).bytes],
    ["entry-limit", zip(images(176).map(path => ({path}))).bytes],
    ["entry-edge", zip(images(175).map(path => ({path}))).bytes],
    ["signature-edge", zip(signatures(8).map(path => ({path}))).bytes],
    ["signature-limit", zip(signatures(9).map(path => ({path}))).bytes],
]) await read(bytes, label);
const changes = [
    ["comment-length","end",20,2,1], ["disk","end",4,2,1], ["central-disk","end",6,2,1],
    ["count-mismatch","end",8,2,0], ["central-size","end",12,4,0], ["central-start","end",16,4,0],
    ["zip64-central-size","end",12,4,0xffffffff], ["zip64-central-start","end",16,4,0xffffffff],
    ["central-signature","central",0,4,0], ["entry-disk","central",34,2,1], ["symlink","central",38,4,0xa0000000],
    ["flags","central",8,2,1], ["method","central",10,2,1], ["stored-size","central",24,4,1],
    ["zip64-packed","central",20,4,0xffffffff], ["zip64-bytes","central",24,4,0xffffffff],
    ["central-fields","central",32,2,65535], ["local-offset","central",42,4,0xffffffff],
    ["local-signature","local",0,4,0], ["local-flags","local",6,2,1], ["local-method","local",8,2,8],
    ["local-crc","local",14,4,1], ["local-packed","local",18,4,1], ["local-bytes","local",22,4,1],
    ["local-name-length","local",26,2,0], ["local-data-range","local",28,2,65535], ["local-name","local",30,1,0],
];
for (const [label, place, pos, width, value] of changes) {
    const f = zip([{path:paths[0], ...(label.startsWith("zip64-p") || label === "zip64-bytes" ? {method:8} : {})}]);
    const at = {local:0, central:f.payload, end:f.bytes.length - 22}[place];
    f.bytes.writeUIntLE(value, at + pos, width);
    await read(f.bytes, label);
}
for (const [label, count] of [["zip64-count",65535],["central-short",2],["central-leftover",0]]) {
    const f = zip([{path:paths[0]}]).bytes;
    f.writeUInt16LE(count, f.length - 14);
    f.writeUInt16LE(count, f.length - 12);
    await read(f, label);
}
const embedded = zip([{path:"signatures/in"}]).locals[0];
const overlap = zip([{path:"signatures/out", body:embedded}, {path:"signatures/in", from:30 + "signatures/out".length}]);
await read(overlap.bytes, "overlap");
const reordered = zip([{path:paths[0]}, {path:paths[1]}]);
await read(Buffer.concat([...reordered.locals, ...reordered.centrals.reverse(), reordered.end]), "reordered");
const shuffled = zip([
    {path:paths[0], body:Buffer.from("theme")},
    {path:"theme/images/"},
    {path:paths[1], body:Buffer.from("image")},
]);
await read(Buffer.concat([...shuffled.locals, shuffled.centrals[1], shuffled.centrals[2],
    shuffled.centrals[0], shuffled.end]), "shuffled-central-with-directory");
const kd = zip([{path:"K/"}, {path:"K/"}]);
kd.bytes.writeUInt32LE(0, kd.offsets[1]);
assert.equal("K/".toLowerCase(), "k/");
const asciiFold = path => path.replace(/[A-Z]/g, ch => ch.toLowerCase());
const kdExpected = asciiFold("K/") === asciiFold("K/") ? "BadPath"
    : kd.bytes.readUInt32LE(kd.offsets[1]) !== 0x04034b50 ? "BadZip" : "BadPath";
await read(kd.bytes, "KD-LMAPRB-P2", kdExpected);
const oversized = await oracle.readThemeZip(inputLimit + 1, () => assert.fail("unexpected read"));
emit("input-limit", `readsize ${inputLimit + 1}`, failNames[oversized.code]);

let state = Number(seedText) >>> 0;
function random(n) { state = (Math.imul(state, 1664525) + 1013904223) >>> 0; return (state >>> 8) % n; }
for (let i = 0; i < Number(randomText); i++) {
    const path = paths[random(paths.length)];
    switch (i % 7) {
    case 0: role(random(2) ? path : path.slice(0, random(path.length)) + String.fromCodePoint(random(256))); break;
    case 1: crc(Buffer.from(Array.from({length:random(300)}, () => random(256))), (random(65536) * 65536 + random(65536)) >>> 0); break;
    case 2: build([item(path, random(2048), random(2 ** 24)), item(`theme/images/z${i}.png`, random(30))]); break;
    case 3: files([row(path, random(16) - 4, random(5) ? sha : sha.slice(1))]); break;
    case 4: {
        const raw = zip([{path,body:Buffer.alloc(random(16))}]).bytes;
        if (random(2)) raw[random(raw.length)] ^= 1 + random(255);
        await read(raw);
        break;
    }
    case 5: version(random(5) - 2, random(5) - 2); break;
    case 6: notice(random(2) ? "font" : "icon", "id-" + i); break;
    }
}

