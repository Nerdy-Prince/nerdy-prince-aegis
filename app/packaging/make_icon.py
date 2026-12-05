#!/usr/bin/env python3
"""Draw the Aegis app icon (purple cyberpunk glass) without external assets."""
import math
from PIL import Image, ImageDraw

S = 512
img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
d = ImageDraw.Draw(img)

d.rounded_rectangle([0, 0, S - 1, S - 1], radius=104, fill=(11, 6, 24, 255))
d.rounded_rectangle([0, 0, S - 1, S - 1], radius=104, outline=(169, 112, 255, 120), width=3)

for i in range(22, 0, -1):
    alpha = int(30 * i / 22)
    pad = i * 4
    d.rounded_rectangle(
        [pad, pad, S - 1 - pad, S - 1 - pad],
        radius=104 - i * 3,
        outline=(169, 112, 255, alpha),
        width=2,
    )

cx = cy = S / 2
r = S * 0.30
pts = [
    (cx + r * math.cos(math.pi / 6 + i * math.pi / 3), cy + r * math.sin(math.pi / 6 + i * math.pi / 3))
    for i in range(6)
]
d.polygon(pts, outline=(203, 164, 255, 255), width=10)
r2 = r * 0.72
pts2 = [
    (cx + r2 * math.cos(math.pi / 6 + i * math.pi / 3), cy + r2 * math.sin(math.pi / 6 + i * math.pi / 3))
    for i in range(6)
]
d.polygon(pts2, outline=(169, 112, 255, 150), width=4)

d.line([(cx - r * 0.45, cy + r * 0.28), (cx, cy - r * 0.52)], fill=(203, 164, 255, 255), width=18)
d.line([(cx, cy - r * 0.52), (cx + r * 0.45, cy + r * 0.28)], fill=(203, 164, 255, 255), width=18)
d.line([(cx - r * 0.30, cy + r * 0.04), (cx + r * 0.30, cy + r * 0.04)], fill=(255, 79, 216, 255), width=16)
d.ellipse([cx - 9, cy - r - 14, cx + 9, cy - r + 4], fill=(42, 232, 255, 255))

img.save("app/assets/icon.png")
img.resize((256, 256), Image.LANCZOS).save("app/assets/icon-256.png")
print("wrote app/assets/icon.png and icon-256.png")
