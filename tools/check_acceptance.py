"""Re-check acceptance from the original evidence. Never infer missing results."""
from pathlib import Path
from collections import Counter
from statistics import median
import argparse,hashlib,json,math,re,sys
import numpy as np
from acceptance import version,timestamp,atomic_report,ORDER_PROTOCOL_SHA,LANE_PROTOCOL_SHA,MOTION_PROTOCOL_SHA,BLIND_PROTOCOL_SHA,blind_seeds
from verify_content import verify
from compare_runs import compare
ENG=Path(__file__).resolve().parents[1]
sys.path.append(str(ENG.parent/'tools'))
from storage import require_space
REPORT=ENG/'reports'

def expect(ok,detail):
    if not ok:raise ValueError(str(detail))
def read(name):
    return json.loads((REPORT/(name+'.json')).read_bytes())
def digest(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def identity(label):
    doc=read('run-'+label)
    expect(doc['passed'] and doc['version']==version(),label+' release identity')
    for item in doc['tasks']:
        expect(item['exit']==0 and digest(REPORT/(item['name']+'.json'))==item['sha256'],item['name']+' digest')
    return doc['hardware']
def suite(label,prior,seeds,previous=None):
    current=previous or version()
    plan=read(label+'/declaration')
    group='dev' if len(seeds)==20 else 'holdout' if label=='release-100' else 'lane' if label=='v2-100' else 'motion'
    if label=='blind-100':group='blind'
    declaration=dict(version=current,input='reference',suite=group,seeds=seeds,cap=216000,hz=60)
    if group in ('lane','motion'):declaration.update(protocol=ORDER_PROTOCOL_SHA,lane_check=LANE_PROTOCOL_SHA)
    if group=='motion':declaration['motion_check']=MOTION_PROTOCOL_SHA
    if group=='blind':
        declaration['blind_protocol']=BLIND_PROTOCOL_SHA
        expect(seeds==blind_seeds() and len(seeds)==len(set(seeds))==100 and
               set(seeds).isdisjoint(read('order-protocol')['dev']+read('order-protocol')['original_holdout']+read('order-protocol')['holdout']),
               'independent sample')
    expect(plan==declaration,'pre-registered seeds or release')
    main=read(label+'/summary')
    native=read(label+'/native')
    trace=read(label+'/tick-trace')
    record=read(label+'/progress')
    n=len(seeds)
    expected=hashlib.sha256(b''.join(hashlib.sha256((REPORT/label/f'{s}.rift').read_bytes()).digest()for s in seeds)).hexdigest()
    expect(trace['input_digest']==native['input_digest']==expected,'tapes changed')
    expect(trace['script_sha256']==digest(ENG/'reference/trace.cjs'),'event proof changed')
    expect(main['rules']==native['rules']==trace['rules']==current['rules'],'rules')
    expect(main['completed']==main['replays']==main['distinct_combat']==trace['verified']==native['worlds']==n,label)
    expect(not main['timeouts'] and not main['errors'] and main['passed'] and trace['passed'],'completion')
    equal=None
    if prior is not None:
        actual=compare(REPORT/prior,REPORT/label)
        expect(actual==read(label+'/comparison') and actual['equal']==n,'input or contact change')
        equal=actual['equal']
    ticks=[];winner=Counter()
    for seed,a,b,c in zip(seeds,record['results'],native['results'],trace['results'],strict=True):
        expect(a['seed']==b['seed']==c['seed']==seed,seed)
        expect(0<b['tick']<=216000 and b['tick']==a['tick']==c['ticks'] and b['nexus_event'] and not b['truncated'],seed)
        expect(a['hash']==b['hash'] and a['winner']==b['winner'] and a['winner'] in ('Blue','Red'),seed)
        expect(b['replay_equal'] and b['checkpoint']>0 and b['dual_ticks']==b['tick']-b['checkpoint'],seed)
        expect(b['validated_wasm_checkpoints']==c['checkpoints']==math.ceil(b['tick']/1800),seed)
        expect(all(c[k]==v for k,v in b['tick_trace'].items()) and c['contacts']==b['hits'],seed)
        expect(b['trace_checks'][-1]==b['tick_trace'],seed)
        ticks.append(b['tick']);winner[b['winner']]+=1
    expect(sum(ticks)==trace['ticks'] and main['contacts']==trace['contacts'],'counts')
    return dict(rules=current['rules'],seeds=[seeds[0],seeds[-1]],completed=n,wins=dict(winner),
        min_tick=min(ticks),median_tick=median(ticks),max_tick=max(ticks),ticks=trace['ticks'],
        pid=native['pid'],workers=native['workers'],restored_ticks=sum(b['dual_ticks']for b in native['results']),
        checkpoints=main['cross_checks'],contacts=main['contacts'],team_events=trace['events'],
        commands=main['command_count'],identical_command_sequences=equal,input_digest=expected,
        usage={k:np.max([b['usage'][k] for b in native['results']],axis=0).tolist()
              for k in ['peaks','capacity','allocations','queries','candidates','max_candidates']})
def orders():
    """Coverage of the original controller output, not ability hit or success counts."""
    folder=REPORT/'v3-100'
    plan=read('v3-100/declaration')
    heroes=json.loads((ENG/'content/champions.json').read_bytes())
    totals=Counter();items=Counter()
    spells=[Counter() for _ in heroes]
    submitted=[0 for _ in heroes]
    minimum=None
    for seed in plan['seeds']:
        tape=json.loads((folder/f'{seed}.rift').read_bytes())
        seen=[0]*10
        for record in tape['commands']:
            seat=record['seat']
            seen[seat]+=1
            submitted[seat]+=1
            kind=record['kind']
            tag=kind if isinstance(kind,str) else next(iter(kind))
            totals[tag]+=1
            if tag=='Cast':spells[seat][kind['Cast']['slot']]+=1
            if tag=='Buy':items[kind['Buy']]+=1
        expect(min(seen)>0,('uncontrolled seat',seed))
        minimum=min(seen) if minimum is None else min(minimum,min(seen))
    expect(sum(submitted)==read('v3-100/summary')['command_count'],'coverage counts')
    doc=dict(rules=plan['version']['rules'],seeds=len(plan['seeds']),min_inputs_per_seat_per_game=minimum,
             types=dict(totals),buy_attempts=dict(items),seats=[dict(key=hero['key'],seat=i,
             admitted=submitted[i],casts=[spells[i][k]for k in 'QWER'])for i,hero in enumerate(heroes)])
    atomic_report(folder/'order-coverage.json',doc)
    return doc
def previous():
    plan=read('order-protocol')
    expect(digest(REPORT/'order-protocol.json')==ORDER_PROTOCOL_SHA,'order protocol')
    old=read('release-dev/declaration')['version']
    expect(old['rules']==plan['previous_release'],'previous release')
    a=suite('release-dev','rc-dev',plan['dev'],old)
    b=suite('release-100','final-100',plan['original_holdout'],old)
    verify_replay=playback('release-dev','ui-full',old['rules'])
    return dict(dev=a,holdout=b,replay=verify_replay)
def timing_rule():
    source=read('order-protocol')
    expect(digest(REPORT/'order-protocol.json')==ORDER_PROTOCOL_SHA,'order protocol')
    new=read('v1-dev/declaration')['version']
    expect(all(new['files'][k]==v for k,v in source['controller_files'].items()),'controller changed')
    expect(not set(source['holdout']).intersection(source['dev']+source['original_holdout']),'sample overlap')
    a=compare(REPORT/'release-dev',REPORT/'v1-dev')
    expect(a['previous']==source['previous_release'] and a['current']==new['rules'],'timing revision')
    for match in a['results']:
        delta=read('order-delta-'+str(match['seed']))
        expect(delta['before']==a['previous'] and delta['after']==a['current'],'wrong simulation for diagnostic')
        expect(delta['fingerprint']==digest(REPORT/'release-dev'/(str(match['seed'])+'.rift')),'paired input')
        if not match['inputs_equal'] or match['different_fields']:
            expect(delta['first'] and delta['start']+1==delta['end'],'missing first divergence')
    atomic_report(REPORT/'v1-dev/order-comparison.json',a)
    return dict(original=source['previous_release'],revised=a['current'],identical=a['equal'],
          changed_inputs=sum(not q['inputs_equal']for q in a['results']),
          changed_winners=sum('winner'in q['different_fields']for q in a['results']))
def lane_regression():
    """Review the prior failure separately. suite() still requires 100/100 from the published build."""
    plan=read('lane-protocol')
    expect(digest(REPORT/'lane-protocol.json')==LANE_PROTOCOL_SHA,'recorded lane scope')
    old=read('v1-100/declaration')
    report=read('v1-100/summary')
    events=read('v1-100/tick-trace')
    audited=read('v1-100/native')
    expect(old['seeds']==plan['holdout']==read('order-protocol')['holdout'],'changed samples')
    expect(report['rules']==events['rules']==old['version']['rules']==plan['before'],'old rules')
    expect(report['completed']==99 and report['timeouts']==1 and report['replays']==100 and
           not report['passed'] and not report['errors'],'retained timeout')
    expected=hashlib.sha256(b''.join(hashlib.sha256((REPORT/'v1-100'/f'{s}.rift').read_bytes()).digest()for s in plan['holdout'])).hexdigest()
    expect(events['verified']==100 and events['input_digest']==audited['input_digest']==expected and events['passed'],'previous trace identity')
    failure=read('v1-100/191096-structures')
    expect(failure['input']==digest(REPORT/plan['prior_failure']) and failure['tick']==216000,'timeout evidence')
    end=[r for r in audited['results'] if r['truncated']]
    expect(len(end)==1 and end[0]['seed']==failure['seed'] and end[0]['hash']==failure['hash'] and not end[0]['winner'],'timeout')
    current=read('v2-dev/declaration')['version']
    old_dev=suite('v1-dev',None,plan['dev'],old['version'])
    old_play=playback('v1-dev','ui-v1',plan['before'])
    comparison=compare(REPORT/'v1-dev',REPORT/'v2-dev')
    expect(comparison['current']==current['rules'] and comparison['previous']==plan['before'],'lane candidate')
    expect('5 failed' in (REPORT/'lane-cases-before.log').read_text('utf8')
           and '5 passed' in (REPORT/'lane-cases-after.log').read_text('utf8'),'earlier failure cases')
    for row in comparison['results']:
        d=read('lane-delta-'+str(row['seed']))
        expect(d['before']==plan['before'] and d['after']==current['rules'] and d.get('first') and
               d['end']==d['start']+1 and d['fingerprint']==digest(REPORT/'v1-dev'/(str(row['seed'])+'.rift')),'lane delta')
    atomic_report(REPORT/'v2-dev/lane-comparison.json',comparison)
    return dict(baseline=report['rules'],old_dev=old_dev,old_play=old_play,failed=plan['prior_failure'],
        previous_completed=report['completed'],previous_replays=report['replays'],previous_timeouts=report['timeouts'],
        original_commands=failure['receipts'],red_hp=failure['samples'][-1]['hp'][22],idle=failure['idle_s'],
        winner_changes=sum('winner' in row['different_fields']for row in comparison['results']))
def movement_regression():
    note=read('movement-protocol')
    expect(digest(REPORT/'movement-protocol.json')==MOTION_PROTOCOL_SHA,'motion protocol')
    old=read('v2-dev/declaration')['version']
    new=version()
    expect(note['before']==old['rules'] and note['holdout']==read('order-protocol')['holdout'],'motion sample')
    a,b=read('mirror-baseline'),read('mirror-attacks')
    expect(a['rules']==old['rules'] and digest(REPORT/'mirror-baseline.json')==note['mirror_test'],'old mirror proof')
    expect(a['simultaneous']==3 and b['simultaneous']==10 and b['rules']==new['rules'] and all(
       item['blue']==item['red'] and item['offset']==0 for item in b['results']),'mirror regression')
    expect(all(new['files'][k]==v for k,v in read('order-protocol')['controller_files'].items()),'control origin')
    before_dev=suite('v2-dev',None,note['dev'],old)
    before_result=suite('v2-100',None,note['holdout'],old)
    before_ui=playback('v2-dev','ui-v2',old['rules'])
    comparison=compare(REPORT/'v2-dev',REPORT/'v3-dev')
    for case in comparison['results']:
        d=read('motion-delta-'+str(case['seed']))
        expect(d['before']==old['rules'] and d['after']==new['rules'] and d['first'] and
              d['end']==d['start']+1 and d['fingerprint']==digest(REPORT/'v2-dev'/(str(case['seed'])+'.rift')),
              'first movement difference')
    atomic_report(REPORT/'v3-dev/motion-comparison.json',comparison)
    return dict(dev=before_dev,previous=before_result,playback=before_ui,old_synchronous=a['simultaneous'],
                new_synchronous=b['simultaneous'],winner_changes=sum('winner'in x['different_fields']for x in comparison['results']))
def content():
    data=verify()
    log=(REPORT/'v3-build.log').read_text('utf8')
    names=re.findall(r'^test (.+?) \.\.\. ok$',log,re.M)
    expect(len(names)>=142 and 'FAILED' not in log,'Rust tests')
    for case in ['equal_approach_crosses_range_on_the_same_tick_for_all_ten_champions',
                 'attack_range_is_sampled_before_either_side_withdraws',
                 'mirrored_minions_take_range_before_movement_and_scan_by_wave_age',
                 'lane_catalog_rejects_legacy_or_invalid_curve_parameters',
                 'wave_interval_and_caster_count_use_distinct_boundary_times',
                 'super_regeneration_respects_the_upgrade_curve_and_cap',
                 'mixed_build_structure_attack_adds_both_stats_then_selects_damage_type',
                 'minion_acquisition_respects_priority_and_sticky_equal_ranks',
                 'call_for_help_does_not_break_active_turret_attack_or_leak_across_map',
                 'exact_smite_tie_is_not_fixed_to_a_team_or_player_slot',
                 'simultaneous_nexus_victory_has_one_replayable_winner_and_no_fixed_side',
                 'three_champions_contesting_one_hit_follow_the_champion_across_team_swaps',
                 'tied_shared_barrier_arbitrates_all_holders_once','a_composed_projectile_uses_the_existing_command_and_event_schema',
                 'every_rank_checks_input_resource_release_and_replay',
                 'every_published_item_is_atomic_at_the_price_boundary_and_replays',
                 'lane_flow','full_push','saturated_inbox_rejects_atomically_and_event_gaps_are_detectable']:
        expect(any(x.endswith(case)for x in names),case)
    build=log
    expect('143 requests' in build and data['rules'] in build and 'FAILED'not in build,'release tests')
    lanes=read('lane-activity')
    expect(lanes['rules']==data['rules'] and lanes['winner'] in (0,1) and lanes['longest_inactive_s']<180 and not lanes['missing'],'lanes')
    perm=read('permissions')
    expect(perm['rules']==data['rules'] and perm['subsets']==1024 and perm['denied_reads']==25600 and
           perm['commands']==perm['identical_personal_rows']==5120,'seat masks')
    roster=read('roster')
    expect(roster['rules']==data['rules'] and not roster['errors'] and len(roster['seats'])==10,'lobby')
    for i,q in enumerate(roster['seats']):
        expect(q['seat']==i and not q['lost'] and not q['errors'] and len(q['events'])>=4 and all(
            v[2]=='Applied'for v in q['events']),q['champion'])
    camera=read('camera')
    expect(bytes(camera['rules']).hex()==data['rules'] and len(camera['marks'])==65 and
           camera['summary']['click_error']<1 and camera['summary']['focus_error']<1e-6 and camera['mini'][0]==camera['mini'][1]
           and all(abs(row['fov']-40)<1e-8 and abs(row['pitch']-56)<1e-8 and abs(row['distance']-2306)<1e-6 for row in camera['marks']),'camera')
    diff=read('diagnostic-self-test')
    expect(not diff['match'] and diff['tick']==15 and diff['synthetic'] and diff['rules']==data['rules'],'diagnostic test')
    passive=read('passive-lanes')
    expect(passive['rules']==data['rules'] and passive['orders']==0 and passive['roster_pairs_equal'] and
           not passive['regular_gaps'] and len(passive['samples'])==20,'passive lane test')
    scene=read('scene-qa')
    expect(scene['total']==37 and not scene['errors'] and not scene['missing'] and not scene['failed'],'models')
    legacy=read('legacy')
    expect(not legacy['errors'] and legacy['active']=='true' and legacy['scene'] and legacy['sha256']==digest(ENG.parent/'上路對練.html'),'legacy')
    smoke=read('smoke')
    expect(not smoke['lost'] and not smoke['errors'] and smoke['windup_ticks']==15 and smoke['wards_left']==0,'smoke')
    expect(all(q['lost']==0 for q in read('seat-handoff')),'handoff')
    ui=read('ui-replay')
    expect(ui['replays']==1 and not ui['failures'] and ui['rules']==data['rules'],'player save/reload')
    recon=read('reconnect-play')
    expect(recon['host']['rules']==data['rules'] and recon['hash_before']==recon['hash_after'] and len(recon['background_deltas'])==20
           and min(recon['background_deltas'])>0 and recon['host']['rejoin_hash_ok'],'foreground reload')
    return {**data,'tests':len(names),'browser_actions':sum(len(r['events'])for r in roster['seats'])}
def playback(directory='v3-dev',prefix='ui-v3',rules=None):
    both=[]
    tape=REPORT/directory/'7001.rift'
    original=json.loads(tape.read_bytes())
    for speed in (1,4):
        r=read(prefix+'-'+str(speed)+'x')
        expect(r['passed'] and r['rules']==(rules or version()['rules']) and r['input_sha256']==digest(tape),speed)
        expect(r['end']['verified'] and r['end']['digest']==original['hash'] and r['end']['winner']==original['winner']
               and r['end']['tick']==original['until'],'replay terminal')
        expect(not r['lost'] and not r['errors'] and r['speed']==speed and len(r['seats'])>=5,'playback changes')
        both.append(dict(speed=speed,wall_s=r['wall_s'],actual=r['observed_speed'],seats=r['seats']))
    return both

def sustained(label):
    identity(label)
    r=read('soak-'+label)
    expect(r['rules']==version()['rules'] and r['worlds']==r['background']==32 and r['workers']==4 and
           r['read_only_tables']==r['map_copies']==1 and r['pid']>0,label+' host')
    expect(r['wall_s']>=1800 and r['achieved_duration'] and r['throughput_pass'] and not r['lost'],label)
    expect(r['hz']>=1920 and r['decisions_s']>=256 and r['observations_s']>=2560,label+' aggregate')
    for n,m in zip(r['per_world_ticks'],r['per_world_decisions'],strict=True):
        expect(n/r['wall_s']>=60 and m/r['wall_s']>=8,label+' slowest')
    expect(len(r['per_world_ticks'])==32 and r['commands']==r['batches']*320 and
           r['commands']==r['committed']+r['rejected_in_game'],'missing command outcome')
    expect(all(not q['drops'] for q in r['samples']),'event cursor gap')
    if label=='watch':
        ui=r['ui']
        expect(not r['watch_lost'] and ui['switches']>31 and len({q[0]for q in r['watched']})==32,'view switch')
        before=ui['reconnect']['before'];after=ui['reconnect']['after']
        expect(before[1]==after[1]==r['pid'] and before[0]<after[0] and not ui['errors'],'reconnect')
    else:expect(not r['renderer'],'headless')
    return {key:r[key]for key in ('worlds','workers','pid','wall_s','read_only_tables','map_copies','hz','decisions_s',
           'observations_s','slowest_hz','slowest_steps_s','rss_peak','lost','committed','rejected_in_game','MB_s',
           'world_incremental_bytes','batch_ms','deadlines_over_125_ms')}
def startup():
    identity('startup')
    data=read('startup')
    settings={}
    for flag in (True,False):
        rows=[v for v in data if v['default_compositor']==flag]
        expect(len(rows)==3 and all(v['size']==[1920,1080] and bytes(v['rules']).hex()==version()['rules'] for v in rows),'startup')
        settings['default' if flag else 'launcher']=dict(
          launch_ms=median(q['from_launch_ms'] for q in rows),lobby_ms=median(q['lobby_ms']for q in rows),
          first_tick_ms=median(q['first_tick_ms'] for q in rows),idle=median(q['idle']['fps']for q in rows),
          spawn=median(q['game']['fps']for q in rows),private_bytes=median(q['memory_at_spawn']['sum_private']for q in rows))
    return settings
def display():
    identity('display')
    out={}
    for which in ('native','wasm'):
        doc=read('display-'+which)
        rows=doc['scenes']
        expect(doc['all_requested_pass'] and doc['backend']==which and doc['disable_direct_composition'],'display')
        expect([s['scene']for s in rows]==['first','repeat','Teamfight','Barrage'],'scenes')
        expect(rows[1]['same_match_after_recall'] and rows[0]['end_tick']<rows[1]['start_tick'],'route')
        if which=='native':expect(rows[0]['host']['pid']==rows[1]['host']['pid'],'same scene host')
        for row in rows:
            name=which+' '+row['scene']
            expect(row['qualified'] and not row['errors'] and not row['lost'] and row['size']==[1920,1080],name)
            expect(row['requested_s']>=60 and row['frame']['seconds']>=60,name+' timing')
            for timing in (row['frame'],row['complete']):
                expect(timing['fps']>=59 and timing['p99_ms']<=25 and timing['over50']==0 and timing['max_ms']<=50,name+' pacing')
            if row['scene'] in ('first','repeat'):
                expect(row['jungle']['inside']>0 and row['jungle']['travelled']>7000,name+' jungle')
                expect(row['inputs']==len(row['acknowledged'])>=7 and all(
                      a['event']==[a['submitted'],'Applied'] and not a['error'] for a in row['acknowledged']),name+' input')
            elif row['scene']=='Teamfight':
                expect(row['visible_heroes']['ten_heroes']>0,name+' heroes')
            else:expect(row['max_projectiles']>=90,name+' barrage')
            if which=='native':
                h=row['host']
                expect(h['rules']==version()['rules'] and h['worlds']==21 and h['background']==20 and h['throughput_pass']
                     and h['pid']==h['foreground']['pid'] and h['rejoin_hash_ok'] and not h['foreground']['dropped']
                     and h['slowest_hz']>=60 and row['background']['slowest_hz']>=60,name+' background')
            else:expect(bytes(row['rules']).hex()==version()['rules'],name+' rules')
            out[name]=dict(fps=row['frame']['fps'],raf_p99=row['frame']['p99_ms'],submit_p99=row['complete']['p99_ms'],
                max_ms=max(row['complete']['max_ms'],row['frame']['max_ms']),hz=row['tick_rate'],
                background=row.get('background',{}).get('slowest_hz'),inputs=row['inputs'])
    return out
def display_history():
    result={}
    current=version()
    for folder in ('display-initial','display-recheck'):
        stamp=read(folder+'/run-display')
        expect(stamp['version']==current and len(stamp['tasks'])==2,folder+' identity')
        groups={}
        for t in stamp['tasks']:
            name=t['name'];doc=read(folder+'/'+name)
            if 'sha256' in t:expect(t['sha256']==digest(REPORT/folder/(name+'.json')),name+' archive')
            rows=doc['scenes']
            expect([s['scene']for s in rows]==['first','repeat','Teamfight','Barrage'],folder+' coverage')
            expect(all(s['frame']['seconds']>=60 and s['size']==[1920,1080]for s in rows),folder+' duration')
            failures=[]
            for s in rows:
                slow=max(s[k]['max_ms']for k in ('frame','complete'))
                if not s['qualified']:failures.append(dict(scene=s['scene'],longest=slow))
                if folder=='display-recheck':
                    expect(s['qualified'] and s['input_pass'] and s['load_pass'] and slow<=50 and all(
                      s[k]['fps']>=59 and s[k]['p99_ms']<=25 and not s[k]['over50']for k in ('frame','complete')),'recheck')
            groups[name]=dict(failed=failures,min_fps=min(s[k]['fps']for s in rows for k in ('frame','complete')),
                max_p99=max(s[k]['p99_ms']for s in rows for k in ('frame','complete')),
                max_ms=max(s[k]['max_ms']for s in rows for k in ('frame','complete')))
        result[folder]=groups
    return result
def resources():
    identity('resources')
    r=read('lifecycle-final')
    workers=r['workers'];iso=r['isolation'];life=r['lifecycle']
    expect([w['workers']for w in workers]==[1,2,4,8] and all(w['hashes']==workers[0]['hashes'] and len(w['hashes'])==20 for w in workers),'workers')
    expect(iso['together']==iso['isolated'] and len(iso['together'])==20 and len(iso['watched'])>1,'independent worlds')
    expect(life['rules']==version()['rules'] and life['releases']>=34000 and life['restores']==life['resets']>=2000,'recycle')
    catalog=read('catalog-bench')
    expect(catalog['rules']==life['rules'] and len(catalog['json'])==len(catalog['ldb'])>=100,'catalog')
    return dict(releases=life['releases'],resets=life['resets'],worlds=len(iso['together']),last=life['samples'][-1],first=life['samples'][0],
        peak=max(m['rss']for m in life['samples']),json_ns=median(m[4]for m in catalog['json']),ldb_ns=median(m[4]for m in catalog['ldb']))
def phases():
    identity('phases')
    first=read('phases');second=read('phases-wasm')
    expect(len(first)==len(second)==3,'phase run count')
    base=first[0]
    plan=read('phase-selection')
    expect(plan['rules']==version()['rules'] and plan['accepted']==base['seed'] and all(
           not v['objective_ticks']for v in plan['probes'][:-1]) and plan['probes'][-1]['objective_ticks']>0,'phase choice')
    expect([v['seed']for v in plan['probes']]==list(range(7001,base['seed']+1)),'phase order')
    for v in plan['probes']:
        expect(digest(REPORT/'v3-dev'/(str(v['seed'])+'.rift'))==v['input'],'phase input digest')
    expect(all(base[k] and base[k]['ticks']>0 for k in ('opening','middle','contested','encounter','finish')),'phase coverage')
    for r in first+second:
        expect(not r['lost'] and r['rules']==version()['rules'] and r['hash']==base['hash'] and r['verified']==base['verified'],'phase validation')
        for key in ('opening','middle','contested','encounter','finish','whole'):
            expect(all(base[key][s]==r[key][s] for s in ('ticks','team_event_rows','first_tick','last_tick','requests')),key)
    return {k:dict(ticks=base[k]['ticks'],native=median(r[k]['ticks_s'] for r in first),wasm=median(r[k]['ticks_s']for r in second))
            for k in ('opening','middle','contested','encounter','finish','whole')}
def throughput():
    machine=identity('throughput')
    needed=dict(throughput=[1,8,16,20,32,64],late=[1,32],teamfight=[1,32],barrage=[1,32],scaling=[1,2,4,8])
    out=dict(machine=machine)
    for group,counts in needed.items():
        rows=read(group)
        key='workers'if group=='scaling'else'worlds'
        expect(Counter(r[key]for r in rows)==Counter({n:3 for n in counts}),group)
        for r in rows:
            expect(r['rules']==version()['rules'] and not r['lost'] and r['shared_tables']==r['map_copies']==1
                   and r['game_seconds']>=30 and r['batches']>=240 and r['slowest_hz']>0,group)
        out[group]={}
        for n in counts:
            selected=[r for r in rows if r[key]==n]
            out[group][n]=dict(slowest=min(r['slowest_hz'] for r in selected),
                median_ticks=median(r['ticks_s'] for r in selected),peak_rss=max(r['peak_rss']for r in selected),
                worst_p99_ms=max(r['batch_ms']['p99']for r in selected))
    return out
def main():
    plan=read('order-protocol')
    groups={'content':content,'orders':orders,'previous':previous,'timing':timing_rule,'lane':lane_regression,
       'movement':movement_regression,'dev':lambda:suite('v3-dev',None,plan['dev']),
       'holdout':lambda:suite('v3-100',None,plan['holdout']),
       'blind':lambda:suite('blind-100',None,blind_seeds()),
       'replay':playback,'headless':lambda:sustained('headless'),'watch':lambda:sustained('watch'),
       'startup':startup,'display':display,'display_history':display_history,'resources':resources,'phases':phases,'throughput':throughput}
    parser=argparse.ArgumentParser()
    parser.add_argument('--only',nargs='+',choices=list(groups))
    args=parser.parse_args()
    checks={};failures={}
    for name in args.only or groups:
        try:checks[name]=groups[name]()
        except Exception as exc:
            failures[name]=str(exc)
            print(name,'FAIL',type(exc).__name__,str(exc)[:300],flush=True)
        else:print(name,'PASS',flush=True)
    if failures:raise SystemExit(1)
    if args.only:return
    fingerprints=[game['contact_sha256'] for collection in ('v3-100','blind-100') for game in read(collection+'/native')['results']]
    expect(len(set(fingerprints))==200,'duplicate combat recordings across the two 100-match groups')
    used,free=require_space()
    atomic_report(REPORT/'verified.json',dict(time=timestamp(),version=version(),storage_bytes=used,
           available_after_reserve=free,checks=checks))
    print('All automated checks passed for',version()['rules'])
if __name__=='__main__':main()
