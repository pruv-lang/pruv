import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [copy, seed, count] = process.argv.slice(2);
// SHA-256 of each UTF-8 line from Lair 2572645e, including the final empty line.
const pinned = {
  'src/logic/project-view.ts': `
2a992abdccbfc2caf379c9cc1dc4109d97c0c012548612e540a7f2e746bf6010
92ce4049839c3939900ba3c49ddf82cf5f1ff1139a83addee94c8e3e7fe07ebb
9268bd2b6db59235e0fbf8824d0a761f6dff8cdd9ccb951529c7419dd562b780
b948b66b151869151aca69691e9a0924fd7c9968decdb965866a7d53f6ea7727
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
0ff3b718467858e015fc7c25dcfe49e37457c6ba14fa47a4610aa15701dc6086
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
37d15a117009def6b205a9d17899384f1da292c7bd4a1ced41536816151892bf
5c7fd07be64b16d94ecbc89e46aa2fd2e6deb38bc296d139939add224c444f71
cacad978824fe996bcb458d3d152ee9c75bfab796ea6d98b4d3d0f7aedf8b4c7
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
8d64a30d9de151b649006a1d9871037ac5649ab6162ea5d7fd77c54fed07b155
4daafd7170fe3321f0ca44ab281e90b29c0af51e4920d70efcb793a93945a0a7
25c886688c99b34d78b75034f5b5280b9c9e2932f46417f92a6e002d6a3233f4
fc831a5cd6e2e17dc33b8830af5f3db8c2f72cc15ac39a7e094acdf48e0bd99f
d3f5ddb8b9b58a946efd6bc3ef3ebb76c5d56e57d0a239530011c0e309a410a1
533a9f1155720e5ec0eeca021f8c261af4cac8d334f12b856f2c8f3941a2c611
45477b9d2e1baf6726903d5e68dc3db1a124791f80d06f5d859b31a6f185a72f
619fd58ea8cc5a546ee5f30369ad21bf9bc1059c1ea8d090911557a4ffae8b71
b8e10af95507d3dbd76e8a49d63c858dca86fadce96b6ffd3cb7aea796446ff4
cd5e13459bdf9f0b957398b81bf0ff7d0374217638c3c2d986fa804d40f50007
bc45d20a31aebd314f679cbb3b27d0e20ffb81debbf00b62233d045c2e623101
7ad79ee9253ebbb5c6eef773ed01454311c9534c17f75ccf12258857a21a4bfb
5c0254acd0251619029b7742ce33ed692f1099571cf182117eb4e87b71bcf031
2e815438608608cf6db3772e838095e8608dc3f27ceff64b0e9404ff6f4a7d0e
bab721e6d4e2e4f164ffa14d75311c4ac62bffc01e8b3385279f6c8dbcba83a2
f0c80d0161744fbec51c903b44b653b5dd23ae5c12a21224c96ed3fd04f7ac80
75fd1ffa2db18e79b2764f9671ef117c88e263db4fa061ccbabb1f9864fe25e5
7b10b40c3c50fd0ef608106e014e6e96f2a5e18792980d42989dfbdca845288c
ec94512a0f68922bbb44347c0149c6bd5b5383e85df9dbe5301fc8e5f7bc6bea
64ab00c76c355bcaac32e24154c3df8ccd2133181bcf9c9d28208d2bd34ebf41
ede6981f0e7ca6223c82211674172ee2e3bb7c492d42f4bd4be7dcc7ce8930ee
2590a4c9315d1b3a8ba3658e604b6f1721a1730faf5402ac3ce720242eb1c7ec
9e20dc5b49ae678db4ca199264b3bdfa3385c8121704870bace4e8ee0419df63
1dfc693daf78869ca07e8e052ec12750303cccff1000a6dc1ac116466427421d
1dae2afbd2ce42d81ea46f6eb9251728469683417a34dcc5151172f572361a49
737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20
51fb4ec811fefce58641801582b690696ae0c7fc1a78ec4cae5333045dc40bb5
9a08faf1c116ae582b8fbc69d89ede1da6479d4766609a7d5b4f613eb73a12bd
eed80dac640ccce0a8916706f38739fa4577599f38c559cc06310e7407e03b95
737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20
2da2d7479fb13f8708330c2ed52220a988d7807ce98265d5930d89045f00d99d
fa19d4601b22f2bdf563e37ded115c5a83855d15cd188d648a0246d71f7d5731
d63f7805c662469f9e78a5f2f1ae698f4ffb9b9b24f6d10b298d03920be0106a
737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20
b9cc613b2e52bb31adcabbf92cdf2bd74a91d3894224e8c3959bc459357b1f8c
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
74145fd8b671b81321f9456ed94a2604e2bd02bb71ba91c797566a7117cc7250
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
95be5eab64115efab220326d133c4015f1c866ba19d65645572c98fa477d06be
30ed4301f329d525cbac895f3529f9b6ad69721770a9b309f97bb0f6ea647b5f
74b4f13c52b3221ff95822a15362353efb201589306c3c5ca65aabb936fbe505
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
7454f695ec9e39f7e62c2f705f2ad0197502984ef3095914abec0bfdaccabddd
0c9875766361274341400449aa703e7684fb7c8fdef0a40d4f163c1828316421
5c5a3b29154583ff5a469657512ff55270e2837ec881f8ab6302b1b25b813062
f733b982459b3d2d3d9b62372e52e6f277c26007cdc8a0171341b99f5d668014
fd9650c6300fe00a199d77a995fbd675ee98ac930ceffaf11e7b668679f1949e
674fc7cbb63651f69977d0da4c239d9520a0e555e5a1e170d6f6d9f5e9786638
d2e6c2519726caebe8fddb830de62c7249c6da70ac2b2cc7dc841a3b303bc18c
3d4491bc184a086821c3a835d7da93215585e0491b8edb20b4b156d711d002d3
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
400374f83afdac7a22f40c206f2e0a4a2d76cade0d827ad17d9c7223c0c32e7d
54f202814e5ec7ad738868b42acde2b519bbad2c0d6dabd134222f84be6afce9
a9fb8a22a088c67071f801f8ffc8a455244a762cc603b096bcfcc8e88f932ffb
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
3229b6345006cab1101e0b9aac3679d6a4b1c94554f3a5abbbc58f2599d37ec3
fa63497f525b5cf6c04d77f68964641cda50f5698c7bde6d58d55e1c219ae70a
c2e99de1e2b9f004720ff4ed06994e112d5a163a92b8a897f519772b6ec680e5
e75e6717d6f4a2b32c1dddf2bbfa5707fb202e1bf9f7ac3591aec11073001d2f
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
946205e8bc71551f3e964eed38cab1a4612d1674c92688df842f8507bc947584
930bd278a2ad85c111fbc0ddcdaaa936c4fa5680a53fee9df83bf5699798929d
ca827661571376c40566e1f8a24fd58384f5478e1f9afec26ba713efd636cfb8
27b7e9a5970003999996eb2282d62a2b828e45e334d65fa3f9e90da63cd78f9b
e6af679817407c605640585603b94d3dd20ced3f5f42170c8a2f34fd014c9c01
dbbbb8d7db25a0ca649a9e83d7d6d25cfc4c2ed2aebc1e7da073d0156d9e0bbd
737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20
f448cfa8e4b685a053965cc5e2522af73585ba379371f78189d6deb96f75c61f
e2999da1e7c5d8e9c7281d7678fb7deb13aa93c3c5e1654291a723fb7c9f2ffa
ecc9bd3914bbee0a17b2c2aa3207b5544a2052620ff81284e2d9651290ff1441
737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20
276abe0e61d3022a2daf1428fed908e46a8835684d145d0158a273bba74a7634
35c04c723014ca9f1098c162259098217a3454645b3663afa6bb20a8e8b6f94e
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
  `,
  'src/shared/requests/project-groups.ts': `
95b43552dbf878a33007d895fcbe09be4f66f5b807af3c7ed436069d6bd44d77
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
7b914b218b45ac5f09f27a91d3c45fc4e6faa77476d5a41765f585fabfd809ad
4d7b99ae5e0e3c615afa0caf9dda3d4e443d7511fd20d3ae46454c01386b4753
8ad1c279c9e42587f7369bd3ba1a1835550b4856965c3b303e650e78b268bbb7
daa9939a3f5de1183efdbb291583b4ca5fa59c9dba836f25b7c0de7f3c560bc8
5daa5f570d834930f9f451fecd1ae3ce5d4e5a114b55c7c16da178592f4babb4
b8571f8df65c56d9ded1aa0fb2be4db9173561f9578fac42fd9f9c2a03f1c51d
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
0a291a337941fbda9b540019d02e5ab63d99d4bf1f95be458ebaed35896cb7f6
9cda320bd98d128d5cbd49c4a4aced5e84cd55aa882d8cd1a87178d54d6e0a29
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
a562ec4516055b0577f2c00b6a9706f2772d5349c6918137c41d4bced713b63c
17ca7281c675ef5f4d5f7d05d569710ae484dec93961c3c6ec166b962552131b
052215e934eb5929f337c437211233543178713c2170e44321b3ba20193ce90b
b74a71ed765e6a83c6f80c87a13c25e4934dbca98eb79bd06260efa3c7530284
495e23d5fe7bf4383d61831fd39810187e361cb52929b70a3f61b3469477db52
0306885f1279d8de2e973342beba7fc03729e327ddae1ecf90f6a1c6557c2f8a
0c2cb24c64bc5209c05f7be77a4b74eec96f860aff0d4f70f74875804b035884
113386b665db746df7cef6c71ca8536bff6fe6900fd38e23d94830f8adbeb5d9
cc4e8d5da7f3eb5a9b3f6ec8b519880a6593ae59d66c0c8559273f202650f101
ffbdbb2e0e4fd975e70c9e492e887dda5d51a7b64e184415c4d559e0ffdc0a08
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
c42aad2f19c4017093dd6c74dd7e7301ebd4e5640c9a0f345dd2cba37cfe2d3c
0a9c8cd76cc8ab907869b8cf0bf6b83668d9ecd44c33d2f92353d4e39b68b498
87a2021d63c1753c9d281619145352196e71d6cecca3c82a18c3618810f9b32a
3cf7796faba3740031f7f41c7ed9f19f5ed1af23380f321c4722aed28324f311
0980f4a0c8196e389b6ded6f3969225e53cc6068b2a3d7158e18cdfb7eedf45f
998079d3a20557324001c033182e3094abf78574615409fab928021a17739090
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
8baf172e22c2d967a90a46cacf32ba163b7ec3ea0ed4b4b3ad27612db36eb93e
e2ed338973e9f8c92897a01d8cc355a2e9c6fd5ba36894634daa56d0f2be8db1
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
6fc1367ec739a3d78454463f3f88dfb8c652161328cc088dcbc7bfa2abe988be
74bcb3fb1121ad84610b7088e6878db9b923a606a83d12ef14f82afd5be14ba5
8d78b98647a28ed20efec627fd0749a04d8cb1801d1a8bfb34936bcb9f890f2b
70c9c825a065b589e9c2ba1d1858c9c1cb9db8707ba661f40f14d567ef476f1a
f00332ba29fd0b29877a1302600560d0ac21d480a73084ac8263f9c24ccb68a0
815df70a60ea4f2efdabde8d6beb4138d05c616213070ee6c8492e4137096da0
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
8d64a30d9de151b649006a1d9871037ac5649ab6162ea5d7fd77c54fed07b155
13c7f068ddfa864e8e7657ac0f1d03ce5cfaaaa1619f70f90bc56237c46649c0
533a9f1155720e5ec0eeca021f8c261af4cac8d334f12b856f2c8f3941a2c611
c3ce49b5bc28bcc0921d54be76ab1ba97b748c8f68dcd2684e6a507ceced2d2a
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
8d64a30d9de151b649006a1d9871037ac5649ab6162ea5d7fd77c54fed07b155
c13aa17dcbc3aa7eee085c3f614092d01f9c56a90439c8df147db373a7fc11e3
533a9f1155720e5ec0eeca021f8c261af4cac8d334f12b856f2c8f3941a2c611
e332ca5d49b2ad76b6cb62651b15dcace02b7d220d283fb4d45cd108210a6a94
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
8d64a30d9de151b649006a1d9871037ac5649ab6162ea5d7fd77c54fed07b155
48211a56a657bb763128b1178f4813bfff0bf901c329472f878ca97576d8555f
533a9f1155720e5ec0eeca021f8c261af4cac8d334f12b856f2c8f3941a2c611
b384bdc7d9d7f2d53438779b060cb9d6b7665f5a6b317d91b42c41bfae712ef9
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
8d64a30d9de151b649006a1d9871037ac5649ab6162ea5d7fd77c54fed07b155
25f027aa9676ae27b132ed534fb0928d0e4ff508ece2ccd3f8514c1b555112d1
533a9f1155720e5ec0eeca021f8c261af4cac8d334f12b856f2c8f3941a2c611
c39496de33df1f3f6c0b68d94873865d174c69d3474c0c13852c827ad57f33d3
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
8d64a30d9de151b649006a1d9871037ac5649ab6162ea5d7fd77c54fed07b155
fe6642d95a89bdbd3f8aa42d3def91570d888cf416128d725b08b9df570b8a78
533a9f1155720e5ec0eeca021f8c261af4cac8d334f12b856f2c8f3941a2c611
906ad749aa8cb240bab516aa259c1ea26bbe4fbcb39240e3216daac8a222e03f
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
8d64a30d9de151b649006a1d9871037ac5649ab6162ea5d7fd77c54fed07b155
0906aa987f246dff55e1d5073a81eb6c932a5af5ca3290617e5fbb70d6966f08
533a9f1155720e5ec0eeca021f8c261af4cac8d334f12b856f2c8f3941a2c611
72217ddc0cd14fea5da767831a26b0a1c4ad0b3f1465a9667f0da796905e600d
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
8d64a30d9de151b649006a1d9871037ac5649ab6162ea5d7fd77c54fed07b155
ce3561d32ef7015156ddfcde761200ba79798fb3aa843b1ad0fcfeb1a67f1528
533a9f1155720e5ec0eeca021f8c261af4cac8d334f12b856f2c8f3941a2c611
5ebd0024bb9e48c9c9de393295e7fcbb537791c0fda74362790ad9bdefac35a6
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
c04d7c065e9b11aa5096953b0d057539aa7b79876f2dde6742c30a637d773495
02b9f1d491cd8a11fa505ecadef421cde13d589dcadc60f9653828707b719035
039c6379e9df93bb57410d5ccae13c564d60347dbe688826590fb42f692e07a6
0209737841484e0bd3b5acdea1e2f70aedd36072baf6e95e573895ecd497c3ba
580086c454f7d6f47631a8271797bd4278e23e80dbd852b16e1b89b76764a7f3
8979fc42963ce6ed00ea179623ba9c3d06b4b00a13c152492ede1b9c08205d3e
31f8d5402bc32c790d6f13cce53802b0a8d693a58a6719e028aab96d6ed4192d
e74f10f65eacdae6eef1e7c0571a8c034461fa305398b49db11491d9acd26feb
308220c0d67da32511a3add63b70efcf98d660bee85aac1febeb2d2dd13ded89
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
  `,
  'src/shared/attention.ts': `
2fa354c126bc8f68032ffaf18f2bbbdd28678055d5c822a1130a7d765e978748
f7828a57517c4bf909d538b1e2a2d8ba4a5a4a6c6072cbd63032c04fd9e1b697
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
8d64a30d9de151b649006a1d9871037ac5649ab6162ea5d7fd77c54fed07b155
e04d5484ec83d156830c527e2ad973ac47fe5d4f0e0fdec789e764cf8e2c691e
641137fe9fd1ef1f76d0179f5369ce907ca056341da08b214d1bef0e503e491e
533a9f1155720e5ec0eeca021f8c261af4cac8d334f12b856f2c8f3941a2c611
7c8cf92dde0554fbfefae5937558ba23886fbdc5dfb7b5238b507bcbc2945bd5
10aae744aeba2b4cb5255213f953ff25d22c67d53c0cf7d719f136ed13f28959
051f737adbd6ccae39cf2e731f65d3d19b4a96fb8590675756d2597a3f5d3ad5
2ef415a2cd50250894ac752a508ed80f3b6382dfa7f06e7af8c67bb3bf0e53d1
12f3382f3cd8597c1649f7f41916aef77b17ca09704452c157326b0810c4c800
72e8a6ac7de3cd986ad2b19efc4cc3d166d4dc5fe7f07f16ebc1fcf88b7ebbc1
0cc703dec5cb4b17bbb22f32a56fb395853d8ee87ac60b1617ca43b4cfdd260e
b5d79bb65682822e843bbac7559eefdaa649026c5838e6d25960ac89edca3046
aa676cb51369165a1b59cd3494c06ae995b7fc8a64e584958d68a425915bd72a
835f9de4e25c71cf7fb7f5e83ce3e6b05afcbd8444d24391e37f2989e5791ef5
47ee01315302811c88a2887ffdea3463c7d35bdc6c3671fd37f5ddb5a98e3923
ba4b68450a218c5b1b0d9826cd2f7fd9b0ab881115fb571a6cd29ce12597aa11
04b421f6b33c386b32b5f0d14d8c6b892afc8c5d4db8e692b2a8a762dd17ca16
5533f9d00ae7ca1e926ab0b10cbe0b88dcd281d32c028a081f00377fc6c5a4bf
f02daf035cbd8876f4340ec06592b5178ffa80d271d368df00bec9de2f7ff060
1df78f64ca6e420c66d060b2d98be1d6f709265a214b1b8ba98483da25e2259e
deaf9e09862a4b7be6d8657f6de2d33b85c7507c534665e47e8473a26e1be495
816aa36f0fbf74ced88c7583b2f94720d92db335cf49251dacebc3f18a64c2ac
c8b6b6ef4b5820dc55b8b68a038f4d4c84b77376fe95d4dfa55ec498302f7c92
de820a9eb0e90dc598a9390cde980c7d1d3be2c297087db493545d1d0e66c0d9
4c1d87f62bfb3c223feebc22727c57afc8d79787b3ee2d7f71ee4e7c933f74dc
f37e8a142b7889dda8602cc5efd5e4de14f06a5027d0111b74c259b8913b74e4
2ff95e0f36520eaafe2d529e812850c9cf6cbdfcff34da948ba111ea824079fb
7e39a65caf4099281fbe3c3530bc15f6aa5b30591b0c7d0c89b3502ff327459f
582b61272751ed15fa914f7e1e7ea8174c721d963ae07e584e8ee5b1f8a823bb
cff8c7be21e94e895b540f04d8a02442fb440967c6ef410687750bb0bf752c26
e5f067b0b4d43fbd17dda0e1a9d96bef8fa3f5ebab4e6f41834074aa12fca17d
d5e68aa5d813d15e14b802fd7f7b962ff77276bf9436c6ffd54c2d29cf0d207b
d32f0c8929261cbe1ade9fb07ff5f791c3a935e77770fe17d0e839e9187ff35a
b2ebe23448c242b1af2c459e3b62bc68bccb049721bdca6de36c1f546ec4fde4
5166ee073146c178eacfbf2cbe3642d1d46efb69b6e2bc54cce1df101b45b88f
5d5fe0ecbadbcfcdace99c4d3bd7eee49de849381043763769737b3d04d9cd9c
ec3f211618315572d18cc8d686ac131acf8e196fb4affdaa6ba2ab226e5bc9da
4751fe43c6470b8914017792ac777ae20572d2093d564349693d431b796910ae
b7fe25e37064a311739686142483491de23d74a5cf2d1942dd11ec90c2cdba26
6d55a52e7e02e0dc34992ae534c0049a7717eaf7e9b61b826f58e9fac1e19f20
5b1196d1c8791a3c3a3cf1e954dfc515b3743fad33ab229f7f8c9b9d000fd48e
4581174971f67b837702d867f0a061caf8da6d2c5546502b1ba768594615679b
55cbc9bfd5f4b0fa1df3bf340673a00a83b93b06047b7437f556c1b677efa0ee
91d8aa00330f3ed542598da9a465bc40744f3a71b10b10c7765c4bb058983537
af8544f0170c6940e8623bab393920d858c68055a8777b120b519d3006a9573e
85e2b5055b9136f2a69af5e522a8c6f3b3dd3cdbba6b3ca8b187a181413a9aa3
dd20efdc10120524ce7f3f78dea386ec2280ef9ebd28cf6ea74178642fc1393a
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
236ae7903aa97539843eb7626885833f7a15e34fe838825a6139a4dc41e478fe
33791c1b504713ad5f5598a0dd07cd7b79b16b75b47fe07c0ee7321460a23ade
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
ffaf9fa8cada0ee28fe6db50f4dc1439911b33cb3500d675446fec88984ae5ef
ca636e6b4ea8e1f2c66e01d3ea940bc2c59ac859a63e1508355f4754c8a40680
0cc703dec5cb4b17bbb22f32a56fb395853d8ee87ac60b1617ca43b4cfdd260e
c948c61d5e1ca73161113a6098b2b663a987cca7a908d85070bc515f31e9a8f1
835f9de4e25c71cf7fb7f5e83ce3e6b05afcbd8444d24391e37f2989e5791ef5
47ee01315302811c88a2887ffdea3463c7d35bdc6c3671fd37f5ddb5a98e3923
b7fe25e37064a311739686142483491de23d74a5cf2d1942dd11ec90c2cdba26
5b1196d1c8791a3c3a3cf1e954dfc515b3743fad33ab229f7f8c9b9d000fd48e
55cbc9bfd5f4b0fa1df3bf340673a00a83b93b06047b7437f556c1b677efa0ee
af8544f0170c6940e8623bab393920d858c68055a8777b120b519d3006a9573e
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
a7d225208e73706ebd0937439d92f6b5c943a977784ec7833b8a7b23e512ed05
dbd7f6bf97eef96ceb60235b6ef3659913f0de001fd1e1ff0c38f06c7b328bbc
b0ef0cd4fbbe2d503104493d46397c5c30c0b5d70c1c44a3c60792f7c9e2dfe1
0da75f81cf0be6af623ca05f8d2962a0595031288781ca1662e64ae0e9560e85
44ea7edd9087be2bc9f0e1a7420e8f429e1d548da239a1f3d464a614a9236900
a67092efea8798705511e3208b7cd207e481bad621781b177716d07706281f55
121297aebdeaa6a7f293760d4e8c8a257cdee5320ae257b7ef927472680fd949
f1352026286a6c2de4398099a2f9a76b9614a28102ed4822622490109482e9c9
b00311967a0da8d1f01f0a108cd7172adea25c7f4f86eec0330827a1e6342082
c8b6b6ef4b5820dc55b8b68a038f4d4c84b77376fe95d4dfa55ec498302f7c92
a46857ffdbe4331a8e105ae15dd3570ab0e54a176ff395ee55f4782cfecc560e
b0c8927b76f0ff93c8425cff60e76a3ffb9c361f8ba78328f703cc8fbf7f604f
03ab92cf1ac4efcc329a3b33e02a9f83a3f1d302c22590f48df3db17d7a0c24d
0f20959c709280e0041cba1bab1c8efa814b1f78cdfc736bc315ac592cd88de4
83096ab2a2f8f400dd3d164d8de82df53957c5026bc2dad4f7826cc1e36cf2bd
f886f71f9b2b1345352a42761ac214a8abb03cd7701f306f00d55e3c8cec2242
4518ecce11e1a96d119b31a2d204eebaaca90b5275bad9f10722f458b55c5165
5592f04b9c5e2dfcf2f6d04fff8f4993086e59d9a91d26b2b128ccfd3ddfdd1d
36d12a2868f9f1451b18c0d5d6cecc909738ccaa3fe069c5e6fdbaea25ce1f55
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
  `,
};
function source(name) {
  const text = readFileSync(join(copy, name), 'utf8');
  const lines = text.split('\n');
  const expected = pinned[name].trim().split('\n');
  assert.equal(lines.length, expected.length, name);
  for (const [i, line] of lines.entries()) {
    assert.equal(createHash('sha256').update(line).digest('hex'), expected[i], `${name}:${i + 1}`);
  }
  return text;
}
const groups = source('src/shared/requests/project-groups.ts');
source('src/shared/attention.ts');
const none = /^export const PROJECT_GROUP_NONE = ('[^']+');$/m.exec(groups)[1];
const view = source('src/logic/project-view.ts')
  .replace(/^import type .*;\n/gm, '')
  .replace(/^import \{ PROJECT_GROUP_NONE, type ProjectFilterRule \} .*;$/m,
    `const PROJECT_GROUP_NONE = ${none};`);
const oracle = await import('data:text/javascript;base64,' +
  Buffer.from(stripTypeScriptTypes(view)).toString('base64'));

const cases = [];
const enc = s => Buffer.from(s).toString('hex') || '-';
const col = (values, encode = Number) => [values.length, ...values.map(encode)].join(' ');
const list = values => values.join(',') || '-';
function add(op, args, result, difference = '') {
  cases.push({ input: [op, ...args].join(' '), expected: String(result), difference });
}
function stats(sessions, projects, items, mismatch = false) {
  const result = oracle.computeProjectStats(sessions, projects, items, s => s.home);
  const updated = sessions.map(s => Date.parse(s.updatedAt));
  const created = projects.map(p => Date.parse(p.createdAt));
  const args = [
    col(sessions.map(s => s.id), enc), col(sessions.map(s => s.home), enc),
    col(sessions.map(s => !!s.temporary)), col(sessions.map(s =>
      ['running', 'waiting-approval', 'stopping'].includes(s.status) ||
      !!s.compacting || s.terminal?.state === 'working')),
    col(sessions.map(s => !!s.unread)), col(sessions.map(s => s.status === 'failed')),
    col(updated.map(x => x || 0)), col(updated.map(Number.isFinite)),
    col(items.map(x => x.sessionId), enc), col(items.map(x => x.kind === 'result')),
    col(projects.map(p => p.id), enc), col(created.map(x => x || 0)), col(created.map(Number.isFinite)),
  ];
  if (mismatch) {
    args[mismatch - 1] = args[mismatch - 1] === '0' ? '1 0' : '0';
    add('stats', args, '!', 'KD-1');
    return;
  }
  const rows = [...result].map(([id, s]) =>
    [enc(id), s.count, s.attention, s.running, s.unread, s.failed, s.lastActive].join(':'));
  add('stats', args, list(rows));
}

const states = ['attention', 'running', 'unread', 'failed'];
const activities = [undefined, 'today', '7d', '30d'];
function filters(rule, project, stat, clock, ids) {
  const stateCodes = (rule.states ?? []).map(s => states.indexOf(s));
  const activity = activities.indexOf(rule.activity);
  const ruleGroups = rule.groupIds ?? [];
  const group = oracle.groupOfProject(project, ids);
  const hasGroup = !!project.groupId;
  const known = ids.has(project.groupId);
  const listed = oracle.projectMatches({ groupIds: ruleGroups }, project, undefined, clock, ids) &&
    ruleGroups.length !== 0;
  add('group_code', [+hasGroup, +known], +(group !== 'none'));
  add('rule_empty', [stateCodes.length, activity, ruleGroups.length], +oracle.ruleIsEmpty(rule));
  const effective = oracle.effectiveRule(rule, ids);
  const kept = effective.groupIds ?? [];
  let from = 0;
  const indices = kept.map(id => {
    const index = ruleGroups.indexOf(id, from);
    assert.ok(index >= from);
    from = index + 1;
    return index;
  });
  add('kept_groups', [col(ruleGroups, enc), col([...ids], enc)], list(indices));
  add('group_listed', [col(ruleGroups, enc), enc(project.groupId ?? ''), +hasGroup, +known], +listed);

  // Recover the exact cutoff from the original activity predicate.
  if (activity) {
    let low = -8_000_000_000_000_000;
    let high = 8_000_000_000_000_000;
    while (low < high) {
      const mid = low + Math.floor((high - low) / 2);
      if (oracle.projectMatches({ activity: rule.activity }, project, { lastActive: mid }, clock, ids)) high = mid;
      else low = mid + 1;
    }
    add('since', [activity, clock.now, clock.dayStart], low);
  } else {
    add('since', [activity, clock.now, clock.dayStart], 0, 'KD-2');
  }
  add('matches', [col(stateCodes), +!!stat, ...states.map(s => stat?.[s] ?? 0),
    activity, stat?.lastActive ?? 0, clock.now, clock.dayStart, ruleGroups.length, +listed],
  +oracle.projectMatches(rule, project, stat, clock, ids));
}

const date = ms => new Date(ms).toISOString();
const sessions = [
  { id: 'duplicate', home: '', status: 'running', updatedAt: date(90) },
  { id: 'duplicate', home: 'β', status: 'failed', compacting: true, unread: true, updatedAt: date(75) },
  { id: 'duplicate', home: 'temp', temporary: true, updatedAt: date(999) },
  { id: 'neg', home: 'negative', status: 'idle', terminal: {state: 'working'}, updatedAt: date(-1) },
  { id: 'bad', home: 'β', status: 'stopping', updatedAt: 'bad' },
  { id: 'empty', home: '', status: 'waiting-approval', updatedAt: date(40) },
];
const projects = [
  { id: 'β', createdAt: date(999) }, { id: 'z', createdAt: date(-30) },
  { id: 'invalid', createdAt: 'bad' }, { id: 'last', createdAt: date(50) },
  { id: 'last', createdAt: date(-70) },
];
const items = [
  { kind: 'approval', sessionId: 'duplicate' }, { kind: 'result', sessionId: 'duplicate' },
  { kind: 'question', sessionId: 'unknown' }, { kind: 'approval', sessionId: 'empty' },
];
stats([], [], []);
stats([], projects, []);
stats([], [projects[1]], []);
stats([], [projects[2]], []);
stats([sessions[0]], [], items);
stats(sessions, projects, items);
stats(sessions, [], items);
stats([sessions[2]], [], items);
for (const column of [2, 3, 4, 5, 6, 7, 8, 10, 12, 13]) stats(sessions, projects, items, column);

const clock = { now: 3_000_000_000, dayStart: 2_937_600_000 };
filters({}, {}, undefined, clock, new Set());
filters({ states: [], groupIds: ['gone', 'none', 'β', 'β', 'gone', 'none'] },
  { groupId: '' }, undefined, clock, new Set(['β']));
filters({ groupIds: ['β'] }, { groupId: 'β' }, undefined, clock, new Set(['β']));
filters({ groupIds: ['β'] }, { groupId: 'β' }, undefined, clock, new Set());
for (const activity of activities.slice(1)) {
  const cutoff = activity === 'today' ? clock.dayStart :
    clock.now - (activity === '7d' ? 7 : 30) * 86400000;
  for (const delta of [-1, 0, 1]) {
    filters({ activity, states: ['attention', 'failed'], groupIds: ['none'] }, {},
      { attention: 0, running: 0, unread: 0, failed: 1, lastActive: cutoff + delta }, clock, new Set());
  }
}
filters({ activity: 'today' }, {}, undefined, { now: 1, dayStart: 0 }, new Set());
filters({ activity: 'today' }, {}, undefined, { now: 1, dayStart: 1 }, new Set());
filters({ states: ['running'] }, {}, undefined, clock, new Set());
filters({ states: ['running', 'unread'] }, {},
  { attention: 1, running: 0, unread: 0, failed: 1, lastActive: 0 }, clock, new Set());
add('matches', [col([]), 0, 9, 9, 9, 9, 1, -500, 100, 0, 0, 0],
  +oracle.projectMatches({ activity: 'today' }, {}, undefined, { now: 100, dayStart: 0 }, new Set()));

let rng = Number(seed) >>> 0;
function rand(n) {
  rng = (Math.imul(rng, 1664525) + 1013904223) >>> 0;
  return Math.floor(rng / 2 ** 32 * n);
}
const gen = (n, fn) => Array.from({ length: rand(n) }, fn);
const pick = xs => xs[rand(xs.length)];
const flag = () => rand(2) === 0;
const keys = ['', 'a', 'b', 'β', 'a b', '🧩'];
const gids = ['gone', 'a', 'β', '🧩'];
const time = () => rand(4) === 0 ? 'invalid' : date(rand(200) - 100);
for (let i = 0; i < Number(count); i++) {
  stats(gen(18, () => ({
    id: pick(keys), home: pick(keys), temporary: rand(4) === 0, compacting: flag(),
    status: pick(['running', 'waiting-approval', 'stopping', 'failed', 'idle']),
    unread: flag(), updatedAt: time(), terminal: flag() ? { state: 'working' } : undefined,
  })), gen(10, () => ({ id: pick(keys), createdAt: time() })),
  gen(18, () => ({ sessionId: pick([...keys, 'unknown']), kind: pick(['approval', 'question', 'result']) })));
  filters({
    states: flag() ? gen(6, () => pick(states)) : undefined,
    activity: pick(activities),
    groupIds: flag() ? gen(8, () => pick([...gids, '', 'none'])) : undefined,
  }, { groupId: pick([...gids, '', undefined]) },
  flag() ? { ...Object.fromEntries(states.map(s => [s, rand(5) - 1])), lastActive: rand(4_000_000_000) - 100 } : undefined,
  { now: rand(4_000_000_000), dayStart: rand(4_000_000_000) - 100 },
  new Set(gen(6, () => pick(gids))));
}
console.log(JSON.stringify(cases));
