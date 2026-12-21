"""Negative qualification of the same native front end used for assembly."""
import argparse
from pathlib import Path
import sys
import unittest
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'tools'))
from sculpt.engine import Studio,Solid
from build_atlas import encode


class Checks(unittest.TestCase):
    def test_no_external_inputs(self):
        for i,word in enumerate(['load','read','import','include','LOAD']):
            with self.assertRaisesRegex(ValueError,'external geometry'):
                self.studio.run('forbidden'+str(i),{'human':word+'("test.obj")'})
        self.assertEqual(list(self.studio.path.glob('forbidden*')),[])

    def test_bad_names(self):
        for item in ('../../x','_skipped','1unbound','a b'):
            with self.assertRaisesRegex(ValueError,'invalid assembly name'):
                self.studio.run('bad',{item:'box(2,3,4)'})

    def test_disconnected(self):
        with self.assertRaisesRegex(ValueError,'invalid solid'):
            self.studio.run('disconnected',{'component':'box(2,3,4) | add(box(2,3,4,at=(10,0,0)))'})

    def test_injected_part(self):
        with self.assertRaisesRegex(ValueError,'incomplete'):
            self.studio.run('extra',{'intended':'box(2,3,4)\nextra=box(2,3,4)'})

    def test_failure_no_cache(self):
        with self.assertRaisesRegex(RuntimeError,'Sculta exited'):
            self.studio.run('failed',{'component':'missing_operation(12)'})
        self.assertNotIn('failed',self.studio.log)

    def test_quantization_and_open_mesh(self):
        box=self.studio.run('closed',{'sample':'box(25,3,4)'})['sample']
        self.assertEqual(encode(box)[:2],(8,12))
        with self.assertRaisesRegex(ValueError,'unsealed'):
            encode(Solid(box.points,box.faces[:-1]))
        with self.assertRaisesRegex(ValueError,'coincident'):
            encode(Solid(box.points+[box.points[0]],box.faces))
        with self.assertRaisesRegex(ValueError,'double edge'):
            encode(Solid(box.points,[box.faces[0][::-1],*box.faces[1:]]))


if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('directory',type=Path)
    Checks.studio=Studio(p.parse_args().directory)
    unittest.main(argv=sys.argv[:1],verbosity=2)
