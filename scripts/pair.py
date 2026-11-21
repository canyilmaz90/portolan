"""Before and after side by side: python3 scripts/pair.py <out.png> <before.png> <after.png> <label>"""
import sys

from PIL import Image, ImageDraw, ImageFont

out, a, b, label = sys.argv[1:5]
A = Image.open(a).resize((960, 540))
B = Image.open(b).resize((960, 540))
W = Image.new("RGB", (1920, 580), (20, 20, 20))
W.paste(A, (0, 40))
W.paste(B, (960, 40))
d = ImageDraw.Draw(W)
try:
    f = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 24)
except OSError:
    f = None
d.text((12, 8), f"{label}: before", fill=(240, 230, 200), font=f)
d.text((972, 8), f"{label}: now", fill=(240, 230, 200), font=f)
W.save(out)
