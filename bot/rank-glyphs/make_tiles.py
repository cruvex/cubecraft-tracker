"""Cuts the rank glyphs in native/ into square emoji tiles in tiles/.

Discord draws every custom emoji in a square slot, so a wide rank tag uploaded as one emoji
shrinks to a sliver. Cut into squares and shown side by side (Discord leaves no gap between
adjacent emojis), the tag keeps its size and its in-game letter spacing.

Each tile is a square 2px taller than the tag, with the tag centred in it, so the tag is a
little smaller than a full-height emoji: 10px for the old 8px tags (Emerald and Lapis), 13px
for the 11px ones. A tag that is not a whole number of tiles wide gets extra background on
both sides of its text, instead of ending in a transparent strip.

Output is rank_<rank>_<n>.png, numbered from 1, scaled up with nearest-neighbour so Discord's
smooth downscaling keeps the pixels sharp. Upload with bot/scripts/upload-emojis.ts.

    python bot/rank-glyphs/make_tiles.py
"""
from collections import Counter
from pathlib import Path
from PIL import Image

MARGIN = 1
SCALE = 16
# The 11px tags have a 3px frame around the text.
FRAMED_HEIGHT = 11
FRAME = 3

HERE = Path(__file__).parent


def fill(g, x, y):
    """The tag's own background at (x, y). The tags are two-toned (top and bottom half) and
    shade from left to right, so it is read per column from the border row on that side."""
    row = 0 if y < g.height // 2 else g.height - 1
    for dx in (0, 1, -1, 2, -2):
        if 0 <= x + dx < g.width and g.getpixel((x + dx, row))[3]:
            return g.getpixel((x + dx, row))
    return (0, 0, 0, 0)


def close(a, b):
    return sum(abs(i - j) for i, j in zip(a[:3], b[:3])) <= 12


def has_letter(g, x):
    """Whether column x holds anything but the tag's background (letters, and TikTok's shadows)."""
    return any(
        g.getpixel((x, y))[3] and not close(g.getpixel((x, y)), fill(g, x, y))
        for y in range(1, g.height - 1)
    )


def column(g, x):
    return [g.getpixel((x, y)) for y in range(g.height)]


def background(g, x):
    return [(0, 0, 0, 0) if g.getpixel((x, y))[3] == 0 else fill(g, x, y) for y in range(g.height)]


def framed_text(g):
    """Where a framed tag's text starts and ends, and a column without text to pad it with."""
    base = g.getpixel((FRAME - 1, FRAME - 1))

    def is_plain(x):
        # The bottom three rows have the frame corner's color; the top two can be lighter, but match.
        top, below, *rest = column(g, x)[FRAME:-FRAME]
        return top == below and all(pixel == base for pixel in rest)

    inner = range(FRAME, g.width - FRAME)
    letters = [x for x in inner if not is_plain(x)]
    plain = Counter(tuple(column(g, x)) for x in inner if is_plain(x))
    if plain:
        padding = list(plain.most_common(1)[0][0])
    else:
        # TikTok's colored shadows leave no column without text, so build one.
        middle = column(g, g.width // 2)
        padding = middle[:FRAME] + [base] * (g.height - 2 * FRAME) + middle[-FRAME:]
    return letters[0], letters[-1] + 1, padding


def tiles(g):
    size = g.height + 2 * MARGIN
    extra = -g.width % size
    if g.height == FRAMED_HEIGHT:
        first, last, left = framed_text(g)
        right = left
    else:
        letters = [x for x in range(g.width) if has_letter(g, x)]
        first, last = letters[0], letters[-1] + 1
        left, right = background(g, first - 1), background(g, last)
    cols = (
        [column(g, x) for x in range(first)]
        + [left] * (extra // 2)
        + [column(g, x) for x in range(first, last)]
        + [right] * (extra - extra // 2)
        + [column(g, x) for x in range(last, g.width)]
    )
    out = []
    for i in range(len(cols) // size):
        tile = Image.new("RGBA", (size, size))
        for tx, col in enumerate(cols[i * size : (i + 1) * size]):
            for ty, pixel in enumerate(col):
                tile.putpixel((tx, MARGIN + ty), pixel)
        out.append(tile.resize((size * SCALE, size * SCALE), Image.NEAREST))
    return out


def main():
    out_dir = HERE / "tiles"
    out_dir.mkdir(exist_ok=True)
    for old in out_dir.glob("*.png"):
        old.unlink()

    total = 0
    for glyph in sorted((HERE / "native").glob("*.png")):
        rank = glyph.stem
        for n, tile in enumerate(tiles(Image.open(glyph).convert("RGBA")), 1):
            tile.save(out_dir / f"rank_{rank}_{n}.png")
            total += 1
    print(f"Wrote {total} tiles to {out_dir}")


if __name__ == "__main__":
    main()
