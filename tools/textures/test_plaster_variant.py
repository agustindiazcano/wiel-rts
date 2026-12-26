"""Neutral wall-only numerical and packing contracts."""
import hashlib
import struct
import unittest
from pathlib import Path

import numpy as np
from pack_textures import encode_bc3
from bc3_optimize_wall import optimize, optimize_wall, blocks, decode_color, angular_sse, normals
from build_plaster_variant import periodic_plus_smooth, wrap_ratio
from extract_plain_wall import extract

ROOT=Path(__file__).resolve().parent
ASSET=ROOT/"white-plaster-wall.wtx"
if not ASSET.exists():
    ASSET=ROOT.parent.parent/"assets/textures/variants/white-plaster-wall.wtx"

class Plaster(unittest.TestCase):
    def test_periodic_preserves_mean_and_reduces_ramp_discontinuity(self):
        y,x=np.mgrid[0:64,0:64].astype(float)/64
        a=.2*x+.4*y+.02*np.sin(2*np.pi*4*x)*np.cos(2*np.pi*3*y)
        b=periodic_plus_smooth(a)
        self.assertAlmostEqual(float(a.mean()),float(b.mean()),places=13)
        self.assertLess(max(wrap_ratio(b)),max(wrap_ratio(a))/10)
        self.assertTrue(np.isfinite(b).all())

    def test_endpoint_guardrails_and_determinism(self):
        rng=np.random.default_rng(41)
        raw=rng.integers(0,256,size=(32,32,4),dtype=np.uint8)
        # Include a degenerate constant block as well as varied normal slopes.
        raw[:4,:4]=[128,128,255,100]
        raw[...,2]=255
        old=encode_bc3(raw)
        a,metrics=optimize(raw,old,normal=True)
        b,_=optimize(raw,old,normal=True)
        self.assertEqual(a,b);self.assertEqual(len(a),len(old))
        old_blocks=np.frombuffer(old,np.uint8).reshape(-1,16)
        new_blocks=np.frombuffer(a,np.uint8).reshape(-1,16)
        self.assertTrue(np.array_equal(old_blocks[:,:8],new_blocks[:,:8]))
        base=blocks(raw)
        _,_,_,before=decode_color(old_blocks);_,_,_,after=decode_color(new_blocks)
        self.assertTrue(np.all(np.sum((after-base)**2,axis=(1,2))<=np.sum((before-base)**2,axis=(1,2))))
        self.assertTrue(np.all(angular_sse(normals(base),after)<=angular_sse(normals(base),before)+1e-12))
        self.assertLessEqual(metrics["new_ang"],metrics["old_ang"])

    def test_scope_and_truncation_fail_closed(self):
        with self.assertRaises(ValueError):
            optimize_wall(b"",b"")
        old=ASSET.read_bytes()
        raw=struct.pack("<4sHHII",b"WTX1",512,1,0,0)+struct.pack("<B3x",2)+bytes(2*512*512*4)
        with self.assertRaises(ValueError):
            optimize_wall(raw,old)
        with self.assertRaises(ValueError):
            optimize_wall(raw[:-1],old[:-1])

    def test_extract_only_neutral_wall_entry(self):
        entry=lambda i:struct.pack("<B3x",i)+bytes([i])*(2*512*512)
        head=struct.pack("<4sHHII",b"WTX1",512,3,1,0)
        base=head+entry(0)+entry(4)+entry(2)
        result=extract(base)
        self.assertEqual(result[16:],entry(4))
        with self.assertRaises(ValueError):
            extract(head+entry(4)+entry(4)+entry(2))

    def test_pinned_neutral_asset(self):
        b=ASSET.read_bytes()
        self.assertEqual(len(b),524308)
        self.assertEqual(b[:20],struct.pack("<4sHHII",b"WTX1",512,1,1,0)+struct.pack("<B3x",4))
        self.assertEqual(hashlib.sha256(b).hexdigest(),"145bdc84cd9e2cdda8a3e9f85728228ee5c1b5748b672c6fdd2938117a75d525")

if __name__=="__main__":
    unittest.main()
