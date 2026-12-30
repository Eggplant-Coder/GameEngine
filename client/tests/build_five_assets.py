"""Rebuild the five base rigs, texture sheets and HUD artwork from the local installation."""
import argparse
import io
import json
from pathlib import Path

from convert_skin0 import names,records,build as model_files
from pack_roster_effects import profiles,allsystems,build as fx_file
from pack_spell_effects import Archive,CLIENT,GAME,Image,Wad,binfile,check,path_id,sha

ROOT=CLIENT/'assets/ready-five'
INDEX=[
 ('Nasus',75,'納瑟斯',['食魂者','虹吸打擊','枯萎','靈魂烈焰','死神降臨']),
 ('Amumu',32,'阿姆姆',['詛咒之觸','繃帶牽引','絕望','憤怒','木乃伊之咒']),
 ('Kassadin',38,'卡薩丁',['虛空之石','虛無法球','虛空之刃','能量脈衝','虛空行走']),
 ('Blitzcrank',53,'布里茨',['法力屏障','火箭抓取','過載運轉','充能一擊','靜電力場']),
 ('Veigar',45,'維迦',['極度邪惡能量','黑暗祭祀','黑暗物質','扭曲空間','能量爆裂'])
]

def clip_choices(h):
    values = dict(idle1='Idle1',run='Run',attack1='Attack1',attack2='Attack2',
                  spell1='Spell1',spell2='Spell2',spell3='Spell3',spell4='Spell4',
                  crit='Crit',death='Death',recall_loop='Recall')
    if h=='Nasus':
        values.update(idle1='Idle1_Base',spell1='{3355bef7}',spell2='{432b1d96}',spell3='{e8c35985}',
                      spell4='{dd8094d4}',recall_loop='{7b201d91}')
    if h=='Amumu':values['recall_loop']='Idle1'
    if h=='Kassadin':values.update(run='{f112f5b2}',run_fast='{f925da22}',recall_loop='Idle2')
    if h=='Veigar':values['recall_loop']='{b4dcde19}'
    return values

def select_kit(hero,systems):
    prefix=hero.lower()+'_base_'
    chosen={}
    for name,system in systems.items():
        if not name.lower().startswith(prefix):continue
        short=name.lower()[len(prefix):]
        if not short.startswith(('p_','q_','w_','e_','r_','ba_','aa_','idle_','i_steam')):continue
        if any(tag in short for tag in ['_crit','_laugh','death_sfx','_trail1','_trail2']):continue
        if hero=='Blitzcrank' and short in ('q_mis_01','w_overdrive_tires_01','r_tetherdistancering','r_idle',
                                          'e_buf_01','ba_tar','r_passive_self_indicator','r_zaptargetindicator',
                                          'r_tether','i_steam','r_timer'):continue
        if profiles(system):chosen[short]=profiles(system)
    return chosen


def hud_files(game):
    files={}
    for path in sorted((game.parents[3]/'Plugins/rcp-be-lol-game-data').glob('*.wad')):
        archive=Wad(path,{})
        for r in archive.files:
            files[r.path_hash]=(path,archive,r)
    def read(relative):
        path,archive,r=files[path_id('plugins/rcp-be-lol-game-data/global/default/'+relative)]
        with path.open('rb')as stream:return archive.read_file_data(stream,r)
    return read


def selection(game,h):
    source=Archive(game,h)
    for name in ['SelectionHeight','SelectionRadius']:
        binfile.hashfile_binfields.hashes[binfile.compute_binhash(name)]=name
    for _,kind,_,reader in records(source.read(f'data/characters/{h}/{h}.bin')):
        if kind==binfile.compute_binhash('CharacterRecord'):
            data=reader.read_binfile_entry(kind).to_serializable()
            return dict(height=data['SelectionHeight'],radius=data['SelectionRadius'])
    raise ValueError('missing selection data '+h)


def assets(game):
    names()
    get=hud_files(game)
    results={};rows=[];sources={}
    def icon(key,path,extent):
        relative=path.removeprefix('/lol-game-data/assets/')
        raw=get(relative)
        with Image.open(io.BytesIO(raw)) as image:
            check(image.format=='PNG' and image.size==(extent,extent),'incorrect icon '+key)
            image.verify()
        results[ROOT/'icons'/(key+'.png')]=raw
        sources[key]=dict(source=relative,sha256=sha(raw))
        return key
    for hero,number,name,labels in INDEX:
        slug=hero.lower()
        c=json.loads(get(f'v1/champions/{number}.json'))
        check(c['alias']==hero,hero+' source mismatch')
        avatar=None
        if hero=='Nasus':
            emitters=profiles(allsystems(hero,game)[1]['Nasus_Base_R_Avatar'])
            override,=(e for e in emitters if e['emitterName']=='override_base')
            check(override['{f50b1a41}']['{14435bb0}']==['BaseNasus'],'unexpected avatar')
            avatar=override['{332b2c86}'][0]['{a24d4513}']
        models=model_files(hero,choices=clip_choices(hero),game=game,root=ROOT,avatar=avatar)
        results.update(models)
        path,packed=fx_file(hero,select=select_kit,game=game)
        results[ROOT/'effects'/path.name]=packed
        ref=models[ROOT/(slug+'-base.glb')]
        row=dict(hero=hero,key=slug,cn=name,number=number,portrait=icon(slug,c['squarePortraitPath'],128),
                 spells=[],selection=selection(game,hero),model=dict(bytes=len(ref),sha256=sha(ref)))
        for letter,label,spell in zip('PQWER',labels,[c['passive'],*c['spells']],strict=True):
            key=icon(hero+letter,spell['abilityIconPath'],64)
            video=spell['abilityVideoPath']
            check(not video or video.startswith('champion-abilities/'),'unknown video link')
            row['spells'].append(dict(slot=letter,name=label,en=spell['name'],icon=key,video=video))
        rows.append(row)
    results[ROOT/'manifest.js']=('globalThis.RiftReadyRoster='+json.dumps(rows,ensure_ascii=False,indent=1)+';\n').encode()
    results[ROOT/'icons.json']=(json.dumps(sources,indent=1)+'\n').encode()
    return results


if __name__=='__main__':
    ap=argparse.ArgumentParser()
    ap.add_argument('--game',type=Path,default=GAME)
    ap.add_argument('--check',action='store_true')
    args=ap.parse_args()
    result=assets(args.game)
    for path,content in result.items():
        if args.check:check(path.read_bytes()==content,'outdated '+str(path))
        elif not path.exists() or path.read_bytes()!=content:
            path.parent.mkdir(parents=True,exist_ok=True)
            path.write_bytes(content)
    print(len(result),'files',sum(map(len,result.values())),'bytes')
