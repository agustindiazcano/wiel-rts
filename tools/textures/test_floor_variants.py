import hashlib
import struct
import unittest
from pathlib import Path
from compose_floor_variant import compose, split, HEADER, ENTRY_LEN, CANDIDATE_SHAS

ROOT = Path(__file__).resolve().parent
ASSETS = ROOT.parent.parent / "assets" / "textures" / "variants"
if not ASSETS.exists():  # standalone evidence directory
    ASSETS = ROOT

def fixture(ids):
    return HEADER.pack(b"WTX1", 512, len(ids), 1, 0) + b"".join(
        struct.pack("<B3x", i) + bytes([i]) * (ENTRY_LEN - 4) for i in ids)

class FloorVariants(unittest.TestCase):
    def setUp(self):
        self.variants = [(ASSETS / f"{name}-floor.wtx").read_bytes()
                         for name in ("oak", "parquet")]
    def test_fixed_candidates(self):
        self.assertEqual({hashlib.sha256(v).hexdigest() for v in self.variants},
                         CANDIDATE_SHAS)
        self.assertTrue(all(len(split(v)) == 1 and split(v)[0][0] == 2 for v in self.variants))
    def test_exact_nonwood(self):
        old = fixture([0, 2, 4])
        for v in self.variants:
            new = compose(old, v)
            self.assertEqual(len(old), len(new))
            self.assertEqual(split(old)[0], split(new)[0])
            self.assertEqual(split(old)[2], split(new)[2])
            self.assertEqual(split(new)[1], split(v)[0])
    def test_invalid_base(self):
        for broken in (b"", fixture([0, 4]), fixture([2, 2]), fixture([0, 2])[:-1]):
            with self.assertRaises(ValueError):
                compose(broken, self.variants[0])
    def test_tampered_variant(self):
        v = self.variants[0]
        with self.assertRaises(ValueError):
            compose(fixture([2]), v[:-1] + bytes([v[-1] ^ 1]))
if __name__ == "__main__":
    unittest.main()
