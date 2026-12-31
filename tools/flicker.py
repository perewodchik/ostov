#!/usr/bin/env python3
"""Насколько мерцает картинка: разница соседних кадров на звере и доля точек, которые скачут заметно."""
import sys
from pathlib import Path
from PIL import Image
sys.stdout.reconfigure(encoding="utf8")
for d in sys.argv[1:]:
    for level in "210":
        f = [Image.open(p).convert("L").crop((480, 330, 1300, 800)).tobytes() for p in sorted(Path(d).glob(f"{level}_*.png"))][:4]
        if len(f) < 3: continue
        # вторая разность: плавное движение не в счёт. Только там, где есть рисунок
        jump = [abs(a - 2 * b + c) for i in range(len(f) - 2) for a, b, c, n in zip(f[i], f[i + 1], f[i + 2], f[i + 1][1:]) if abs(b - n) > 3]
        print(f"{Path(d).name} качество {level}: дрожь {sum(jump) / len(jump):5.2f}, скачут {100 * sum(j > 25 for j in jump) / len(jump):5.2f} %")
