import copy
import unittest
from versioning import check_change, label

class Decisions(unittest.TestCase):
    def setUp(self):
        self.first = dict(release=dict(r=1,a=1,b=1),rules_fingerprint='rules-one',
            rules_logic_revision=1,wire=[2,1],wire_schema_hash='s',
            api={'methods':['observe','step'],'fields':['me.hp','me.cooldowns']})
        self.new = copy.deepcopy(self.first)
        self.new['release']['b']=2

    def test_release(self):
        self.assertEqual(label(self.first['release']),'R001.A001.B0001')
        check_change(None,self.first)
        check_change(self.first,self.new)
        self.new['release']['b']=1
        with self.assertRaises(ValueError):check_change(self.first,self.new)

    def test_damage_or_logic_change(self):
        self.new['rules_fingerprint']='rules-two'
        with self.assertRaises(ValueError):check_change(self.first,self.new)
        self.new['release']['r']=2
        check_change(self.first,self.new)
        self.new['release']['b']=1
        with self.assertRaises(ValueError):check_change(self.first,self.new)

    def test_compatible_extension_and_break(self):
        self.new['api']['fields'].append('optional')
        check_change(self.first,self.new)
        self.new['api']['fields'].remove('me.hp')
        with self.assertRaises(ValueError):check_change(self.first,self.new)
        self.new['release']['a']=2
        check_change(self.first,self.new)

    def test_wire_version_independent(self):
        self.new['wire_schema_hash']='changed'
        with self.assertRaises(ValueError):check_change(self.first,self.new)
        self.new['wire']=[3,0]
        check_change(self.first,self.new)

    def test_raw_indices_and_public_metadata_are_part_of_the_api(self):
        from versioning import raw_contract
        fields=raw_contract()
        self.assertIn('layout=trusted_v2',fields)
        self.assertIn('HeroF.30=ASSISTS',fields)
        self.assertIn('HeroF.35=AGE_SECONDS',fields)
        self.assertIn('kill_feed.assist_mask=H[1]',fields)
        self.first['api']['raw']=fields
        self.new['api']['raw']=fields[:-1]
        with self.assertRaises(ValueError):
            check_change(self.first,self.new)

if __name__=='__main__':unittest.main()
