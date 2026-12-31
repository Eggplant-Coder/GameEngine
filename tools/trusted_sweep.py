"""Sequential benchmark driver. Independent processes, balanced order, no training."""
import argparse
import hashlib
import json
import subprocess
import sys
from pathlib import Path

CASES = {'12top12':(12,12,'1,6'), '12top6':(12,6,'1,6'), '12top1':(12,1,'1,6'),
         '32top12':(32,12,'1,6'), '32bot12':(32,12,'0,4'),
         '32blue12':(32,12,'0,1,2,3,4'), '32all12':(32,12,'0,1,2,3,4,5,6,7,8,9')}


def sha(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()


def main(args):
    tool = Path(__file__).resolve().with_name('trusted_bench.py')
    dest = args.out
    dest.mkdir(exist_ok=True, parents=True)
    for key in args.scenarios:
        n, threads, seats = CASES[key]
        consumer = ['--consumer', args.consumer] if args.consumer and seats.count(',')==1 else []
        cmd = [sys.executable, '-B', '-u', '-X', 'utf8', tool, '--old', args.old, '--new', args.new,
               '--cases', args.cases,'--tapes',args.tapes,'--warm',str(args.warm),'--steps',str(args.steps),
               '--worlds',str(n),'--threads',str(threads),'--seats',seats,*consumer]
        files = [tool, tool.with_name('trusted_compare.py'), tool.with_name('trusted_numpy_reference.py'),
                 tool.with_name('trusted_features.py'),args.cases]
        for root in (args.old,args.new):
            files.extend(root/k for k in ('python/rift.py','player_adapter/__init__.py','protocol/schema.json',
                                         'play/version.json','play/player-data.json','play/sim-host.exe'))
        spec={'files':[sha(f) for f in files],'args':list(map(str,cmd[5:]))}
        keyfile=dest/(key+'.meta.json')
        if keyfile.exists():
            assert json.loads(keyfile.read_bytes())==spec, 'build or parameters changed'
        keyfile.write_text(json.dumps(spec, indent=2),encoding='utf8')
        reference = None
        for cycle, order in enumerate(('ABC','BCA','CAB')[:args.rounds],1):
            for arm in order:
                path=dest/f'{key}-{cycle}-{arm}.json'
                if not path.exists():
                    print('start',path.stem,flush=True)
                    with path.with_suffix('.log').open('wb') as log:
                        subprocess.run([*cmd,'--arm',arm,'--out',path],stdout=log,stderr=subprocess.STDOUT,check=True)
                v=json.loads(path.read_bytes())
                current=v['meta']
                if reference:
                    for k in ('replay','counts','score','actions','fingerprint','checkpoint'):
                        if current.get(k)!=reference.get(k):
                            raise ValueError((path.stem,'mismatched '+k))
                reference=current
                summary={k:round(sum(r[k] for r in v['rows'])/len(v['rows']),3)
                         for k in ('step_ms','ready_ms','input_ms','score_ms','total_ms') if k in v['rows'][0]}
                print(path.stem,summary,flush=True)


if __name__=='__main__':
    parser=argparse.ArgumentParser()
    for k in ('old','new','cases','tapes','out','consumer'):
        parser.add_argument('--'+k,type=Path,required=k!='consumer')
    parser.add_argument('--scenarios',nargs='+',choices=list(CASES),default=list(CASES))
    parser.add_argument('--warm',type=int,default=600)
    parser.add_argument('--steps',type=int,default=200)
    parser.add_argument('--rounds',type=int,default=3,choices=[1,2,3])
    main(parser.parse_args())
