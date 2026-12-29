"""Rebuild the two optional file:// packs from the local base-skin resources.

Run with the workspace .cuda Python (cdtb, xxhash and Pillow). Reads local data
only. No asset server, game install or Python is needed when playing a match.
"""
import argparse
import base64
import gzip
import hashlib
import io
import json
from pathlib import Path
import re
import struct

from cdtb import binfile
from cdtb.export import TexConverter
from cdtb.wad import Wad
from PIL import Image
from xxhash import xxh64_intdigest

CLIENT = Path(__file__).resolve().parents[1]
REFERENCE = CLIENT.parents[1] / "practice/web-lol-main/docs/reference"
GAME = Path("C:/Riot Games/League of Legends/Game/DATA/FINAL/Champions")
OUTPUT = CLIENT / "assets/effects"
SYSTEMS = {
    "Ahri": ("Q_cas", "Q_mis", "Q_mis_02", "Q_tar", "Q_tar_02",
             "E_cas", "E_mis", "E_tar", "E_buf"),
    "Lux": ("Q_cas", "Q_mis", "Q_tar", "W_mis", "W_mis_child",
            "W_mis_return", "W_mis_return_child", "W_tar_shield",
            "E_mis", "E_tar_aoe_green", "E_tar_aoe_red", "E_tar_nova", "E_tar_hit"),
}


def check(condition, message):
    if not condition:
        raise ValueError(message)


def path_id(path):
    return xxh64_intdigest(path.lower().encode())


def sha(data):
    return hashlib.sha256(data).hexdigest()


def load_names(folder):
    # Keep the native field names stable across different machine dictionaries.
    tables = {k: {} for k in ("fields", "types", "hashes", "entries", "paths")}

    def gather(obj):
        if isinstance(obj, dict):
            for key, value in obj.items():
                if not key.startswith("{") and key.isascii():
                    tables["fields"][binfile.compute_binhash(key)] = key
                    tables["hashes"][binfile.compute_binhash(key)] = key
                if key == "__type" and isinstance(value, str) and not value.startswith("{"):
                    tables["types"][binfile.compute_binhash(value)] = value
                gather(value)
        elif isinstance(obj, list):
            for item in obj:
                gather(item)
        elif isinstance(obj, str) and obj.isascii() and not obj.startswith("{"):
            for target in ("entries", "hashes"):
                tables[target][binfile.compute_binhash(obj)] = obj
            tables["paths"][path_id(obj)] = obj

    for stem in ("lux-model", "lux-e-vfx", "lux-binding-target-vfx", "lux-w",
                 "lux-binding", "lux-attack-impact", "ahri/q-projectile-bindings"):
        gather(json.loads((folder / (stem + ".json")).read_bytes()))
    for name, data in tables.items():
        getattr(binfile, "hashfile_bin" + name).hashes = data


class Archive:
    def __init__(self, folder, hero):
        self.hero = hero
        self.file = folder / (hero + ".wad.client")
        toc = "data/final/champions/" + hero.lower() + ".wad.subchunktoc"
        self.wad = Wad(self.file, {path_id(toc): toc})
        self.files = {v.path_hash: v for v in self.wad.files}

    def read(self, path):
        with self.file.open("rb") as stream:
            return self.wad.read_file_data(stream, self.files[path_id(path)])

    def systems(self):
        skin = self.read(f"data/characters/{self.hero}/skins/skin0.bin")
        prefix = self.hero + "_Base_"
        found = {}
        wanted = SYSTEMS[self.hero]
        for blob in [skin] + [self.read(p.decode()) for p in re.findall(rb"(?i)[\w/._]+\.bin", skin)]:
            if not any((prefix + k).encode() in blob for k in wanted):
                continue
            records = binfile.BinFile(io.BytesIO(blob)).to_serializable()
            for rec in records.values():
                if not isinstance(rec, dict):
                    continue
                name = rec.get("particleName", "")
                if name.startswith(prefix) and name[len(prefix):] in wanted:
                    key = name[len(prefix):]
                    check(key not in found, f"ambiguous skin0 resource {key}")
                    found[key] = rec
        check(set(found) == set(wanted), f"missing particle system {set(wanted)-set(found)}")
        return {k: found[k] for k in wanted}


def scb(raw):
    check(raw[:8] == b"r3d2Mesh", "SCB signature")
    version = struct.unpack_from("<HH", raw, 8)
    count, faces, flags = struct.unpack_from("<III", raw, 140)
    old = version == (2, 2) and flags == 1
    check(old or (version == (3, 2) and flags == 2), "unsupported mesh variant")
    colors = 0 if old else struct.unpack_from("<I", raw, 176)[0]
    start = 176 if old else 180
    base = start + 12 * count
    first = base + count * 4 * colors + 12
    check(colors in (0, 1) and len(raw) == first + faces * (109 if old else 100), "SCB extent")
    vertices, ids, indices = [], {}, []
    for j in range(faces):
        offset = first + 100 * j
        uvs = struct.unpack_from("<6f", raw, offset + 76)
        for corner, i in enumerate(struct.unpack_from("<3I", raw, offset)):
            check(i < count, "vertex outside mesh")
            u, v = uvs[corner], uvs[corner + 3]
            # Vertices with a different UV at a seam must stay separate.
            key = (i, u, v)
            if key not in ids:
                ids[key] = len(ids)
                xyz = struct.unpack_from("<3f", raw, start + 12 * i)
                bgra = raw[base+4*i:base+4*i+4] if colors else bytes([255]*4)
                vertices.extend([*xyz, u, v, bgra[2], bgra[1], bgra[0], bgra[3]])
            indices.append(ids[key])
    return dict(vertices=vertices, indices=indices, sha256=sha(raw))


def staff(skn, skl):
    # The invisible four-vertex rig supplies two joint origins for the light children.
    check(struct.unpack_from("<IHH", skn) == (0x112233, 4, 1), "Lux staff SKN")
    check(struct.unpack_from("<3I", skn, 96) == (6, 4, 52), "Lux staff layout")
    check(struct.unpack_from("<H", skl, 14)[0] == 2 and b"joint1" in skl and b"joint2" in skl,
          "Lux W attachment skeleton")
    root = struct.unpack_from("<I", skl, 20)[0]
    a = struct.unpack_from("<3f", skl, root + 16)
    b = struct.unpack_from("<3f", skl, root + 116)
    # Root quaternion (0,1,0,0) turns the child translation through 180 degrees.
    rotation = struct.unpack_from("<4f", skl, root+40)
    check(all(abs(v-t) < 1e-6 for v,t in zip(rotation, (0, 1, 0, 0))), "staff joint rotation")
    joints = dict(joint1=a, joint2=(a[0]-b[0], a[1]+b[1], a[2]-b[2]))
    verts = []
    for i in range(4):
        pos = 164 + 52 * i
        verts.extend([*struct.unpack_from("<3f", skn, pos), *struct.unpack_from("<2f", skn, pos+44),
                      255, 255, 255, 255])
    return dict(joints=joints, indices=struct.unpack_from("<6H", skn, 152),
                vertices=verts, sha256=sha(skn), skeletonSha256=sha(skl))


def files(obj):
    if isinstance(obj, dict):
        for v in obj.values():
            yield from files(v)
    elif isinstance(obj, list):
        for v in obj:
            yield from files(v)
    elif isinstance(obj, str) and obj.lower().endswith((".scb", ".tex", ".skn", ".skl")):
        yield obj.lower()


def tile(path):
    return Path(path).stem.lower()


def atlas(archive, names):
    # Keep the native base level byte-for-byte, including RGB at alpha=0. No
    # square crops or packed mip levels. The shader clamps to texel centres.
    pictures = []
    for path in names:
        raw = archive.read(path)
        with Image.open(io.BytesIO(TexConverter.tex_to_dds(raw))) as src:
            rgba = src.convert("RGBA").tobytes()
            pictures.append((src.height, src.width, path, rgba, sha(raw)))
    width, x, y, row = 2048, 0, 0, 0
    meta, placed, seen = {}, [], {}
    for h, w, path, rgba, digest in sorted(pictures, reverse=True):
        signature = (w, h, sha(rgba))
        if signature not in seen:
            if x + w > width:
                x, y, row = 0, y + row, 0
            seen[signature] = (x, y)
            placed.append((x, y, w, h, rgba))
            x += w
            row = max(h, row)
        left, top = seen[signature]
        check(tile(path) not in meta, "texture stem collision " + path)
        meta[tile(path)] = dict(x=left, y=top, w=w, h=h, path=path, sha256=digest)
    height = y + row
    check(height <= 2048, "oversized texture sheet")
    pixels = bytearray(width * height * 4)
    for x, y, w, h, source in placed:
        for j in range(h):
            start = ((y+j)*width+x)*4
            pixels[start:start+w*4] = source[j*w*4:(j+1)*w*4]
    return meta, width, height, pixels


def curve(obj):
    if not isinstance(obj, dict):
        return None
    dyn = obj.get("dynamics", {})
    if dyn.get("times") and len(dyn["times"]) == len(dyn.get("values", [])):
        return [dyn["times"], dyn["values"]]
    return None


def emitter(p):
    shape = p.get("SpawnShape", {})
    erode = p.get("alphaErosionDefinition", {})
    mult = p.get("textureMult", {})
    geom = p.get("primitive", {})
    strip = geom.get("{5e661fd4}", {})
    m = geom.get("mMesh", {})
    result = dict(name=p["emitterName"], tex=tile(p["texture"]), blend=p.get("blendMode", 0),
                  order=p.get("pass", 0), single=bool(p.get("isSingleParticle")),
                  uniform=bool(p.get("isUniformScale")), duration=p.get("lifetime", 0),
                  delay=p.get("{22e763bc}", 0), primitive=geom.get("__type", "billboard"),
                  cells=p.get("texDiv", [1, 1]), frames=p.get("numFrames", 1),
                  ground=bool(p.get("isGroundLayer")), alphaRef=p.get("alphaRef", 0))
    if m.get("{e79da182}"):
        result["actor"] = True
    elif m:
        result["mesh"] = tile(m.get("mSimpleMeshName") or m["{8c41a32e}"])
    if p.get("particleColorTexture"):
        result["lookup"] = tile(p["particleColorTexture"])
    if erode.get("erosionMapName"):
        result.update(erosion=tile(erode["erosionMapName"]), feather=erode.get("{34bee0ea}", .1),
                      featherOut=erode.get("{2244caa3}", .1), erosionWidth=erode.get("{7c7970d8}", 1.5),
                      mixer=erode.get("erosionMapChannelMixer", {}).get("constantValue", [0, 0, 0, 1]))
    if mult.get("textureMult"):
        result["mult"] = tile(mult["textureMult"])
    if "{a03664c8}" in p:
        links = p["{a03664c8}"]
        result["children"] = [x["effectKey"] for x in links["{663f55e6}"]]
        result["bones"] = links["{64fe08ec}"]
    # Preserve birth values and time keys separately. Animated values in the
    # BIN are absolute, so do not multiply them by the constant a second time.
    for name, source, default in (
        ("life", p.get("particleLifetime"), 1), ("rate", p.get("rate"), 1),
        ("bind", p.get("bindWeight"), 0), ("size", p.get("birthScale0"), [1]*3),
        ("scale", p.get("scale0"), [1]*3), ("angle", p.get("birthRotation0"), [0]*3),
        ("spin", p.get("birthRotationalVelocity0"), [0]*3),
        ("position", p.get("EmitterPosition"), [0]*3), ("offset", shape.get("emitOffset"), [0]*3),
        ("velocity", p.get("birthVelocity"), [0]*3), ("accel", p.get("worldAcceleration"), [0]*3),
        ("birth", p.get("birthColor"), [1]*4), ("color", p.get("Color"), [1]*4),
        ("fade", erode.get("erosionDriveCurve"), 0), ("tiling", strip.get("{8c784fc7}"), [0]*3),
        ("uv", p.get("birthUVOffset"), [0, 0]), ("scroll", p.get("{cfb707de}"), [0, 0]),
        ("multScroll", mult.get("birthUvScrollRateMult"), [0, 0]),
        ("multScale", mult.get("{cd124686}"), [1, 1]),
    ):
        keys = curve(source)
        if keys:
            result[name+"Keys"] = keys
        if isinstance(source, dict):
            result[name] = source.get("constantValue", keys[1][0] if keys else default)
        else:
            result[name] = default if source is None else source
    return result


def pack(archive):
    systems = archive.systems()
    paths = sorted(set(files(systems)))
    meshes = {tile(path): dict(path=path, **scb(archive.read(path)))
              for path in paths if path.endswith(".scb")}
    for path in paths:
        if path.endswith(".skn"):
            meshes[tile(path)] = dict(path=path, **staff(archive.read(path), archive.read(path[:-1]+"l")))
    tex, width, height, rgba = atlas(archive, [p for p in paths if p.endswith(".tex")])
    resources = {}
    for name, definition in systems.items():
        items = definition["complexEmitterDefinitionData"]
        profiles = {p["emitterName"]: emitter(p) for p in items}
        check(len(items) == len(profiles), f"duplicate emitter {name}")
        for p in profiles.values():
            for attr in ("tex", "mult", "lookup", "erosion"):
                check(attr not in p or p[attr] in tex, f"unbound texture {name}/{p['name']}")
            check("mesh" not in p or p["mesh"] in meshes, f"unbound mesh {name}/{p['name']}")
        resources[name] = profiles
    hero = archive.hero.lower()
    info = dict(version=1, hero=hero, systems=resources, meshes=meshes,
                textures=tex, width=width, height=height)
    # Only numeric display data, no executable archive content.
    encoded = json.dumps(info, separators=(",", ":"), allow_nan=False).encode()
    blob = gzip.compress(struct.pack("<I",len(encoded))+encoded+rgba, compresslevel=7, mtime=0)
    content = ("// Offline skin0 presentation data. Rebuild with client/tests/pack_spell_effects.py.\n"
               "globalThis.RiftSpellPacks??=Object.create(null);\n"
               "globalThis.RiftSpellPacks."+hero+"=\""+base64.b64encode(blob).decode("ascii")+"\";\n")
    print(hero, len(paths), "sources,", len(tex), "textures,", len(meshes), "meshes,",
          sum(map(len, resources.values())), "emitters,", width, height, "atlas,", len(content), "bytes")
    return content.encode("ascii")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--reference", type=Path, default=REFERENCE)
    parser.add_argument("--game", type=Path, default=GAME)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    load_names(args.reference)
    packs = {OUTPUT/(name.lower()+"-spells.js"): pack(Archive(args.game, name)) for name in SYSTEMS}
    for path, data in packs.items():
        if args.check:
            check(path.read_bytes() == data, f"stale pack {path.name}")
        else:
            path.write_bytes(data)
