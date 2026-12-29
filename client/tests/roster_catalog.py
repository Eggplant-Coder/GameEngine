"""Verify the HUD icons against the supplied client and index Riot's ability paths."""
import argparse
import ast
import io
import json
import re
from pathlib import Path
from pack_spell_effects import Wad, path_id, GAME, CLIENT, Image, check, sha

DEST=CLIENT/'tests/roster'
INDEX=[22,86,11,103,89,81,122,254,99,25]
PASSIVE=['凝霜射擊','毅力','雙重打擊','銷魂','日光','咒能高漲','絞喉','爆裂護盾','光芒四射','靈魂吸取']
NAMES=['艾希','蓋倫','易大師','阿璃','雷歐娜','伊澤瑞爾','達瑞斯','菲艾','拉克絲','魔甘娜']


def catalog(game=GAME, verify=False):
    hud=(CLIENT/'hud.js').read_text('utf8')
    def values(name):
        return ast.literal_eval(re.search('const '+name+r'=(\[.*?\]);',hud,re.S)[1])
    icons,skills,labels=map(values,('passiveIcons','skills','labels'))
    directory=game.parents[3]/'Plugins/rcp-be-lol-game-data'
    files={}
    for path in sorted(directory.glob('*.wad')):
        archive=Wad(path,{})
        for r in archive.files:
            files[r.path_hash]=(path,archive,r)
    def read(relative):
        path,archive,r=files[path_id('plugins/rcp-be-lol-game-data/global/default/'+relative)]
        with path.open('rb')as stream:
            return archive.read_file_data(stream,r)

    root=CLIENT/'assets'
    imported=set(values('skin0Icons'))
    records={}
    outputs={}
    def icon(name,source,size=64):
        relative=source.removeprefix('/lol-game-data/assets/')
        data=read(relative)
        with Image.open(io.BytesIO(data)) as im:
            check(im.format=='PNG' and im.size==(size,size),name)
            rgb=im.convert('RGBA').tobytes()
        original=root/'icons'/(name+'.png')
        with Image.open(original)as current:
            same=current.size==(size,size) and current.convert('RGBA').tobytes()==rgb
        folder='skin0/icons/' if name in imported else 'icons/'
        if name in imported:
            outputs[root/folder/(name+'.png')]=data
        else:
            check(same,'HUD needs new source for '+name)
        records[name]=dict(file=folder+name+'.png',source=relative,sha256=sha(data))
        return folder+name

    out=[]
    for i,ident in enumerate(INDEX):
        c=json.loads(read(f'v1/champions/{ident}.json'));slug=c['alias'].lower()
        hero=dict(name=NAMES[i],slug=slug,portrait=icon(slug,c['squarePortraitPath'],128),spells=[])
        for n,sp in enumerate([c['passive'],*c['spells']]):
            letter='PQWER'[n]
            path=sp['abilityVideoPath']
            assert path==f'champion-abilities/{ident:04}/ability_{ident:04}_{letter}1.webm'
            key=icons[i] if not n else skills[i][n-1]
            hero['spells'].append(dict(key=letter,name=PASSIVE[i] if not n else labels[i][n-1],
                en=sp['name'],icon=icon(key,sp['abilityIconPath']),video=path))
        out.append(hero)
    check(len(outputs)==len(imported) and len(records)==60,'unknown icon bindings')
    outputs[root/'skin0/icons.json']=(json.dumps(records,indent=1)+'\n').encode()
    outputs[DEST/'review-data.js']=('const roster='+json.dumps(out,ensure_ascii=False,indent=1)+';\n').encode()
    for file,content in outputs.items():
        if verify:check(file.read_bytes()==content,'stale '+file.name)
        else:
            file.parent.mkdir(parents=True,exist_ok=True)
            file.write_bytes(content)
    print(len(records),'HUD sources,',len(imported),'local originals,',len(records)-len(imported),'matched existing files')


if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('--check',action='store_true')
    parser.add_argument('--game',type=Path,default=GAME)
    args=parser.parse_args()
    catalog(args.game,args.check)
