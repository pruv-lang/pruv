import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync, writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {join} from 'node:path';

const [source, wirePath, seed, randomCount] = process.argv.slice(2);
const path = 'src/backend/engine-keepalive.ts';
// Lair 417befa1, lines 8–244, one SHA-256 per line.
const hashes = `
e12d08f3ae80200f22522848a21c129ab5fd49793cd91ff7efc7803438b1e373
312ec18054c11ed8b484a7b026454d9959aed6d22d9ef6e457404bfa19a75aca
7e5a05a3e42b85c5aa128387cc8bfd376aaad951ee6c4e7f48c5c7b12d8216de
c1ea4c0298c591ae3e53819c07c23b3b3651ca65b9aff0166f9f671fb1d4101f
9fbc863d948815303d6c7fd27cb86bfa524e3b32f22f2ef69b10bc7cbecedc76
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
c3bfe200536be3a24ada0b3dbb5410d7b8560fac8b9dd6876c604806ccaa87fd
d5ee3b54a78a6244b1622aa0adae04a41fa7395c13fd1422d79604c00e9a2b57
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
e35da09c9152cae4ab8470aece6718d0a21db421cba65234ace313ba4a523586
cd0e4b7b44ce47ef3ba047b9a2d5b8f79a5e0227a35cb4ae1f685a4b10b5655d
45339b40a52e458219127f3488f8e328a4ed9dd69597982e06e9d4c4ecc7558b
03764953952e13bb713e518e21f135e8139f07dfe2f689b85113c97a0ae9c5c2
6c7633bfd29237057db54dd3c8af810ba0e6e9bd0cf3ce6a53fe58708e0b91b8
7b5799561c3e35609621561f80a462231d8f194c878b31599b4502e8c4e9a78d
6b58d298f59396f0c8aa36d208e9f385d6458800747c02cba37a5105e9af6519
39c81092f803f975b8eb1330f6dbc28fec9ec4f4c7d367221c6a43ea9ae8826a
1d5deab0f87fd50edfda2bf8ae66ed75b36c4a7d47e0dd30597d318c2541dfbd
c366f82463b69c4663ec73021c2651eaffaa6b836071057b1772ffbb9e88d653
abdc3d4a66e49ff979991403e7227a0a084e92c2f1aced4915e0f237dc2bd7bc
762f6e031aa720b17793e18c2ce353d4ed6f43f0760499267a793ca159c62391
627ca0b5d1f628da8440f8edd8e5f72924a28e957ffd6a2783f17008bcbb0234
b0eeb9e8f6a9a172e9fd859f352ac0816db6742f4e5df865a9c3139917c8f7d8
694b112a23763cf333282d06b9c513d24763800f60c28fbddaa12e2e703e76b9
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
d3ca1c06789afa7eda3f2be19f2d0fe51a2ae393d2031a9c641fd90cc8beb9ba
c713bad4dee0dada1f38fdb05b9e2cb8e84e615520caad6d1e0596967652592e
8fc8bf5d767ddaa66c60ff7151dea42037b9ea1b5b3cf2558856f5ad27be2e47
0d15137ac1f659f2aaf35823874a42ed7bd5a9371e78b230877b25623d0cd4f5
81ef17f65461e3490bdd8e9fc21eb20075ce5aa71a3ff3ce2b9a74ff4f5eeba0
fd962a6405c8e6752baa3774edd2e2a07a9102e485a1daae1173845110d6dbf8
ddc9786d57163074de8fab0e8dcd3e64fb587f1a9d3948e4adc173edb5554c7f
ed7b77aa795a2797253a09db524756d06e3c3b275466e086d37a0b97c161f809
03b72b52fb9bdc26752800940d2ca0ddd0d50cf8785076b3facac9a5dfa2282b
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
79380d35be675a365e63a1c469aa22794d72cf39121feec30c7e51dd1c37c7ec
d78f9d353a54b3e6cf20454a2ceb8b440ad94ae95a491046f88338cbee47978d
712475c9fe1a1d552d8d90adf1565171d865dc6d58b7f6ddbbbc19f223ed17d7
0d7427a5b8a213e515174ca9a1e775e46187128e5808ab3f2944e9429e392381
eb4669ad21d74c9d6c9b163a67eead67e68141c5b341ae31f3bd1ce3c13fd41a
70f033f865755b22c57797b6b3fd8cb328f2730e2e4962bf56a65951cc81a2f8
74f69c08254114ac5667f23d5164ed786612b2defbf719f31b1acdfd16b2e693
544bf110ff43c38d327e07f1a682ba4844e67cd84af04cad8e803f9a6df0c139
5c0254acd0251619029b7742ce33ed692f1099571cf182117eb4e87b71bcf031
e7b506525dea1e15cbd58277f8bf83e94afcdd91d02ad6ef4a6b0d32ea2a1c6c
1b7ce5091f99ef260fff87db1465d95fe7eed8967e6e2628d54e906a654aa6e5
67ae58c821d81b267ce59ea21a89f011d367ac5b0776e56da1446bcfba956c00
d22814a1eb21f246e839f0aa6bf4c518b78ec77a02b2ef608dd0474c0221f3b9
07afeb2d314887460124498ce04ce925685c5e91b31bff30553d86330082de49
dccadd02583a6704a2f0d703d910d95b7a37021ad13f4a308ba43719b55ef7b5
ae6d63c8a6aa8cab71cd4c8526d33cd0a3c1e44b438fbc994f62c8ae44c723d1
e7b5f7bd0da964a4eb25801af0c07c66c768f55d7671c404da78b5ec0974fae8
8918205c87aec718d8ed26668abe0962b53a36e38887e5434ec02d59639e3ec1
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
9be54d314a2ab61b0121aa6f491afbf75bd6a13ef696e3ccb562d3f78df45575
a998c4f45c347858a6d3332d71fadc276d7ee93c2f1c4ac832ad05b8883a006f
ea72abfc6eef8c2155717cee716163f6132229e609f44a1499a4744b5d81f308
981123cfd30d844870f35151e58be913b46fbaec765cf9ff3e5325ba0951798a
e38ab436847f587418b8be774178a9d9bf04b974ca236cf1b987bb9f7851f0d3
382667d22762bb2c96897e80088ae0355f07b8b323f6c1185df21692130fb776
8efe513dab5682253f20a810d6cc8ae29754673f95c561519e74e78eb2efa419
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
adabea771cbf422b4f032cfee63346e27fdd91405a895e13738899efa4cb6d60
4b2742426cb658148df8c1d2354f8be2e63a8ac44060a39e2f6a1ce7c4f62ab7
60668d91420906341eaf84dc89e7b2af268d71e600caa58d88127e1419e858ea
36f4d0d410c04bd72bda3a7d71605d062d01fbe983da79d410311d91bc40e0de
05ac0983f8138733100a890dc94edd123bfda905db32e192ede9e487b7b57ca0
2b22233e7ff8dce981c2412d7810318ff2d004a6dab5527e73aa952c719fc743
5c0254acd0251619029b7742ce33ed692f1099571cf182117eb4e87b71bcf031
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
d24933e8740db51468362a5aaac177f201411815746d416031ede8dcfc3d3821
0af23b1f791c31097132f4c5f31bba2fb04113feaa8de809be8953886b1d4a16
5d0ee87c1356c27f082e915f946ff70efdab79dff91dd4ebb968880fac28f459
28d86778615f6af47bb1bc4f40face756749768e5111f114cfa234a5060c25af
54ac500c1eb633367d22f44021494458ea513b4a4e97eb7931c4216ce9058d4b
5c0254acd0251619029b7742ce33ed692f1099571cf182117eb4e87b71bcf031
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
72e19cee5306ca27a9db8d834ad18c5d5ba44b658d552bc3c98c7ca515ca231f
0f6fe9c4d3519ac477b78f5c41b529b1ee737f40a2dc44d74a67fc30deeb4056
e0104054a7646e7e277711fc8c9dd7859862632b40938918d63c4406564b000b
925b3c16c900d88d0520be53ffd4fa7ac17b1ea311b8512098d869b50d2d576b
5c0254acd0251619029b7742ce33ed692f1099571cf182117eb4e87b71bcf031
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
0a366199926b05d60ca7b02086b28b21b2acb3d90969db3335809da1eab06ffa
372e18666c9b7749acdf00c37fdd5bb15994c5f049caadf5297012c8da0bacf9
423c1f1e23564092e663ce2e8f1f4e96c8c847fcc672bfbcfe99349e01f649d9
84d5089fc4634319f8359ca1c5d220f6088825a02cb27f3de8b90f939eeab435
fe3035184ec74b567c92a44b3cce021856bf8261e68d9c1fd73c874ed72353fb
806a82fff1d61421577a302b4bd57d825c4854e66ff7778e6741b7e5b9082f2b
e3a469e2c9465def38166e2dc8cc849b221857760638711f71817f61af494700
6dace697c1252025592766782e7d21fd22e0d28acfbba47ce781e0a46ea317cb
272b8f291d17a2aee6cef70a2d2fa943bc95ca3ba02d730bbe5cd658548db337
275a923163c40021b18d55557a9627fd01a87b44bc2258b504d65c31f5e06a9d
8f6df25c36d4839b38a169aa30401e5b41e1cfbaa75fd09632ca5f49dad9eae7
c413b2ad6ab7bf8b6a5e50af6945c225e627bfe44dcdce55a4a706676ff54f14
5c0254acd0251619029b7742ce33ed692f1099571cf182117eb4e87b71bcf031
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
955d76db8a04722f9c21d6d7d9f2c47e9facab4582769ee144bbf253680f776d
a323e4a2373cb841a18d38e146529ce257ad7f78f5db9ef9e9995692cfcfd666
16fe598ab4b2a025997b3bc52bd899bed8234bf8c20852cf12f78d276e9cb031
5c0254acd0251619029b7742ce33ed692f1099571cf182117eb4e87b71bcf031
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
a4e1b65410fc14962541d06e9bc2130e1c08abe17c2a98152b6bb9f1289432de
04091c87927022cc0480db3f7bb51156c9d92ab57a8f87e7e776166438ea799f
dc773479bf3204948ddc32aa972c698bbf6f7574f0e789550baaf69815f456d0
3f73bc4488a7bc18fc34cd40570f994c24ec517888e452a2eb39df85d84ec21d
5c0254acd0251619029b7742ce33ed692f1099571cf182117eb4e87b71bcf031
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
e935b9d16fe438be56d73a20f242b9d2c395d49249eefeaf4b88ba000887aa99
ff0e2060a0443b3df8aa7449068e5b8a8f37d7d29e0903bfc9b16e798761cf43
5dc9e9466c52c9584ead662042264e51d9eefe35a841d5c6bc53cb41719cdca1
4d990b2f5c2602e0a40074cd82e3e7df72431a21dea2d6ccef4e377707076e0d
7f757f89a0495a26b60cc33b2ad4653654db8cdb3eca355ee98cc1a5a72706fd
5c0254acd0251619029b7742ce33ed692f1099571cf182117eb4e87b71bcf031
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
16766aa3913c819cde85614a0ab8d5eaf4c462b970d03d6d12a35f0d9150827b
3b82e56f52adf8af0431bc2fd5b90ea2f50af3edb48a34f779969d742352996b
12780049dcb76e4c54ce5667ae603a8ed52d6150bc5f33280f761f58336338d3
9444efef9adce2d357937575576cd4bc236deb3a144cb0d9e67d98dfd99782c4
99d1d0140ef04d28345ea2a149dee5275a55dba4ec111fa199a0f04faddf4e48
c4e49aeea1e8401bbc91b27ddb5afa2aaa4ea8ece321ae2680b864ce88e42639
8dd05e8ba01df406a55d3ad486352dac26f351e4bff883982ee4e3a0572a4b6c
6e628b57e59a0d13f493e1cd92cfc57651bd8dfa52d2d20222e4f10b1dedcc8d
b7ac5532e7f1f772360be18bccded0b7875de642991767a7606d74e4b320e3eb
ffe0f421f28647c7a95f34f982129850f7d0c4fe64a22e12313f36f7c19ab6f8
9e5000dca9a14af585ef669170b727ea32ef4d1db2b569a2a1b18340093e17c9
08e6f81246fc984df5b6a0020148c11f8d387db6808f6ae7271a8085d8a19854
0a2e0f18c256dce7a0f5ec3cc1bf834c66a9383fba633011ea3bb1f41f7774c2
1aa93e3854688025b75e433846eaf3a0380cf0cc03cf3e9a834e202e5adfac44
8c55a0506c560b682b7df5ee6ffc8567a89de914ae1cb4989d99b6a38afbfbb3
d3a5d049a9f933b28fc79f6b8a84099affe2850d7e85718fcc94bfc45bc1ff54
8b7d747156482c0755c4d7603e78bd9e145a81f4affc57338d204090b1a6bd19
70ef7a3ecda7e93e50c81a556d0151970349168a1661c04724dde00635849edd
17149d3d5b495ca1a40ed8dc47fa3ef5bd9e38080efe106bb275bb26523b990a
c7ffa17250e4664da679ff7bf8cca76ff31391dc3168e18f3750f754d6bdf554
5b2141c4e124ae746c84607821595996ccec4d7923431b57595152f5b69eb961
58d0c809babe0caad13b4947f52f4cc2c0c70f22cd88bb3bce90c41d013f3f80
4f66868a3f86944c64183b740026f7a31ffd9989c093050d8690346eef627fdd
f61f5bbc379fd349ffd484746f91dcd132c4bb0b0a919ca7ec94604bf9ca2435
f47ff83266c98bfade5116c08befbdaefed498e0bc91a11553379e55c559e073
f5f8844e032510f6921bbbb67df640ee0619587c5684e2142fff65f98765ce2a
fdd78c403450cc6571522d782cde326a2d0209dff9dd40c67f5143d18b837eee
f61f5bbc379fd349ffd484746f91dcd132c4bb0b0a919ca7ec94604bf9ca2435
bbd7be682ca0c5148f85be913a1a87d5ccbb5e3930800d377624f1db32dc9caa
a486a5ae6b1c4b54d8b3a04df2f2c4f64aa18fed66830b99edd0310c10999e8a
46373112a661fbe1ccf8db59dcf6bc592f276ce232426fa2f21eca2e08b012dd
d32c73aa9040bee30461f9e0d52ed6bfaea536082cd5159d33a8dd2edd304984
58636dd91683339092f700bf39dd97cef08ab7e1a75e5ae24bdc7de2ecf16d40
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
a2dbc5f450673929631ce007bca8ac16c588d92ea08398b562100e4570fb21ca
a9c4d64640ceb41c781d307791b17828df59a1bb4c137f0eff2440483c65c834
c6c9a06156cd1b224046ea2aec1a00f92e9362b47393a598929d9810651e3a4f
8a36d25c41d7fddaf8ad5bee9f245444bb265d642ceb86ff7c652dd8b1093af8
6cc901f360989de15d9852fb5e0eced5c777331091cf8bd78e44ecbae3b54c7c
6ea1144a3c2cda301ef312a1e1227f2f47a10219d5034ca3ec02124143bbb6b1
f7cb3dde7b190f9433915f8df676928fc00ecfc6547bd8363b9bb93b5e63eae2
2a44168318e224e1f830fe9ab620aa00dd4f7b3fb19ef4399abf59593cf0756d
f61f5bbc379fd349ffd484746f91dcd132c4bb0b0a919ca7ec94604bf9ca2435
0dadbd0c515479739508f97562335e93bb742f19185b5b4be32b0a1c4bbf1d1e
f5bc9eb5d4fc8448b8bd079df200db4d24e352809ff67eb8a86128fc29e52d7e
6d8abf848fc60190eeb201bc49fb39ee45e1693a532bdc03c43214b21d7a2447
a4e7f929feb659016a800621af5bd8b9cc3b19c0d0819416fcb2e7a303bd4549
613ec645e7df4a6dc0a928db2ef57268a8a7d59860088025f74f9be70543a9bb
736c1eb3d20e998aa9a124f87799171057376bb07c751db02d3eecf8c053db1a
75c68df01dd549be0e35afed67b8bc2d90d2a660a7b57e628551745dfc323a38
c71be3fe26dd1d30ecf0331727b650f997298a9bb604a585cdd2b2af907a4f82
b259eec90aab0511864f022db3a6dd69ad39267c2f0d1f7b5867022e488ce6bb
ff6407161f16deb9be86b6d70fd084f78c46e34aa6315d31eee8dc656edd7994
8cb7fc2de7b3f5b2a9edbf916142df71a4928a9e4c7442934bc198e150d94810
a7c5d8af496ad5c79aafc3d5f037907130757cdda4557a36f74837d4ad250d46
152d11f8d157dc347a2151fd6f29fe5c2e8e567b98c12de82fa89a01cb5268fb
205e0d72c201b700d14b27e74cc3c8448bd7a16f8e0cf38f4ed9b3dba39efbf5
8a7ab158034dce96e6c39db66d17d45cbd466ca30e66c620ce0ea0f1a9038ab3
20b8fc3a4279e1344eb7e83a23cfe441b5c4cb02bea898ee6d49ec34cc30a298
27466c3a748b9b0aa1a2d18cfe3299f5014f8bf3f3fac06d0f203e4ae99b27a4
471c79e9104976506377c294fd19035e48c150ebf732bfb87f2428a64e75074c
eb5e5cbe7c88d6f9f16d6160251524d23b1c6884d3a31525f2563c7cd33e1386
f16e8bf6ead76673f826f295f4190a15465a3096b200fc8061f458c87d3b8903
df1522b6cd86050dcec11204aeb0b36086671fa57441fe30f0b7b1e56b900041
7fc84db935c5380b2589876343e384eb7ebe3256fde54fec81eb9189d3814c7b
2a44168318e224e1f830fe9ab620aa00dd4f7b3fb19ef4399abf59593cf0756d
091e62f026eac472310c96a6d1ca74ea9a6e6b6e46729081ba3037750fb0a4c7
1ad87220b0193f08a88aea7cc309eba1080975d80f1b5923a428b900a1366828
7c2d4afada774899cd6c7c3c67ac0fb44c25fbdf7072ad446c890ef5e0d099ac
f61f5bbc379fd349ffd484746f91dcd132c4bb0b0a919ca7ec94604bf9ca2435
cea95e2fbb1e33fc65f0ea33256c67edeae50bd0b7e07875c56a8a3796e80e6f
8355c1e4d1b8ea032c748fb3305bb4cba4bbcf3f4c263df5a9fa49e4e86663e6
d8ec3f8fe28d7d23c88ef42f3bcb984bd517bc1b30ac049a5bbe685d664da8b2
32b58617c06a6bd785ca7e20c18d15d26f6023835f1576d44f5f86208de64485
c98317ba9aeceaf7c4c213aaefe33af40ae83298f7b28366ec258ecf1e2935f1
b636d4355f013ffcc1384c6e22c3db9d6fe6ab44ef1bd8db521cb2ad26c1e3fc
42054db82c414668da76abb4277376c17ece9bef45610f4fa15eb5c051d6bf08
9726a7494bd555db3c8018a2eb6d1da4a8a6d066a7d4d1fc387acba8b911f42a
1d194d3687af32b91de41366bc4433b188b77cdca653dcf0e088eb2b8dd324d6
613ec645e7df4a6dc0a928db2ef57268a8a7d59860088025f74f9be70543a9bb
c360db57fc5ffdcab3cea1266b0cb23acfe0f0d6974bbb7c3407223699606e6d
6b829d124eaaed1bdd3e3d21ced9222fe566d5ba06990e2f0d5fc6b48995ba70
78e431132e0821a8daa43a3ac9ccaa423d84e5f4e3ea406d061505eea40211e4
e7d32fac050030a43c51b601e58365eff3d597837e0c9ee7fb70975dc2c51d9d
e67d0b8e820444397f8caf6220e0b122d6eebd5b333efac493f825c652f4eaf4
2568a407b88b9e93149d6c33143295dc7e2abb9b84ecbc81c40c70ee71416163
47dc9615613f57c302b7a0507459fa78e635eb81cb53a8aa8edc2f95ca3c2d64
4ee39afc2fd6dd8889739c9178dc6de9bd7e95df176e0a2b1cd1bdd0c17ab470
5d18ccacaac95c4b32742c685f8758f49552dfb21e5ff6e5adb6cbb94d8cd360
4ab3f8753565152461c796d2358abb551ff37c00127d0ac9e838333553f8ce06
67427b7789e14f0720403b33eb4d3937c744d0a4d56f68947495d318a6d23062
9726a7494bd555db3c8018a2eb6d1da4a8a6d066a7d4d1fc387acba8b911f42a
e206c9cb620591dcefff58bdc9eaa327b41e0ef8abd2ea4922bfc2a94233b746
f0e48af4b7cddc4305f0a5d7727ffcf0c4d066fcfc7098f36c00fd0282e60854
5d395ce2140708228401cf180f5a893d9dcdbf97ba3e0eb2713ab81dedd5b610
f61f5bbc379fd349ffd484746f91dcd132c4bb0b0a919ca7ec94604bf9ca2435
58636dd91683339092f700bf39dd97cef08ab7e1a75e5ae24bdc7de2ecf16d40
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
60eae04bd672c34145b36409c78de0c3e181b4391f42e96e4f3a8bd5056744fe
0a7db9d4a53016a17964c40854ba2c04d17ae7b7fcfd6a9d37da04388f43f39c
6da96e0c62a27c7707930114c97a334f428a5f0513c7ad9e3f92e963878c188a
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
0a58c54bfd12743c457aabb698b66ae5591c18a70d9ce97baf7d92b1900a3cbd
9d31642f1d813bdf4569e23d160c416d92b0e390c8defce23e47b6a0054d353c
ca21faa32dc44bfe23781abbc0ed98b53ce7d920e0abc0ab0e29637d57c91313
5c8a836fcbe31014f3bf98bd4ca440959485f20a8b32d0af40533ac221bc28bf
58636dd91683339092f700bf39dd97cef08ab7e1a75e5ae24bdc7de2ecf16d40
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
88c7d3cb112cc68d37ec268712e4fb534d1285bbc8fd2dcb6494fb1b85738a6a
5e824d176571b69eba1fc5ddf26f56ff672ef3ae37d3886a35476d80c9f7b810
564c06f1b1ea47275d9b5ce2f5e0aaa92e042a742f043f59f6d5531928013552
f7d0214d3ca802b05fd8f694ca57f2cf661032e66443b16c115a8f3e33eac8f7
33ae958e467fcc359f065d9ee37cd97d152d7160ca897f0a199e023d41fb82a5
e1e09f7ef1575a617e4d4586221b9a50283cbaaa927ff0a2aae3d564e963069b
8ffd2efdb9a5f2ec5382adb7cae5010b7b5f5a96379a0547781f0c53c6909d89
f61f5bbc379fd349ffd484746f91dcd132c4bb0b0a919ca7ec94604bf9ca2435
f93b030c9d9e78c0258f9a20c876640b2a591b435e19ca707fa232eb38dc7cdb
58636dd91683339092f700bf39dd97cef08ab7e1a75e5ae24bdc7de2ecf16d40
5c0254acd0251619029b7742ce33ed692f1099571cf182117eb4e87b71bcf031
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
`.trim().split('\n');
const lines = readFileSync(join(source, path), 'utf8').split('\n');
const excerpt = hashes.map((hash, offset) => {
  const line = lines[7 + offset];
  assert.equal(createHash('sha256').update(line ?? '').digest('hex'), hash, path + ':' + (8 + offset));
  return line;
}).join('\n');

// Expose the kept map for setup/observation. The original decisions run unchanged.
const load = new Function('setTimeout', 'clearTimeout', 'freemem',
  stripTypeScriptTypes(excerpt.replace(/^export /gm, '').replace('    discard,\n', '    kept,\n    discard,\n')) +
  '\nreturn {createEngineKeepalive, defaults: [KEEPALIVE_MAX, KEEPALIVE_IDLE_MS, ' +
  'KEEPALIVE_MIN_AVAILABLE_BYTES, KEEPALIVE_LONG_IDLE_MS, KEEPALIVE_LONG_IDLE_AVAILABLE_BYTES]};'
);
const {createEngineKeepalive, defaults} = load((_, delay) => ({delay}), () => {}, () => {
  throw new Error('expected injected memory reader');
});
const never = new Promise(() => {});
const scope = {sessionId: 's', engine: 'test', projectPath: '/'};
const launch = {parkable: true, fingerprint: 'fp'};
const connection = (facts = {}) => ({
  fingerprint: 'fp', threadId: 'thread', reusable: () => true,
  close: () => never, closed: never, ...facts,
});
const settings = [{}, {max: 4, idleMs: 1999, minAvailableBytes: 2048,
  longIdleMs: 2999, longIdleAvailableBytes: 4096}];
const rows = [];
const counts = {};
function row(kind, ...fields) {
  counts[kind] = (counts[kind] ?? 0) + 1;
  rows.push([kind, ...fields].join(' '));
}

async function take(mode, mem, parkedAt, age, parkable, fp, thread, reusable, revalidate, blocked, still) {
  let nowAt = parkedAt;
  let taking = false;
  let revalidated = false;
  const logs = [];
  const ctx = createEngineKeepalive({...settings[mode], now: () => nowAt,
    availableMemory: () => mem, log: line => logs.push(line)});
  const conn = connection({
    reusable: () => !taking || (revalidated ? !!still : !!reusable),
    revalidate: revalidate === 0 ? undefined : async () => {
      revalidated = true;
      if (blocked) ctx.block(() => true);
      if (revalidate === 3) throw Error('revalidation failed');
      return revalidate === 1;
    },
    close: async () => {},
  });
  ctx.park('key', scope, launch, conn);
  assert.ok(ctx.kept.has('key'));
  nowAt += age;
  taking = true;
  const result = await ctx.take('key', {parkable: !!parkable, fingerprint: fp ? 'fp' : 'other'},
    thread === 1 ? 'thread' : thread === 0 ? 'other' : undefined);
  const [, reason, seconds] = logs.at(-1)?.match(/^engine-keepalive take (\S+) engine=test(?: age=(-?\d+)s)?$/) ?? [];
  assert.equal(result, reason ? undefined : conn);
  const code = reason ? ({'not-parkable': 1, fingerprint: 2, thread: 3, expired: 4,
    'not-reusable': 5, revalidate: 6, blocked: 7})[reason] : 0;
  assert.ok(Number.isInteger(code));
  row('T', mode, mem, parkedAt, age, parkable, fp, +(thread === 1), reusable,
    revalidate === 3 ? 2 : revalidate, blocked, still, seconds === undefined ? code : [code, seconds].join(','));
}

function observePark(mode, mem, nowAt, parkable, reusable, blocked, closing, timestamps, maxOverride) {
  const logs = [];
  const evicted = [];
  const ctx = createEngineKeepalive({...settings[mode], ...maxOverride, now: () => nowAt,
    availableMemory: () => mem, log: line => logs.push(line)});
  for (let i = 0; i < closing; i++) void ctx.discard(scope, connection());
  for (const [i, parkedAt] of timestamps.entries()) {
    ctx.kept.set(String(i), {scope, parkedAt, timer: {}, connection: connection({
      close: () => { evicted.push(i); return never; },
    })});
  }
  if (blocked) ctx.block(() => true);
  ctx.park('new', scope, {parkable: !!parkable}, connection({reusable: () => !!reusable}));
  const entry = ctx.kept.get('new');
  if (entry) {
    assert.equal(entry.parkedAt, nowAt);
    return [0, entry.timer.delay, entry.expiresAt, evicted.length, ...evicted];
  }
  assert.deepEqual(evicted, []);
  const reason = logs.at(-1)?.split(' ')[2];
  const code = ({'not-parkable': 1, 'not-reusable': 2, blocked: 3, memory: 4, full: 5})[reason];
  assert.ok(code);
  return [code];
}
function park(mode, mem, nowAt, p, r, b, closing, timestamps) {
  row('P', mode, mem, nowAt, p, r, b, closing, ...timestamps,
    observePark(mode, mem, nowAt, p, r, b, closing, timestamps).join(','));
}

row('D', defaults.join(','));
const bits = [0, 1];
for (const [mode, opts] of settings.entries()) {
  const min = opts.minAvailableBytes ?? defaults[2];
  const longAt = opts.longIdleAvailableBytes ?? defaults[4];
  const max = opts.max ?? defaults[0];
  for (const mem of [min, longAt]) {
    const idle = mem === min ? (opts.idleMs ?? defaults[1]) : (opts.longIdleMs ?? defaults[3]);
    for (const age of [idle - 1, idle, idle + 1, Math.ceil((idle + 1) / 1000) * 1000]) {
      for (const p of bits) for (const fp of bits) for (const t of [0, 1, 2]) for (const r of bits) {
        for (const v of [0, 1, 2, 3]) for (const b of bits) for (const s of bits) {
          await take(mode, mem, 10000, age, p, fp, t, r, v, b, s);
        }
      }
    }
  }
  for (const mem of [min - 1, min, min + 1, longAt - 1, longAt, longAt + 1]) {
    for (const p of bits) for (const r of bits) for (const b of bits) {
      for (const closing of [0, max - 1, max, max + 1]) {
        for (const timestamps of [[], [2], [8, 1], [1, 8], [2, 2, 1, 1, 3]]) {
          park(mode, mem, 10000, p, r, b, closing, timestamps);
        }
      }
    }
  }
}

// Force an expired take at negative as well as positive rounding boundaries.
for (const age of [-1001, -1000, -999, -1, 0, 1, 999, 1000, 1001]) {
  let nowAt = 10000;
  const logs = [];
  const ctx = createEngineKeepalive({now: () => nowAt, availableMemory: () => defaults[2],
    log: line => logs.push(line)});
  ctx.park('key', scope, launch, connection({close: async () => {}}));
  nowAt += age;
  ctx.kept.get('key').expiresAt = nowAt - 1;
  await ctx.take('key', launch, 'thread');
  const seconds = logs.at(-1).match(/ age=(-?\d+)s$/)[1];
  row('A', age, seconds);
}
const many = Array.from({length: 4096}, (_, i) => i % 113 === 72 ? -3 : i % 19);
const observed = observePark(0, defaults[2], 10000, 1, 1, 0, 0, many, {max: many.length});
assert.equal(observed[3], 1);
row('L', ...many, observed[4]);

let rng = Number(seed) >>> 0;
function random(n) {
  rng = (Math.imul(rng, 1664525) + 1013904223) >>> 0;
  return (rng >>> 8) % n;
}
for (let i = 0; i < Number(randomCount); i++) {
  const mode = random(2), opts = settings[mode];
  const min = opts.minAvailableBytes ?? defaults[2], longAt = opts.longIdleAvailableBytes ?? defaults[4];
  const mem = [min - 1, min, longAt - 1, longAt, longAt + 1][random(5)];
  park(mode, mem, random(20000) - 10000, +(random(8) > 0), +(random(8) > 0),
    +(random(8) === 0), random(6), Array.from({length: random(24)}, () => random(11) - 5));
  await take(mode, Math.max(min, mem), random(20000) - 10000, random(350000) - 2000,
    +(random(8) > 0), +(random(8) > 0), random(4) ? 1 : random(3), +(random(8) > 0),
    random(4), random(2), random(2));
}

writeFileSync(wirePath, rows.join('\n') + '\n');
console.log(Object.entries(counts).map(([kind, count]) => kind + '=' + count).join(' '), 'seed=' + seed);
