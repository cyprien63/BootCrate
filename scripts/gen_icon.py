#!/usr/bin/env python3
"""Generate BootCrate's icon assets (PNG + ICO) without external tooling."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "assets"
ASSETS.mkdir(exist_ok=True)

S = 1024
BG = (17, 19, 26, 255)
BORDER = (48, 54, 68, 255)
AMBER = (245, 165, 36, 255)
AMBER_DARK = (196, 124, 18, 255)
AMBER_LIGHT = (255, 196, 84, 255)
INK = (20, 22, 30, 255)


def rounded_mask(size: int, radius: int) -> Image.Image:
    mask = Image.new("L", (size, size), 0)
    d = ImageDraw.Draw(mask)
    d.rounded_rectangle((0, 0, size - 1, size - 1), radius=radius, fill=255)
    return mask


def make_icon() -> Image.Image:
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle((8, 8, S - 9, S - 9), radius=210, fill=BG, outline=BORDER, width=10)

    # Soft amber glow behind the crate.
    glow = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    gd = ImageDraw.Draw(glow)
    gd.ellipse((230, 250, 800, 820), fill=(245, 165, 36, 90))
    glow = glow.filter(ImageFilter.GaussianBlur(90))
    img.alpha_composite(glow)

    # Isometric crate: top, left, right faces.
    top = [(512, 186), (782, 330), (512, 474), (242, 330)]
    left = [(242, 330), (512, 474), (512, 764), (242, 620)]
    right = [(512, 474), (782, 330), (782, 620), (512, 764)]
    d.polygon(top, fill=AMBER_LIGHT)
    d.polygon(left, fill=AMBER_DARK)
    d.polygon(right, fill=AMBER)

    # Crate slats.
    for offset in (92, 178):
        d.line([(242, 330 + offset), (512, 474 + offset)], fill=(255, 224, 160, 120), width=12)
        d.line([(512, 474 + offset), (782, 330 + offset)], fill=(120, 74, 10, 110), width=12)
    d.line([(512, 474), (512, 764)], fill=INK, width=16)
    d.line([(242, 330), (512, 474), (782, 330)], fill=INK, width=16)

    # Latch on the front edge.
    d.rounded_rectangle((470, 548, 554, 636), radius=18, fill=BG, outline=AMBER_LIGHT, width=12)
    d.ellipse((494, 562, 530, 598), fill=AMBER_LIGHT)

    # Subtle highlight on top.
    d.line([(300, 330), (512, 224), (724, 330)], fill=(255, 245, 220, 180), width=14)

    mask = rounded_mask(S, 210)
    img.putalpha(Image.composite(img.getchannel("A"), Image.new("L", (S, S), 0), mask))
    return img


def main() -> None:
    icon = make_icon()
    icon.save(ASSETS / "bootcrate.png")
    icon.resize((256, 256), Image.LANCZOS).save(ASSETS / "bootcrate-256.png")
    icon.resize((512, 512), Image.LANCZOS).save(ASSETS / "bootcrate-512.png")
    icon.save(
        ASSETS / "bootcrate.ico",
        sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
    )
    print("generated", ASSETS)


if __name__ == "__main__":
    main()
