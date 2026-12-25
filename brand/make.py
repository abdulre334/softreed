"""Draws every SoftReed logo file. Run it after a change here:

    pip install cairosvg fonttools brotli pillow
    python brand/make.py examples/portfolio/assets/bricolage.woff2

The word is outlined from Bricolage Grotesque (SIL Open Font License), so no file needs the font.
"""
import io, pathlib, sys
import cairosvg
from PIL import Image
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen

OUT = pathlib.Path(__file__).parent
GREEN, SHOOT, INK, PAPER, DARK = "#0f6b4a", "#36b37e", "#14231c", "#f5f7f2", "#101a15"

# Two reeds that bend in the same wind. 64 x 64 units.
TALL = "M14 58V30A24 24 0 0 1 38 6H52L44 18H38A12 12 0 0 0 26 30V58Z"
YOUNG = "M32 58V34A10 10 0 0 1 42 24H52L44 36V58Z"

def mark(tall, young): return f'<path d="{TALL}" fill="{tall}"/><path d="{YOUNG}" fill="{young}"/>'

def svg(name, box, body, title="SoftReed"):
    text = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{box}" role="img" aria-label="{title}">{body}</svg>\n'
    (OUT / f"{name}.svg").write_text(text)
    return text

def png(text, name, width, height=None):
    data = cairosvg.svg2png(text.encode(), output_width=width, output_height=height or width)
    if name: (OUT / f"{name}.png").write_bytes(data)
    return Image.open(io.BytesIO(data)).convert("RGBA")

def ico(text, name, sizes):
    big = [png(text, None, s) for s in sizes]
    big[-1].save(OUT / f"{name}.ico", sizes=[(s, s) for s in sizes], append_images=big[:-1])

font = instantiateVariableFont(TTFont(sys.argv[1]), {a.axisTag: v for a, v in ((a, {"wght": 650}.get(a.axisTag, a.defaultValue)) for a in TTFont(sys.argv[1])["fvar"].axes)})
glyphs, names, unit = font.getGlyphSet(), font.getBestCmap(), font["head"].unitsPerEm

def word(text, x, baseline, size, color, tight=-0.02):
    pen, k = SVGPathPen(glyphs, ntos=lambda n: f"{n:.2f}".rstrip("0").rstrip(".")), size / unit
    for c in text:
        g = names[ord(c)]
        glyphs[g].draw(TransformPen(pen, (k, 0, 0, -k, x, baseline)))
        x += (glyphs[g].width / unit + tight) * size
    return f'<path d="{pen.getCommands()}" fill="{color}"/>', x

symbol = svg("symbol", "0 0 64 64", mark(GREEN, SHOOT))
svg("symbol-dark", "0 0 64 64", mark("#e8efe9", "#5fd3a0"))
svg("symbol-one-color", "0 0 64 64", mark("currentColor", "currentColor"))
png(symbol, "symbol-512", 512)

for name, ink, tall, young in (("logo", INK, GREEN, SHOOT), ("logo-dark", "#f1f5f1", "#e8efe9", "#5fd3a0")):
    path, end = word("SoftReed", 70, 47, 46, ink)
    text = svg(name, f"8 0 {end - 2:.0f} 64", mark(tall, young) + path)
    png(text, name, 1200, round(1200 * 64 / (end - 2)))

app = svg("app-icon", "0 0 64 64", f'<rect width="64" height="64" rx="14" fill="{GREEN}"/><g transform="translate(7.4 8) scale(.75)">{mark("#fff", "#7fe0b4")}</g>')
png(app, "app-icon-512", 512)
ico(app, "softreed", [16, 24, 32, 48, 64, 128, 256])
# A favicon is tiny, so the mark fills more of it.
fav = svg("favicon", "0 0 64 64", f'<rect width="64" height="64" rx="12" fill="{GREEN}"/><g transform="translate(2.6 3.2) scale(.9)">{mark("#fff", "#7fe0b4")}</g>')
ico(fav, "favicon", [16, 32, 48])
page = svg("file-icon", "0 0 64 64", f'<path d="M12 2H40L54 16V58A4 4 0 0 1 50 62H12A4 4 0 0 1 8 58V6A4 4 0 0 1 12 2Z" fill="#fff" stroke="{GREEN}" stroke-width="3" stroke-linejoin="round"/><path d="M39 3V17H53" fill="none" stroke="{GREEN}" stroke-width="3" stroke-linejoin="round"/><g transform="translate(9.6 18) scale(.68)">{mark(GREEN, SHOOT)}</g>', "SoftReed file")
ico(page, "file-icon", [16, 32, 48, 256])

title, end = word("SoftReed", 452, 330, 150, "#f1f5f1")
line, _ = word("One small language for programs, web apps and services", 458, 400, 27, "#9db0a5", 0)
social = f'<rect width="1280" height="640" fill="{DARK}"/><g transform="translate(110 150) scale(5.3)">{mark("#e8efe9", "#5fd3a0")}</g>{title}{line}'
png(svg("social-preview", "0 0 1280 640", social), "social-preview", 1280, 640)
