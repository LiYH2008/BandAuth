import io
import struct
import sys
from pathlib import Path

from PIL import Image


def bitmap(png):
    return bytes.fromhex('19 10 00 00 34 00 34 00 d0 00 00 00') + png.tobytes('raw', 'BGRA')


source = Path(sys.argv[1])
root = Path(__file__).resolve().parent
catalog = bytearray(b'SBI1')
previews = {}
for path in sorted(source.iterdir()):
    if path.suffix not in ('.png', '.webp'):
        continue
    name = path.stem.encode('ascii')
    image = Image.open(path).convert('RGBA')
    image.thumbnail((52, 52), Image.Resampling.LANCZOS)
    canvas = Image.new('RGBA', (52, 52))
    canvas.paste(image, ((52 - image.width) // 2, (52 - image.height) // 2))
    data = io.BytesIO()
    canvas.save(data, format='PNG', optimize=True)
    png = data.getvalue()
    catalog.extend(struct.pack('<BH', len(name), len(png)) + name + png)
    if path.stem in ('github', 'google', 'steam', 'binance'):
        previews[path.stem] = bitmap(canvas)

assert len(previews) == 4
with (root / 'stratum-icons.bin').open('xb') as file:
    file.write(catalog)
with (root / '../watch/bandtotp/assets/devbox-stratum.bin').open('xb') as file:
    for name in ('github', 'google', 'steam', 'binance'):
        file.write(previews[name])
