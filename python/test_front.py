import unittest
import time
from rift import Host, EngineError, BatchError
class Foreground(unittest.TestCase):
    def test_invalid_start_and_detach_while_waiting(self):
        with Host(2) as h:
            w=h.create([95])[0]
            s=h.foreground(w)
            try:
                s.socket.settimeout(4)
                s.send({'op':'start','seat':1,'mask':0})
                self.assertEqual(s.read()['error'],'InvalidCommand')
                s.send({'op':'start','seat':1,'mask':0,'period':18})
                self.assertEqual(s.read()['frame']['tick'],0)
                h._one('detach',w)
            finally:s.close()
    def test_reload_during_pause_retains_selected_seat_and_state(self):
        with Host(2) as h:
            w=h.create([95])[0]
            s=h.foreground(w)
            try:
                s.socket.settimeout(4)
                start={'op':'start','seat':0,'mask':1022,'period':18}
                s.send(start)
                self.assertEqual(s.read()['frame']['tick'],0)
                time.sleep(.12)
                s.send({'op':'pause','value':True})
                while True:
                    msg=s.read()
                    if msg['type']=='frame' and msg['paused']:break
                s.send({'op':'seat','seat':6,'take':True})
                view=s.read()
                self.assertTrue(view['initial'] and view['paused'])
                s.send({'op':'hash'})
                saved=s.read()
                self.assertGreater(saved['tick'],0)
                # A browser reload sends the original launcher parameters.
                s.send(start)
                resumed=s.read()
                self.assertEqual(resumed['type'],'frame',resumed.get('error'))
                self.assertEqual(resumed['frame']['seat'],6)
                self.assertTrue(resumed['initial'] and resumed['paused'])
                self.assertEqual(resumed['controlled'],view['controlled'])
                self.assertEqual(resumed['generation'],view['generation'])
                s.send({'op':'hash'})
                self.assertEqual(s.read(),saved)
            finally:h.detach(w,s)
    def test_independent_clocks_and_live_input(self):
        with Host(4) as h:
            f,*back=h.create(range(900,921))
            stream=h.foreground(f)
            self.assertEqual(h.info['pid'],h.pid)
            try:
                stream.socket.settimeout(4)
                stream.send({'op':'start','seat':0,'mask':0,'period':18})
                first=stream.read()
                self.assertEqual(first['frame']['seat'],0)
                self.assertEqual(first['frame']['tick'],0)
                stream.send({'op':'action','kind':{'Move':{'x':0,'y':0}},'input':2.0})
                mark=time.perf_counter()
                # Fast builds may finish the first batch in less than a few
                # foreground frames. Keep the background busy for at least six.
                advanced=0
                while time.perf_counter()-mark < .2:
                    h.step_ticks(back,2400,mask=0)
                    advanced+=2400
                elapsed=time.perf_counter()-mark
                rec=None;latest=None;limit=max(2,int(elapsed*1000/h.tick_ms)-3)
                for _ in range(360):
                    m=stream.read()
                    if m['type']=='receipt':rec=m
                    if m['type']=='frame' and m['frame']['tick']>=limit:
                        latest=m['frame'];break
                self.assertTrue(rec and not rec.get('error'))
                self.assertNotEqual(latest['me']['pos'],first['frame']['me']['pos'])
                self.assertTrue(all(w.tick==advanced for w in back))
                self.assertGreaterEqual(latest['tick'],limit)
                self.assertGreater(limit,2)
                with self.assertRaises(EngineError):h.inspect(f)
                stream.send({'op':'pause','value':True})
                while True:
                    q=stream.read()
                    if q['type']=='frame' and q['paused']:break
                stream.send({'op':'seat','seat':8,'take':True})
                q=stream.read()
                self.assertEqual(q['frame']['seat'],8)
                self.assertTrue(q['initial'])
                self.assertEqual(q['controlled']&(1<<8),0)
            finally:
                report=h.detach(f,stream)
            self.assertGreater(report['tick'],0)
            self.assertEqual(report['dropped'],0)
            self.assertEqual(report['hash'],h.digest(f))
            self.assertEqual(f.tick,report['tick'])
            h.pause(f,False)
            h.step_ticks([f],8)
            self.assertEqual(f.tick,report['tick']+8)
if __name__=='__main__':unittest.main(verbosity=2)
