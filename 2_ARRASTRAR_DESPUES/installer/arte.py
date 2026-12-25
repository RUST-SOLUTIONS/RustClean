"""Genera las imágenes del instalador al tamaño exacto de cada escala de pantalla."""
from PIL import Image, ImageDraw
import sys
logo = Image.open(sys.argv[1]).convert("RGBA")
BG = (11, 14, 18)
for w in [191, 215, 239, 263, 287, 311, 334, 358, 382, 430, 478, 526, 573]:
    name, h = w, round(w * 1.895)
    k = 4
    # Margen: el instalador recorta lo que sobra, así que nunca falta imagen.
    aw, ah = w + 24, round(w * 2.45) + 20
    im = Image.new("RGB", (aw * k, ah * k))
    d = ImageDraw.Draw(im)
    a, b = (24, 29, 36), (18, 58, 80)
    for y in range(ah * k):
        t = max(0, y / (h * k) - .35) / .65
        d.line([(0, y), (aw * k, y)], fill=tuple(round(a[i] + (b[i] - a[i]) * t) for i in range(3)))
    cx, cy = aw * k // 2, round(ah * k * .45)
    for r, c in [(1.05, (38, 58, 72)), (.8, (42, 72, 92)), (.56, (49, 92, 116))]:
        r = r * w * k * .75
        d.ellipse([cx - r, cy - r, cx + r, cy + r], outline=c, width=k)
    im = im.resize((aw, ah), Image.LANCZOS)
    s = round(w * .62)
    l = logo.resize((s, s), Image.LANCZOS)
    im.paste(l, ((aw - s) // 2, round(ah * .45) - s // 2), l)
    im.save(f"lado{name}.bmp")
