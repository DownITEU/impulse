"""Generate a synthetic island, its tiles and pin icons for /?demo."""
from math import cos, sin, tau
from pathlib import Path

from PIL import Image, ImageDraw


out = Path(__file__).with_name('terrain')
out.mkdir(exist_ok=True)
with Image.new('RGB', (4096, 4096), '#102432') as image:
    draw = ImageDraw.Draw(image)
    for i, color in enumerate(('#244559', '#396070', '#b9aa7f', '#65765c', '#4c6453', '#384f43')):
        shore = []
        for j in range(720):
            angle = tau * j / 720
            radius = 1600 - 135 * i + 185 * sin(5 * angle) + 108 * cos(9 * angle) + 45 * sin(31 * angle)
            shore.append((2048 + radius * cos(angle), 2048 + radius * sin(angle)))
        draw.polygon(shore, color)
    for inset in range(0, 620, 52):
        draw.ellipse((1350 + inset, 1350 + inset, 2750 - inset, 2750 - inset), outline='#68785d', width=5)
    image.save(out / '4096.jpg', quality=86)
    for level in range(5):
        count = 1 << level
        plane = image.resize((256 * count,) * 2, Image.Resampling.BOX)
        if level == 3:
            plane.save(out / '2048.jpg', quality=86)
        for row in range(count):
            for col in range(count):
                x, y = col * 256, row * 256
                part = plane.crop((x, y, x + 256, y + 256))
                part.save(out / f'{level}-{col}-{row}.jpg', quality=86)

for i, color in enumerate(('#ffaa45', '#67c9ed', '#bc98ff')):
    pin = Image.new('RGBA', (104, 152))
    draw = ImageDraw.Draw(pin)
    ink = '#101214'
    for pad, fill in [(0, ink), (7, color)]:
        draw.polygon([(10 + pad, 76), (52, 149 - 2 * pad), (94 - pad, 76)], fill)
        draw.ellipse((3 + pad, 4 + pad, 101 - pad, 102 - pad), fill)
    if i == 0:
        draw.rectangle((33, 34, 71, 72), outline=ink, width=6)
        draw.line((33, 34, 71, 72), ink, 6)
        draw.line((33, 72, 71, 34), ink, 6)
    elif i == 1:
        draw.line((32, 80, 32, 30, 72, 30, 72, 55, 32, 55), ink, 7)
    else:
        draw.line((31, 53, 73, 53), ink, 9)
        draw.line((52, 32, 52, 74), ink, 9)
    pin.resize((52, 76), Image.Resampling.LANCZOS).save(out / f'{i}.png')
