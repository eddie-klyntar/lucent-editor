#!/usr/bin/env python3
"""Generate LUCENT application icons (deterministic, no placeholders).

Writes src-tauri/icons/{32x32.png,128x128.png,128x128@2x.png,icon.png,icon.ico}
and public/favicon.png. Run: python scripts/generate-icons.py  (needs Pillow).
"""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
CANVAS_TOP = (10, 14, 19)
CANVAS_BOT = (21, 28, 38)
ACCENT = (142, 168, 255)
TEXT = (237, 242, 247)


def lerp(a, b, t):
    return tuple(int(a[i] + (b[i] - a[i]) * t) for i in range(3))


def master(size=1024):
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    # Rounded-square canvas with vertical gradient.
    grad = Image.new("RGBA", (size, size))
    gd = ImageDraw.Draw(grad)
    for y in range(size):
        gd.line([(0, y), (size, y)], fill=lerp(CANVAS_TOP, CANVAS_BOT, y / size) + (255,))
    mask = Image.new("L", (size, size), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, size - 1, size - 1], radius=int(size * 0.22), fill=255)
    img.paste(grad, (0, 0), mask)

    d = ImageDraw.Draw(img)
    s = size
    # Incoming light beam (left) refracting into a spectrum fan (right).
    beam = [(int(s * 0.10), int(s * 0.50)), int(s * 0.055)]
    d.line([ (int(s*0.08), int(s*0.50)), (int(s*0.40), int(s*0.50)) ],
           fill=TEXT + (230,), width=int(s * 0.045))
    spectrum = [(255, 107, 107), (232, 180, 76), (76, 195, 138), (124, 184, 255), (189, 147, 249)]
    cx, cy = int(s * 0.42), int(s * 0.50)
    for i, col in enumerate(spectrum):
        ang = (-2 + i) * 0.16
        x2 = int(s * 0.90)
        y2 = int(cy + ang * s * 1.1)
        d.line([(cx, cy), (x2, y2)], fill=col + (235,), width=int(s * 0.035))
    # Prism triangle.
    tri = [(int(s*0.34), int(s*0.30)), (int(s*0.34), int(s*0.70)), (int(s*0.56), int(s*0.50))]
    d.polygon(tri, fill=ACCENT + (70,), outline=ACCENT + (255,))
    d.line(tri + [tri[0]], fill=TEXT + (200,), width=int(s * 0.012))
    # Soft glass highlight along the top edge.
    hl = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    ImageDraw.Draw(hl).rounded_rectangle(
        [int(s*0.05), int(s*0.04), int(s*0.95), int(s*0.30)],
        radius=int(s*0.16), fill=(255, 255, 255, 26))
    hl = hl.filter(ImageFilter.GaussianBlur(int(s * 0.02)))
    img.alpha_composite(hl)
    return img


def main():
    icons = ROOT / "src-tauri" / "icons"
    icons.mkdir(parents=True, exist_ok=True)
    (ROOT / "public").mkdir(parents=True, exist_ok=True)
    m = master()
    m.resize((32, 32), Image.LANCZOS).save(icons / "32x32.png")
    m.resize((128, 128), Image.LANCZOS).save(icons / "128x128.png")
    m.resize((256, 256), Image.LANCZOS).save(icons / "128x128@2x.png")
    m.resize((512, 512), Image.LANCZOS).save(icons / "icon.png")
    m.resize((32, 32), Image.LANCZOS).save(ROOT / "public" / "favicon.png")
    sizes = [16, 24, 32, 48, 64, 128, 256]
    frames = [m.resize((n, n), Image.LANCZOS) for n in sizes]
    frames[0].save(icons / "icon.ico", format="ICO",
                   sizes=[(n, n) for n in sizes], append_images=frames[1:])
    print("icons written:", ", ".join(sorted(p.name for p in icons.iterdir())))


if __name__ == "__main__":
    main()
