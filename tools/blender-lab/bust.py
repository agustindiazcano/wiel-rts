"""Only the head of `human.py`, to work on the face quickly."""

import sys
from pathlib import Path

here = Path(__file__).parent
sys.path.insert(0, str(here))
text = (here / "human.py").read_text(encoding="utf8")
a, b, c = (text.index(k) for k in ("look = Matrix", "ends = " if "ends = " in text else "add(mesh(flesh", "STONE, SHADE"))
exec(text[: text.index("J = {")])
exec(text[text.index("def curls") : text.index("head = placed(look")])
face = skull(open_=0.9)
pieces = [Piece(mesh(blend(0.003, face, hair), (-0.12, -0.04, -0.14), (0.12, 0.31, 0.15), 0.0017, 26000), color=srgb(0xA8A498), mat="stone", node="LabHuman", smooth=80)]
write(out / "bust.glb", pieces, reach=0.05, dark=0.3)
