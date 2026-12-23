"""Draws the program icon and the pictures in the Windows installer (desktop/build/).

    python3 tools/make_installer_art.py SCREENSHOT.png

SCREENSHOT is a picture of the game at sunset (any 16:9 picture works); the installer's side picture is cut from it.
The results are committed, so this only needs to run when the artwork changes.
"""
import sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont, ImageFilter

OUT = Path(__file__).resolve().parent.parent / "desktop" / "build"
BOLD = "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf"
REG = "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf"
PLANE = [(32, 4), (34, 6), (35, 10), (35, 24), (59, 38), (59, 43), (35, 34), (35, 47), (42, 52), (42, 56), (32, 53),
         (22, 56), (22, 52), (29, 47), (29, 34), (5, 43), (5, 38), (29, 24), (29, 10), (30, 6)]


def gradient(size, top, bottom):
    w, h = size
    img = Image.new("RGB", size)
    px = img.load()
    for y in range(h):
        t = y / max(1, h - 1)
        c = tuple(round(top[i] + (bottom[i] - top[i]) * t) for i in range(3))
        for x in range(w):
            px[x, y] = c
    return img


def plane_mark(size, colour=(255, 255, 255, 255), angle=-38):
    """A white aeroplane seen from above, on a transparent square."""
    big = 4 * size
    layer = Image.new("RGBA", (big, big), (0, 0, 0, 0))
    k = big * 0.62 / 64
    off = big * 0.19
    ImageDraw.Draw(layer).polygon([(off + x * k, off + y * k) for x, y in PLANE], fill=colour)
    return layer.rotate(-angle, resample=Image.BICUBIC, center=(big / 2, big / 2)).resize((size, size), Image.LANCZOS)


def icon(size=1024):
    base = gradient((size, size), (24, 33, 82), (255, 138, 61))
    glow = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(glow)
    d.ellipse([size * 0.1, size * 0.62, size * 0.9, size * 1.5], fill=(255, 214, 150, 150))
    glow = glow.filter(ImageFilter.GaussianBlur(size * 0.08))
    base = Image.alpha_composite(base.convert("RGBA"), glow)
    shadow = plane_mark(size, (0, 0, 0, 150)).filter(ImageFilter.GaussianBlur(size * 0.02))
    base.alpha_composite(shadow, (int(size * 0.012), int(size * 0.025)))
    base.alpha_composite(plane_mark(size))
    mask = Image.new("L", (size, size), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, size - 1, size - 1], radius=size * 0.22, fill=255)
    out = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    out.paste(base, (0, 0), mask)
    return out


def sidebar(photo, size=(164, 314), uninstall=False):
    w, h = size
    pw, ph = photo.size
    cw = round(ph * 0.84 * w / h)                       # a tall cut through the middle, around the plane
    left = round(pw * 0.5 - cw / 2)
    cut = photo.crop((left, round(ph * 0.10), left + cw, round(ph * 0.10) + round(ph * 0.84))).resize(size, Image.LANCZOS)
    shade = Image.new("RGBA", size, (0, 0, 0, 0))
    px = shade.load()
    for y in range(h):
        a = int(max(0, (y / h - 0.55)) / 0.45 * 215)
        for x in range(w):
            px[x, y] = (4, 10, 22, a)
    img = Image.alpha_composite(cut.convert("RGBA"), shade)
    d = ImageDraw.Draw(img)
    d.text((14, h - 74), "FLYING", font=ImageFont.truetype(BOLD, 25), fill=(255, 255, 255, 255))
    d.text((14, h - 46), "SIMULATOR", font=ImageFont.truetype(REG, 19), fill=(255, 214, 160, 255))
    d.text((15, h - 22), "THE WHOLE REAL WORLD", font=ImageFont.truetype(REG, 9), fill=(190, 205, 225, 255))
    img = img.convert("RGB")
    return img.convert("L").convert("RGB") if uninstall else img


def header(size=(150, 57)):
    img = Image.new("RGB", size, (255, 255, 255))
    mark = icon(256).resize((40, 40), Image.LANCZOS)
    img.paste(mark, (size[0] - 48, 8), mark)
    d = ImageDraw.Draw(img)
    d.text((8, 15), "Flying", font=ImageFont.truetype(BOLD, 14), fill=(18, 30, 60))
    d.text((8, 32), "Simulator", font=ImageFont.truetype(REG, 13), fill=(232, 110, 40))
    return img


def main():
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    OUT.mkdir(parents=True, exist_ok=True)
    photo = Image.open(sys.argv[1]).convert("RGB")
    big = icon(1024)
    big.save(OUT / "icon.png")
    big.save(OUT / "icon.ico", format="ICO", sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
    sidebar(photo).save(OUT / "installerSidebar.bmp")
    sidebar(photo, uninstall=True).save(OUT / "uninstallerSidebar.bmp")
    header().save(OUT / "installerHeader.bmp")
    print("wrote", ", ".join(sorted(p.name for p in OUT.iterdir())))


if __name__ == "__main__":
    main()
