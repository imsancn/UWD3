from PIL import Image, ImageDraw, ImageFilter, ImageFont
import math

S = 2
L = 1024 * S
def sc(v): return int(round(v * S))
def lerp(a, b, t): return a + (b - a) * t

def squircle_points(cx, cy, a, b, n=4.6, steps=720, inset=0):
    pts = []
    aa, bb = a - inset, b - inset
    for i in range(steps):
        t = 2 * math.pi * i / steps
        ct, st = math.cos(t), math.sin(t)
        pts.append((sc(cx + aa * math.copysign(abs(ct) ** (2.0 / n), ct)),
                    sc(cy + bb * math.copysign(abs(st) ** (2.0 / n), st))))
    return pts

# ---------- dark navy tile ----------
N = 360
c_top = (20, 29, 43)      # #141D2B
c_mid = (13, 17, 22)      # #0D1116 (UWD2 banner ink)
c_bot = (12, 27, 43)      # #0C1B2B
grad = Image.new('RGB', (N, N)); px = grad.load()
for y in range(N):
    for x in range(N):
        t = (x * 0.45 + y * 0.55) / (N - 1)
        if t < 0.55:
            u = t / 0.55; c = [lerp(c_top[i], c_mid[i], u) for i in range(3)]
        else:
            u = (t - 0.55) / 0.45; c = [lerp(c_mid[i], c_bot[i], u) for i in range(3)]
        # warm signal glow bottom-right, matching the UI accent
        dx, dy = x / N - 0.86, y / N - 0.9
        glow = 0.16 * math.exp(-(dx * dx + dy * dy) / (2 * 0.28 * 0.28))
        c[0] = lerp(c[0], 228, glow); c[1] = lerp(c[1], 87, glow); c[2] = lerp(c[2], 45, glow)
        # soft white sheen top-left
        dx2, dy2 = x / N - 0.22, y / N - 0.16
        sheen = 0.10 * math.exp(-(dx2 * dx2 + dy2 * dy2) / (2 * 0.30 * 0.30))
        c = [lerp(v, 255, sheen) for v in c]
        px[x, y] = tuple(max(0, min(255, int(round(v)))) for v in c)
grad = grad.resize((L, L), Image.Resampling.LANCZOS).convert('RGBA')

mask = Image.new('L', (L, L), 0)
ImageDraw.Draw(mask).polygon(squircle_points(512, 512, 448, 448), fill=255)
tile = grad; tile.putalpha(mask)

# drop shadow
smask = mask.filter(ImageFilter.GaussianBlur(sc(15))).point(lambda v: int(v * 0.52))
shadow = Image.composite(Image.new('RGBA', (L, L), (2, 6, 14, 255)), Image.new('RGBA', (L, L), (0, 0, 0, 0)), smask)
canvas = Image.new('RGBA', (L, L), (0, 0, 0, 0))
canvas.alpha_composite(shadow, (0, sc(12)))
canvas.alpha_composite(tile)

# crisp inner rim: cool light top-left, subtle cyan bottom-right
rim = Image.new('RGBA', (L, L), (0, 0, 0, 0)); rd = ImageDraw.Draw(rim)
rd.line(squircle_points(512, 512, 448, 448, inset=4), fill=(140, 175, 210, 90), width=sc(3), joint='curve')
canvas.alpha_composite(rim)

# ---------- white UWD glyph from UWD2 reference alpha ----------
src = Image.open('artifacts/uwd2-ref/assets/uwd2.png').convert('RGBA')
bbox = src.getchannel('A').getbbox()
glyph_alpha = src.getchannel('A').crop(bbox)
glyph_size = 620
gw = sc(glyph_size)
gh = int(round(gw * glyph_alpha.height / glyph_alpha.width))
glyph_alpha = glyph_alpha.resize((gw, gh), Image.Resampling.LANCZOS)
glyph = Image.new('RGBA', (gw, gh), (255, 255, 255, 0)); glyph.putalpha(glyph_alpha)
gx = sc(462) - gw // 2
gy = sc(486) - gh // 2
# glyph soft shadow
gsh_alpha = Image.new('L', (L, L), 0); gsh_alpha.paste(glyph_alpha, (gx, gy))
gsh_alpha = gsh_alpha.filter(ImageFilter.GaussianBlur(sc(8))).point(lambda v: int(v * 0.45))
gsh = Image.composite(Image.new('RGBA', (L, L), (0, 0, 0, 255)), Image.new('RGBA', (L, L), (0, 0, 0, 0)), gsh_alpha)
canvas.alpha_composite(gsh, (0, sc(8)))
canvas.alpha_composite(glyph, (gx, gy))

# ---------- badge with gradient 3 ----------
bx, by = 752, 734
# separator ring in tile ink
sep = Image.new('RGBA', (L, L), (0, 0, 0, 0)); sd = ImageDraw.Draw(sep)
sd.ellipse([sc(bx - 174), sc(by - 174), sc(bx + 174), sc(by + 174)], fill=(13, 17, 22, 255))
canvas.alpha_composite(sep)
# white outer ring
ring = Image.new('RGBA', (L, L), (0, 0, 0, 0)); rd2 = ImageDraw.Draw(ring)
rd2.ellipse([sc(bx - 156), sc(by - 156), sc(bx + 156), sc(by + 156)], fill=(255, 255, 255, 255))
canvas.alpha_composite(ring)
# inner disc: flat signal orange shared with the home page accent
R = 130
disc = Image.new('RGBA', (sc(2 * R), sc(2 * R)), (228, 87, 45, 255))
dm = Image.new('L', (sc(2 * R), sc(2 * R)), 0)
ImageDraw.Draw(dm).ellipse([0, 0, sc(2 * R) - 1, sc(2 * R) - 1], fill=255)
canvas.paste(disc, (sc(bx - R), sc(by - R)), dm)
# digit 3
font = ImageFont.truetype(r'C:/Windows/Fonts/seguibl.ttf', sc(176))
digit = '3'
bb = ImageDraw.Draw(canvas).textbbox((0, 0), digit, font=font)
tw, th = bb[2] - bb[0], bb[3] - bb[1]
tx = sc(bx) - tw // 2 - bb[0]
ty = sc(by) - th // 2 - bb[1] - sc(2)
# shadow + white text
tsh = Image.new('RGBA', (L, L), (0, 0, 0, 0))
ImageDraw.Draw(tsh).text((tx, ty + sc(5)), digit, font=font, fill=(13, 17, 22, 80))
tsh = tsh.filter(ImageFilter.GaussianBlur(sc(5)))
canvas.alpha_composite(tsh)
ImageDraw.Draw(canvas).text((tx, ty), digit, font=font, fill=(255, 255, 255, 255))

master = canvas.resize((1024, 1024), Image.Resampling.LANCZOS)
master.save('artifacts/icon-uwd3-master-1024.png')

# preview sheet
PW, PH = 980, 560
prev = Image.new('RGB', (PW, PH), (32, 32, 34)); pd = ImageDraw.Draw(prev)
pd.rectangle([0, 280, PW, PH], fill=(242, 243, 246))
big = master.resize((256, 256), Image.Resampling.LANCZOS); prev.paste(big, (30, 12), big)
for row, y in enumerate((16, 292)):
    x = 330
    for size in (128, 64, 48, 32, 24, 16):
        im = master.resize((size, size), Image.Resampling.LANCZOS)
        prev.paste(im, (x, y + (128 - size)//2), im)
        x += size + 28
prev.save('artifacts/icon-uwd3-preview.png')
print('uwd3 icon generated')
