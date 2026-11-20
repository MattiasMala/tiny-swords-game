"""Generates the 2D effect sprite sheets used by Kit.fx sockets (horizontal frame strips).

Pure numpy + zlib, so it runs with Blender's bundled Python:
    "C:/Program Files/Blender Foundation/Blender 5.3/5.3/python/bin/python.exe" assets/Models/FX/make_fx.py

Colours are the Tiny Swords flame / gold / smoke pixels sampled from the sprites
(campfire, shrine candle, Gold_Big); every sheet has the pack's 1 px navy outline.
Frame counts must match FX_KINDS in _lib/tsw.py.
"""
import math
import os
import struct
import zlib

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = (22, 28, 46)
FLAME = [(101, 50, 59), (246, 112, 62), (255, 220, 0), (253, 224, 134)]   # outer -> core
GOLD = [(255, 220, 0), (233, 240, 68), (255, 255, 255)]
SMOKE = [(124, 124, 134), (167, 171, 180), (184, 193, 195)]


def write_png(path, rgba):
    h, w = rgba.shape[:2]
    raw = b"".join(b"\x00" + rgba[y].tobytes() for y in range(h))

    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0))
    png += chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")
    with open(path, "wb") as fh:
        fh.write(png)


def outline(frame):
    """1 px navy border around the opaque pixels (4-neighbourhood)."""
    a = frame[:, :, 3] > 0
    grow = np.zeros_like(a)
    grow[1:, :] |= a[:-1, :]
    grow[:-1, :] |= a[1:, :]
    grow[:, 1:] |= a[:, :-1]
    grow[:, :-1] |= a[:, 1:]
    edge = grow & ~a
    frame[edge] = (*OUT, 255)
    return frame


def flame(w, h, frames, tongues, seed):
    rng = np.random.default_rng(seed)
    phases = rng.uniform(0, 2 * math.pi, tongues)
    offs = np.linspace(-0.28, 0.28, tongues) if tongues > 1 else np.zeros(1)
    hs = rng.uniform(0.75, 1.0, tongues)
    hs[tongues // 2] = 1.0
    yy, xx = np.mgrid[0:h, 0:w]
    v = (h - 1 - yy) / (h - 1)                 # 0 bottom .. 1 top
    u = (xx - (w - 1) / 2) / (w / 2)           # -1 .. 1
    sheet = []
    for k in range(frames):
        t = 2 * math.pi * k / frames
        heat = np.zeros((h, w))
        for i in range(tongues):
            top = hs[i] * (0.86 + 0.12 * math.sin(t * 2 + phases[i]))
            sway = 0.10 * np.sin(t + phases[i] + v * 3.2) * v
            width = 0.30 * np.clip(1 - v / top, 0, 1) ** 0.75 * (1 + 0.6 * (1 - v))
            d = 1 - np.abs(u - offs[i] * (1 - 0.6 * v) - sway) / np.maximum(width, 1e-3)
            heat = np.maximum(heat, d * (1.15 - 0.55 * v / top))
        heat += 0.12 * np.sin(6 * v * math.pi - 2 * t + u * 4) * (heat > 0.05)   # rising flicker
        f = np.zeros((h, w, 4), np.uint8)
        for level, col in zip((0.05, 0.38, 0.62, 0.86), FLAME):
            f[heat > level] = (*col, 255)
        sheet.append(outline(f))
    return np.concatenate(sheet, axis=1)


def sparkle(s, frames):
    sizes = [3, 5, 3, 1, 0, 1][:frames]          # frame 0 visible: it is the preview frame
    c = s // 2
    sheet = []
    for r in sizes:
        f = np.zeros((s, s, 4), np.uint8)
        if r:
            for d in range(-r, r + 1):
                col = GOLD[2] if abs(d) <= r // 3 else GOLD[1] if abs(d) <= 2 * r // 3 else GOLD[0]
                f[c + d, c] = (*col, 255)
                f[c, c + d] = (*col, 255)
            if r >= 3:
                for dx, dy in ((1, 1), (-1, 1), (1, -1), (-1, -1)):
                    f[c + dy, c + dx] = (*GOLD[1], 255)
            f = outline(f)
        sheet.append(f)
    return np.concatenate(sheet, axis=1)


def smoke(w, h, frames, puffs=3):
    yy, xx = np.mgrid[0:h, 0:w]
    sheet = []
    for k in range(frames):
        f = np.zeros((h, w, 4), np.uint8)
        for p in range(puffs):
            age = ((k / frames) + p / puffs) % 1.0          # 0 just emitted .. 1 gone
            cy = (h - 5) - age * (h - 10)
            cx = w / 2 + math.sin(age * 5 + p) * 2.5
            r = 2.2 + age * 4.5
            inside = (xx - cx) ** 2 + (yy - cy) ** 2 <= r * r
            if age > 0.9:
                continue                                          # puff has dissolved
            col = SMOKE[min(2, int(age * 3))]
            f[inside & (f[:, :, 3] == 0)] = (*col, 255)
        sheet.append(outline(f))
    return np.concatenate(sheet, axis=1)


def main():
    write_png(os.path.join(HERE, "fire.png"), flame(32, 40, 8, tongues=3, seed=4))
    write_png(os.path.join(HERE, "candle.png"), flame(12, 18, 6, tongues=1, seed=9))
    write_png(os.path.join(HERE, "sparkle.png"), sparkle(15, 6))
    write_png(os.path.join(HERE, "smoke.png"), smoke(20, 36, 8))
    print("FX sheets written to", HERE)


if __name__ == "__main__":
    main()
