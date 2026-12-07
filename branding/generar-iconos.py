"""Genera los iconos de la aplicación a partir de branding/Kuepaloni-logo.jpg.

Recorta el margen blanco del logo, redondea las esquinas con transparencia y escribe:

  app/assets/icon.png   256x256: icono de la ventana y logo dentro del programa
  app/assets/icon.ico   icono del .exe, en varios tamaños

Uso (requiere Pillow):  python branding/generar-iconos.py
"""

from pathlib import Path

from PIL import Image, ImageChops, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
LOGO = ROOT / "branding" / "Kuepaloni-logo.jpg"
OUT = ROOT / "app" / "assets"

ICO_SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]
INSET = 3  # píxeles recortados de más, para no dejar un filo blanco
RADIUS = 0.045  # radio de las esquinas, como fracción del lado


def rounded_logo() -> Image.Image:
    """El cuadro de color del logo, sin el margen blanco y con esquinas transparentes."""
    logo = Image.open(LOGO).convert("RGB")
    white = Image.new("RGB", logo.size, "white")
    not_white = ImageChops.difference(logo, white).convert("L").point(lambda v: 255 if v > 40 else 0)
    left, top, right, bottom = not_white.getbbox()
    side = min(right - left, bottom - top) - 2 * INSET
    square = logo.crop((left + INSET, top + INSET, left + INSET + side, top + INSET + side))

    # La máscara se dibuja a 4x y se reduce, para que el borde quede suave.
    big = side * 4
    mask = Image.new("L", (big, big), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, big - 1, big - 1), radius=round(big * RADIUS), fill=255)
    square.putalpha(mask.resize((side, side), Image.Resampling.LANCZOS))
    return square


def scaled(image: Image.Image, size: int) -> Image.Image:
    # Se reduce con el color premultiplicado para que el fondo transparente no tiña el borde.
    return image.convert("RGBa").resize((size, size), Image.Resampling.LANCZOS).convert("RGBA")


def main() -> None:
    logo = rounded_logo()
    OUT.mkdir(parents=True, exist_ok=True)

    scaled(logo, 256).save(OUT / "icon.png", optimize=True)

    frames = [scaled(logo, size) for size in ICO_SIZES]
    frames[-1].save(
        OUT / "icon.ico",
        format="ICO",
        sizes=[(size, size) for size in ICO_SIZES],
        append_images=frames[:-1],
    )
    for name in ("icon.png", "icon.ico"):
        print(f"{OUT / name}  ({(OUT / name).stat().st_size:,} bytes)")


if __name__ == "__main__":
    main()
