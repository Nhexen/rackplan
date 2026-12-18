"""Génère le logo de RackPlan (assets/icon.png, assets/icon.ico).

Dessin vectoriel simple, rendu en suréchantillonnage x4 puis réduit.
Usage : python tools/make_icon.py
"""
from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
S = 1024  # taille de travail


def lerp(a, b, t):
    return tuple(int(a[i] + (b[i] - a[i]) * t) for i in range(len(a)))


def logo(size: int) -> Image.Image:
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    # Fond : carré arrondi en dégradé bleu (accent de l'interface).
    grad = Image.new("RGBA", (S, S))
    gd = ImageDraw.Draw(grad)
    top, bottom = (0x5B, 0xA6, 0xFF, 255), (0x0B, 0x54, 0xAD, 255)
    for y in range(S):
        gd.line([(0, y), (S, y)], fill=lerp(top, bottom, y / S))
    mask = Image.new("L", (S, S), 0)
    ImageDraw.Draw(mask).rounded_rectangle([40, 40, S - 40, S - 40], radius=220, fill=255)
    img.paste(grad, (0, 0), mask)
    d = ImageDraw.Draw(img)
    # Baie : cadre blanc et montants.
    x0, x1, y0, y1 = 300, 724, 210, 814
    d.rounded_rectangle([x0, y0, x1, y1], radius=36, outline=(255, 255, 255, 255), width=44)
    # Trois appareils : barres blanches avec voyants.
    leds = [(0x3D, 0xDC, 0x84), (0xFF, 0xC8, 0x3D), (0x3D, 0xDC, 0x84)]
    for i, y in enumerate([300, 450, 600]):
        d.rounded_rectangle([x0 + 70, y, x1 - 70, y + 96], radius=18, fill=(255, 255, 255, 235))
        cx, cy = x1 - 104, y + 48
        d.ellipse([cx - 18, cy - 18, cx + 18, cy + 18], fill=leds[i] + (255,))
        for k in range(4):
            px = x0 + 108 + k * 48
            d.rounded_rectangle([px, y + 30, px + 34, y + 66], radius=6, fill=(0x0B, 0x54, 0xAD, 255))
    # Pieds.
    d.rounded_rectangle([x0 + 20, y1 - 10, x0 + 90, y1 + 40], radius=12, fill=(255, 255, 255, 255))
    d.rounded_rectangle([x1 - 90, y1 - 10, x1 - 20, y1 + 40], radius=12, fill=(255, 255, 255, 255))
    return img.resize((size, size), Image.LANCZOS)


def main():
    out = ROOT / "assets"
    out.mkdir(exist_ok=True)
    big = logo(512)
    big.save(out / "icon.png")
    big.save(out / "icon.ico", sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
    print("assets/icon.png, assets/icon.ico")


if __name__ == "__main__":
    main()
