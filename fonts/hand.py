"""Makes the three fonts of the handwritten note from the originals:
   python fonts/hand.py PatrickHand-Regular.ttf PlaypenSans[wght].ttf LXGWWenKai-Regular.ttf
Cut to what is needed and given names of their own, as their licence asks. Needs fonttools."""
import os, sys
from fontTools import subset
from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

here = os.path.dirname(os.path.abspath(__file__))
latin = [*range(0x20, 0x7F), *range(0xA0, 0x300), *range(0x300, 0x363), 0x3B2, 0x3B8, 0x3C7, *range(0x1E00, 0x1F00), *range(0x2010, 0x2028), 0x2030, 0x2032, 0x2033, 0x2039, 0x203A, 0x203F, 0x20AB, 0x20AC, 0x2190, 0x2191, 0x2192, 0x2193, 0x2212, 0x2016]
chinese = [ord(bytes([a, b]).decode("gb2312")) for a in range(0xA1, 0xF8) for b in range(0xA1, 0xFF) if a not in range(0xA4, 0xB0) and not (a == 0xD7 and b > 0xF9) and bytes([a, b]).decode("gb2312", "ignore")]


def make(font, name, signs):
    o = subset.Options(layout_features=["kern", "mark", "mkmk", "ccmp", "locl"], hinting=False, notdef_outline=True, name_IDs=[], drop_tables=["DSIG", "vhea", "vmtx", "VORG", "BASE"])
    s = subset.Subsetter(o)
    s.populate(unicodes=signs)
    s.subset(font)
    font["name"].names = []
    for i, v in ((1, name), (2, "Regular"), (4, name), (6, name)):
        font["name"].setName(v, i, 3, 1, 0x409)
    font.save(f"{here}/{name}.ttf")
    print(name, os.path.getsize(f"{here}/{name}.ttf"), "bytes")


hand = TTFont(sys.argv[1])
# It is a small one: a little larger, so that sizes mean the same in all of them.
hand["head"].unitsPerEm = round(hand["head"].unitsPerEm / 1.08)
make(hand, "Felix-Hand", latin)

# Patrick Hand has no phonetic signs.
signs = instancer.instantiateVariableFont(TTFont(sys.argv[2]), {"wght": 350})
for t in signs["cmap"].tables:
    if t.isUnicode():
        t.cmap.setdefault(0x261, t.cmap[ord("g")])
        t.cmap.setdefault(0x2D0, t.cmap[ord(":")])


def turned(font, sign, of, change, source=None):
    """A sign the font lacks, from the shape of another: turned, mirrored or moved."""
    if sign in font.getBestCmap():
        return
    source = source or font
    name, old = f"uni{sign:04X}", source.getBestCmap()[of]
    glyphs, width = source.getGlyphSet(), source["hmtx"][old][0]
    shape = DecomposingRecordingPen(glyphs)
    glyphs[old].draw(shape)
    g = source["glyf"][old]
    pen = TTGlyphPen(None)
    shape.replay(TransformPen(pen, change(g, width)))
    font.setGlyphOrder(font.getGlyphOrder() + [name])
    font["glyf"][name] = pen.glyph()
    font["glyf"][name].recalcBounds(font["glyf"])
    font["hmtx"][name] = (width, font["glyf"][name].xMin)
    for t in font["cmap"].tables:
        if t.isUnicode():
            t.cmap[sign] = name


around = lambda g, w: (-1, 0, 0, -1, g.xMin + g.xMax, g.yMin + g.yMax)
mirrored = lambda g, w: (-1, 0, 0, 1, g.xMin + g.xMax, 0)
turned(signs, 0x252, 0x251, around)  # ɒ
turned(signs, 0x279, ord("r"), around)  # ɹ
turned(signs, 0x25C, 0x25B, mirrored)  # ɜ
turned(signs, 0x2CC, 0x2C8, lambda g, w: (1, 0, 0, 1, 0, -g.yMax + 60))  # ˌ
wenkai = TTFont(sys.argv[3])
for c in (0x255, 0x291, 0x203F, 0x2016, 0x32C, 0x32A, 0x31A):  # rare ones: ɕ ʑ ‿ ‖ and three marks
    turned(signs, c, c, lambda g, w: (1, 0, 0, 1, 0, 0), wenkai)
make(signs, "Felix-Phonetics", latin)

make(wenkai, "Felix-Chinese", chinese)
