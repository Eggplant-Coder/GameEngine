"""Extract one complete, verified gold-acquisition sound from the local Common WAD.
Keep the WEM byte for byte. Decode at its original rate with one constant PCM
headroom factor. No cutting, layering, envelopes, filtering or pitch changes.
"""
import argparse
import io
import json
from pathlib import Path
import struct
import subprocess
from tempfile import TemporaryDirectory
import wave

import numpy as np

from build_rift_world import MapArchive, bank, sources, save
from pack_spell_effects import CLIENT, GAME, check, sha

BANK = 'MISC_Gameplay_SFX'
EVENT = 'Play_sfx_GoldAquisition_P_cast'
ROOT = CLIENT / 'assets/audio/last-hit'
RATE = 44100
MEDIA = 661711436
SOURCE_SHA = 'a7f8f3c2cc019fb0f1939368c904098f5efc5da17f438e6708c1898b90d53ac4'
# One level trim for both the standalone WAV and every Client playback.
# Relative to the first full-length export (.45), this is -6.02 dB.
PCM_GAIN = .225


def decode(raw, tool, folder, *, mono=True):
    src, dest = folder/'coin.wem', folder/'coin.wav'
    src.write_bytes(raw)
    subprocess.run([str(tool), '-i', '-W', '4', '-o', str(dest), str(src)],
                   stdout=subprocess.DEVNULL, check=True,
                   creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0))
    wav = dest.read_bytes()
    check(wav[:4] == b'RIFF' and wav[8:12] == b'WAVE', 'bad WAVE header')
    fmt, channels, rate = struct.unpack_from('<HHI', wav, 20)
    check(fmt in (3, 65534) and rate == RATE and channels in (1, 2), 'expected 44.1 kHz float PCM')
    offset = wav.index(b'data', 36)
    n = struct.unpack_from('<I', wav, offset + 4)[0]
    data = np.frombuffer(wav, '<f4', n // 4, offset + 8).reshape(-1, channels)
    if mono:data = data.mean(1)
    check(np.isfinite(data).all(), 'invalid decoded samples')
    return data.astype(float)


def cues(archive, tool):
    check(tool.is_file(), 'provide --vgmstream path to vgmstream-cli')
    table, media = bank(archive, BANK)
    check(MEDIA in sources(table, media, EVENT), 'missing verified gold event')
    raw = media[MEDIA]
    check(sha(raw) == SOURCE_SHA, 'the verified WEM changed; compare new audio before replacing it')
    with TemporaryDirectory(prefix='client-coin-') as temp:
        samples = decode(raw, tool, Path(temp), mono=False)
    check(samples.shape == (74380, 2), 'unexpected length or channel count')
    # The floating point decode peaks above full scale. Preserve both
    # channels and every original sample without hitting the PCM limiter.
    scaled = samples * PCM_GAIN
    check(np.max(np.abs(scaled)) < 1., 'PCM clipping')
    pcm = np.rint(scaled * 32767).astype('<i2')
    out = io.BytesIO()
    with wave.open(out, 'wb') as wav:
        wav.setnchannels(samples.shape[1])
        wav.setsampwidth(2)
        wav.setframerate(RATE)
        wav.writeframes(pcm.tobytes())
    decoded = out.getvalue()
    info = dict(bank=BANK, event=EVENT, media=MEDIA, source=f'{MEDIA}.wem',
                source_sha256=SOURCE_SHA, sample_rate=RATE, frames=len(samples),
                channels=samples.shape[1], pcm_gain=PCM_GAIN, wav_sha256=sha(decoded))
    yield ROOT/f'{MEDIA}.wem', raw
    yield ROOT/'gold.wav', decoded
    yield ROOT/'sources.json', (json.dumps(info, indent=2)+'\n').encode()


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--maps', type=Path, default=GAME.parent/'Maps/Shipping')
    parser.add_argument('--vgmstream', type=Path, required=True)
    parser.add_argument('--check', action='store_true')
    args = parser.parse_args()
    save(cues(MapArchive(args.maps,'Common'), args.vgmstream.resolve()), args.check)
    print('Verified shared gold cue' if args.check else 'Wrote shared gold cue')
