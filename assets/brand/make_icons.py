from PIL import Image, ImageDraw

TILE, EDGE, BRASS, INK = "#17181b", "#3a3d44", "#e2b04a", "#e8e9ec"
SS = 16


def full(d, k):
    # 256-unit master: screen tile, brass key inlaid in the bottom-left corner, outline key beside it.
    d.rounded_rectangle([4 * k, 4 * k, 252 * k - 1, 252 * k - 1], 54 * k, fill=TILE, outline=EDGE, width=round(6 * k))
    d.rounded_rectangle([40 * k, 148 * k, 118 * k, 216 * k], 14 * k, fill=BRASS)
    d.rounded_rectangle([132 * k, 148 * k, 198 * k, 216 * k], 14 * k, outline=INK, width=round(13 * k))


def small(d, k):
    # 16-unit grid for 16-32 px: tile and the brass key only, edges on whole pixels.
    d.rounded_rectangle([0, 0, 16 * k - 1, 16 * k - 1], 3.5 * k, fill=TILE, outline=EDGE, width=round(1 * k))
    d.rounded_rectangle([2 * k, 9 * k, 8 * k - 1, 13 * k - 1], 1.2 * k, fill=BRASS)
    d.rounded_rectangle([9 * k, 9 * k, 14 * k - 1, 13 * k - 1], 1.2 * k, outline=INK, width=round(1 * k))


def render(size):
    big = Image.new("RGBA", (size * SS, size * SS), (0, 0, 0, 0))
    d = ImageDraw.Draw(big)
    if size <= 32:
        small(d, size * SS / 16)
    else:
        full(d, size * SS / 256)
    return big.resize((size, size), Image.LANCZOS)


# Run from the repo root: python assets/brand/make_icons.py
sizes = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256]
imgs = [render(s) for s in sizes]
imgs[-1].save("assets/windows/app.ico", sizes=[(s, s) for s in sizes], append_images=imgs[:-1])
render(128).save("assets/brand/inlay-128.png")
render(512).save("assets/brand/inlay-512.png")
