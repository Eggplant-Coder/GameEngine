"""Pack unmodified Skin0 ability WEM streams for offline file:// playback.

The two stripped Vorbis setup packets are expanded once with ww2ogg. The
runtime reconstructs framing only. No transcoded sound, voiceover, music,
or game installation paths are included in these JS transports.
"""
import argparse
import base64
from collections import defaultdict
import json
from pathlib import Path
import re
import struct
import subprocess
from tempfile import TemporaryDirectory

from build_attack_audio import HEROES, MATERIALS, skin_bank
from build_rift_world import chunks, event_key, save
from convert_skin0 import names
from pack_spell_effects import Archive, CLIENT, GAME, binfile, check, path_id, sha

OUT = CLIENT/'assets/audio/skills'
LIVE = HEROES
SETUPS = OUT/'setups.js'
HEADER = 'globalThis.RiftWemSetups='
# These Play actions refer to missing objects in Ashe's own events bank.
# Never guess a replacement by looking for other samples with similar IDs.
UNRESOLVED = {
    'AsheCritChanceReady_OnBuffActivate':125783175,
    'FrostArrow_OnCast':9057, 'FrostArrow_OnHit':9055, 'FrostArrow_OnMissileLaunch':9056
}


def u32(b, offset):
    return struct.unpack_from('<I', b, offset)[0]


def b64(data):
    return base64.b64encode(data).decode('ascii')


def js(value):
    return json.dumps(value, ensure_ascii=True, separators=(',', ':'))


def ability(hero, event):
    # The same bank also contains emotes, respawn, recalls and ordinary AA.
    if not event.startswith(('Play_sfx_'+hero+'_', 'Stop_sfx_'+hero+'_')):
        return False
    name = event.split('_', 3)[3]
    # The champion slow rides this existing impact. Keep its three native
    # variants together and never play a second invented FrostArrow layer.
    if hero == 'Ashe' and name == 'AsheBasicAttack_OnHit':
        return True
    if re.match(r'(Dance|Death|Respawn|Taunt|Recall|Laugh|Joke|Idle)(?:3D|_)', name, re.I):
        return False
    return 'wuju' in name.lower() or not re.match(hero+r'(BasicAttack|CritAttack)', name, re.I)


def amumu_events(ar, unit, table):
    # The Skin0 string list names two OnHit actions that aren't present.
    # Resolve only the exact sound names in the linked Skin0 particle BINs.
    skin = ar.read('data/characters/Amumu/skins/skin0.bin')
    refs = {p.decode() for p in re.findall(rb'(?i)[\w/._]+\.bin', skin)}
    found = {s.decode() for path in refs if path_id(path) in ar.files
             for s in re.findall(rb'Play_sfx_Amumu_[A-Za-z0-9_]+', ar.read(path))}
    prefix = 'Play_sfx_Amumu_'
    extra = [prefix+s for s in ('CurseoftheSadMummy_hit','CurseoftheSadMummy_hitlocation','Tantrum_hit')]
    check(all(e in found and event_key(e) in table for e in extra),'missing Amumu particle event')
    skip = {prefix+'CurseoftheSadMummy_OnHit',prefix+'Tantrum_OnHit'}
    check(all(e in unit['events'] and event_key(e) not in table for e in skip),'review updated Amumu bank')
    return dict(unit,events=[e for e in unit['events'] if e not in skip]+extra)


def parent_offset(kind, raw):
    # HIRC v145. Source data comes before the base node in a Sound.
    # Morgana's FX overrides include both bypass and slot/plugin fields.
    start = 14 if kind == 2 else 0
    check(raw[start+1] in (0, 1), 'unexpected effect chain')
    return start + 9 + (8 if raw[start+1] else 0)


def children(table):
    links = defaultdict(list)
    for node, (kind, raw) in table.items():
        if kind not in (2, 5, 6, 7, 9):
            continue
        parent = u32(raw, parent_offset(kind, raw))
        if parent not in table:
            continue
        typ, body = table[parent]
        check(typ in (5, 6, 7, 9) and struct.pack('<I', node) in body, 'bad child link')
        links[parent].append(node)
    return links


def voice_properties(table, links, node):
    # Resolve every leaf through its own hierarchy, as two play actions can
    # legitimately share a WEM but assign different levels to it.
    def read(k):
        ty, data = table[k]
        off = parent_offset(ty, data)
        props = off+5
        count = data[props]
        base = props+1+count
        values = {data[props+i+1]:struct.unpack_from('<f', data, base+i*4)[0]
                  for i in range(count)}
        check(set(values) <= {0, 2, 4, 6, 7, 58, 59, 70}, 'unreviewed Wwise properties')
        return u32(data, off), values

    def leaves(k):
        if table[k][0] == 2:
            yield k
        else:
            for child in links[k]:
                yield from leaves(child)

    result = {}
    for leaf in leaves(node):
        k, gain, cents, loop = leaf, 0, 0, False
        ancestry = set()
        while k:
            check(k not in ancestry, 'cycle in audio hierarchy')
            ancestry.add(k)
            k, p = read(k)
            gain += p.get(0, 0)+p.get(6, 0)
            cents += p.get(2, 0)
            loop |= p.get(58) == 0
        check(-96 <= gain <= 12 and abs(cents) <= 2400, 'invalid audio properties')
        mid = u32(table[leaf][1], 5)
        result[mid] = [round(gain, 3), round(cents, 3), int(loop)]
    return result


def playlist(raw, kids):
    # Wwise 145 random/sequence tail: uint16 count, (child, weight)[].
    for n in range(len(kids), min(512, (len(raw)-2)//8)+1):
        tail = len(raw)-2-n*8
        if struct.unpack_from('<H', raw, tail)[0] != n:
            continue
        order = [u32(raw, tail+2+i*8) for i in range(n)]
        if set(order) == set(kids):
            return order
    raise ValueError('Missing native random/sequence list')


def pools(table, links, node):
    typ, raw = table[node]
    if typ == 2:
        return [u32(raw, 5)]
    if typ == 6:
        # Master Yi's double strike reuses the physical material switch.
        branches = {}
        for mat in MATERIALS:
            key = struct.pack('<II', event_key(mat), 1)
            check(raw.count(key) == 1, 'missing '+mat+' switch')
            k = u32(raw, raw.index(key)+len(key))
            check(k in links[node], 'unknown material branch')
            branches[mat] = pools(table, links, k)
        return branches
    check(typ == 5 and links[node], 'unsupported Wwise node '+str(node))
    seq = playlist(raw, links[node])
    if all(table[k][0] == 2 for k in seq):
        return [u32(table[k][1], 5) for k in seq]
    # Each Ahri Q leg starts with one distinct contact and then uses the
    # lighter repeated-contact pool. Preserve the exact authored order.
    check(all(table[k][0] == 5 for k in seq), 'unexpected nested switch')
    return dict(sequence=[pools(table, links, k) for k in seq])


def flatten(p):
    if isinstance(p, int):
        yield p
    else:
        for group in (p.values() if isinstance(p, dict) else p):
            yield from flatten(group)


def event_table(hero, unit, table):
    links = children(table)
    events = {}
    unresolved = {}
    ids = set()
    stops = {}
    for name in unit['events']:
        if not ability(hero, name):
            continue
        stop = name.startswith('Stop_')
        label = name.split('_', 3)[3]
        typ, b = table[event_key(name)]
        check(typ == 4 and len(b) == 1+b[0]*4, name)
        actions = []
        for aid, in struct.iter_unpack('<I', b[1:]):
            kind, a = table[aid]
            check(kind == 3, name)
            if a[1] not in (1, 4):
                continue  # bus/playlist resets do not produce a sample
            node = u32(a, 2)
            count = a[7]
            props = {a[8+j]: u32(a, 8+count+4*j) for j in range(count)}
            delay, fade = props.get(15, 0), props.get(16, 0)
            check(delay <= 5000 and fade <= 5000, name+' unexpected timing')
            if a[1] == 1:
                if stop:
                    stops[node] = (delay, fade)
                continue
            if node not in table:
                check(hero == 'Ashe' and UNRESOLVED.get(label) == node, name+' missing target')
                unresolved[label] = node
                continue
            pool = pools(table, links, node)
            ids.update(flatten(pool))
            props = voice_properties(table, links, node)
            check(set(flatten(pool)) == set(props), name+' incomplete leaves')
            p = dict(id=node, pool=pool, voices=props)
            if delay:
                p['delay'] = delay
            if fade:
                p['rise'] = fade
            actions.append(p)
        if actions:
            # Ahri W has a final Play inside the native stop event.
            events[('stop:' if stop else '')+label] = actions
    for actions in events.values():
        for a in actions:
            if a['id'] in stops:
                a['stop'] = stops[a['id']]
    return events, sorted(ids), unresolved


def packets(ogg):
    i, packet = 0, b''
    while i < len(ogg):
        check(ogg[i:i+4] == b'OggS', 'invalid page')
        end = i+27+ogg[i+26]
        segments = ogg[i+27:end]
        i = end
        for size in segments:
            packet += ogg[i:i+size]
            i += size
            if size < 255:
                yield packet
                packet = b''
    check(i == len(ogg) and not packet, 'truncated Ogg')


def expand(tool, wem, setup):
    # Two static Vorbis headers shared by all clips, independent of the
    # actual waveforms. The rest of the sample is never shipped as Ogg.
    with TemporaryDirectory(prefix='client-setup-') as folder:
        src, dst = Path(folder)/'source.wem', Path(folder)/'expanded.ogg'
        src.write_bytes(wem)
        book = tool.parent/'packed_codebooks_aoTuV_603.bin'
        subprocess.run([str(tool), str(src), '--pcb', str(book), '-o', str(dst)],
                       stdout=subprocess.DEVNULL, check=True, timeout=15,
                       creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0))
        seq = packets(dst.read_bytes())
        first, _, third = next(seq), next(seq), next(seq)
        check(first.startswith(b'\x01vorbis') and third.startswith(b'\x05vorbis'), 'Vorbis headers')
        return dict(source=b64(setup), identification=b64(first), setup=b64(third))


def build(game, tool):
    names()
    binfile.hashfile_binfields.hashes[binfile.compute_binhash('armorMaterial')] = 'armorMaterial'
    profiles = {}
    cached = {} if tool else json.loads(SETUPS.read_text('utf8').removeprefix(HEADER).strip().removesuffix(';'))
    index = {}
    outputs = {}
    for hero in LIVE:
        ar = Archive(game, hero)
        unit, (table, media), _ = skin_bank(ar, hero)
        if hero == 'Amumu':
            unit = amumu_events(ar, unit, table)
        events, ids, unresolved = event_table(hero, unit, table)
        raw, source = bytearray(), {}
        for mid in ids:
            v = media[mid]
            check(v[:4] == b'RIFF' and len(v) == u32(v, 4)+8 and v[8:16] == b'WAVEfmt ', 'WEM '+str(mid))
            ch = struct.unpack_from('<H', v, 22)[0]
            check(ch in (1, 2) and u32(v, 16) == 66 and v[20:22] == b'\xff\xff'
                  and u32(v, 24) == 44100 and v[84:86] == b'\x08\x0b', 'unsupported WEM profile')
            body = dict(chunks(v[12:]))[b'data']
            setup = body[u32(v, 60):u32(v, 64)]
            check(len(setup) == struct.unpack_from('<H', setup)[0]+2, 'setup length')
            if str(ch) not in profiles:
                profiles[str(ch)] = expand(tool, v, setup) if tool else cached[str(ch)]
            check(profiles[str(ch)]['source'] == b64(setup), 'unexpected Vorbis setup')
            source[mid] = dict(bytes=len(v), frames=u32(v, 44), channels=ch, sha256=sha(v))
            raw += v
        # Each transport contains the exact RIFF files in ID order. No second
        # copy of the WEM folder is needed on disk, even when offline.
        meta = dict(hero=hero, ids=ids, events=events)
        script = 'globalThis.RiftSpellAudio.receive('+js(meta)+',"'+b64(raw)+'");\n'
        outputs[OUT/(hero.lower()+'.js')] = script.encode()
        index[hero] = dict(bank=unit['name'], paths=unit['bankPath'], unresolved=unresolved,
                           sha256=sha(raw), files=source)
        print(hero, len(events), 'events', len(ids), 'streams', len(raw), 'bytes', flush=True)
    outputs[SETUPS] = (HEADER+js(profiles)+';\n').encode()
    outputs[OUT/'sources.json'] = (json.dumps(index, indent=1)+'\n').encode()
    total = sum(map(len, outputs.values()))
    check(total < 20_000_000, 'skill pack exceeds 20 MB')
    print('Skill audio', total, 'bytes')
    return outputs


if __name__ == '__main__':
    ap = argparse.ArgumentParser()
    ap.add_argument('--game', type=Path, default=GAME)
    ap.add_argument('--ww2ogg', type=Path, help='Optional rebuild of the two pinned codec headers with ww2ogg 0.24')
    ap.add_argument('--check', action='store_true')
    args = ap.parse_args()
    save(build(args.game, args.ww2ogg).items(), args.check)
