"""Exercise the measurements without a renderer or a fitted person."""
import unittest

import numpy as np

from check_fingers import diameter, failures_in, flexion, normals, paired_faces, require_matte, turned_over


class HandChecks(unittest.TestCase):
    def test_only_the_matte_surface_can_omit_the_plates(self):
        body = dict(name='body', primitives=[dict(material=0)])
        matte = dict(name='Neutral anatomical inspection')
        require_matte(dict(meshes=[body], materials=[matte]))
        with self.assertRaises(ValueError):
            require_matte(dict(meshes=[body], materials=[dict(name='Body skin'), matte]))
        with self.assertRaises(ValueError):
            require_matte(dict(meshes=[body, dict(name='nails')], materials=[matte]))
        for index in (None, False, -1, 1):
            body['primitives'][0]['material'] = index
            with self.assertRaises(ValueError):
                require_matte(dict(meshes=[body], materials=[matte]))

    def test_motion_is_relative_and_quaternion_sign_is_free(self):
        a = np.deg2rad([30, 90, 30]) / 2
        keys = np.column_stack([np.sin(a), np.zeros((3, 2)), np.cos(a)])
        keys[1:] *= -1
        arc = flexion(keys)
        self.assertEqual(arc['peak_key'], 1)
        self.assertAlmostEqual(arc['change_deg'], 60.)
        self.assertAlmostEqual(arc['end_deg'], 0., places=5)
        for bad in (keys[:2], keys[:, :3], 2*keys, np.zeros_like(keys), keys*np.nan):
            with self.assertRaises(ValueError):
                flexion(bad)

    def test_stationary_and_still_closing_fingers_fail(self):
        open_hand = [0., 0., 0., 1.]
        bent = [0., .6, 0., .8]
        motion = {
            'L1': flexion([open_hand, bent, open_hand]),
            'L2': flexion([open_hand, open_hand, open_hand]),
            'R3': flexion([open_hand, bent, bent]),
        }
        bind = dict(count=0, reversed_web={'L': 0, 'R': 0})
        sample = dict(seconds=.5, count=3, reversed_web={'L': 0, 'R': 1})
        self.assertEqual(failures_in({'L1': motion['L1']}, bind, []), [])
        errors = failures_in(motion, bind, [sample])
        self.assertEqual([e[0] for e in errors], ['L2', 'R3', '0.5 s', '0.5 s'])
        self.assertEqual([e[1] for e in errors[-2:]], ['crossing triangles', 'reversed triangles'])

    def test_manifold_except_at_the_forearm_cut(self):
        faces = np.array([[0, 1, 2], [2, 1, 3]])
        outside = np.zeros(4, bool)
        edges, a, b = paired_faces(faces, outside)
        np.testing.assert_array_equal(edges, [[1, 2]])
        self.assertEqual({a.item(), b.item()}, {0, 1})
        with self.assertRaisesRegex(ValueError, 'open edge'):
            paired_faces(faces, ~outside)
        with self.assertRaisesRegex(ValueError, 'winding'):
            paired_faces(np.array([[0, 1, 2], [1, 2, 3]]), outside)
        with self.assertRaisesRegex(ValueError, 'nonmanifold'):
            paired_faces(np.vstack([faces, faces[0]]), outside)

    def test_inversion_compares_to_the_carried_normal(self):
        p = np.array([[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]])
        f = np.array([[0, 1, 2]])
        rest, area = normals(p, f)
        self.assertEqual(area.item(), .5)
        with self.assertRaisesRegex(ValueError, 'collapsed'):
            normals(p*0, f)
        turns = np.stack([np.eye(3), np.diag([1., -1., -1.])])
        joints = np.array([[0, 1], [1, 0], [1, 0]])
        weights = np.array([[.1, .9], [.8, .2], [.7, .3]])
        self.assertEqual(turned_over(rest, -rest, f, turns, joints, weights), 0)
        self.assertEqual(turned_over(rest, rest, f, turns, joints, weights), 1)

    def test_section_interpolates_both_diameters(self):
        t = np.arange(12)*np.pi/6
        u, v = np.cos(t), np.sin(t)
        cuts = np.column_stack((np.arange(12), 12 + np.arange(12)))
        args = np.r_[2*u, 4*u], np.r_[2*v, 6*v], np.repeat([0., 4.], 12)
        np.testing.assert_allclose(diameter(cuts, *args, 1.), [5., 6.])
        with self.assertRaisesRegex(ValueError, 'incomplete'):
            diameter(cuts, *args, 5.)


if __name__ == '__main__':
    unittest.main()
