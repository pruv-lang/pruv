import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [copy, seed, count] = process.argv.slice(2);
// SHA-256 of each UTF-8 line at Lair 08544590, including the final empty line.
const pinned = {
  'src/renderer/project-paths.ts': `
f9f5f233807f78150e47a81d46202b6fd0b52d77c29ff19f51046d2cfdba6d31
7c3e4dcff00ec78841b8680aaae0e8c010e8584b9fb5f477d6d52f4cdd5fba04
b370bdc9be9b51434d6e5cb4061f72a1626f12b858fd26aa93293b605d17b7be
96f0ac777320659ea0107e043d75a27de98ccaf1d1c2a811c2a92b40d57e03dd
bc6e940e2a96e8a024633e04a0237bad8d5db0c413e90965d3885dbcbbef7922
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
6dadabe32369963bfc3d9c5be7a814c7dd98f8e15397bfd729d9db0803bd8b1f
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
2f53c424c38327f0f1256fb00db65d7eb0546b2e81f8fe078155c4c26f92583f
37c37393575c99a3fc13e29e1ee302cce145ffe3418a5ebc8424f833fa770efe
8bbe121c9418ff33b5f1a42eef827544424e2b16e233ad5a88a6f5ddc6a3ff28
d0d47cf5c3de8c5bc55e768c17c0759ef930a86279fc1b7793673da6fc0bf8a3
b950368ed3766107575894d2312a1fba40c0226914309333fe39fc07419acede
1c6a640d858f0279045f5321fc9c96c9bdaac76ae0fe9e9ecc71a47e3ed40a62
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
050499e588b13ceec9663290be8b36f411fb0837cd5beb2ccb144560ca559a5c
9241330179fceeedd2d5d8ccda81962f887e5b431f77887978ce1fbe2be82831
3c0d63ad600b946b9ad061a209a79af2949264cd4827388f66e31c71c8b68913
771a9ae99ebb0fa166a43bfe2b50abffbd13a3879637014b8f351c84c3609daa
2b2c37177f4e4ff07bd85fa33ad98edc8ad329fb50f179f59b41102fc22febd0
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
8d64a30d9de151b649006a1d9871037ac5649ab6162ea5d7fd77c54fed07b155
fd402eed1fee310291c1e521d2d0525a831ed2ce01b9d613e4daf8535a9f7e94
b34df586978bffdcd347db4f0b14205aff66fed64548d8fbc23feaa7ee171b18
b4fa824585b7488b7c4313878353de06dae977b4084549bdaed665b974252a0c
a429a2f246eec815908b49e4be6cfbabb9d44d6c5aabc9027ececf3d87015f94
ffa99850724616bb98875d6b787903c51d271cf6def58da6ffa31cd95906d145
988f3e87394856de53903e8b66e9de7b01c875bef42a50f37650cbccee0903f6
533a9f1155720e5ec0eeca021f8c261af4cac8d334f12b856f2c8f3941a2c611
5a5c12cd1f8d0cf3c7571b5a929f4fdeb2a80d9cda8ae9d084a47ce73b93dcef
6392f2fc12156dd629d2a1017cc5d059a9c2b7655295703262a6cfb9ddde2645
1f6875b819361526aa1f0052d2da8c2bf185d50dea139ea65a023f4ff2b56991
dcbe6f10a1ecd3d4b8a235b1e48dfc61c6defc3904d7318a32bb07def36d5492
c46754041469e88473d1723c4521e38a4d259c212861798699e8ec8c7c7d7c22
27d908645ebeb882dfd266cfdb3ca5d756f2ffb0858c500d56900b3c50318fb3
8455b8fe436c1d050c411c313b8983d3333490de777dfbc850d32239dc18f0df
c46d057ef884a6e3929242df7ff6abbe511815dfcb0a66994e5934dc0338c77a
737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20
a04da00360973cd9a2b9bc634b9be781c32578dbda68d6c90c8b0262ad9e973b
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
  `,
  'src/renderer/sidebar-list-model.ts': `
5b8f7cb25a548163c453132a09de3ddb5b95339c5c4926974a7fdca6b5fe384e
de9d6c5d373b06e4ffe10f5ad0ce87b31822a048d89266ccc73e8674cf08d5f9
4c45aa4fc85f58ed6508f7d633d1850ba98322fb2a930900045b3a990dc7d366
70956533102e2e25ce5a10db31353e23c68a1f0d89b9ab41c52ca5b9ab2728dd
7dd38d2cd69a94fb10905d0d7079b86e0b0e019a1b0ffac4c03cbec65f1cdd35
e693c497a1e79b4ff741ab199e9743aa2f2e324072a71ec4a205f60a423beb82
b473d11d96249606138a2cc7609f9c1b39ee4226bdb00b240da9f68bc99d767e
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
b5ba1a28c9946a214c2ede27416f11859a79abb5e6ad732315e8226d5f7c9a33
a5fc7fd58b4a1d6541cb84ca24485129a86d033a059ce8b4c29b0faf62ed2e1a
e9de6ed404d4ce2a8071413898aa5185ad6aad5d2967bbb34dcb7ac10babb622
bdfbc781ac338e509a7952e8053ad36f3cb2751751d0dfe601ed0fc3e65b3454
e8e4a429806986502a7d6bd2adce530e8c2bf6f9b8ae5d89de03df4de80a33f1
a082845612082bf4eeebd8dd66e4cf00dee275b38093b21fdc497302fb4e779f
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
cd29b9de3eaf8e5c1f21b0dd361bc3a588452f789fe7890c0e616793e5e2fe5f
edc2364bb503d809e5a06f855d5172fd4c7c5ce034bfc2516044b995247ef8dc
28ef6f130a53752ddd7b70906010e769e578b092b5441964f341e9b394b19bfd
e0834d4de1625f8ce621cbd1acccdb49cbd5b21479ba414d6737db0346b72ea2
100eb41f46c35ee2fc28a3781ded0992d12ec8e5ee7d91c7fcf07963f32b4306
802b30ce071e55397ae3f88a43c3e9350fe3ab3c598048401f58c9f0a0593853
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
514259a0bfc414b42c8a033cb6a91b4391c282b7718c70068e85886e7eb218b4
1ba27bc34748ef5be788490210b2aa8b99c3dafb32f2aea19259ba5001fd9117
4afa4e82a9179d0974611b9a97e0ff1c496aaeb7afc825e77052888be9041992
c68d0147be0ade1e0090932c91a071063199a56701957e68e283cf9bca169ca2
4f54b2fd8144fbeeccea05e2e374e8f1f48858caa93897e423fa579b3bc4a2d7
3fcb6d932c73fdaec015f085d96696a8d37672a729053ccfd61f46c3f1b62b1b
066b40548698d6d534d8b00eb5b429c42e330646c16f17062a3726c67c110047
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
8d64a30d9de151b649006a1d9871037ac5649ab6162ea5d7fd77c54fed07b155
99c11d5e2cba13f81295f462857c190886a8140eeeb53cfffd3766ce2ab38bd9
533a9f1155720e5ec0eeca021f8c261af4cac8d334f12b856f2c8f3941a2c611
50ac65ecb8d92985d57b5807e5769337fbbfd8063620ffe1dc1cf07ea5012926
f40c00e0f0a8cc0ee48fabc7d907e371ea06dee95299b16a01fddf7c5f9f4e6d
943be0c2bb9a957e80d6e8077c2f76bdd6eea19606609fe84d1063824c0e55d8
cb8e6d414ff57117d4ba6fc639cb74c4e99e451d7b665859735d6c18e7bafc99
b0702456f0ff8741e541dbf94607571014468b2dc7c08f7adc7f5d1e97beb490
e699c1cbde1dfbaae32f0a7cea3e7ed73833797ba6b2d528da0ffe9e770558a9
10227e9024d912d488cc3e77778de871962167a4290570b98d1c46005f9ecb7e
4f5b27fd204362a772e3ba43af3599bccdbecf0e89d98a3d8e5a698989e15755
737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20
c8cfba0687ecd1fa553e98faa7bff8e9ef3d0d6bc6ca381bfd70a90f80bceac3
d3184d6d10b7162b78d07cfd22af549325bd902bebd8a649d5347d7fde811858
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
8d64a30d9de151b649006a1d9871037ac5649ab6162ea5d7fd77c54fed07b155
908c0a04e08da87135631000ebec845271408fc8ebd44dd6d3eaea049c1faace
4224f304a3bab7cdb7f0e287e7c2fdac303e62404fc19652c794d3e40635b0d9
533a9f1155720e5ec0eeca021f8c261af4cac8d334f12b856f2c8f3941a2c611
7ab81bffebc5405ec9da552e819252681472c1bcd87383d2b54355b9cbeb6f78
38205882713b007854e1e4ae0dcfdc0a61f9732eb2c8b32aa61c24dd1228a4dc
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
702933303089b96a3116e340fcce606413575685d24740d52649468af185bff6
5bcfd9a99fba091bc441de1d7ff4e53b13fe4ba166942f8fa1daf57ab5f2d43f
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
d9b06a98742b0e324612fb9710c49736d01cedce696f118e76067faeb77f61de
dd54634a9d18e724c6dd7ef3ca90a48e82fdba49d4de0048591cb34c1de1e236
a71177f44885e625910789ffa71aaa4314dedde6c6a186908142db04f1ff06ed
c74356ac259cbfbaa8735da7a1a38e36d68be1f16c59c67815096f84bbbf99b8
e659c2ec69a8483a7cbc0581dec488c07d2c377d8d2f34ef998709181e46a9e1
e69796a06219e8c9eb96b98b76a2810acabe53c2205cd239d5d3324fb20c811f
21fcd350e4ca9383a7db3e6c8d8dd19f8277fd7d56087f0ecc4a59f777d7d396
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
29c0602636d7d9c57deef99ed99f13e7029f575160b8bbbc14571f54747112bc
a2167c588af0c41c55472b057fbe221017452406da34177e721ea26bd2c685ba
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
b17816c4a7848665a7409b183ed4fc5522968535681246f3fb3026bb24a603bc
459969c9571ebfdcd7e4b92a3349f2cc26821cbb093b6dcbc9e5feec1399b4e3
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
8d64a30d9de151b649006a1d9871037ac5649ab6162ea5d7fd77c54fed07b155
d8a364b9be8685133d62938631cfc9034ff7da454184653ba9aaa07a40b66811
27a7556985492bcb3999ef3b910f213d12503ce1d6a4f7ad41931c2b99c46cc4
533a9f1155720e5ec0eeca021f8c261af4cac8d334f12b856f2c8f3941a2c611
df5ef9ed825ab3c8dac5469fb10f8dea982715237f53daaec4be657a7f9c07f8
0af2cd4185faaef6e49e375c68f1adaa1da32289275a33e7dc4a072ab3be2e91
244a80b61887a965c7660dcdc4b62e1d819de70e9e1c2e68c86170c74169188a
4ede0174a716343a25fb5800d571b06c50b0906945281cd3f24bb1d180d81d4c
88281a60182143a68fceffc9479d27ea8f8e4326b915c33150175f9b75373380
23756bb0548e882334b59897d0f589bd5f8bf86c6f23775fdfb185c789482606
695204c9935dbc9fce3c5df4fd6b4cede2936c4d526c17887e98dd3ef766d6b6
b16b89447192bad66559c6125becca1261e988106707cbb5cf1e16b097871a0a
737db166c79ae98e44bbe5ad43e03bf3774f7b3696068842d56a72e863dfeb20
bdb2d66172ea82f19b0f7ed0d43bce99b5ef2177d7117a46bc6e91b51d70077c
599f1dc1a72b0f087d3f4f43e455f14def02f5d30d104fc8c958b47c02aeb831
d10b36aa74a59bcf4a88185837f658afaf3646eff2bb16c3928d0e9335e945d2
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
  `,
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
};

function load(path) {
  const source = readFileSync(join(copy, path), 'utf8');
  const lines = source.split('\n');
  const expected = pinned[path].trim().split(/\s+/);
  assert.equal(lines.length, expected.length, path + ' line count');
  lines.forEach((line, i) => assert.equal(createHash('sha256').update(line).digest('hex'),
    expected[i], path + ':' + (i + 1)));
  return source.replace(/^import .*;\s*$/gm, '').replace(/^export /gm, '');
}

const pathSource = load('src/renderer/project-paths.ts');
const sideSource = load('src/renderer/sidebar-list-model.ts');
const viewSource = load('src/logic/project-view.ts');
const groupSource = load('src/shared/requests/project-groups.ts');
const groupConstant = groupSource.match(/^const PROJECT_GROUP_NONE = .*;$/m)[0];
const groupFunction = viewSource.match(/^function groupOfProject\([^\n]+\n[\s\S]*?^}/m)[0];
const window = { lair: { hostPlatform: 'linux' } };
let knows = false;
const oracle = new Function('window', 'hostSupports', 'GUEST_FEATURE_SESSION_PROJECT', 'isWorking',
  stripTypeScriptTypes([groupConstant, groupFunction, pathSource, sideSource].join('\n')) +
  '\nreturn {insideFolder, deepestProject, homeProject, projectGroupFoldKey, projectGroupIdOfKey,' +
  ' isVirtualFoldKey, sessionListModel, sessionFoldGroups, projectListModel};')(
    window, () => knows, 'session-project', () => { throw new Error('unexpected isWorking call'); });

const hex = s => Buffer.from(s).toString('hex') || '-';
const encode = x => Array.isArray(x) ? [x.length, ...x.map(encode)].join(' ')
  : typeof x === 'string' ? hex(x) : Number(x);
const list = xs => xs.join(',') || '-';
const rows = [];
function add(op, args, expected, difference = null) {
  rows.push({ input: [op, ...args.map(encode)].join(' '), expected: String(expected), difference });
}
function platform(win) { window.lair.hostPlatform = win ? 'win32' : 'linux'; }
function inside(path, folder, win) {
  platform(win);
  add('inside', [path, folder, win], Number(oracle.insideFolder(path, folder)));
}
function deepest(path, paths, win) {
  platform(win);
  const projects = paths.map(path => ({ path }));
  add('deepest', [path, paths, win], projects.indexOf(oracle.deepestProject(path, projects)));
}
function home(id, path, tree, root, ids, paths, trees, links, roots, host, win) {
  const args = [id, path, tree, root, ids, paths, trees, links, roots, host, win];
  if (ids.length !== paths.length || trees.length !== links.length || trees.length !== roots.length) {
    add('home', args, -1, 'KD-1');
    return;
  }
  platform(win);
  knows = host;
  const projects = ids.map((id, i) => ({ id, path: paths[i] }));
  const worktrees = trees.map((id, i) => ({ id, projectId: links[i], sourceRoot: roots[i] }));
  const model = oracle.homeProject({ projectId: id, projectPath: path, worktreeId: tree, sourceRoot: root },
    projects, worktrees);
  add('home', args, projects.indexOf(model));
}
function folds(nFavorites, indices, dates, nUnfiled) {
  const model = {
    favorites: Array(nFavorites).fill({}),
    folders: indices.map(index => ({folder: { id: String(index), index }, members: []})),
    unfiledAsDates: dates,
    unfiled: Array(nUnfiled).fill({}),
  };
  const kinds = { virtual: 0, manual: 1, unfiled: 2 };
  const result = oracle.sessionFoldGroups(model).flatMap(row => [kinds[row.kind], row.folder?.index ?? -1]);
  add('folds', [nFavorites, indices, dates, nUnfiled], list(result));
}
function flatten(rows, select) {
  const values = [];
  const ends = [];
  for (const row of rows) {
    for (const item of select(row)) values.push(item.index);
    ends.push(values.length);
  }
  return [values, ends];
}
function sessions(pinned, ids, all, folders, scoped) {
  const args = [pinned, ids, all, folders, scoped];
  if (pinned.length !== ids.length) {
    add('sessions', args, '-:-:-:-:-:0', 'KD-1');
    return;
  }
  const sessions = ids.map((id, index) => ({ folderId: id || undefined, pinned: pinned[index], index }));
  const model = oracle.sessionListModel(sessions, all.map(id => ({ folderId: id || undefined })),
    folders.map((id, index) => ({id, index})), scoped);
  const [members, ends] = flatten(model.folders, folder => folder.members);
  add('sessions', args, [model.favorites.map(s => s.index), model.folders.map(r => r.folder.index),
    members, ends, model.unfiled.map(s => s.index)].map(list).concat(Number(model.unfiledAsDates)).join(':'));
}
function projects(ids, groups, known, matches, active) {
  const args = [ids, groups, known, matches, active];
  if (ids.length !== matches.length) {
    add('projects', args, '-:-:-:-:-:-', 'KD-1');
    return;
  }
  const model = oracle.projectListModel(ids.map((groupId, index) => ({groupId, index})),
    groups.map((id, index) => ({id, index})),
    {groupIds: new Set(known), matches: p => matches[p.index], active});
  const [members, memberEnds] = flatten(model.groups, row => row.members);
  const [shown, shownEnds] = flatten(model.groups, row => row.shown);
  add('projects', args, [model.groups.map(r => r.group.index), members, memberEnds,
    shown, shownEnds, model.loose.map(p => p.index)].map(list).join(':'));
}
function keyCases(key) {
  add('fold', [key], hex(oracle.projectGroupFoldKey(key)));
  add('offset', [key], oracle.projectGroupIdOfKey(key) === null ? -1 : Buffer.byteLength(key) -
    Buffer.byteLength(oracle.projectGroupIdOfKey(key)));
  add('virtual', [key], Number(oracle.isVirtualFoldKey(key)));
}

const paths = ['', '/', '/한', '/한/', '/한/🌿', '/한x', 'C:\\', 'C:\\작업', 'C:\\작업\\x', 'C:/작업',
  '/a', '/abc', '/a\\b', 'relative', 'relative/sub'];
const keys = ['', 'none', '__fav__', '__unfiled__', '__fav__x', 'project-group:', 'project-group:🌿', '프로젝트', 'a b', '\0'];
for (const win of [false, true]) {
  for (const path of paths) for (const folder of paths) inside(path, folder, win);
  for (const path of paths) deepest(path, ['', '/한', '/한', '/한/', '/a', 'C:\\'], win);
}
for (const key of keys) keyCases(key);
deepest('/한/x', ['/한', '/한'], false);
deepest('/a', [], false);
home('', '/a', '', '', ['p'], ['/a'], [], [], [], true, false);
home('p', '/a', 't', '/a', ['p', 'p'], ['/b', '/a'], ['t'], ['p'], ['/a'], true, false);
home('missing', '/a', 't', '/a', ['p'], ['/a'], ['t'], ['p'], ['/a'], true, false);
home('', '/a', 't', '/a', ['p', 'q'], ['/a', '/b'], ['t', 't'], ['q', 'p'], ['/a', '/a'], false, false);
home('', '/a', 't', '/a', ['p', 'q'], ['/a', '/b'], ['t'], ['missing'], ['/b'], false, false);
home('', '/a', 't', '/b', ['p', 'q'], ['/a', '/b'], ['t'], [''], [''], false, false);
home('', '/a', '', '', ['p'], [], [], [], [], false, false);
home('', '/a', 't', '', ['p'], ['/a'], ['t'], [], [''], false, false);
home('', '/a', 't', '', ['p'], ['/a'], ['t'], ['p'], [], false, false);
sessions([], [], [], [], false);
sessions([true], [], [], [], false);
sessions([true, false, false, false], ['a', 'a', '', 'unknown'], ['a', '', 'b'], ['a', 'b', 'a', ''], true);
sessions([true], ['a'], ['a'], ['a', 'unused'], true);
for (const fav of [0, 1]) for (const unfiled of [0, 1]) for (const dates of [false, true]) {
  folds(fav, [], dates, unfiled);
  folds(fav, [0, 4], dates, unfiled);
}
projects([], [], [], [], false);
projects([], ['a'], ['a'], [], false);
projects(['a'], [], ['a'], [true], true);
projects(['a'], ['a'], ['a'], [], false);
projects(['bad', 'a', '', 'a'], ['bad', 'a', 'a', 'none'], ['a'], [true, false, true, true], true);
projects(['a'], ['a', 'b'], ['a'], [false], true);
projects(['a'], ['a', 'b'], ['a'], [false], false);

let state = Number(seed) >>> 0;
function rand(n) {
  state = (Math.imul(1664525, state) + 1013904223) >>> 0;
  return Math.floor(state / 2 ** 32 * n);
}
const pick = xs => xs[rand(xs.length)];
const col = (n, next) => Array.from({length: n}, next);
const flag = () => !!rand(2);
const id = () => pick(['', 'a', 'b', '한', '🌿', 'none', 'unknown']);
const path = () => pick(paths);
for (let i = 0; i < Number(count); i++) {
  const p = rand(10), w = rand(6), n = rand(14);
  const win = flag();
  const folder = path();
  inside(flag() ? folder + pick(paths) : path(), folder, win);
  deepest(path(), col(p, path), win);
  home(id(), path(), id(), path(), col(p, id), col(p, path), col(w, id), col(w, id),
    col(w, path), flag(), win);
  sessions(col(n, flag), col(n, id), col(rand(14), id), col(rand(8), id), flag());
  folds(rand(5), col(rand(8), (_, j) => j * 2), flag(), rand(5));
  projects(col(p, id), col(rand(8), id), col(rand(8), id), col(p, flag), flag());
  keyCases(pick(keys) + pick(keys));
}
process.stdout.write(JSON.stringify(rows));
