import unittest
from wave_calibration_clock import corrected
class ClockTest(unittest.TestCase):
    def test_world_anchor_is_packet_not_current_ego(self):
        cats={600:{1:(104.,0.,20.,0.,0.),2:(111.,0.,18.,0.,0.)}}
        peers={(600,1):{2:(9.,1.,18.,0.,0.,2.)}}
        packet={(600,1):dict(s=100.,age=12,complete=True,fresh=True)}
        f,d=corrected(cats,peers,packet,600,1)
        self.assertAlmostEqual(f[2][0],112.6)
        self.assertAlmostEqual(f[2][1],1.4)
    def test_stale_is_incomplete(self):
        cases=[dict(s=1.,age=61,complete=True,fresh=True),dict(s=1.,age=20,complete=False,fresh=True),dict(s=1.,age=20,complete=True,fresh=False)]
        for p in cases:
            self.assertIsNone(corrected({}, {}, {(1,1):p},1,1))
        self.assertIsNone(corrected({},{},{},1,1))
if __name__=='__main__':unittest.main()
