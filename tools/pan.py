#!/usr/bin/env python3
"""Склеивает полоски от `tools/robot.sh pan=папка` в круговой размытый задник: tools/pan.py папка куда.png"""
import sys, glob
import numpy as np
from PIL import Image

files = sorted(glob.glob(sys.argv[1] + "/[0-9][0-9].png"))
strips = [np.asarray(Image.open(f).convert("RGB"), float) / 255 for f in files]
h, w, _ = strips[0].shape
n = len(strips)
half = np.tan(np.radians(40)) * w / h
W, H = 1024, 256
out = np.zeros((h, W, 3))
for x in range(W):
    a = x / W * n
    i = int(round(a))
    off = np.tan((a - i) * 2 * np.pi / n) / half  # -1..1 внутри полоски
    px = np.clip((off * 0.5 + 0.5) * w - 0.5, 0, w - 1.001)
    k = int(px)
    s = strips[i % n]
    out[:, x] = s[:, k] * (1 - (px - k)) + s[:, k + 1] * (px - k)
out = out[:: h // H][:H] ** 2.2


def soft(img, r, axis, wrap):
    k = np.exp(-0.5 * (np.arange(-3 * r, 3 * r + 1) / r) ** 2)
    k /= k.sum()
    pad = [(0, 0)] * 3
    pad[axis] = (3 * r, 3 * r)
    p = np.pad(img, pad, mode="wrap" if wrap else "edge")
    return np.apply_along_axis(lambda v: np.convolve(v, k, "valid"), axis, p)


R = int(sys.argv[3]) if len(sys.argv) > 3 else 9
out = soft(soft(out, R, 1, True), R * H // 256, 0, False) ** (1 / 2.2)
Image.fromarray((np.clip(out, 0, 1) * 255 + np.random.default_rng(1).random(out.shape) * 0.99).astype("uint8")).save(sys.argv[2])
