import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';

const [copy, casesFile, wireFile, answersFile] = process.argv.slice(2);
const source = readFileSync(join(copy, 'src/renderer/markdown.ts'), 'utf8').split('\n');
const ranges = [[209, 211], [213, 301], [306, 318], [319, 322], [371, 408]];
// SHA-256 per source line at Lair 08544590.
const pinned = [
  "615d751f7014eb1c484a307085de56d223ebeb5d4b7f1357d6bc54888180400b",
  "cf36c7ab3358c3b277c512302c9ef15fa809ea88de7122f5a647829ccff2c03b",
  "84e4e396aed424e2e6269cac5eae2085eb8918ecbaace5153ee2c5b61c9113c7",
  "e7f86484c02dd51a8808d37bf30e2ed95ead01e469f139fa9b31d80ca1a6d96f",
  "c09748a30c35cf8404e56a131181ddeadc4c0144807a27afb8ee4f1310cbac28",
  "6acd8e65a725b76e9c06686f67169fa3bf2262b8a8ed8daf5e12e6a7c665509b",
  "9fe447d5f2f47bfbde31f7b54d8736dd07ad02c2377ec73cba74afc66abbbed1",
  "f4edcead43d36b71176897f5616467f7ada14fbe2b7423759f1f96d84cdacda5",
  "4d2fe1287694105be8592af489fc96022f8805e489f9d16d3203d16c03c4a718",
  "e03e0e94bd9c01779e3441f2627155d348c2f8c29d387e448c21ab8e777eb55e",
  "5b7108cc71b6e345e7402f979b24fd34accd33523c463b260508fdb9b0c559e1",
  "0305518379df96adc84f019bf32c8adc5d504521108ecb5d5224fb1202ea8f0a",
  "737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20",
  "5782b503ad15b758f75b2076b6595bb6ac16b5be6d0d97e5b5b906565bf98958",
  "78770fe3afaa271490e68ae0ad3d0a15f22a57598ffa35a5ab765a53b3a07a2b",
  "e0ca40eedca633cab0a9c02ef54bde7552e0a79960c4f0b57720b8e4e5598858",
  "b3f186d37ce6621ea69e3eda0db058ca2d5523fea48b255cd61acf118ae45d16",
  "295679b5324be45f3749d6552b89f1733a32663781de630c1c26a1955a462948",
  "f5a551850cbff388f6d731c0eb47b22169b15aca966dcf8469a3bd09a5ccb816",
  "c5aa9dfb4586bdab3a3a48537391df2a4ff3ed34f97e703bd32e9a92e9bcfc66",
  "75bffd7a8b7c4df9f2d26f2a54ba0af4b1720aadc279f9ba5a0b68960176085b",
  "74e783b7c65ead855d0b723352f56910b9be1b724c674dafe611d6fe35d8f785",
  "9ebd7d3cf5d860d537a4012b69390b223474718193c542642f8c0fa760a272ad",
  "23a9b5a60536b634f8f2c9db002e5f2d1eb8c9f98abf6f565f812a5f7bc6e099",
  "63d946a72294e2c86de3a727ca6dbdb6e4bda70a2576c88e19c35c4121eed65e",
  "0b272e23ccd141f37827a9687c3055c8507fae2718209aebe824793b8ee23291",
  "efbcd6e239665ed7b932efe3168c12013445e91bbd54b30a4040cbd7e9d462b6",
  "ca30dffe0b7cceb84778e64a1c50a28f89ba1a5db972b2400f4ee2e7135c05c6",
  "31120866b6dcbcda0bd8e796d515979ddcec12816734ced2a90796f765f8e045",
  "551a661a07a4029cce9f23a9f536d63e12fa5f40bcab3cb9fae21eadd2b8e04b",
  "8668471ad71697fb16e43e441fcc43fb292990d5078a43280fa928a3656b0890",
  "77e37e2069ca7967b66ce19e652301576f1381900b73b19ec7fcf755d65320ba",
  "433a98ecf9bc771042a6da10dec32ab5caaac24d6c328307ba3d6ca156292b4e",
  "818c486fda32fbf7f527729cd4ad4fdb79b170b442ba08bd274e8ba2419246e0",
  "517675274a51075ae3cec0ab61cff938bfef9acf6fb215c635531033f5765720",
  "040c41935025b96604e84893e37e5895f3d902dd98e444322cdb7a447f26e17d",
  "743e81f0a9c2685aa6e615600bc7c536a5a3a5267de8444a83e1197f26c9f51e",
  "77ff6c2a7228723cb1881fad6136368c74cd67ff41aa4caf4d32901df4eb6f4b",
  "28d86778615f6af47bb1bc4f40face756749768e5111f114cfa234a5060c25af",
  "7b80353af3b04fa6ded6b92b1d4ea4b29ca4607744ad0a3763d874472f37779f",
  "c73fea5d725cae7334f998faecc347f204e1576580c16ca142b2209eae912743",
  "d60e1205cb82543f568564fcc69e080bcc34a1ff9633c73fa1dc2c99276c9ce8",
  "82779a2e3f616bf0ce4707e4c544878da1a6f8e444d1a256bb99f3ec7c91eb2d",
  "28d86778615f6af47bb1bc4f40face756749768e5111f114cfa234a5060c25af",
  "d32a036e03f43c36370d76155e30c3ed70d9df89be491f0ef042ab431b1968a1",
  "66f0cdb765e1803c02a782515288b4c6be7f174fbe1bb95c5c7dc6133e3ff84b",
  "9153e11a7abe177f2e6a382ac0c23733509eb6f7756ba93cd472446abfc7c6b2",
  "28d86778615f6af47bb1bc4f40face756749768e5111f114cfa234a5060c25af",
  "46ee0afd2e839a779fad6c0f56a957325365ae50e6af6c819651345cbf0bd63d",
  "9daf497268a2156c9edbcb53a4d0fd1efc97996cd9ee30c61d147ba41c22dfbb",
  "ec966ee3ebdc3e4c8a7132d4e84c5da06ce852c5d61c6c079a8ae5cfc05a6ef6",
  "e094aaf0fc419256e3d74509d546fc03a97abadcb456838a01de3647e9c5575d",
  "be70c860f5e380917af11c1c09142c1849dcaa02a5849e176fc44a02a499fd23",
  "28d86778615f6af47bb1bc4f40face756749768e5111f114cfa234a5060c25af",
  "0caaa4680dd0b29fca8fede3c4e116ddf2e41f50c83bc709a1e50f636040e28b",
  "c0c80837784b5c54650a7c948b2923072b3c7f382d0db9fd75f4ef90d89b04c0",
  "c51fa1f19b8b8e1214b3d65eb6f6ca613f79358c393c36af9ec71d47da1358ce",
  "b158f2c6d59f63937d0d5800ca481c22d915f5fbd0aa224ebbd22b46a2c0bc72",
  "5bba29597ae65e939c84ad95728eece6f6b37e55b98cd2294a671cc307533e94",
  "ab11a3ccfae9f0e98c39015fbd6d5daff475ea9f977a09f26f9a82a7cf5e34a5",
  "f61f5bbc379fd349ffd484746f91dcd132c4bb0b0a919ca7ec94604bf9ca2435",
  "aad35ce54ed35b983d7d350673e358a29027dc54e080323b7a451876ed6da111",
  "38b7cd5f268a53195ccd9ffa0caaf9aa35de50ddd30125c08b01af93b73779e7",
  "ab11a3ccfae9f0e98c39015fbd6d5daff475ea9f977a09f26f9a82a7cf5e34a5",
  "24e9c3e34230390168e422327f50d6e48721fd664c3c18cdf59007082273f042",
  "77b77bac7d8fba05646f0e781eba248a9bc86214ad40ed66945bdec9dbcea828",
  "9b9165e443d7cd023dc7957106132f2f392ab0c5e155bcec2b5566bc4ed89bd1",
  "179b66f2bfd82d754bd4e13559178b7eb77455a86ddffc26f89dd199088816f2",
  "28d86778615f6af47bb1bc4f40face756749768e5111f114cfa234a5060c25af",
  "737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20",
  "147653f16523585f2cc0459d6fb239fd1732e2314510425535055ce53fe59e82",
  "da5fdd168cc19e84a24c1b9451345b8e28a8695ef44fd7020b24ee6aae980b79",
  "5dfcf799f5afc775b17b5aa19b74ab043eb41a208b48060c4ef6a44725006c5d",
  "141a01691f64d3262bfce4125685b25022e20b6fdc49ffa8e58f721d0be87cbd",
  "c432c006de649f3b182d957c6bf47d515c20c97edf9082e9b7477321cc8d6b98",
  "ef81b56508173a848a159ba5d1cdef288a7718c403816268339321e5a929f77b",
  "bd685f86b1de15c242614f19c5f784b6bb2d963885c01ac84db62c838b085f4f",
  "1faa0a52871ae4512cb5933f1ac785db11778d8fd06e27286f5ed056d0045b5c",
  "3dad153708f25a893340904b772187980c1c0f5434c6794809d4b4d87a7880ba",
  "6875ddb407005244f988d340ee0650731df55be0d866dd46f5fb139a56144141",
  "0d64770a8e00e9e694e5f7a056acd00e6c85a2cb5c9a3f2dfc3c00fbe2ee5458",
  "707e78c8f2d3e61950eaac87d4b431049e79a1d41ee017095eb9242e0cef8b8b",
  "737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20",
  "eba76501d075e11a7d4baf01a50a38656f3a7d3f87d5b791de366ab9ddcb2670",
  "2ae08b4e28dda3438f5a090da2b85f7bd15eabd168e8312bf2154e74ed3faf7f",
  "e9fbf44efb9bdaadcd19f99695dca4b949decea02f28274ea9030787e000e2aa",
  "d6074c466e893b38cf726504e5062899e96a9e8860b8a348e3016ac196930dc0",
  "b97c456b8e39ca386ee7c7064dfcb27242058974d4cec877ac68ce906f0ed6f1",
  "4798d1e9322c41a6fc3eed985b3822bf35a93bf2ee0a12a3c94567b8fb8f67e8",
  "2a8648229dbc41acdac414dab1a10f494543751ce5d17c949e0798b72ad2dd8f",
  "aa9a97c874810c412f6f54393aeb84b8ac296c37049d0411911f39fde8f53641",
  "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2",
  "24b154e926ccbf7742c0430f3089c9a9ffd2511bf5f2bd352d0c8ef64a76ef14",
  "bd8698b7dc54b0ba7fdc1e438b6e2919e2a4eb4bc0ec4d3746e417c0f6b7363b",
  "0bbb9896f4a42d78303471d2e11e0c490e1048c5cd818c2109161bd31babcc7b",
  "5928a279839a8ba3d9645a7fb5a706d2dd2c106c68313c041f82e04ed571e07c",
  "13742f73e2f56ac29bd91299006ffb74c1a8a6aaf2e1104ad627e11b86ecaca8",
  "f0aa7cad20424ad605bfa4f4354b4839dd063a7a960564dfa8c1fcdbdaadfa82",
  "66dc1049142cf7fd3997fdb24ddcbc155b2c50f03446a22e60f6fb6e54cccd1f",
  "e6790e481f7131f79f20b8ec059109f158680aba5d154a82871eb497c298a005",
  "35131b9dca12fd02f5b52a6deabc026b7d5cd591755b9f19209c53fc6a288eb3",
  "2a44168318e224e1f830fe9ab620aa00dd4f7b3fb19ef4399abf59593cf0756d",
  "f61f5bbc379fd349ffd484746f91dcd132c4bb0b0a919ca7ec94604bf9ca2435",
  "d32c73aa9040bee30461f9e0d52ed6bfaea536082cd5159d33a8dd2edd304984",
  "58636dd91683339092f700bf39dd97cef08ab7e1a75e5ae24bdc7de2ecf16d40",
  "5b5b9a1341b3a5a13deccbe99b73e75d452f6ead690f88468e5af034b690e480",
  "e906743d59a7eecce4a9824119130b59f598ecf66d33633b4b561dc5d4a12bee",
  "474d27c728889af06fdcf0e830957f79a46acf5c0acb21ef755a0c5404fe5959",
  "4850d4a1e46cb9a1406add999576fb313427496d8cc4540da8fa063a9765d33b",
  "045b674364e585b94d36c7a344aad222184cc9eb1fa16190d3386e800e518cb3",
  "b578295445209cbe2732520e75bb4efaaf7ea11776695b44e2614fff27736da7",
  "703ddab2e75c975e836af48ba56b8e95dee2945fd18056f1370bb782c201901b",
  "51e3ad9f0a6b7470ee57737c85626c7c9cc4defaec7483a72ee5d8998fd9debb",
  "9fc8aa9d4ee08238284bde8e66e2623ff14ec90a0f5a257b5553c83d5f311af6",
  "c74532db9698a80ccf19f0a38dc2959f7473b5975083a523e69567b406b29847",
  "7226e6da27bd7b1e24c5b1ba572e5d684d6462172c1fa87fcad470f116bfa3cc",
  "efd6e16c91c88270a0e33be72ebd4cad10c54333ce59668bed005169c7e96574",
  "2d6f80fefc5f8d9e14e9dc22bf3dca7b2e2561ec48cb61774556d5cc37dc663d",
  "658c95cf3cc55393569e3fdb07152a604fa18e0e7881ec8131bcd68c5e3a47a1",
  "40ad9bd1fbe28320c8bd4a321fcf2be72ff8d3b1dc14e282f3832de265745633",
  "ebf0263e5e984dcef6eac91fdc5ca20bb4f4047826b9a8fe5067a271675eefb9",
  "7ed303af7cbaa17aefb43dd7ea4038e2c06455278da828911dc290eddef28ee5",
  "2da42e32286ea95e1f559fef12f76d890cbbc89d2dec8a56a3095682cac53bd0",
  "44660fea54c1ffb777c003f3441952872be64e1d7c4c68ed3340cb4c6b50c9a6",
  "33eb87f4361e87e941542645bbe685c8905c50db6020c4cedfcb621e5c71b84b",
  "32f5727b8845a72a3070f77309f0192380f805daf4f7b879a4d56fecc42181ed",
  "28d86778615f6af47bb1bc4f40face756749768e5111f114cfa234a5060c25af",
  "737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20",
  "681b761defcb74fb266b4a41ee1f8e706dad4359d19cbefeea5109f887d5edc5",
  "dc1a387b9cd47f22932ecfb032e97e4fb168177c1707269b38324fa8ae9b4017",
  "4cbf7e0931049a81fad69652228006598c98d6c114ba4dfe5c22b90de88dfec4",
  "2f7c7cade6e24f091792bc12abaae11c9dc8b09ae4b9313a73567dddbe0eddfd",
  "808b9afaf64c825eb494993dd5afbc06a8266e8c49aa9fa226e359642b88ce3a",
  "e1cc82dfdfee44d7552a5a9ae72cf36f98b0d093f9487d766bdac964c548acd6",
  "45e1153a4a62084a7ddb8603ec29c51ed08d96d474b6c8c145b824db5b8f61f7",
  "6c7f57333ddfc6b5ec91f7bce8a0d1e282769d0dbdb69b2cca95b4a2e76e3b21",
  "c158eecf3d7d7c3e6c79583f75fbd68f1bcabba830240fa10532572c75b8a8a7",
  "28d86778615f6af47bb1bc4f40face756749768e5111f114cfa234a5060c25af",
  "737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20",
  "387372fdcef976833ce63f93bd370e4a799ad9bebdf01660711b35a2db845d9f",
  "b4eb986ffc817cff9b6fcdc1f9ab61fc46c1b0a90d121202a1096e6c75787b91",
  "b6e95d86a884160312b48f8120470c1b0d53d98c0e03ef8b3079c94f8eb668ab",
  "5f4bbb69a9e881441a36238773aa9dc0ea190da1fc30df7785e6b8732ac2f4b4",
  "987f3fb7bd5a0b6c420e44825a2291930eac9877b954bafd0fa63d2dbae33b80",
  "5efc02444954bd0c65bd6ed429ac00353e77e16bd4a84351827bb298665a1c30",
  "abed71c988fb1b7e6565bbfc937dabff633429239af0d6cc3840574f346d3d0e",
  "d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2"
];
let index = 0;
const [constants, read, start, prefix, tail] = ranges.map(([lo, hi]) =>
  source.slice(lo - 1, hi).map((line, i) => {
    assert.equal(createHash('sha256').update(line).digest('hex'), pinned[index++], 'markdown.ts line ' + (lo + i));
    return line;
  }).join('\n'));
assert.equal(index, pinned.length);

const counts = Object.fromEntries([
  'moved', 'keepA', 'keepB', 'keepC', 'revert', 'quote-title', 'paren-title',
  'angle-closed', 'angle-open', 'angle-double', 'angle-single', 'angle-paren',
].map(key => [key, 0]));
const hit = key => { counts[key]++; };
const readJs = read
  .replace(/function readSpacedLocalLink[^\n]+/, 'function readSpacedLocalLink(src, open) {')
  .replace(/(if \(next .*?\)) return null;/, '$1 { hit("quote-title"); return null; }')
  .replace('  if (moved && !keepA', '  if (moved) { hit("moved"); if (keepA) hit("keepA"); if (keepB) hit("keepB"); if (keepC) hit("keepC"); }\n  if (moved && !keepA')
  .replace('    end = firstEnd;', '    hit("revert"); end = firstEnd;')
  .replace('.test(href)) return null;', '.test(href)) { hit("paren-title"); return null; }')
  .replace('return { text, href:', 'return { text, targetStart, hrefEnd: targetStart + href.length, posix, href:');
const tailJs = tail
  .replace('(text: string): string', '(text)')
  .replace('.test(line.slice(angle))) return text;', '.test(line.slice(angle))) { hit("angle-closed"); const title = line.slice(angle + 1).trimStart()[0]; if (title === \'"\') hit("angle-double"); if (title === "\'") hit("angle-single"); if (title === "(") hit("angle-paren"); return text; } hit("angle-open");')
  .replace("  return text.slice(0, lineStart + start)", "  capture(lineStart + start, lineStart + open + 1, lineStart + mid);\n  return text.slice(0, lineStart + start)");
const oracle = new Function('hit', 'capture', [
  constants, readJs, tailJs,
  start.replace('start(src: string)', 'function linkStart(src)').replace(/},$/, '}'),
  prefix.replace('tokenizer(this: TokenizerThis, src: string)', 'function linkPrefix(src)')
    .replace('const found = readSpacedLocalLink(src, image ? 1 : 0);', 'return image ? 1 : 0;') + '\n}',
  'return {readSpacedLocalLink, linkStart, linkPrefix, withoutOpenLinkTail};',
].join('\n'));
let plan;
const {readSpacedLocalLink, linkStart, linkPrefix, withoutOpenLinkTail} =
  oracle(hit, (...fields) => { plan = fields; });
const wire = [];
const answers = [];
for (const [op, src, ...input] of JSON.parse(readFileSync(casesFile, 'utf8'))) {
  const bytes = Buffer.from(src);
  const offset = i => Buffer.byteLength(src.slice(0, i));
  let args = input;
  let answer;
  switch (op) {
    case 'prefix': answer = linkPrefix(src) ?? -1; break;
    case 'start': {
      const i = linkStart(src);
      answer = i === undefined ? -1 : offset(i);
      break;
    }
    case 'read': {
      const open = linkPrefix(src) ?? -1;
      args = [input[0] ?? open];
      const found = open >= 0 && open === args[0] && readSpacedLocalLink(src, open);
      answer = found ? [1, open + 1, offset(open + 1 + found.text.length), offset(found.targetStart),
        offset(found.hrefEnd), offset(found.end), Number(found.posix)] : [0];
      break;
    }
    case 'href': {
      if (input.length === 0) {
        const open = linkPrefix(src);
        if (open === undefined) continue;
        const found = readSpacedLocalLink(src, open);
        if (!found) continue;
        args = [offset(found.targetStart), offset(found.hrefEnd), Number(found.posix)];
        answer = found.href;
      } else {
        const [lo, hi, posix] = args;
        const href = bytes.subarray(lo, hi).toString();
        answer = posix === 1 ? href.replace(/\\([()\\])/g, '$1') : href;
      }
      break;
    }
    case 'tail':
    case 'without': {
      plan = undefined;
      const after = withoutOpenLinkTail(src);
      answer = op === 'without' ? after : plan ? [1, ...plan.map(offset), Number(plan[1] === plan[2])] : [0];
      break;
    }
    default: throw new Error('Unknown operation ' + op);
  }
  answers.push(typeof answer === 'string' ? Buffer.from(answer).toString('hex') : JSON.stringify(answer));
  wire.push([op, bytes.toString('hex'), ...args].join('\t'));
}
for (const [rule, count] of Object.entries(counts)) assert.ok(count > 0, 'Missing coverage: ' + rule);
console.log('Node 08544590: ' + answers.length + ' cases; ' +
  Object.entries(counts).map(([rule, count]) => rule + '=' + count).join(', '));
writeFileSync(wireFile, wire.join('\n') + '\n');
writeFileSync(answersFile, JSON.stringify(answers));
