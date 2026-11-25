import os
from PIL import Image, ImageDraw, ImageFont

os.makedirs('src-tauri/installer', exist_ok=True)

def font(size, bold=True):
    for f in (r'C:\Windows\Fonts\segoeuib.ttf' if bold else r'C:\Windows\Fonts\segoeui.ttf', r'C:\Windows\Fonts\arialbd.ttf'):
        if os.path.exists(f):
            return ImageFont.truetype(f, size)
    return ImageFont.load_default()

def gradient(w, h, c1, c2, vertical=True):
    img = Image.new('RGB', (w, h), c1)
    px = img.load()
    for y in range(h):
        for x in range(w):
            t = (y / (h - 1)) if vertical else (x / (w - 1))
            px[x, y] = tuple(int(c1[i] + (c2[i] - c1[i]) * t) for i in range(3))
    return img

def logo(d, x, y, r):
    d.rounded_rectangle([x, y, x + r * 2, y + r * 2], radius=int(r * 0.6), fill=(255, 90, 54))
    d.ellipse([x + r * 0.55, y + r * 0.55, x + r * 1.45, y + r * 1.45], fill=(255, 255, 255))

# sidebar 164x314 (welcome / finish pages)
sb = gradient(164, 314, (30, 22, 20), (11, 12, 16))
d = ImageDraw.Draw(sb)
logo(d, 38, 46, 44)
d.text((82, 150), 'AnyRec', font=font(26), fill=(255, 255, 255), anchor='mm')
d.text((82, 178), 'Record. Edit. Publish.', font=font(11, False), fill=(190, 194, 208), anchor='mm')
d.rectangle([20, 230, 144, 232], fill=(255, 90, 54))
d.text((82, 262), 'Screen recorder', font=font(11, False), fill=(150, 154, 170), anchor='mm')
d.text((82, 278), '& video studio', font=font(11, False), fill=(150, 154, 170), anchor='mm')
sb.save('src-tauri/installer/sidebar.bmp')

# header 150x57
hd = gradient(150, 57, (30, 22, 20), (18, 19, 26), vertical=False)
d = ImageDraw.Draw(hd)
logo(d, 10, 12, 16)
d.text((52, 28), 'AnyRec', font=font(18), fill=(255, 255, 255), anchor='lm')
hd.save('src-tauri/installer/header.bmp')
print('assets ok')
