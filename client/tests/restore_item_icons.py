"""Restore local, unmodified item PNGs from the same game-data index as the HUD.
Uses IDs from the packaged Client, including the three trinkets.
"""
import argparse
import io
import json
from pathlib import Path

from build_five_assets import hud_files
from pack_spell_effects import CLIENT, GAME, Image, check, sha

ICONS = CLIENT/'assets/icons'
TRINKETS = {3340:'Stealth Ward',3363:'Farsight Alteration',3364:'Oracle Lens'}


def extract(game):
    packed = (CLIENT.parent/'play/data.js').read_text('utf8')
    data = json.loads(packed.split('=',1)[1].strip().removesuffix(';'))
    wanted = {item['id']:item['name'] for item in data['items']}
    wanted.update(TRINKETS)
    check(set(wanted)=={int(i) for i in data['icons'] if str(i).isdigit()},'unmapped inventory icon')
    get = hud_files(game)
    table = json.loads(get('v1/items.json'))
    rows = {entry['id']:entry for entry in table}
    output = {}
    provenance = {}
    # IDs do not always match the prefix of the PNG's actual asset name.
    for key,expected in sorted(wanted.items()):
        row = rows[key]
        check(row['name'].casefold()==expected.casefold(),'different item for '+str(key))
        path = row['iconPath'].removeprefix('/lol-game-data/assets/')
        check(path.lower().startswith('assets/items/icons2d/'),path)
        png = get(path)
        with Image.open(io.BytesIO(png)) as im:
            check(im.format=='PNG' and im.size==(64,64),'unexpected item PNG '+path)
            im.verify()
        output[ICONS/(str(key)+'.png')] = png
        provenance[key] = dict(name=row['name'],source=path,sha256=sha(png))
    output[ICONS/'items.json'] = (json.dumps(provenance,indent=1)+'\n').encode()
    return output


if __name__=='__main__':
    ap = argparse.ArgumentParser()
    ap.add_argument('--game',type=Path,default=GAME)
    ap.add_argument('--check',action='store_true')
    args = ap.parse_args()
    # Resolve and validate the whole set before updating any bindings.
    files = extract(args.game)
    count = 0
    for path,raw in files.items():
        if path.is_file() and path.read_bytes()==raw:continue
        check(not args.check,'different or missing '+path.name)
        path.write_bytes(raw)
        count += path.suffix=='.png'
    print(f'{len(files)-1} verified native item and trinket PNGs, {count} replaced')
