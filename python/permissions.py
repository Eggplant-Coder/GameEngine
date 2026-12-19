"""Exercise all 1,024 subsets of 10 seats over the real local binary protocol."""
from rift import Host,ALL,ROOT
from multiplay import atomic_report

def main():
    total=0;denied=0;observed=0;rows=0
    with Host(4) as h:
        w=h.create([7421])[0]
        orders=[w.command(i,'AttackMove',point=(0.,0.)) for i in range(10)]
        h.step_ticks([w],3600,[orders])
        h.step_ticks([w],1800)
        before=h.digest(w)
        cursor=w.after.copy()
        base=h.observe([w])
        shape=base.seats.dtype.itemsize
        static=[n for n in base.units.dtype.names if n!='in_range']
        for mask in range(1024):
            out=h.observe([w],mask=mask)
            assert int(out.results[0]['mask'])==mask
            for i in range(10):
                if mask & 1<<i:
                    assert out.seats[0,i].tobytes()==base.seats[0,i].tobytes(),(mask,i,'selected row')
                    observed+=1
                else:
                    assert out.seats[0,i].tobytes()==bytes(shape),(mask,i,'unselected row')
                    for read in (out.entities,out.projectiles,out.zones,out.last_seen,out.since):
                        try:read(0,i)
                        except PermissionError:denied+=1
                        else:raise AssertionError((mask,i,'unauthorized data slice'))
            expected=0
            for team in (0,1):
                hot=mask & (31<<(5*team))
                if not hot:continue
                seat=hot.bit_length()-1
                a,b=out.entities(0,seat),base.entities(0,seat)
                assert len(a)==len(b) and all((a[name]==b[name]).all()for name in static),(mask,team,'world view')
                assert (a['in_range']==(b['in_range']&mask)).all(),(mask,team,'attack range')
                expected+=len(a)
                for field in ('projectiles','zones','last_seen','since'):
                    assert getattr(out,field)(0,seat).tobytes()==getattr(base,field)(0,seat).tobytes(),(mask,team,field)
            assert len(out.units)==expected,(mask,'unexpected team')
            rows+=expected
        assert w.after==cursor and h.digest(w)==before
        # Synchronization masks can also select any subset of senders.
        for mask in range(1024):
            orders=[w.command(i,'Hold') for i in range(10)if mask&1<<i]
            out=h.step_decision([w],[orders],mask=ALL,required=mask)
            assert len(out.receipts)==mask.bit_count() and not out.dropped,(mask,'receipts')
            total+=len(out.receipts)
        assert total==observed==5120 and denied==25600
        result=dict(pid=h.pid,rules=h.rules.hex(),seed=7421,subsets=1024,identical_personal_rows=observed,
                    shared_units_checked=rows,denied_reads=denied,commands=total,start_hash=before,
                    end_hash=h.digest(w),tick=w.tick,read_only=True)
        print(result)
        atomic_report(ROOT/'reports'/'permissions.json',result)
if __name__=='__main__':main()
