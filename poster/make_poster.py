"""Build the final project poster from the instructor's template.

    python3 poster/make_poster.py      (run from the repository root, after `cargo run --release -- ibl`)

Reads  poster/FinalProjectPosterTemplate.pptx and renders/ibl_*.png
Writes poster/images/*.png (crops) and poster/poster.pptx

The template's header, background, fonts and section-bar style are kept;
every content shape is rebuilt here so the poster can be regenerated after
the renders change. Edit the TEXT below, not the .pptx, to keep them in sync.
"""

import copy
import csv
import math
import os

from lxml import etree
from PIL import Image
from pptx import Presentation
from pptx.chart.data import XyChartData
from pptx.dml.color import RGBColor
from pptx.enum.chart import XL_CHART_TYPE, XL_LEGEND_POSITION, XL_MARKER_STYLE
from pptx.util import Emu, Inches, Pt

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TEMPLATE = os.path.join(ROOT, "poster", "FinalProjectPosterTemplate.pptx")
OUT = os.path.join(ROOT, "poster", "poster.pptx")
IMG = os.path.join(ROOT, "poster", "images")
R = lambda name: os.path.join(ROOT, "renders", name)

NS = {"a": "http://schemas.openxmlformats.org/drawingml/2006/main",
      "p": "http://schemas.openxmlformats.org/presentationml/2006/main"}
A = "{%s}" % NS["a"]

BODY_PT = 29.87      # the template's body size
SMALL_PT = 22        # captions, references
NAVY = RGBColor(0x1F, 0x38, 0x64)

# Column x positions (inches) of the template's four white columns.
COLS = [0.76, 12.59, 24.36, 36.17]
COL_W = 10.9
PAD = 0.45                     # inner margin of content inside a column
TOP = 6.19                     # first section bar
BOTTOM = 35.1                  # last usable y


# ---------------------------------------------------------------- images ---

def prepare_images():
    os.makedirs(IMG, exist_ok=True)
    out = {}

    def save(name, im):
        path = os.path.join(IMG, name)
        im.save(path)
        out[name] = path

    hero = Image.open(R("ibl_hero.png")).convert("RGB")
    save("hero.png", hero)
    # Glass detail: clear glass ball and green glass ball.
    save("glass_detail.png", hero.crop((720, 250, 1440, 830)))

    save("before.png", Image.open(R("ibl_before_point_light.png")).convert("RGB"))
    save("after.png", Image.open(R("ibl_after_environment_map.png")).convert("RGB"))
    # Tone mapping: the sky band, where clipping shows.
    sky = (0, 0, 1280, 400)
    save("sky_gamma_only.png", Image.open(R("ibl_tonemap_gamma_only.png")).convert("RGB").crop(sky))
    save("sky_reinhard.png", Image.open(R("ibl_after_environment_map.png")).convert("RGB").crop(sky))

    # Noise at 16 rays/pixel for the three strategies: floor and matte ball.
    for m in ("cosine", "luminance", "mis"):
        im = Image.open(R("ibl_noise_%s_16spp.png" % m)).convert("RGB").crop((300, 90, 480, 270))
        save("noise_%s.png" % m, im.resize((im.width * 3, im.height * 3), Image.NEAREST))

    # Fireflies: the same floor patch, enlarged 2x with no smoothing so the
    # single-pixel specks stay visible from a few feet away.
    box = (880, 470, 1120, 650)
    for src, name in [("ibl_bug_fireflies_cosine_sampling.png", "fireflies_bug.png"),
                      ("ibl_fix_mis_sampling.png", "fireflies_fix.png")]:
        im = Image.open(R(src)).convert("RGB").crop(box)
        save(name, im.resize((im.width * 3, im.height * 3), Image.NEAREST))
    return out


def read_measurement():
    rows = {}
    with open(R("ibl_noise.csv")) as f:
        for r in csv.DictReader(f):
            rows.setdefault(r["method"], []).append((int(r["spp"]), float(r["seconds"]), float(r["rmse"])))
    return rows


# ------------------------------------------------------- shape helpers ---

class Poster:
    def __init__(self):
        self.prs = Presentation(TEMPLATE)
        self.slide = self.prs.slides[0]
        tree = self.slide.shapes._spTree
        by_id = {sh.shape_id: sh for sh in self.slide.shapes}
        # Prototypes: a section bar and a body text box from the template.
        self.bar_proto = copy.deepcopy(by_id[154]._element)
        self.body_proto = copy.deepcopy(by_id[155]._element)
        self.title = by_id[153]
        self.name_box = by_id[169]
        keep = {153, 168, 169, 170}          # title, department, name, logo
        for sh in list(self.slide.shapes):
            if sh.shape_id not in keep:
                tree.remove(sh._element)
        self.tree = tree

    def _new(self, proto, x, y, w, h):
        el = copy.deepcopy(proto)
        c = el.find(".//p:cNvPr", NS)
        # Shape ids must be unique on the slide; python-pptx's add_picture and
        # add_chart also take max id + 1, so always count from the tree.
        new_id = 1 + max(int(e.get("id")) for e in self.tree.iter("{%s}cNvPr" % NS["p"]))
        c.set("id", str(new_id))
        c.set("name", "Poster shape %d" % new_id)
        off = el.find(".//a:xfrm/a:off", NS)
        ext = el.find(".//a:xfrm/a:ext", NS)
        off.set("x", str(int(Inches(x)))); off.set("y", str(int(Inches(y))))
        ext.set("cx", str(int(Inches(w)))); ext.set("cy", str(int(Inches(h))))
        self.tree.append(el)
        return el

    def bar(self, col, y, text):
        """Navy section bar, as in the template. Returns the y below it."""
        el = self._new(self.bar_proto, COLS[col], y, COL_W, 0.57)
        el.find(".//a:t", NS).text = text
        return y + 0.57 + 0.25

    def text(self, col, y, paragraphs, size=BODY_PT, x_off=0.0, w=None, est_h=None):
        """Body text. `paragraphs` is a list of paragraphs; each is a string
        or a list of runs (text, style) where style has b/i/math/center.
        Returns the y below the box (estimated: the box auto-fits)."""
        w = w or (COL_W - 2 * PAD)
        h = est_h or estimate_height(paragraphs, size, w)
        el = self._new(self.body_proto, COLS[col] + PAD + x_off, y, w, h)
        body = el.find(".//p:txBody", NS)
        bpr = body.find("a:bodyPr", NS)
        for k in ("lIns", "rIns", "tIns", "bIns"):
            bpr.set(k, "0")
        for p in body.findall("a:p", NS):
            body.remove(p)
        for i, para in enumerate(paragraphs):
            body.append(make_paragraph(para, size, first=(i == 0)))
        return y + h

    def picture(self, col, y, path, w=None, x_off=0.0):
        w = w or (COL_W - 2 * PAD)
        im = Image.open(path)
        h = w * im.height / im.width
        pic = self.slide.shapes.add_picture(path, Inches(COLS[col] + PAD + x_off), Inches(y), Inches(w), Inches(h))
        pic.name = os.path.basename(path)
        pic.line.color.rgb = RGBColor(0xA6, 0xA6, 0xA6)   # thin frame: white sky meets white column
        pic.line.width = Pt(1.5)
        return y + h


def make_paragraph(para, size, first):
    if isinstance(para, str):
        para = [(para, "")]
    center = any("center" in st for _, st in para)
    p = etree.SubElement(etree.Element(A + "dummy"), A + "p")
    ppr = etree.SubElement(p, A + "pPr", marL="0", indent="0", algn="ctr" if center else "l")
    etree.SubElement(etree.SubElement(ppr, A + "spcBef"), A + "spcPts", val="0" if first else "1200")
    etree.SubElement(ppr, A + "buNone")
    for text, style in para:
        r = etree.SubElement(p, A + "r")
        rpr = etree.SubElement(r, A + "rPr", lang="en-US", sz=str(int(round(size * 100))),
                               b="1" if "b" in style.split() else "0", i="1" if "i" in style.split() else "0")
        if "sub" in style:
            rpr.set("baseline", "-25000")
        elif "sup" in style:
            rpr.set("baseline", "30000")
        fill = etree.SubElement(rpr, A + "solidFill")
        if "navy" in style:
            etree.SubElement(fill, A + "srgbClr", val="1F3864")
        else:
            etree.SubElement(fill, A + "schemeClr", val="dk1")
        face = "Arial" if "math" in style else "Arial Narrow"
        for tag in ("latin", "ea", "cs", "sym"):
            etree.SubElement(rpr, A + tag, typeface=face)
        etree.SubElement(r, A + "t").text = text
    return p


FONT_DIR = "/System/Library/Fonts/Supplemental/"
_fonts = {}


def _font(style, size):
    """The font a run is drawn with, for measuring (macOS system fonts)."""
    from PIL import ImageFont
    words = style.split()
    if "math" in words:
        name = "Arial.ttf"
    else:
        name = {(False, False): "Arial Narrow.ttf", (True, False): "Arial Narrow Bold.ttf",
                (False, True): "Arial Narrow Italic.ttf", (True, True): "Arial Narrow Bold Italic.ttf"}[
            ("b" in words, "i" in words)]
    pts = size * (0.65 if ("sub" in words or "sup" in words) else 1.0)
    key = (name, pts)
    if key not in _fonts:
        _fonts[key] = ImageFont.truetype(FONT_DIR + name, int(round(pts * 10)))  # 10 px per point
    return _fonts[key]


def _lines(para, size, width_pt):
    """Word-wrap one paragraph the way the text box will, and count lines."""
    if isinstance(para, str):
        para = [(para, "")]
    words = []  # (word_with_trailing_space, width in points)
    for text, style in para:
        f = _font(style, size)
        for piece in text.replace(" ", " \0").split("\0"):
            if piece:
                words.append((piece, f.getlength(piece) / 10))
    lines, x = 1, 0.0
    for piece, wpt in words:
        if x > 0 and x + wpt - (f.getlength(" ") / 10 if piece.endswith(" ") else 0) > width_pt:
            lines += 1
            x = 0.0
        x += wpt
    return lines


def estimate_height(paragraphs, size, w):
    """Height the auto-fitting text box will take, in inches."""
    width_pt = w * 72 * 0.98
    lines = sum(_lines(p, size, width_pt) for p in paragraphs)
    line_h = size * 1.1 / 72  # measured from a Keynote export: 33 pt pitch at 29.87 pt
    return lines * line_h + (len(paragraphs) - 1) * 12 / 72 + 0.05


# ------------------------------------------------------------ the chart ---

def add_chart(poster, col, y, data):
    w = COL_W - 2 * PAD
    h = 10.5
    cd = XyChartData()
    names = {"cosine": "Cosine sampling", "luminance": "Luminance sampling only", "mis": "MIS (final)"}
    for key in ("cosine", "luminance", "mis"):
        s = cd.add_series(names[key])
        for spp, _, err in data[key]:
            s.add_data_point(spp, err)
    gf = poster.slide.shapes.add_chart(XL_CHART_TYPE.XY_SCATTER_LINES, Inches(COLS[col] + PAD), Inches(y),
                                       Inches(w), Inches(h), cd)
    gf.name = "Measurement chart"
    ch = gf.chart
    ch.font.size = Pt(22)
    ch.font.name = "Arial Narrow"
    ch.has_title = True
    ch.chart_title.text_frame.text = "Image error vs. samples per pixel (lower is better)"
    ch.chart_title.text_frame.paragraphs[0].runs[0].font.size = Pt(26)
    ch.chart_title.text_frame.paragraphs[0].runs[0].font.bold = True
    ch.has_legend = True
    ch.legend.position = XL_LEGEND_POSITION.BOTTOM
    ch.legend.include_in_layout = False
    colors = [RGBColor(0x8C, 0x8C, 0x8C), RGBColor(0xE0, 0x7A, 0x1F), NAVY]
    for s, c in zip(ch.plots[0].series, colors):
        s.format.line.color.rgb = c
        s.format.line.width = Pt(4)
        s.smooth = False
        s.marker.style = XL_MARKER_STYLE.CIRCLE
        s.marker.size = 12
        s.marker.format.fill.solid()
        s.marker.format.fill.fore_color.rgb = c
        s.marker.format.line.color.rgb = c
    xa, ya = ch.category_axis, ch.value_axis
    xa.has_title = True; xa.axis_title.text_frame.text = "samples per pixel (log scale)"
    ya.has_title = True; ya.axis_title.text_frame.text = "RMSE vs. reference (log scale)"
    for ax in (xa, ya):
        ax.axis_title.text_frame.paragraphs[0].runs[0].font.size = Pt(22)
        ax.axis_title.text_frame.paragraphs[0].runs[0].font.bold = False
        ax.has_major_gridlines = ax is ya
        if ax is ya:
            ax.major_gridlines.format.line.color.rgb = RGBColor(0xD9, 0xD9, 0xD9)
    xa.minimum_scale, xa.maximum_scale = 1, 256
    ya.minimum_scale, ya.maximum_scale = 0.005, 0.3
    ya.tick_labels.number_format = "0.000"; ya.tick_labels.number_format_is_linked = False
    # Log scale on both axes (python-pptx has no property for it).
    C = "{http://schemas.openxmlformats.org/drawingml/2006/chart}"
    for ax_el in (xa._element, ya._element):
        scaling = ax_el.find(C + "scaling")
        lb = etree.Element(C + "logBase", val="2" if ax_el is xa._element else "10")
        scaling.insert(0, lb)
    return y + h


# ------------------------------------------------------------- content ---

def build():
    imgs = prepare_images()
    data = read_measurement()
    mis16 = next(e for s, _, e in data["mis"] if s == 16)
    cos16 = next(e for s, _, e in data["cosine"] if s == 16)
    lum16 = next(e for s, _, e in data["luminance"] if s == 16)
    less = round(100 * (1 - mis16 / cos16))

    P = Poster()

    # Header ----------------------------------------------------------
    tb = P.title.text_frame._txBody
    ps = tb.findall("a:p", NS)
    runs = ps[0].findall("a:r", NS)
    runs[0].find("a:t", NS).text = "Final Project"
    runs[1].find("a:t", NS).text = ": Lit by a Photograph"
    sub = copy.deepcopy(ps[1])
    for r, t in zip(sub.findall("a:r", NS), ["Image-Based Lighting with an HDR Environment Map", ""]):
        r.find("a:t", NS).text = t
    ps[0].addnext(sub)
    name_runs = P.name_box.text_frame._txBody.findall(".//a:r", NS)
    name_runs[0].find("a:t", NS).text = "Student Name"   # <- put your name here

    # Column 1: Introduction + hero + lookup ---------------------------
    y = P.bar(0, TOP, "Introduction")
    y = P.text(0, y, [
        [("Goal: ", "b"), ("make rendered objects look as if they were photographed in a real place, "
                          "by lighting them with a photograph of that place instead of with point lights.", "")],
        [("An HDR environment map stores the light arriving from every direction. One lookup, ", ""),
         ("“what light comes from direction d?”", "i"),
         (", is at once the background, the reflection in a mirror, and the light that falls on a matte surface.", "")],
        [("Builds on: ", "b"), ("Image-Based Lighting, Refraction, Texture Mapping, Sampling & Distributed Ray Tracing.", "")],
    ]) + 0.3
    y = P.picture(0, y, imgs["hero.png"]) + 0.1
    y = P.text(0, y, ["Hero image: 1920×1080, 256 rays per pixel. No point lights: all of the light "
                      "comes from Venice Sunset, a 1024×512 HDR photograph."], size=SMALL_PT) + 0.5

    y = P.bar(0, y, "Methodology: the environment map")
    y = P.text(0, y, [
        [("Lookup. ", "b"), ("A ray that hits nothing returns the map in its direction d:", "")],
        [("u = atan2(d.x, −d.z) / 2π + 0.5      v = acos(d.y) / π", "math center")],
        "Bilinear filtering between the four nearest texels; u wraps around, v is clamped at the poles.",
        [("Tone mapping. ", "b"), ("The sun is over 6000, a screen shows 0 to 1. Multiply by the exposure, "
                                    "compress with Reinhard, then gamma:", "")],
        [("c → c / (1 + c) → c", "math center"), ("1/2.2", "math sup")],
    ]) + 0.3
    half = (COL_W - 2 * PAD - 0.3) / 2
    y = P.picture(0, y, imgs["sky_gamma_only.png"]) + 0.05
    y = P.text(0, y, [[("Gamma only: the sky clips to white", "center")]], size=SMALL_PT) + 0.2
    y = P.picture(0, y, imgs["sky_reinhard.png"]) + 0.05
    P.text(0, y, [[("Reinhard: the same HDR values keep the sunset\u2019s color", "center")]], size=SMALL_PT)

    # Column 2: glass + sampling -------------------------------------
    y = P.bar(1, TOP, "Methodology: glass")
    y = P.picture(1, y, imgs["glass_detail.png"], w=8.4, x_off=0.75) + 0.1
    y = P.text(1, y, [[("Clear glass (index 1.5) and green glass that absorbs red and blue.", "center")]],
               size=SMALL_PT) + 0.3
    y = P.text(1, y, [
        [("Snell’s law ", "b"), ("bends the ray: n₁ sin θᵢ = n₂ sin θₜ. "
                                      "Past the critical angle there is no θₜ: total internal reflection.", "")],
        [("Fresnel (Schlick): ", "b"), ("glass reflects more at grazing angles.", "")],
        [("R = R₀ + (1 − R₀)(1 − cos θ)⁵    L = R·L", "math center"),
         ("refl", "math sub"), (" + (1 − R)·L", "math"), ("refr", "math sub")],
        [("Epsilon fix: ", "b"), ("the refracted ray starts just inside the surface (p − εn), the "
                                  "reflected one just outside (p + εn); otherwise a ray re-hits the surface it left.", "")],
        [("Beer–Lambert: ", "b"), ("after travelling a distance s inside, light keeps e", ""),
         ("−σs", "math sup"), (" of itself, so thick glass is darker green.", "")],
    ]) + 0.5

    y = P.bar(1, y, "Methodology: light on matte surfaces")
    y = P.text(1, y, [
        "A matte point gathers light from the whole sky above it:",
        [("L = (k", "math center"), ("d", "math sub"), (" / π) ∫ L", "math"), ("env", "math sub"),
         ("(ω) cos θ dω", "math")],
        "There are too many directions to add up, so we pick random ones (Monte Carlo) and average:",
        [("1. Cosine sampling: ", "b"), ("directions near the normal more often. Finds the big sky well, "
                                         "the tiny sun almost never.", "")],
        [("2. Luminance sampling: ", "b"), ("pick texels in proportion to brightness × sin θ "
                                            "(a row, then a column, by inverting running sums), plus a shadow ray.", "")],
        [("3. Multiple importance sampling: ", "b"), ("use both, and weight each sample by", "")],
        [("w = p", "math center"), ("this", "math sub"), (" / (p", "math"), ("this", "math sub"), (" + p", "math"),
         ("other", "math sub"), (")", "math")],
        "The two weights add to 1 for every direction, so light is counted once, and each direction is "
        "trusted mostly to the strategy more likely to find it.",
    ]) + 0.3
    third = (COL_W - 2 * PAD - 0.6) / 3
    for i, (m, label) in enumerate([("cosine", "1. Cosine"), ("luminance", "2. Luminance"), ("mis", "3. MIS")]):
        yb = P.picture(1, y, imgs["noise_%s.png" % m], w=third, x_off=i * (third + 0.3)) + 0.05
        P.text(1, yb, [[(label, "center")]], size=SMALL_PT, w=third, x_off=i * (third + 0.3))
    P.text(1, yb + 0.5, [[("Same 16 rays/pixel, enlarged 3\u00d7: floor and matte ball.", "center")]], size=SMALL_PT)

    # Column 3: results -----------------------------------------------
    y = P.bar(2, TOP, "Analysis and Results")
    y = P.text(2, y, [[("Before: ", "b"), ("the renderer before this project. A flat sky color, one point light "
                                           "where the sun is, no reflection or refraction.", "")]]) + 0.2
    y = P.picture(2, y, imgs["before.png"]) + 0.4
    y = P.text(2, y, [[("After: ", "b"), ("same scene and camera, lit only by the HDR map.", "")]]) + 0.2
    y = P.picture(2, y, imgs["after.png"]) + 0.6

    y = P.bar(2, y, "A bug and its fix: fireflies")
    P.picture(2, y, imgs["fireflies_bug.png"], w=half)
    y2 = P.picture(2, y, imgs["fireflies_fix.png"], w=half, x_off=half + 0.3) + 0.1
    P.text(2, y2, [[("Bug: cosine sampling, 64 rays/pixel", "center")]], size=SMALL_PT, w=half)
    y = P.text(2, y2, [[("Fix: MIS, same 64 rays/pixel", "center")]], size=SMALL_PT, w=half, x_off=half + 0.3) + 0.3
    y = P.text(2, y, [
        "White specks on the floor (enlarged 3\u00d7) where light focused by the green glass lands: a random "
        "ray that happens to reach the 6000-bright sun adds about 6000 / 64 \u2248 94 to one pixel, far "
        "brighter than its neighbours.",
        "Aiming some rays at the sun, and weighting those hits with MIS, removes the bright specks. A faint "
        "trace of the glass caustic remains: a shadow ray cannot bend through glass, so that light is still "
        "found only by chance.",
    ]) + 0.5
    y = P.bar(2, y, "Verification: 113 automated tests")
    P.text(2, y, [
        [("Energy: ", "b"), ("in a uniform white world, clear glass returns white at every angle and a "
                             "white floor returns the sky.", "")],
        [("Optics: ", "b"), ("Snell\u2019s law, total internal reflection past 41.8\u00b0, R\u2080 = 4% for glass.", "")],
        [("Sampling: ", "b"), ("the map\u2019s pdf integrates to 1; all three strategies agree on the mean.", "")],
    ])

    # Column 4: measurement, conclusions, references -------------------
    y = P.bar(3, TOP, "Measurement")
    y = add_chart(P, 3, y, data) + 0.2
    y = P.text(3, y, [
        [("Conditions: ", "b"), ("480×270, hero scene (5 spheres + floor, 0 triangles), error against a 2304 rays/pixel "
                                 "reference, 12 threads, Apple M4 Pro.", "")],
        [("At 16 rays/pixel MIS has %d%% less error than cosine sampling " % less, ""),
         ("(%.3f vs %.3f)." % (mis16, cos16), "")],
        [("Surprise: ", "b"), ("luminance sampling alone is worse (%.3f). The sun is only 3° above the "
                               "horizon, so it grazes the floor: samples go to the sun but add little, while the "
                               "sky that really lights the floor is undersampled." % lum16, "")],
    ]) + 0.4
    y = P.bar(3, y, "Summary/Conclusions")
    y = P.text(3, y, [
        "One environment lookup lights, reflects and backgrounds the whole scene. Glass needs Fresnel, "
        "total internal reflection and the right epsilon side; HDR light needs tone mapping; a tiny bright "
        "sun needs importance sampling, and MIS, because no single strategy wins everywhere.",
    ]) + 0.4
    y = P.bar(3, y, "Key References")
    y = P.text(3, y, [
        "[1] J. F. Blinn, M. E. Newell. Texture and reflection in computer generated images. CACM 19(10), 1976.",
        "[2] P. Debevec. Rendering synthetic objects into real scenes. SIGGRAPH 1998.",
        "[3] E. Reinhard et al. Photographic tone reproduction for digital images. ACM TOG 21(3), 2002.",
        "[4] E. Veach, L. Guibas. Optimally combining sampling techniques for Monte Carlo rendering. SIGGRAPH 1995.",
        "[5] M. Pharr, W. Jakob, G. Humphreys. Physically Based Rendering, 4th ed., 2023.",
        "[6] C. Schlick. An inexpensive BRDF model for physically-based rendering. CGF 13(3), 1994.",
    ], size=24) + 0.4
    y = P.bar(3, y, "Acknowledgements")
    P.text(3, y, ["Venice Sunset HDR by Greg Zaal, Poly Haven (CC0). Thanks to Professor Kevin Smith."],
           size=SMALL_PT)

    P.prs.save(OUT)
    print("wrote", OUT)


if __name__ == "__main__":
    build()
