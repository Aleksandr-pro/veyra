import unittest
from android_frame_gate import parse_latency,summarize
from verify_release_gate import verify,VISUAL
class Gate(unittest.TestCase):
    def test_pending_and_duplicate(self):
        p,t=parse_latency("16666667\n0 0 0\n1 9223372036854775807 2\n1 3 4\n1 3 4\n5 6 7")
        self.assertEqual(p,16666667);self.assertEqual(t,{3,6})
    def test_true_30fps(self):
        self.assertTrue(summarize([i*33333333 for i in range(3601)],120)["pass"])
    def test_25fps_even_when_deadline_fraction_is_good(self):
        self.assertFalse(summarize([i*40000000 for i in range(3001)],120)["pass"])
    def test_stalls_and_short_samples_fail(self):
        self.assertFalse(summarize([i*33333333 for i in range(360)],120)["pass"])
        self.assertFalse(summarize([i*33333333+50000000*(i//40) for i in range(3601)],120)["pass"])
    def test_release_missing_device_evidence_fails_closed(self):
        errors=verify([], [{"mode":m,"exact":True} for m in VISUAL],"x","phone")
        self.assertEqual(len(errors),9)
    def test_invalid_latency(self):
        with self.assertRaises(ValueError):parse_latency("Surface not found")
if __name__=="__main__":unittest.main()
