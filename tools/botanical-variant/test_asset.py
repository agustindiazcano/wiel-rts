"""Asset-only structural checks, no game or renderer state."""
import hashlib,json,math,struct,unittest
from pathlib import Path
ROOT=Path(__file__).resolve().parent
FILE = ROOT / 'potted-plant-broadleaf.glb'
if not FILE.exists():
    FILE = ROOT.parent.parent / 'assets/models/variants/potted-plant-broadleaf.glb'

class Botanical(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        b=FILE.read_bytes()
        assert struct.unpack_from('<4sII',b)==(b'glTF',2,len(b))
        n,t=struct.unpack_from('<I4s',b,12);assert t==b'JSON'
        cls.doc=json.loads(b[20:20+n])
        size,t=struct.unpack_from('<I4s',b,20+n);assert t==b'BIN\0'
        cls.data=b[28+n:28+n+size]
        cls.prim=cls.doc['meshes'][0]['primitives'][0]
    def read(self,k,fmt):
        a=self.doc['accessors'][k];v=self.doc['bufferViews'][a['bufferView']]
        start=v.get('byteOffset',0)+a.get('byteOffset',0)
        return list(struct.iter_unpack(fmt,self.data[start:start+v['byteLength']]))
    def test_asset_contract(self):
        self.assertEqual(self.doc['nodes'][0]['name'],'potted_plant_broadleaf')
        self.assertEqual(self.doc['materials'][0]['name'],'plain.botanical')
        self.assertEqual(hashlib.sha256(FILE.read_bytes()).hexdigest(),
                         'bae813971dc58f07fcbdd940ef091e9cd29b8a4a84a98813972c231198acd18d')
        self.assertEqual(len(self.read(self.prim['attributes']['POSITION'],'<3f')),1951)
        self.assertEqual(len(self.read(self.prim['indices'],'<H'))//3,3084)
    def test_geometry(self):
        p=self.read(self.prim['attributes']['POSITION'],'<3f')
        normals=self.read(self.prim['attributes']['NORMAL'],'<3f')
        self.assertTrue(all(math.isfinite(x) for v in p for x in v))
        self.assertTrue(all(abs(sum(x*x for x in n)-1)<1e-5 for n in normals))
        indices=[i[0] for i in self.read(self.prim['indices'],'<H')]
        self.assertTrue(all(0<=i<len(p) for i in indices))
        for i in range(0,len(indices),3):
            a,b,c=(p[k] for k in indices[i:i+3])
            u=[b[k]-a[k] for k in range(3)];v=[c[k]-a[k] for k in range(3)]
            area2=math.sqrt(sum((u[(k+1)%3]*v[(k+2)%3]-u[(k+2)%3]*v[(k+1)%3])**2 for k in range(3)))
            self.assertGreater(area2,1e-7)
        self.assertAlmostEqual(min(v[1] for v in p),0,places=6)
        self.assertAlmostEqual(max(v[1] for v in p),1.1,places=5)
if __name__=='__main__':
    unittest.main()
