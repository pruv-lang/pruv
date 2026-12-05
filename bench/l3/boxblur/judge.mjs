import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { join } from "node:path";

// One digest per original line, including its line ending, at 8bd72631.
const sourceLineHashes = `eaf22cf0732592c247141cbe61efa11012612f5a3122b9af9bbaf52f5724d194
df52f47583121c2f69e5046f122c7606c5a6387a0d5d2291cd93d83df86ed62b
41228ab48f641a34136453aaef0c9cd71a89ce6fa112b2ab5b680d1290838576
6a076b389ac1c17ed5cd9774d6d6cc81849bf95cb3ebe6b3c04ed9a907034a3f
6fa831eebbd34091389e686c532522ee3c8d69a14012a5d2f979db74e9087dc9
972a429382b2e14718e0e37b0570a8a1702991fcd8498cd84060a8bf4f05017b
01ba4719c80b6fe911b091a7c05124b64eeece964e09c058ef8f9805daca546b
69d7244f4d2245725dc4e9dc5e558c82479b0296396c5bf5fef072410216654c
6090cd8b9cb22c54a1325d13c0ae1e9c21dcb99282cd2915fcddb56b31b7053f
42cbcc3c8edf99c89a5cf0e07f31c6fd2334a0fe5d97af3266bcb727a974ee23
0a5e30945956655706bdec8f085c57cbd93fa6044326bd7fd6f97cd047f6cc9a
ca5a9bcbe66913c0d10c7c9ebdf685da88302b1ae13f732ce1ff56eaaab7ee81
412ca345ccf75bf9c0806bce695be8de808b79984251a7a54d202cf6101dd451
01ba4719c80b6fe911b091a7c05124b64eeece964e09c058ef8f9805daca546b
afe94452205b0fb3ec81493f445cbd08248550c98b01f528c47e54011a3d1b99
4542b91274b48d07f46b8350a884874594401aabeaef85f265a07a947cb2658d
01ba4719c80b6fe911b091a7c05124b64eeece964e09c058ef8f9805daca546b
3800f6535ae72ffe72315bfe66b3ee99747c725a343735eca86893e44fb0f77d
eec8a83fadf92062ca9dfc9750a96cb2a96fec1203d92d0beaf7e3dceba59c13
fa01bfed3ffc534a32a67a2eb4d1cd6967a3f4841b2171f6088f44d9ea018526
3c0ad9059a278abe0c9e2b2de385b0739c7c8fafac80e4818ba2497c733e11ce
61bce499ccccdce47feb65a464c3e3e3523fea7ea2022869763e27d95e4d93f5
d7467444247e8123c3d27952ded3e27630191d95f38e589e642bf63ef0bf4da3
b44530d933165657a825122e3fcacf0e4da9a0d93d134a87ac3aa98293bb3613
e4e8d80943824ae5594bb8791f97c42f26423f1ca4970ea43dccebc572012ae7
412ca345ccf75bf9c0806bce695be8de808b79984251a7a54d202cf6101dd451
01ba4719c80b6fe911b091a7c05124b64eeece964e09c058ef8f9805daca546b
4e5ab89edea5be7b3d4167267753345f2cbca5a3d17a2ca273eebeabfdf933c7
01ba4719c80b6fe911b091a7c05124b64eeece964e09c058ef8f9805daca546b
c12d8209f47532095ff6c0e0b75ded69e87910a3d1befaab706f47a639ec40de
68361b4c84a2e46f19e977c87abb11a2a078cda5de734dd68f7d02291599d7ab
770873be179e0286a084b26e03b9cbb8598891a73c7be42049056952d21aa801
1930edd26175116cdc5e6865d3b1c3a584de1d6631be53f33bc4446e4e9f0e1a
041956d4308bf8a3090dd3dbd9235f65bb4b408fb7a2a20c057a45036d10a90b
19201742d2a29f0c84874f7045b96927c94d1dcc54490ee691da644a0dd82673
41f43545b3aa1ab7dc0a311ff244f17095b537ccfaf904fb6a11da0eabd79fd9
1652492db78fb70feaf3b06df1a94fa478ba29839bbcfcb97a3bb035917679bc
ac8e68aeec3becfe30b76eea7c86745201d2d3c939e19f6762a400cdf2f85e0f
06e098d67e907dede0ebb70f8bb4e1f772785a583c59f8b1b80b2c0df61c90dc
396dd992f15c9dd4f5fd9f8a09b6a71ea77ad5bd5ff74ccef385048a1c9ae7c0
dfbeb06334d4af22781072be9ef6d38552886ea960a60d7b5bf28a3a24e6f7ed
71b7c4359ad36b6e021d80e4eb05025657923ff2ae0f285fb76921fe2583ca8f
aa99cfd3afb486f1616e960201dd2c9cd16d46539dd002a277a75029ee194e49
e6b04491469722e8363a94e4044538e013a2a217e36b1e568ba60acb7b4c8f2e
9b62f60d8590a579cf46f8d67378c4c572b962ceccdb90c7a5f7b42b960782a4
4893f40e3781eb896c82d046a08067a11e35cdf2f1dfaf26fea90b8db6676413
5d5cfe2a912c7719985542c5c3b9017d506fd0e7353899672dbc45042c688dce
27e5788d5d9d73d24a81dbc0a5a74bfa82c9c3b3af99e52af796e90b468a8a3d
412ca345ccf75bf9c0806bce695be8de808b79984251a7a54d202cf6101dd451
01ba4719c80b6fe911b091a7c05124b64eeece964e09c058ef8f9805daca546b
84590e1c23004928f5b6e2fb09c6eb4feee503d5e9b608df660eaa451491f88b
289e5bbb390208964ce5038525b3e141a9fbb00ba177f7fc5c137616cbdb5757
770873be179e0286a084b26e03b9cbb8598891a73c7be42049056952d21aa801
ffd858ab7f8cb66ba3ff7d1cf97b90a05f843e988a56bce4319cb1dc402324cc
fd6fcc63d5393a39fa78ad38b6443e27d5949630f111a108815f820d325d2947
6d5e40bbb05078588c29d1c0e7c301331892a281d1efb13c0f886db91dfcf1d0
c5e0dec941c52f5805c02d22004c3862f2df9ba42c09a76c2c8e0bab6c8c1474
bcd5c74057ec4f9ecc266ff80864bd53c4c3a414232b1f3334b08d1cce72b5a5
bfd02693641e4a82d2d71c8e631540e8c7d3f61ec6dd313c74b0d6ebac2641cc
27e5788d5d9d73d24a81dbc0a5a74bfa82c9c3b3af99e52af796e90b468a8a3d
041956d4308bf8a3090dd3dbd9235f65bb4b408fb7a2a20c057a45036d10a90b
19201742d2a29f0c84874f7045b96927c94d1dcc54490ee691da644a0dd82673
41f43545b3aa1ab7dc0a311ff244f17095b537ccfaf904fb6a11da0eabd79fd9
3f6c253fe654c55658d944af9c137e94134d1fdd31680786f70416b88be72b0f
48dde7571409dd1f7f540660b54460f9aa4bc49159c689845e2f396834c4918b
f5d50e76ca0961711c59e3e58ccce459011295f70023c099cf8d260db3b164e1
3bcee0647b72e30b10866e3224be3d61091121983d268716d8ffa38e53ae4f69
8f2fadc38d21c0269ecdc3c322c81e0fc6a2dfe943b8c4c061ede3e19728bde0
209c5b857e521a7ae7e4a5e1411b271b41dfa76afb3ca479462b675511d2b1c7
9b62f60d8590a579cf46f8d67378c4c572b962ceccdb90c7a5f7b42b960782a4
4893f40e3781eb896c82d046a08067a11e35cdf2f1dfaf26fea90b8db6676413
5d5cfe2a912c7719985542c5c3b9017d506fd0e7353899672dbc45042c688dce
27e5788d5d9d73d24a81dbc0a5a74bfa82c9c3b3af99e52af796e90b468a8a3d
412ca345ccf75bf9c0806bce695be8de808b79984251a7a54d202cf6101dd451
01ba4719c80b6fe911b091a7c05124b64eeece964e09c058ef8f9805daca546b
eaf22cf0732592c247141cbe61efa11012612f5a3122b9af9bbaf52f5724d194
8f7450a04e4483f3419b0f952d819731bef957d69c3c4522c9d1364135ba6ab6
73620a180e1206095462e152f40a1d81f547c45cae0964e760bfcc9d61ce9547
972a429382b2e14718e0e37b0570a8a1702991fcd8498cd84060a8bf4f05017b
96a989b9d7355994fb8a11b7b0afe632e66072506ab4e1c33ba907b8e656a970
7509b771d45f18dc50138ee9caeea6f4c64a4977bb02146cb958336f306dea82
08bc793793f9425cf945af4400e2b877e1d40c6f542ecf677fcb930eb3b64db3
1449914b13c91187d0f701b647ca4b7f0ab156c6cd104404b51d24abac0dcf47
26d468962859a4851139428a9d852878dc668e308392dcf645deab387da343fe
d9c1500cd076ca95b68e0c6805012e3e979fa007ff09109f2f9e7e1fc8446c92
527ef597d7814c3b05cf63a640d93f7b0f8fadbac2986edfaa713eeae49056d2
4ce9cd3bc1393107bba992b4fc827bf0b894dcaa85393e3c9bf25922a7bd27d9
2abea3a7802a02d7db63510db27c6505c88dc4040b1355cbc54cfea65fc0ea48
0e641afdfc8fb24cc00497b4d0a0f13b38a50a9e7df4585d063b3ff0b8552379
2bccb000e8ad29860852dc9fed483fba63db52b59676d92a94aafad982b8ec3e
546cceffc573b75d0074f7d10bbbe1e36d7aaa8dbefeadfd6d3893ec694b142f
206ef3484be001bfc6ebce950dcc577fe7800b93598fd50a386c9050944897a5
f5a0107ca509545b366ac0ad74304b041c18eb9781bb95b72c449deaddbfef18
206ef3484be001bfc6ebce950dcc577fe7800b93598fd50a386c9050944897a5
27e5788d5d9d73d24a81dbc0a5a74bfa82c9c3b3af99e52af796e90b468a8a3d
62c77ddc3724c69ac56b72d249621377ca1fb2ed59819f98d15706e88095935f
412ca345ccf75bf9c0806bce695be8de808b79984251a7a54d202cf6101dd451`.split("\n");

const [copy, casesPath, wire, expectedPath] = process.argv.slice(2);
const source = readFileSync(join(copy, "src/logic/image-blur.ts"), "utf8");
const lines = source.match(/[^\n]*\n|[^\n]+$/g);
assert.equal(lines.length, sourceLineHashes.length, "Lair source line count");
for (const [i, line] of lines.entries()) {
  assert.equal(createHash("sha256").update(line).digest("hex"), sourceLineHashes[i], `Lair source line ${i + 1}`);
}
const js = stripTypeScriptTypes(source + "\nexport { clampIndex, boxHorizontal, boxVertical };\n");
const { boxRadii, clampIndex, boxHorizontal, boxVertical, blurBitmap } =
  await import("data:text/javascript;base64," + Buffer.from(js).toString("base64"));

// The harness rejects non-positive dimensions and treats non-finite sigma as skip.
function hostSpec(width, height, pixels) {
  if (width <= 0 || height <= 0) return null;
  const out = new Uint8Array(width * height * 4);
  out.set(pixels.subarray(0, out.length));
  return Array.from(out);
}

const cases = JSON.parse(readFileSync(casesPath, "utf8"));
const rows = [];
const expected = [];
const pause = async () => {};
for (const [kind, a, b, param, pixels] of cases) {
  let result;
  let known = null;
  if (kind === "t") {
    const integer = (2n * BigInt(a) + BigInt(b)) / (2n * BigInt(b));
    result = Number(BigInt.asUintN(8, integer));
    if (0 <= a && a <= 255 * b) {
      assert.equal(result, Math.round(a / b), `rounding at sum=${a}, span=${b}`);
    }
  } else if (kind === "c") {
    result = clampIndex(a, b);
  } else if (kind === "r") {
    result = boxRadii(a, b);
  } else {
    const src = Uint8Array.from(pixels);
    if (kind === "b") {
      const sigma = param === "inf" ? Infinity : param === "-inf" ? -Infinity : Number(param);
      if (a <= 0 || b <= 0 || !Number.isFinite(sigma)) {
        result = hostSpec(a, b, src);
        if (a <= 0 || b <= 0) known = "non-positive dimensions";
        else if (sigma === Infinity) known = "positive infinity";
        else assert.deepEqual(Array.from(await blurBitmap(src, a, b, sigma)), result);
      } else {
        result = Array.from(await blurBitmap(src, a, b, sigma, { slicePixels: a, pause }));
        if (src.length < a * b * 4 || sigma <= 0) assert.deepEqual(result, hostSpec(a, b, src));
      }
    } else {
      const dst = new Uint8Array(src.length);
      await (kind === "h" ? boxHorizontal : boxVertical)(src, dst, a, b, param, 1, pause);
      result = Array.from(dst);
    }
  }
  rows.push([kind, a, b, ...(pixels ? [param, ...pixels] : [])].join(" "));
  expected.push({ result, known });
}
writeFileSync(wire, rows.join("\n") + "\n");
writeFileSync(expectedPath, JSON.stringify(expected));
