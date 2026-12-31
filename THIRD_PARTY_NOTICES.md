# Third-party notices

Pruv is licensed under MIT OR Apache-2.0 (LICENSE-MIT, LICENSE-APACHE). This file lists the
code and data in this repository that come from other projects, with their licences.
Libraries that Cargo downloads at build time are not copied here and keep their own licences.

Four bridges carry their own notices:

- bridge/regex/NOTICE.md: regress (MIT OR Apache-2.0), modified.
- bridge/text/NOTICE.md: url and idna (MIT OR Apache-2.0), modified.
- bridge/collate/NOTICE.md: ICU4X and compiled Unicode data (Unicode-3.0).
- bridge/ocr/NOTICE.md: Tesseract, Leptonica, libjpeg, libpng, zlib, giflib, libtiff, libwebp
  and musl's smoothsort.

| Item | Files | Licence |
|---|---|---|
| base64 0.22.1 | bench/perf/base64/upstream/, matched.rs, base64.pruv; pkgs/wire/wire.pruv; tests/runtime/p2_rt_kernels.pruv | MIT OR Apache-2.0 |
| kostya/benchmarks | bench/perf/base64/reference.rs; bench/perf/brainfuck/ (except gen.py); bench/perf/primes/ | MIT |
| The Computer Language Benchmarks Game | bench/perf/{binarytrees,fannkuch,revcomp}/ | BSD-3-Clause |
| attractivechaos/plb2 | bench/perf/{nqueen,bedcov,sudoku}/; tests/runtime/p2_rt_kernels.pruv | CC0-1.0 |
| rustc-hash 2.1.4 | pruvc-rs/crates/pruv-core/src/fx_hasher.rs | MIT OR Apache-2.0 |
| serde_json | pkgs/json/lib/lex/lex.pruv, pkgs/json/lib/parse/parse.pruv, bench/l3/lib/parse.pruv, bench/l3/pkgs/ (string scan) | MIT OR Apache-2.0 |
| jpeg-js 0.4.4 | pkgs/jpeg/ (inverse transform, colour conversion, encoder) | BSD-3-Clause and Apache-2.0 |
| Node.js 26.4.0 | bench/l3/lib/ent_path.pruv, bench/l3/lib/hand/ent_path.rs | MIT |
| WHATWG Encoding Standard | bench/l0/data/index-euc-kr.txt | CC-BY-4.0 |
| xterm.js 6.0.0 and addons | pkgs/vt/ (behaviour and serializer adapted; width.pruv, charset.pruv generated) | MIT |
| Unicode Character Database | see below | Unicode-3.0 |

## base64

Source: https://github.com/marshallpierce/rust-base64, version 0.22.1. The files in
bench/perf/base64/upstream are excerpts of the crate; matched.rs, base64.pruv and
pkgs/wire/wire.pruv are adapted from it. Used under the MIT licence:

~~~text
The MIT License (MIT)

Copyright (c) 2015 Alice Maz

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
~~~

## kostya/benchmarks

Source: https://github.com/kostya/benchmarks. The reference.rs, secondary.rs and bench.b files
come from that repository; matched.rs and the .pruv files are adapted from them.

~~~text
Copyright (c) 2014 'Konstantin Makarchev'

MIT License

Permission is hereby granted, free of charge, to any person obtaining
a copy of this software and associated documentation files (the
"Software"), to deal in the Software without restriction, including
without limitation the rights to use, copy, modify, merge, publish,
distribute, sublicense, and/or sell copies of the Software, and to
permit persons to whom the Software is furnished to do so, subject to
the following conditions:

The above copyright notice and this permission notice shall be
included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE
LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION
WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
~~~

## The Computer Language Benchmarks Game

Source: https://salsa.debian.org/benchmarksgame-team/benchmarksgame/. The reference.rs and
fasta_reference.rs files name their contributors; matched.rs, the .pruv files and
revcomp/gen.py are adapted from them.

~~~text
Copyright © 2004-2008 Brent Fulgham, 2005-2024 Isaac Gouy
All rights reserved.

Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the documentation and/or other materials provided with the distribution.

3. Neither the name "The Computer Language Benchmarks Game" nor the name "The Benchmarks Game" nor the name "The Computer Language Shootout Benchmarks" nor the names of its contributors may be used to endorse or promote products derived from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
~~~

## plb2

Source: https://github.com/attractivechaos/plb2. The reference.rs files are unmodified;
matched.rs and the .pruv files are adapted from them. The authors dedicated plb2 to the public
domain under CC0 1.0 (https://creativecommons.org/publicdomain/zero/1.0/).

## rustc-hash

Source: https://github.com/rust-lang/rustc-hash, version 2.1.4. Used under the MIT licence;
the upstream licence file has no copyright line:

~~~text
Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
~~~

## serde_json

Source: https://github.com/serde-rs/json. The string scan follows serde_json's
`skip_to_escape`. Used under the MIT licence; the upstream licence file has no copyright line:

~~~text
Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
~~~

## Node.js

Source: https://github.com/nodejs/node, version 26.4.0. The path functions follow
`path.posix` in lib/path.js.

~~~text
Copyright Node.js contributors. All rights reserved.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to
deal in the Software without restriction, including without limitation the
rights to use, copy, modify, merge, publish, distribute, sublicense, and/or
sell copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS
IN THE SOFTWARE.
~~~

## jpeg-js

Source: https://github.com/jpeg-js/jpeg-js, version 0.4.4. pkgs/jpeg is written in Pruv to give the same
bytes. pkgs/jpeg/idct.pruv and pkgs/jpeg/color.pruv follow its decoder, which is Copyright 2011
notmasteryet and licensed under the Apache License, Version 2.0 (LICENSE-APACHE). pkgs/jpeg/writer.pruv
follows its encoder:

~~~text
Copyright (c) 2008, Adobe Systems Incorporated
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

* Redistributions of source code must retain the above copyright notice,
  this list of conditions and the following disclaimer.

* Redistributions in binary form must reproduce the above copyright
  notice, this list of conditions and the following disclaimer in the
  documentation and/or other materials provided with the distribution.

* Neither the name of Adobe Systems Incorporated nor the names of its
  contributors may be used to endorse or promote products derived from
  this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS
IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO,
THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR
PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR
CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL,
EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO,
PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR
PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF
LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING
NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
~~~

## rustls-webpki

Source: https://github.com/rustls/webpki, version 0.103. pkgs/x509 is written in Pruv to give the same verdicts.
pkgs/x509/distrust.pruv holds the eight distrusted keys of its `DISTRUSTED_SPKIS`:

~~~text
Copyright 2015 Brian Smith.

Permission to use, copy, modify, and/or distribute this software for any
purpose with or without fee is hereby granted, provided that the above
copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHORS DISCLAIM ALL WARRANTIES
WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHORS BE LIABLE FOR
ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.
~~~

## WHATWG Encoding Standard

bench/l0/data/index-euc-kr.txt is an unmodified copy of
https://encoding.spec.whatwg.org/index-euc-kr.txt. Copyright © WHATWG (Apple, Google, Mozilla,
Microsoft). It is licensed under the Creative Commons Attribution 4.0 International License
(https://creativecommons.org/licenses/by/4.0/).

pkgs/documents/ks.bin is a table of KS X 1001 rows as Unicode code points. Its standard
characters agree with the WHATWG index; the two user-defined rows map to the private use area.
It is 94 x 94 little-endian 16-bit values (rows and columns 0xA1-0xFE), produced by decoding each byte pair with
Python's `cp949` codec (part of CPython, PSF License, https://docs.python.org/3/license.html; no CPython code is included), setting pairs it cannot decode to U+FFFD, then filling rows 0xC9 and 0xFE from U+E000 and marking the two later additions (0xA2E6,
0xA2E7) as unassigned (U+FFFD).

## xterm.js

Source: https://github.com/xtermjs/xterm.js (@xterm/headless 6.0.0, addon-serialize 0.14.0, addon-unicode11 0.9.0).
pkgs/vt is written in Pruv after its behaviour; serialize.pruv is adapted from the serialize addon, and the width and
character set tables are generated from it. Used under the MIT licence:

~~~text
Copyright (c) 2014-2024 The xterm.js authors. All rights reserved.
Copyright (c) 2014-2016, SourceLair Private Company (https://www.sourcelair.com)
Copyright (c) 2012-2013, Christopher Jeffrey (https://github.com/chjj/)

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
~~~

## Unicode Character Database

Tables derived from Unicode 17.0 data are in bench/l0/tokenize.pruv,
bridge/node/gen/tokenize_gen.rs, pruvc-rs/crates/pruv-core/src/unicode.rs and nfc.rs, the tables
that pruvc-rs/crates/pruv-core/build.rs writes, and bridge/regex/vendor/regress/src/unicodetables.rs.
pruvc-rs/crates/pruv-core/src/pyrepr_table.rs is derived from Unicode 13.0 data.

~~~text
UNICODE LICENSE V3

COPYRIGHT AND PERMISSION NOTICE

Copyright © 1991-2026 Unicode, Inc.

NOTICE TO USER: Carefully read the following legal agreement. BY
DOWNLOADING, INSTALLING, COPYING OR OTHERWISE USING DATA FILES, AND/OR
SOFTWARE, YOU UNEQUIVOCALLY ACCEPT, AND AGREE TO BE BOUND BY, ALL OF THE
TERMS AND CONDITIONS OF THIS AGREEMENT. IF YOU DO NOT AGREE, DO NOT
DOWNLOAD, INSTALL, COPY, DISTRIBUTE OR USE THE DATA FILES OR SOFTWARE.

Permission is hereby granted, free of charge, to any person obtaining a
copy of data files and any associated documentation (the "Data Files") or
software and any associated documentation (the "Software") to deal in the
Data Files or Software without restriction, including without limitation
the rights to use, copy, modify, merge, publish, distribute, and/or sell
copies of the Data Files or Software, and to permit persons to whom the
Data Files or Software are furnished to do so, provided that either (a)
this copyright and permission notice appear with all copies of the Data
Files or Software, or (b) this copyright and permission notice appear in
associated Documentation.

THE DATA FILES AND SOFTWARE ARE PROVIDED "AS IS", WITHOUT WARRANTY OF ANY
KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF
THIRD PARTY RIGHTS.

IN NO EVENT SHALL THE COPYRIGHT HOLDER OR HOLDERS INCLUDED IN THIS NOTICE
BE LIABLE FOR ANY CLAIM, OR ANY SPECIAL INDIRECT OR CONSEQUENTIAL DAMAGES,
OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS,
WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION,
ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THE DATA
FILES OR SOFTWARE.

Except as contained in this notice, the name of a copyright holder shall
not be used in advertising or otherwise to promote the sale, use or other
dealings in these Data Files or Software without prior written
authorization of the copyright holder.
~~~
