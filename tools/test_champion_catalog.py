"""Exercise the client projection independently of the shipping hero count."""
import unittest
from package import playable_tables


class ChampionProjection(unittest.TestCase):
    def test_larger_catalog_is_ordered_by_id_and_needs_no_art_for_stats_only(self):
        names=['Hero'+str(n) for n in range(11)]
        stats=[{'key':name.lower(),'ms':315+i} for i,name in enumerate(names)]
        kits=[{'key':row['key'],'tag':i} for i,row in enumerate(stats)]
        champions,abilities=playable_tables(
            [{'key':'spare'},*reversed(stats)],kits[4:]+kits[:4],names)
        self.assertEqual(champions,stats)
        self.assertEqual(abilities,kits)
        self.assertEqual(champions[10]['ms'],325)

    def test_invalid_keys_are_rejected(self):
        rows=[{'key':'one'},{'key':'two'}]
        for stats,kits in [(rows[:1],rows),(rows,rows[:1]),(rows*2,rows),
                           (rows,rows*2),(rows,[*rows,{'key':'extra'}])]:
            with self.subTest(stats=stats,kits=kits),self.assertRaises(ValueError):
                playable_tables(stats,kits,['One','Two'])


if __name__=='__main__':
    unittest.main()
