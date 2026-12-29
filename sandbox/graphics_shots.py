"""Writes the script that captures the same places with several graphics presets.

    python sandbox/graphics_shots.py OUT_DIR SPOT[,SPOT..]|all PRESET [PRESET..] > script.txt
"""
import sys

SPOTS = {
    "earth": ("map earth", "day", "cam pose 10 6 14 0 1 0"),
    "lv2": ("map lv2\nskip", "sunset", "cam pose 14 4 30 0 3 0"),
    "city": ("map city\nskip", "night", "cam pose 5 3 -30 0 9 40"),
    "jungle": ("map jungle\nskip", "day", "cam pose 8 3 -6 32 0 22"),
    "carrier": ("map carrier\nskip", "day", "cam pose 100 12 62 135 -1 88"),
    "desert": ("map desert", "day", "cam pose -34 20 -48 6 1 10"),
    "wallstreet": ("map wallstreet\nskip", "day", "cam pose 16 15 -14 -3 0 24"),
    "fortress": ("map fortress\nskip", "sunset", "cam pose -40 14 -60 0 4 0"),
    "antarctica": ("map antarctica\nskip", "sunset", "cam pose 14 5 24 0 2 0"),
    "lv426": ("map lv426\nskip", "night", "cam pose 0 5 2 0 1 14"),
    "command": ("map earth", "day", "cam pose 0 55 40 0 0 0"),
}


def main():
    out, spots, presets = sys.argv[1], sys.argv[2], sys.argv[3:]
    print("god on\nhud off\nfixeddt 0.016\nframes 3")
    for name in SPOTS if spots == "all" else spots.split(","):
        world, tod, cam = SPOTS[name]
        print(f"{world}\ntod {tod}\nfrozen\nwait 1\nfreeze on\n{cam}".replace("frozen\n", ""))
        for p in presets:
            # Enough frames to settle what is joined between them
            print(f"gfx {p}\nframes 24\nscreenshot {out}/{name}_{p}.png")
        print("freeze off")
    print("quit")


main()
