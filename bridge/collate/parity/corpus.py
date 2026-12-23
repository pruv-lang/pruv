"""Deterministic scalar-only collation inputs."""
import random


def fixed():
    values = ["", "\u200b", "\xad", "\ufeff", "\0", "\ufe0f", " ", "\xa0", "\u3000",
              "a\0b", "ab", "a\u200bb", "a b", "a\xa0b", "a\u3000b", "\r", "\n"]
    values += """
        a A ß ss SS ẞ ﬁ fi FI ａ Ａ ǅ Ǆ ǆ Dž I i İ ı
        resume résumé cote coté côte côté Å Å Å é é ȩ́ ȩ́
        .git _x -x ~x x x. x-y x_y src/a src\\a
        file1 file2 file10 file01 file001 1.5 1.10 v1.2.10 v1.10.2
        file٢ file२ file２ file² file2️⃣ file2⃣ ١٠ १० １０
        한 한 가 가 ㄱ 각 갂 国 國 神 神 金 金 あ ア ｱ が ガ ｶﾞ
        Ω ω Σ σ ς Я я אב عربى भारत ไทย বাংলা 𐐀 𐐨
        😀 👍 👍🏻 👍🏿 👩 👩‍💻 👩🏽‍💻 👨‍👩‍👧‍👦 🇰🇷 🇺🇸 ❤ ❤︎ ❤️
    """.split()
    values += ["9" * 300, "1" + "0" * 299, "0" * 299 + "1", "1"]
    values += ["x" * 65535 + c for c in "aA2"]
    values += [chr(i) for i in range(33, 127)]
    values += [stem + tail for stem in ("a", "A", "é", "한", "中", "Ω", "👍", "x-")
               for tail in ("", "\0", "\xad", "\u200b", "\ufe0f", "́", "̈", "̧",
                            ".", "-", "_", "~", " ", "\xa0", "\u3000", "a", "A",
                            "ａ", "ß", "ss", "가", "あ", "漢", "🍎", "0", "00",
                            "01", "1", "2", "10", "11", "002", "20", "100",
                            "١", "१", "１", "²", "1️⃣", "1.2", "1.10", "9" * 254,
                            "9" * 255, "9" * 256, "9" * 300, "10.txt", "2.txt")]
    return list(dict.fromkeys(values)) + ["a", "", "file1"]


def generated():
    rng = random.Random(0xB04)
    stems = "src test Readme README .git 한글 中文 カナ é é résumé Ω файл 👩‍💻".split()
    for _ in range(20_000):
        yield (rng.choice(stems) + rng.choice(["", ".", "-", "_", " "])
               + str(rng.randrange(1000)).zfill(rng.randrange(1, 6))
               + rng.choice(["", ".ts", ".pruv", ".txt", ".tar.gz"]))


def sweep():
    for i in range(0x110000):
        if not 0xD800 <= i <= 0xDFFF:
            c = chr(i)
            yield from (c, "a" + c, c + "a")
