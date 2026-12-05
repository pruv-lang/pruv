import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

const [source, work, cases] = process.argv.slice(2);
// SHA-256 prefixes of each line including its newline, in source order.
const lineHashes = (
  'eaf22cf0732592c24dd18b1d4db8ebe9e55455f2d25c8439943b7c7d1077062f972a429382b2e14701ba4719c80b6fe9' +
  'b26bc2721e7171d4d31a1e9f5465c8bb21c99ff31b2702e885b03d92e2c4afbd4774c4a6f0a0102492124560e4ed56cf' +
  'aa1d1a63390229c78be007e3c4e11c14bb1234521f1c3fb16014ceb4f05a3dd8a71e548efbcf99be01ba4719c80b6fe9' +
  '2bd338d48c06cd0a77f1b5b32550a6a301ba4719c80b6fe95591116a2942b4d4ff0186ab120d0f7c3d58a24a361a9d9f' +
  '095fa0f1117b5ea4f684fd70fcbbc75b42c0511daf814e2c3d9b402201c332cdadfcf7bef8ac8b189b62f60d8590a579' +
  '2e3728d6df9266bd1f0cdb972a7bfb7e42a2cb25a122b442412ca345ccf75bf901ba4719c80b6fe9978bb5845f143b4d' +
  '5b6f3f259f1b5b207ad8c8f863844c9ffeb080d0022a354ef70e9601ff09e762548a5fed549cc2960bdbaa168b78a961' +
  'a697d74cdb2b4c42c4a235a3ccd04e6d28ef273c6b72ca62520f6b72de03af428d4522ee0550e56a1d812739c14bf234' +
  '8941e27bf45ff79d8262e29c0d936f40412ca345ccf75bf901ba4719c80b6fe96196dab85031c5cc01ba4719c80b6fe9' +
  'cd60be884643e23295faf505f593205183a6e3cd9996ac10ba2c29d497e0046b3297b32b8a90b38f62c77ddc3724c69a' +
  'aa1d1a63390229c7e0c42a99dc517d9f9eb18d381c475613d43b60caf7ade86a845424b0ca446f1eaa1d1a63390229c7' +
  '0188bad99c2d2acf542fac8f44dc6e52711cfbdae441e85bae1a93e28cb13e47685ef936e0e18fdc15958d9f6cfaf8de' +
  'd1a004d2dd86f6ef62c77ddc3724c69aaa1d1a63390229c7a8ea9bd9d0db509132f5d5f65598469fe86ebc6d0e8ed561' +
  'c89cac6d44d86e50b182c3eb9604fb6c62c77ddc3724c69aaa1d1a63390229c760370ad91dace56301ba4719c80b6fe9' +
  'ed250428f1a10b6d01ba4719c80b6fe9019b20704e5a3e54ce584ab4379e6fadb83f0dc0bc2a313af22f82b2a620eaca' +
  '22521211f0964bff4c08b52d306ec82c5b9362027e2f755d39dc463a2fa13b39e12e1907f1777d7601ba4719c80b6fe9' +
  '01a76a50af8bc3b301ba4719c80b6fe93dd5a5e2d9b5ff3401ba4719c80b6fe963e1ec14f98818bf593fc58e9f52682b' +
  '899c07bb3dfe24c4709bbbd520754c081b51eb3545a070f14b5414e6b15d412537c431bcdb15da4790242c499978c8ef' +
  'c7100f8975e4cf5a62f9fa68203d7b5085c1be07148a071d04e50efff47913f317495916440e8fa1f3b54a4ebc304a53' +
  '4893f40e3781eb8930972c10f887da45803867d0b293ff1eeb19e9c5ed25cc14c47cac94f759ca5c9fd9bc4e43ca3ff7' +
  '038fb1f776bc42f5b1b4f664568e860c73c3dac9edcd063b1060620719379ecf69dd07cc515248c827af9e2959cbbea1' +
  '0e62ef531a8e9a183f03999f4356b48d568072c6f64efdd3e893f3cdb017b80b7879d59b306796cfcf2b0a9cf15f840a' +
  '5001b8d9a3a664021533d3e0aae2fd702276fd6c8adaa5871a570a529dd8372eb2f6d5f670b38bac04375174621a11e9' +
  '4b57c67bcc7e6f0e88005d57106a362ee6b04491469722e8889eaf366637f91103547c67ddf5d87f2d573047caeba9cb' +
  'c63d513ba2f3755150b85717b825bdcc71a26ca62bb9778dec3379e2ed932024d756a92634c5f42e38c3e745e8f931e2' +
  '9c4c3916a406c809d24c56450e1f01e4c460f7035fc0537788005d57106a362ee6b04491469722e89b62f60d8590a579' +
  '2585f747762082214893f40e3781eb89d51437770ba2663427e5788d5d9d73d2a89b25cbf35676a4412ca345ccf75bf9' +
  '01ba4719c80b6fe96ddd2e05a3650242b484aad7b6a2723606595f4ee5ff63d56858fef09284c30781680ce6e7bd007f' +
  'fae7c2125e458224ad786311a9631a56906d3632cbeec7ff61ecc965b396f338feac8ad3ff5b0dcd0626698578b6adc9' +
  '01ba4719c80b6fe9eadaa60210674b31bdbb4971c3d182eef0aa2bd7faa8ae819f4e0ac7b3f3119af12aef45979a46ef' +
  '618685045854926c44c2f0cb76c99795fdef17dcef052ab45490fa2351869cc62c2c7d2fd8e8320011abfeae2e19cea2' +
  'cc4ce01713f401356bcad2b24ef483216d7dd5711ee4e32f1521a0780b9cbbdb50c743c0452e1ed297433c1cac7c32df' +
  'be51896ba5c418f17b079e9f0392f1869b02e6440c53437ce220aeb8ef3533d0af2c9f677368fda55fb0ff37c73f8643' +
  'e6b04491469722e81ddc9197b50f0ac5a3c3b3d9261394da88e1a9aaf04e249e8f09b26149a724caed5a8674288ae342' +
  'ae3d4b07eedff33e9b62f60d8590a57917495916440e8fa14893f40e3781eb89883904123163b5df01ba4719c80b6fe9' +
  '9fb01b8fabaa5ce3e7d7a3d03ef8c4e5052c18b2a6b3d8547261a98027d9ce9401ba4719c80b6fe9d70efc7d12e995b8' +
  'a7abc9d5c14d0710178b3bc0d3344fc0fb9be248ad6f3f1afceec0faacbc5d7ec8d3d71870e5fe43635ee0f9d2319778' +
  'bb58a1b22ff63a4ebcf95e53cdd41b81fe69c09d0f2d3e5a30a2c4038def42e62b701e93a7e0d75aae39628b9a8d278e' +
  '96405f6b19e964e4ae0799c8024e9d33ff84c0bd872ffa8fe1b1ff6416e5c67bc3821d4a3d4874c11538d3b15fb29ce9' +
  '27e5788d5d9d73d2412ca345ccf75bf901ba4719c80b6fe93527135d3080a1036062a099a1dbd749548a5fed549cc296' +
  '9eda8f72814f01feb0d6ea73caca3c7128ef273c6b72ca628d4522ee0550e56a117d996cb7add5d50b1d87413370a46f' +
  '6dd148b036c6276468c1b9d62753a0fd412ca345ccf75bf901ba4719c80b6fe9342feb51d4043cf35353a16dbcd50886' +
  '854547797eeddc9263ff718c51d888a63a3f7a42452c49a607258bb2727cd4c988398f18194d9b4d4210aa5b2e252639' +
  'bfcff39a3dca840166621344513d8a9945a27b0b5a76f5699b62f60d8590a57907214dfac3c999084893f40e3781eb89' +
  'b37391eff00f442227e5788d5d9d73d243d8869cba222e00412ca345ccf75bf9'
).match(/.{16}/g);
const upstream = readFileSync(source, 'utf8');
const lines = upstream.match(/[^\n]*\n/g);
assert.equal(lines.length, 268);
assert.equal(lines.join(''), upstream);
assert.equal(lineHashes.length, lines.length);
for (const [i, line] of lines.entries()) {
  assert.equal(createHash('sha256').update(line).digest('hex').slice(0, 16), lineHashes[i], `pinned Lair line ${i + 1}`);
}
assert.equal(createHash('sha256').update(upstream).digest('hex'),
  'bbf98a26c93a0cc51c0caed092c923d4b655d5d431e5434571c0e6ccc01f419a');
const modulePath = join(work, 'webm-index.ts');
writeFileSync(modulePath, upstream + '\nexport { ID, header, sizeBytes, scanClusters, findVideoTrack, buildCues, sliceHeader };\n');
const { ID, header, sizeBytes, scanClusters, findVideoTrack, buildCues, sliceHeader, indexWebm } =
  await import(pathToFileURL(modulePath).href);

const safe = Number.MAX_SAFE_INTEGER;
const win = b => ({
  async get(at, length) { return b.subarray(at, at + length); },
});
const status = new Map([
  ['eof', 1], ['bad id', 2], ['bad size', 3], ['already indexed', 4],
  ['bad element', 5], ['truncated cluster', 6], ['unknown child size', 7],
  ['truncated child', 8], ['bad group child', 9], ['bad block', 10],
]);
const hex = b => Buffer.from(b).toString('hex');
const unhex = s => Buffer.from(s === '-' ? '' : s, 'hex');
const cueValues = cues => cues.flatMap(c => [c.time, c.track, c.cluster, c.rel]);
const integer = bytes => bytes.reduce((v, byte) => 256n * v + BigInt(byte), 0n);
const uint = bytes => Number(integer(bytes) > BigInt(safe) ? BigInt(safe) : integer(bytes));

async function plan(b) {
  try {
    const reader = win(b);
    const ebml = await header(reader, 0);
    if (ebml.size === null) return null;
    const segment = await header(reader, ebml.hdr + ebml.size);
    if (segment.id !== ID.segment) return null;
    const base = segment.start + segment.hdr;
    const end = segment.size === null ? b.length : base + segment.size;
    if (end > b.length) return null;
    let info = -1, tracks = -1, scale = 1000000, video = null, at = base;
    const ranges = [];
    while (at < end) {
      const h = await header(reader, at);
      if (h.id === ID.cluster) break;
      const next = at + h.hdr + h.size;
      if (h.size === null || h.size > 1048576 || next > b.length || h.id === ID.cues || h.id === ID.seekHead) return null;
      let filtered = -1;
      const whole = b.subarray(at, next);
      if (h.id === ID.info) {
        if (info !== -1) return null;
        info = ranges.length / 3;
        filtered = 0;
        for (let p = h.hdr; p < whole.length;) {
          const child = sliceHeader(whole, p);
          const nextChild = p + child.hdr + child.size;
          if (child.id === ID.timecodeScale) scale = uint(whole.subarray(p + child.hdr, nextChild)) || scale;
          if (child.id !== ID.duration) filtered += nextChild - p;
          p = nextChild;
        }
      }
      if (h.id === ID.tracks) {
        tracks = ranges.length / 3;
        video = findVideoTrack(whole, h.hdr);
        assert(video === null || Number.isSafeInteger(video));
      }
      if (h.id !== ID.voidEl) ranges.push(at, next, filtered);
      at = next;
    }
    if (at >= end || info < 0 || tracks < 0) return null;
    const scan = await scanClusters(reader, at, end, base, video, scale);
    if (scan.cues.length === 0) return null;
    return [0, segment.start, at, end, scan.maxTime, base, info, tracks, ranges.length / 3, ...ranges, ...cueValues(scan.cues)];
  } catch (err) {
    if (err instanceof assert.AssertionError) throw err;
    if (!status.has(err.message) && err.message !== 'truncated element') throw err;
    return null;
  }
}

const kd = [0, 0, 0];
async function one(line) {
  const [op, a, ...rest] = line.split(' ');
  const nums = rest.map(Number);
  if (op === 'W') return String(sizeBytes(Number(a), nums[0] || undefined).length);
  if (op === 'Z') return hex(sizeBytes(Number(a), nums[0] || undefined));
  if (op === 'G') {
    const scale = BigInt(a);
    const nearest = (2000000000n + scale) / (2n * scale);
    kd[1]++;
    return String(nearest < 1n ? 1n : nearest);
  }
  if (op === 'C') {
    const cues = [];
    for (let i = 0; i < nums.length; i += 4) {
      const [time, track, cluster, rel] = nums.slice(i, i + 4);
      assert(Number.isSafeInteger(cluster + Number(a)));
      cues.push({ time, track, cluster, rel });
    }
    return hex(buildCues(cues, Number(a)));
  }
  const b = unhex(a);
  if (op === 'H') {
    try {
      const h = await header(win(b), nums[0]);
      assert(h.size === null || Number.isSafeInteger(h.size));
      return [0, h.id, h.hdr, h.size ?? -1].join(',');
    } catch (err) {
      if (!status.has(err.message)) throw err;
      return [status.get(err.message), 0, 0, 0].join(',');
    }
  }
  if (op === 'X') {
    const at = nums[0];
    assert.equal(b[at], 0x81);
    assert.equal(b[at + 1], 1);
    const size = integer(b.subarray(at + 2, at + 9));
    assert(size > BigInt(safe) && size < 2n ** 56n - 1n);
    return `0,129,9,${size}`;
  }
  if (op === 'T' || op === 'K') {
    const [start, end, hdr] = nums;
    try {
      const track = findVideoTrack(b.subarray(start, end), hdr);
      if (op === 'K') {
        // This fixture is a single TrackEntry with a TrackNumber and type 1.
        const exact = integer(b.subarray(start + hdr + 4, end - 3));
        assert(exact > BigInt(safe));
        assert(!Number.isSafeInteger(track));
        kd[0]++;
        return String(safe);
      }
      assert(track === null || Number.isSafeInteger(track));
      return String(track ?? -1);
    } catch (err) {
      if (!['bad element', 'truncated element'].includes(err.message)) throw err;
      return '-2';
    }
  }
  if (op === 'S' || op === 'Q') {
    const [from, end, base, track, scale] = nums;
    try {
      const scan = await scanClusters(win(b), from, end, base, track === -1 ? null : track, scale);
      if (op === 'Q') {
        const cluster = await header(win(b), from);
        const p = from + cluster.hdr;
        const tc = await header(win(b), p);
        const first = p + tc.hdr;
        const end = first + tc.size;
        assert.equal(tc.id, ID.timecode);
        assert(integer(b.subarray(first, end)) > BigInt(safe));
        assert(!Number.isSafeInteger(scan.maxTime));
        assert.equal(scan.cues.length, 1);
        kd[0]++;
        return [0, safe, safe, 1, from - base, end - p].join(',');
      }
      assert(Number.isSafeInteger(scan.maxTime));
      assert(cueValues(scan.cues).every(Number.isSafeInteger));
      return [0, scan.maxTime, ...cueValues(scan.cues)].join(',');
    } catch (err) {
      if (!status.has(err.message)) throw err;
      return String(status.get(err.message));
    }
  }
  const result = await indexWebm(new Blob([b], { type: 'video/webm' }));
  const projected = await plan(b);
  if (op === 'D') {
    assert(result && projected === null, 'KD3 fixture must expose the corrupt upstream head');
    const indexed = win(new Uint8Array(await result.arrayBuffer()));
    const ebml = await header(indexed, 0);
    const segment = await header(indexed, ebml.hdr + ebml.size);
    const seek = await header(indexed, segment.start + segment.hdr);
    assert.equal(seek.id, ID.seekHead);
    const firstKept = await header(indexed, seek.start + seek.hdr + seek.size);
    assert.equal(firstKept.id, ID.timecodeScale, 'upstream leaked an Info child at Segment level');
    kd[2]++;
    return '13|N';
  }
  assert.equal(op, 'I');
  assert.equal(projected === null, result === null, 'plan projection and upstream Blob disagree');
  if (projected === null) return 'N|N';
  assert.equal(result.type, 'video/webm');
  return projected.join(',') + '|' + hex(new Uint8Array(await result.arrayBuffer()));
}

const output = [];
for (const [i, line] of readFileSync(cases, 'utf8').trimEnd().split('\n').entries()) {
  try {
    output.push(await one(line));
  } catch (error) {
    throw new Error(`case ${i + 1}: ${line.slice(0, 120)}`, { cause: error });
  }
}
process.stdout.write(output.join('\n') + '\n');
console.error(`KD1 saturation ${kd[0]}; KD2 exact rounding ${kd[1]}; KD3 duplicate Info ${kd[2]}`);
