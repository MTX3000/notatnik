#!/usr/bin/env python3
"""Generuje ikony aplikacji (PNG, ICO, surowe RGBA) do katalogu assets/.

Wymaga: pip install pillow
Uruchomienie: python3 scripts/generuj_ikony.py
"""
from pathlib import Path

from PIL import Image, ImageDraw

ASSETS = Path(__file__).resolve().parent.parent / "assets"
ROZMIAR = 1024  # rysujemy w dużej rozdzielczości i zmniejszamy (wygładzanie)

TLO_GORA = (36, 40, 59)
TLO_DOL = (22, 24, 34)
AKCENT = (122, 162, 247)
KARTKA = (230, 232, 240)
LINIA = (140, 148, 175)


def rysuj() -> Image.Image:
    obraz = Image.new("RGBA", (ROZMIAR, ROZMIAR), (0, 0, 0, 0))

    # Tło: zaokrąglony kwadrat z pionowym gradientem.
    gradient = Image.new("RGBA", (ROZMIAR, ROZMIAR))
    piksele = gradient.load()
    for y in range(ROZMIAR):
        t = y / (ROZMIAR - 1)
        kolor = tuple(round(g + (d - g) * t) for g, d in zip(TLO_GORA, TLO_DOL))
        for x in range(ROZMIAR):
            piksele[x, y] = (*kolor, 255)
    maska = Image.new("L", (ROZMIAR, ROZMIAR), 0)
    ImageDraw.Draw(maska).rounded_rectangle(
        (0, 0, ROZMIAR - 1, ROZMIAR - 1), radius=int(ROZMIAR * 0.225), fill=255
    )
    obraz.paste(gradient, (0, 0), maska)

    rysunek = ImageDraw.Draw(obraz)

    # Kartka papieru.
    lewo, gora = int(ROZMIAR * 0.27), int(ROZMIAR * 0.20)
    prawo, dol = int(ROZMIAR * 0.73), int(ROZMIAR * 0.80)
    rysunek.rounded_rectangle(
        (lewo, gora, prawo, dol), radius=int(ROZMIAR * 0.05), fill=KARTKA
    )

    # Pasek akcentu u góry kartki (tytuł) i linie tekstu.
    rysunek.rounded_rectangle(
        (lewo + 60, gora + 70, prawo - 160, gora + 110), radius=20, fill=AKCENT
    )
    for i in range(4):
        y = gora + 190 + i * 85
        koniec = prawo - 60 if i < 3 else prawo - 190
        rysunek.rounded_rectangle((lewo + 60, y, koniec, y + 28), radius=14, fill=LINIA)

    return obraz


def main() -> None:
    ASSETS.mkdir(exist_ok=True)
    obraz = rysuj()

    obraz.resize((512, 512), Image.LANCZOS).save(ASSETS / "notatnik.png")
    obraz.resize((64, 64), Image.LANCZOS).tobytes()
    (ASSETS / "icon-64.rgba").write_bytes(
        obraz.resize((64, 64), Image.LANCZOS).convert("RGBA").tobytes()
    )
    obraz.save(
        ASSETS / "notatnik.ico",
        sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
    )
    print("Zapisano ikony w", ASSETS)


if __name__ == "__main__":
    main()
