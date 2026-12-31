# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Lets other programs read the sample files of `tests/files.rs`. Not run by cargo.

    DRAWING_OUT=/some/folder bash x test drawing --test files
    python -I check.py /some/folder

Needs ezdxf, pypdf, pymupdf, cairosvg, svgelements and pillow from the Python package index.
It prints what it found, writes pictures of all three formats into the folder, and ends with 1 when a check fails.
"""
import math
import sys
from pathlib import Path

import cairosvg
import ezdxf
import pymupdf
import pypdf
import svgelements
from PIL import Image, ImageChops, ImageFilter

from ezdxf.addons.drawing import Frontend, RenderContext, layout
from ezdxf.addons.drawing.config import BackgroundPolicy, ColorPolicy, Configuration
from ezdxf.addons.drawing.pymupdf import PyMuPdfBackend
from ezdxf.lldxf.encoding import decode_dxf_unicode
from ezdxf.math import BoundingBox2d

folder = Path(sys.argv[1])
failed = []


def check(name, good, found=""):
    print(("ok    " if good else "FAIL  ") + name + (f": {found}" if found != "" else ""))
    if not good:
        failed.append(name)


print(f"ezdxf {ezdxf.__version__}, pypdf {pypdf.__version__}, pymupdf {pymupdf.__version__}, "
      f"cairosvg {cairosvg.__version__}, svgelements {svgelements.svgelements.SVGELEMENTS_VERSION}")

# --- DXF
doc = ezdxf.readfile(folder / "sample.dxf")
auditor = doc.audit()
check("ezdxf audit without errors and fixes", not auditor.errors and not auditor.fixes,
      [e.message for e in auditor.errors + auditor.fixes])
check("DXF version and units", doc.dxfversion == "AC1015" and doc.units == 4, (doc.dxfversion, doc.units))
msp = doc.modelspace()
kinds = {}
for entity in msp:
    kinds[entity.dxftype()] = kinds.get(entity.dxftype(), 0) + 1
print("      entities:", dict(sorted(kinds.items())))


def length(points):
    return sum(math.dist(a, b) for a, b in zip(points, points[1:]))


lengths = {"dxf": {}, "svg": {}}
for entity in msp:
    if entity.dxftype() in ("LINE", "ARC", "CIRCLE", "ELLIPSE", "SPLINE"):
        # Each entity by its own geometry: ezdxf's paths are Bezier curves near circles, not exact enough here
        if entity.dxftype() == "LINE":
            points = [(p.x, p.y) for p in (entity.dxf.start, entity.dxf.end)]
        elif entity.dxftype() == "SPLINE":
            points = [(p.x, p.y) for p in entity.flattening(0.00001, segments=64)]
        else:
            points = [(p.x, p.y) for p in entity.flattening(0.00001)]
        layer = entity.dxf.layer
        lengths["dxf"][layer] = lengths["dxf"].get(layer, 0) + length(points)
texts = [e.plain_text() for e in msp.query("TEXT")]
check("DXF text: \\U+XXXX stands for the symbols", "\u21a78 \u2334 \u2335" in "".join(map(decode_dxf_unicode, texts)))
# ezdxf decodes %%c and %%d; it leaves \U+XXXX to the program that shows the text
check("DXF text: %%c, %%d, %%p decoded", any("\u00d8" in t and "90\u00b0" in t and "\u00b10.05" in t for t in texts),
      [t for t in texts if "12,5" in t])

# --- SVG
svg = svgelements.SVG.parse(folder / "sample.svg", reify=True, ppi=25.4)
import xml.etree.ElementTree as ET

tree = ET.parse(folder / "sample.svg").getroot()
ns = "{http://www.w3.org/2000/svg}"
for group in tree.findall(ns + "g"):
    if group.get("class") == "WORDS":
        continue
    total = 0
    for element in group:
        if element.tag == ns + "line":
            total += math.dist((float(element.get("x1")), float(element.get("y1"))),
                               (float(element.get("x2")), float(element.get("y2"))))
        else:
            path = svgelements.Path(element.get("d"))
            total += sum(s.length(error=1e-6) for s in path.segments()
                         if not isinstance(s, svgelements.Move))
    lengths["svg"][group.get("class")] = total
for layer, value in sorted(lengths["svg"].items()):
    other = lengths["dxf"].get(layer, 0)
    check(f"length of {layer} in SVG and DXF", abs(value - other) < 0.02, f"{value:.3f} {other:.3f}")

# --- PDF
reader = pypdf.PdfReader(folder / "sample.pdf", strict=True)
boxes = [[round(float(x) * 25.4 / 72, 4) for x in page.mediabox] for page in reader.pages]
check("pypdf: two pages with their sizes in mm", boxes == [[0, 0, 297, 210], [0, 0, 210, 297]], boxes)
check("pypdf: title", reader.metadata.title == 'Sample <1> & "two" \u00d8', reader.metadata.title)
extracted = reader.pages[0].extract_text()
wanted = ["\u230012,5 H7 \u21a78 \u2334 \u2335 \u00b10.05 90\u00b0 \u00c4rger & <\u00d6l> 100%",
          "DRAWING 1:1 \u2316\u24c2", "upwards 123", "HIDDEN_SMOOTH"]
for text in wanted:
    check(f"pypdf finds '{text}'", text in extracted)
pdf = pymupdf.open(folder / "sample.pdf")
page = pdf[0]
for text in wanted:
    found = page.search_for(text)
    check(f"pymupdf finds '{text}'", len(found) >= 1, [tuple(round(v * 25.4 / 72, 1) for v in r) for r in found][:1])
# The unseen text lies on the letters: "DRAWING 1:1 ..." has its middle at x = 148. One hit for each font
hits = page.search_for(wanted[1])
middle = (min(r.x0 for r in hits) + max(r.x1 for r in hits)) / 2 * 25.4 / 72
check("unseen text is centred on its letters", abs(middle - 148) < 1.5, round(middle, 2))
drawings = page.get_drawings()
widths = sorted({round(d["width"] * 25.4 / 72, 3) for d in drawings if d.get("width")})
print("      line widths in mm:", widths)
frame = max((d for d in drawings), key=lambda d: d["rect"].get_area())["rect"]
frame = [round(v * 25.4 / 72, 3) for v in frame]
check("pymupdf: the frame is from (10, 10) to (287, 200)", frame == [10, 10, 287, 200], frame)

# --- pictures of all three, 8 dots for a millimetre
DOTS = 8
size = (297 * DOTS, 210 * DOTS)
cairosvg.svg2png(url=str(folder / "sample.svg"), write_to=str(folder / "svg.png"),
                 output_width=size[0], output_height=size[1])
page.get_pixmap(matrix=pymupdf.Matrix(DOTS * 25.4 / 72, DOTS * 25.4 / 72), alpha=False).save(folder / "pdf.png")
# ezdxf draws \\U+XXXX as it stands (AutoCAD shows the character), so it is decoded before drawing
for entity in msp.query("TEXT"):
    entity.dxf.text = decode_dxf_unicode(entity.dxf.text)
backend = PyMuPdfBackend()
config = Configuration(background_policy=BackgroundPolicy.WHITE, color_policy=ColorPolicy.BLACK)
Frontend(RenderContext(doc), backend, config=config).draw_layout(msp)
sheet = layout.Page(297, 210, layout.Units.mm, margins=layout.Margins.all(0))
(folder / "dxf.png").write_bytes(backend.get_pixmap_bytes(sheet, dpi=round(DOTS * 25.4),
                                                      settings=layout.Settings(fit_page=False, scale=1),
                                                      render_box=BoundingBox2d([(0, 0), (297, 210)])))


def ink(name):
    picture = Image.open(folder / name).convert("RGBA")
    white = Image.new("RGBA", picture.size, "white")
    return Image.alpha_composite(white, picture).convert("L").resize(size).point(lambda v: 255 if v < 128 else 0)


def lonely(one, two, reach):
    """The share of the black dots of one picture with no black dot of the other within `reach` dots."""
    near = two.filter(ImageFilter.MaxFilter(2 * reach + 1))
    alone = ImageChops.subtract(one, near)
    return sum(1 for v in alone.tobytes() if v) / max(1, sum(1 for v in one.tobytes() if v))


pictures = {name: ink(name + ".png") for name in ("svg", "pdf", "dxf")}
for a, b, reach, limit in [("svg", "pdf", 1, 0.002), ("pdf", "svg", 1, 0.002)]:
    share = lonely(pictures[a], pictures[b], reach)
    check(f"black of {a} is black in {b} within {reach} dot", share <= limit, f"{share:.5f}")
for a, b in [("dxf", "pdf"), ("pdf", "dxf")]:
    # DXF has its own letters and dashes, so this is only told
    print(f"      black of {a} without black of {b} within 4 dots: {lonely(pictures[a], pictures[b], 4):.4f}")
sys.exit(1 if failed else 0)
