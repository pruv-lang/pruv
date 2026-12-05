"""Targeted and deterministic randomized Markdown fixtures."""
import random

WS = "\t\n\v\f\r \u00a0\u1680" + "".join(map(chr, range(0x2000, 0x200b))) + "\u2028\u2029\u202f\u205f\u3000\ufeff"


def fixtures(seed, trials):
    links = [
        "[](/ a)",
        "[x](/a b)", "![한😺](~/a b)", "[x](C:\\a b\\file)", "[x](c:/a b)",
        "[x](//a b)", "[x](relative a b)", "[x](/a)", "[[x](/a b)", "[x\n](/a b)",
        "[\\]](/a b)", "[\\😺](/a b)", "[\\[](/a b)",
        "[x](/1)/README)", "[x](/1 2) todo/README)", "[x](/1)a/b.md)",
        "[x](/1 2)에서 읽기/쓰기)", "[x](/1)a/b)", "[x](/1)a/b.abcdefghi)",
        "[x](/a b.md)/README)", "[x](/a b)[](/c d)", "[x](/a b)\x60/next)",
        "[x](/a b) C:/next)", "[x](/a b)https://next)", "[x](/a b))",
        "[x](/a b)<x)", "[x](/a b\n)", "[x](/a b\r)", "[x](/a>b)",
        '[x](/a "title")', "[x](/a 'title')", "[x](/a (title))",
        "[x](/a (title).png)", "[x](/a (nested(title)))", "[x](/a \\(1\\).png)",
        "[x](/a \\\\b)", "[x](/a \\)b)", "[x](/a )", "[x](/a b",
    ]
    for text in links:
        for op in ("prefix", "start", "read", "href", "tail", "without"):
            yield op, text
        yield "start", "😺한 before " + text
        yield "read", text, 99
    for text in (
        "", "plain", "](", "[", "[x](", "[x](a)", "@[x](a", "![x](a", "[](",
        "한😺\n@[label](<path>", "[x](<path", "[x](<path>)",
        '[x](<path>\u2000"title )" )', "[x](<path> 'title )' )",
        "[x](<path> (title) )", '[x](<path> "title )"', "[x](<path> (nested(x)) )",
        "\\[x](a", "[[x]](a", "[x\\]](a", "\x60[x](a", "\x60\x60[x](a",
        "[x](a\\)", "[x](a\\😺)", "[x](a(b)", "[x](a(b))", "[old](a\nlast",
        "lead\n![😺](a", "@[](", "[x](a\\", "first [a]( [last](unfinished",
    ):
        for op in ("prefix", "start", "read", "tail", "without"):
            yield op, text
    for char in WS + "\u0085\u200b":
        for text in (f"[x](/a b{char})", f"[x](/a b{char}(title))"):
            yield "read", text
            yield "href", text
        yield "tail", f"[x](<path>{char})"
        yield "without", f"[x](<path>{char})"
    for char, width in (("a", 1), ("é", 1), ("한", 1), ("😺", 2)):
        def fill(n):
            return char * (n // width) + "a" * (n % width)
        for delta in (-1, 0, 1):
            for escaped in ("", "\\" + char):
                label = fill(1000 + delta - (width + 1 if escaped else 0)) + escaped
                yield "read", "[" + label + "](/a b)"
            target = "/a " + fill(1024 + delta - 3)
            yield "read", "[x](" + target + ")"
            yield "href", "[x](" + target + ")"
    for text in (r"aaa\(b\)\\\(\x", "\\\\", "\\", "한\\)😺", "", "한"):
        for posix in (0, 1):
            yield "href", text, 0, len(text.encode()), posix

    rng = random.Random(seed)
    alphabet = list("[][]()()!@\\\\//~:.\"'<>\x60   \n\t\rabcXYZ012") * 5
    alphabet += list("é한😺") * 4 + list(WS + "\u0085\u200b\0")

    def word():
        return "".join(rng.choices(alphabet, k=rng.randrange(44)))

    for _ in range(trials):
        label, target = word(), word()
        text = rng.choice(("", "!", "한😺 ")) + "[" + label + "](" + rng.choice(("/", "~/", "C:\\", "", "<")) + target
        text += rng.choice(("", ")", ">)", ")/a.md)", ") /next)"))
        for op in ("prefix", "start", "read", "href", "tail", "without"):
            yield op, text
        for op in ("start", "without"):
            yield op, word()
