"""Run with the project Python after a release build. Uses no controller code."""
import unittest
import numpy as np
from rift import Host, EngineError, BatchError, SCHEMA

class BatchTests(unittest.TestCase):
    def test_public_role_order_and_r006_boundary(self):
        from pathlib import Path
        self.assertEqual(tuple(SCHEMA["seat_roles"]), ('top','jungle','mid','bot','support'))
        self.assertEqual(self.service.info['roster'], [
            'Garen','MasterYi','Ahri','Ashe','Leona',
            'Darius','Vi','Lux','Ezreal','Morgana'])
        old = Path(__file__).resolve().parents[1]/'releases/R006.A002.B0008/sample.lrp'
        with self.assertRaises(EngineError):
            self.service.replay(old.read_bytes())

    def setUp(self):
        self.service=Host(threads=3)
    def tearDown(self):
        self.service.close()
    def test_roster_uses_registered_ids_without_changing_the_ten_seats(self):
        h=self.service
        registry=h.info['champions']
        self.assertEqual(registry,[name.replace('_','') for name in SCHEMA['champions']])
        self.assertGreaterEqual(h.info['catalog_size'],len(registry))
        ids=[registry.index(name) for name in h.info['roster']]
        self.assertEqual(len(ids),10)
        world=h.create(7001)[0]
        frame=h.observe([world])
        def check_lineup(batch, expected):
            for team in batch.teams[0]:
                self.assertEqual(team['tab_champions'].tolist(), expected)
        check_lineup(frame, ids)
        picks=[registry[-1]]*10
        h.reset(world,7002,roster=picks)
        after=h.observe([world])
        self.assertEqual(after.seats.shape,(1,10))
        check_lineup(after, [len(registry)-1]*10)
        for bad in [ids[:-1],ids+[0],[len(registry)]+ids[1:]]:
            with self.assertRaises(ValueError):
                h.create(7003,roster=bad)

    def test_twenty_and_ten(self):
        h=self.service
        worlds=h.create(range(7001,7021))
        self.assertEqual(h.info['pid'],h.pid)
        self.assertEqual(h.info['workers'],3)
        self.assertEqual(h.info['rules_tables'],1)
        first=h.observe(worlds)
        self.assertEqual(first.seats.shape,(20,10))
        self.assertFalse(first.seats.flags.writeable)
        old=first.seats['x'].copy()
        for _ in range(8):
            inp=[[w.command(i,'Move',point=(0.,0.)) for i in range(10)] for w in worlds]
            result=h.step_ticks(worlds,4,inp)
            self.assertEqual(len(result.receipts),200)
            self.assertTrue(np.all(result.results['advanced']>0))
            self.assertEqual(result.dropped,0)
        self.assertEqual({w.tick for w in worlds},{32})
        np.testing.assert_array_equal(old,first.seats['x'])
        self.assertTrue(np.all(abs(old-result.seats['x'])>25))
        self.assertTrue(len(result.entities(4,3))>=5)
        self.assertEqual(h.render(worlds[6],1)['tick'],32)
        self.assertEqual(h.render(worlds[15],8)['seat'],8)
        save=h.snapshot(worlds[2])
        fork=h.restore(save)
        pre=h.digest(worlds[2])
        h.reset(worlds[5],73)
        self.assertEqual(h.digest(fork),pre)
        self.assertEqual(h.digest(worlds[2]),pre)
        self.assertEqual(worlds[5].tick,0)
        h.pause(fork,True)
        with self.assertRaises(BatchError):h.step_ticks([fork],30)
        h.pause(fork,False)
        h.step_ticks([fork,worlds[2]],97)
        self.assertEqual(h.digest(fork),h.digest(worlds[2]))
        h.release(fork)
        with self.assertRaises(EngineError):h.digest(fork)
    def test_atomic_stale_and_partial_world_rejection(self):
        h=self.service
        a,b=h.create([141,142])
        before=h.digest(a)
        cmd=a.command(0,'Move',point=(50.,-330.))
        with self.assertRaises(BatchError) as err:
            h.step_ticks([a,b],4,[[cmd,cmd],[b.command(0,'Stop')]])
        self.assertEqual(err.exception.codes,['Duplicate','OK'])
        self.assertEqual(a.tick,0)
        self.assertEqual(b.tick,4)
        self.assertEqual(h.digest(a),before)
        h.transfer(a,0)
        with self.assertRaises(BatchError):h.submit([a],[[cmd]])
        with self.assertRaises(ValueError):h.submit([a],[[b.command(0,'Stop')]])
        h.reset(a,99)
        with self.assertRaises(ValueError):h.submit([a],[[cmd]])
        self.assertEqual(h.step_ticks([a], 4).results[0]['advanced'],4)
        self.assertEqual(h.inspect(a)['champions'],10)
    def test_restore_keeps_sequence_counter(self):
        h=self.service
        a=h.create([31])[0]
        h.step_ticks([a],4,[[a.command(1,'Move',point=(0.,0.))]])
        b=h.restore(h.snapshot(a))
        self.assertEqual(a.seq[1],b.seq[1])
        h.step_ticks([a,b],4,[[w.command(1,'Stop')] for w in [a,b]])
        self.assertEqual(h.digest(a),h.digest(b))
    def test_replay_and_events(self):
        h=self.service
        a=h.create([183])[0]
        h.record(a)
        h.submit([a],[[a.command(0,'Buy',item=1036),a.command(0,'Learn',slot=1),a.command(0,'AttackMove',point=(0.,0.))]])
        frame=h.step_ticks([a],1801,mask=1)
        self.assertEqual(a.tick,1801)
        self.assertEqual(frame.seats[0,0]['items'][0],1036)
        self.assertFalse(frame.seats[0,1:]['hp'].any())
        self.assertTrue(len(frame.entities(0,0))>=9)
        self.assertTrue((frame.events['kind']==SCHEMA['events'].index('Purchase')).any())
        self.assertEqual(len(h.observe([a],mask=1).events),0)
        tape=h.tape(a)
        b=h.replay(tape)
        c=h.fork(a)
        self.assertEqual(h.digest(a),h.digest(b))
        self.assertEqual(h.digest(a),h.digest(c))
        self.assertEqual(h.render(a,0)['me']['items'][0],1036)
        with self.assertRaises(EngineError):h.replay(tape[:-1])
        with self.assertRaises(EngineError):h.restore(h.snapshot(a)[:-1])
        self.assertEqual(h.digest(a),h.digest(c))
if __name__=='__main__':unittest.main(verbosity=2)


