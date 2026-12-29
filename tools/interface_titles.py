"""Bake fixed menu artwork into horizontal runs. Only the artwork ships with the game."""
from pathlib import Path
from struct import pack
from PIL import Image, ImageDraw, ImageFont

# Run on Windows with Pillow. These are finished labels, not a font atlas.
words = ["Inventory", "Play", "My maps", "Labs", "3D Studio", "Settings",
         "Exit game", "Select map", "Paused", "Armory", "Gear", "Graphics",
         "Resume", "Restart battle", "Restart mission", "Map editor", "Main menu",
         "Exit editor", "Inspection", "Loadout"]
dest = Path(__file__).resolve().parents[1] / "assets" / "interface"
dest.mkdir(exist_ok=True)
face = ImageFont.truetype("segoeuib.ttf", 68)
with (dest / "titles.bin").open("wb") as out:
    for word in words:
        mask = Image.new("L", (720, 90))
        ImageDraw.Draw(mask).text((0, 0), word, 255, font=face, anchor="lt")
        # Use the same baseline for adjacent choices, including words with descenders.
        if word in ("Play", "My maps", "Labs", "3D Studio", "Settings", "Exit game"):
            mask = mask.crop((0, 0, mask.getbbox()[2], 66))
        else:
            mask = mask.crop(mask.getbbox())
        height = {"Inventory": 40, "Armory": 42, "Gear": 42,
                  "Paused": 38, "Select map": 43, "Graphics": 27,
                  "Inspection": 16}.get(word, 24)
        mask = mask.resize((round(mask.width * height / mask.height), height),
                           Image.Resampling.LANCZOS)
        runs = []
        for y in range(mask.height):
            start, value = 0, 0
            for x in range(mask.width + 1):
                shade = round(mask.getpixel((x, y)) / 17) if x < mask.width else 0
                if shade != value:
                    if value:
                        runs.append(pack("<HHBB", start, x - start, y, 17 * value))
                    start, value = x, shade
        name = word.upper().encode()
        out.write(pack("<BHHB", len(name), len(runs), mask.width, mask.height))
        out.write(name)
        out.writelines(runs)
