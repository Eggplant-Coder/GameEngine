"""Ten seats per independent match. No policy, model, training or graphics."""
from rift import ALL, Host
def main():
    with Host(threads=4) as host:
        worlds=host.create(range(9001,9021))
        print('Engine',host.pid,host.info,'rules',host.rules.hex())
        print('Initial shape',host.observe(worlds).seats.shape)
        for i in range(8):
            orders=[[w.command(seat,'Move',point=(0.,0.)) for seat in range(10)] for w in worlds]
            batch=host.step_decision(worlds,orders,required=ALL)
            print('Step',i,'tick',worlds[0].tick,'acknowledged',len(batch.receipts),'lost',batch.dropped)
        print('First two seats',batch.seats[0,:2][['x','y','hp','mana','gold','actions']])
        visible=batch.entities(0,0)
        legal=visible[visible['can_target']!=0]
        print(len(visible),'shown,',len(legal),'legal attack targets')
        print('View',host.render(worlds[3],2,after=worlds[3].after[0])['tick'])
        saved=host.snapshot(worlds[3])
        branch=host.restore(saved)
        for w in (branch,worlds[3]):
            host.step_ticks([w],1,[[w.command(0,'Stop')]])
        assert host.digest(worlds[3])==host.digest(branch)
        host.release(branch)
        old=worlds[4].route
        host.reset(worlds[4],123456)
        print('Reset',old[1:],'to',worlds[4].route[1:],'other tick',worlds[3].tick)
if __name__=='__main__':main()
