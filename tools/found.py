#!/usr/bin/env python3
"""Режет найденные записи на звуки игры: голоса в game/sounds/voice, шаги, удары и погоду в game/sounds.

python tools/found.py папка      качает записи в папку (чего там нет) и собирает из них всё
Нужны ffmpeg, numpy, scipy. Откуда что взято и на каких правах: docs/09-sound.md, раздел «Откуда записи».
Кусок записывается так: имя@начало-конец*высота, секунды; высота 0.8 значит ниже и длиннее.
"""
import functools, os, subprocess, sys
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor

os.environ.setdefault("OPENBLAS_NUM_THREADS", "1")  # работников и так десять
import numpy as np
import scipy.signal as S

R = 44100
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "game", "sounds")
NPS = "https://www.nps.gov/nps-audiovideo/legacy/mp3/"
# короткое имя -> запись службы национальных парков США
PARK = dict(
    bison1="imr/avElement/yell-YELLMM8K2005914Bison", bison2="imr/avElement/yell-YELLMM8K2005918Bison", bison3="imr/avElement/YELL-BisonRut-JenniferJerrett",
    coyote="imr/avElement/yell-Coyotes", wolves="imr/avElement/yell-YELLWolves20160111T20ms2", wolf="nri/avElement/nri-WolfDENA", fox="imr/avElement/yell-YELLMJ23200837redfox",
    squirrel="imr/avElement/yell-YELLUintagroundsquirrel20160601T01", chatter="imr/avElement/yell-YELLSGYredsquirrel2004320", crane="imr/avElement/yell-YELLFLBCSACR20075171",
    ptarmigan="nri/avElement/nri-PtarmaginDENA", loon="imr/avElement/yell-YELLCOLO20160913T18ms", chorus="imr/avElement/yell-ChorusFrogs", bugle="imr/avElement/yell-ElkBugle1",
    elk="imr/avElement/yell-YELLElkBullandCows20151018T012", calf="imr/avElement/yell-YELLMJ23ElkCalf20051116", bear="nri/avElement/nri-BearwithCubsDENA",
    gator="nri/avElement/nri-AlligatorEVER1", anhinga="nri/avElement/nri-AnhingaEVER", pigfrog="nri/avElement/nri-PigFrogEvergladesNP", gull="https://www.nps.gov/nps-audiovideo/audiovideo/588a7add-3839-4eb9-86f1-66cfd867224a", raven="imr/avElement/yell-RavenBlackSandBasin")

# Голоса. Порядок криков: бормочет, рад, рёв, толкнулся, сел, больно, зовёт, огрызнулся, испугался, грозит.
# Травоядные не рычат: вместо рыка они мычат, трубят, а грозят фырканьем.
CRIES = ["murmur", "glad", "roar", "effort", "oof", "pain", "call", "snarl", "fear", "growl"]
LOUD = [-25, -20, -14, -21, -19, -17, -17, -18, -17, -20]
VOICES = {
    # зубр
    "bison": ["bison2@20.5-21.75 bison2@23.0-24.95 bison3@33.1-34.35", "bison1@9.25-9.98 bison2@9.6-10.85", "bison1@1.6-2.95 bison1@4.82-6.45", "bison1@0.0-0.45 bison3@11.6-11.95",
        "bison3@2.7-3.42 bison3@7.65-8.26", "bison1@4.82-6.45*1.3 bison2@5.95-7.4*1.3", "bison2@26.1-28.15 bison2@5.95-7.4", "b0287@0-0.6*0.75 b1543@0-0.7*0.75", "bison2@9.6-10.85*1.3 bison1@1.6-2.95*1.35", "bison3@43.8-45.9*0.9 bison3@78.5-80.5*0.9"],
    "cow": ["b2386@0.45-2.4 b0546@12.4-14", "b2385@1.0-3.2*1.1 b2386@0.45-2.4*1.15", "b2383@0.55-2.65*0.85 b2382@0.6-2.4*0.82", "b0286@0.15-0.6*0.8 b0285@0.05-0.55*0.8", "b0287@0-0.6*0.7 b1543@0-0.7*0.7",
        "b2382@0.6-2.4*1.2 b2384@0.5-2.45*1.22", "b2382@0.6-2.4 b2383@0.55-2.65 b2384@0.5-2.45", "b0287@0-0.6*0.75 b1543@0-0.7*0.75", "b2384@0.5-2.45*1.3 b2383@0.55-2.65*1.3", "b2386@0.45-2.4*0.8 b0546@12.4-14*0.78"],
    # олень: телёнок зовёт, самка гудит, на рёв трубит самец
    "deer": ["calf@0.15-2.1*0.62 elk@159.1-160.0*0.7 calf@6.7-8.9*0.58", "calf@3.4-5.65*0.9 elk@159.1-160.0", "bugle@2.8-5.95*0.8 elk@156.4-158.9*0.85 b3617@4.4-6.3*0.7", "b0285@0.05-0.55 b0286@0.15-0.6", "b1543@0-0.7 b0287@0-0.6",
        "calf@0.15-2.1*1.2 calf@6.7-8.9*1.2", "calf@0.15-2.1*0.85 calf@3.4-5.65*0.8 calf@6.7-8.9*0.85", "b0287@0-0.6*0.95 b1543@0-0.7*0.9", "elk@33.8-34.2*1.1 elk@35.05-35.5*1.1 calf@0.15-1.1*1.4", "b1543@0-0.7*0.75 b0287@0-0.6*0.72"],
    "sheep": ["b2346@0.05-0.8*0.9 b2345@0.05-0.9*0.9", "b2350@0.05-0.8 b2351@0.05-0.6", "b2347@0.05-0.9*0.8 b2345@0.05-0.9*0.75", "b0285@0.05-0.55*1.15 b0286@0.15-0.6*1.15", "b2351@0.05-0.6*0.8 b2348@0.05-0.5*0.8",
        "b2344@0.05-0.85*1.1 b2349@0.05-0.9*1.15", "b2343@0.05-0.8 b2348@0.05-0.9 b2349@0.05-0.9", "b0286@0.15-0.6*1.1 b0287@0-0.6*1.1", "b2349@0.05-0.9*1.3 b2344@0.05-0.85*1.25", "b1543@0-0.7 b0287@0-0.6*0.95"],
    "goat": ["b0880@0.25-1.0*0.9 b0880@3.1-3.95*0.9", "b1379@0.05-0.8 b1378@0.05-0.7", "b1380@0-1.2*0.9 b1381@0-1.45*0.9", "b0285@0.05-0.55*1.2 b0286@0.15-0.6*1.2", "b0880@8.05-8.75*0.85 b0880@4.9-5.65*0.85",
        "b1377@10.7-11.75*1.15 b1377@1.3-2.25*1.2", "b0279@0-1.0 b0280@0.05-0.9 b1377@7.4-8.6", "b0285@0.05-0.55*1.1 b0287@0-0.6*1.15", "b1378@0.05-0.7*1.25 b1379@0.05-0.8*1.25", "b1381@0-1.45*0.75 b1380@0-1.2*0.75"],
    "horse": ["b1212@0.05-1.4 b1218@0.1-1.6", "b1213@0.2-1.75*1.05 b1214@0-1.3*1.05", "b0859@0.15-1.95*0.9 b0863@0.1-1.65*0.88", "b0286@0.15-0.6 b0285@0.05-0.55", "b1543@0-0.7 b0287@0-0.6",
        "b1542@0.05-1.4 b0859@6.4-8.4", "b0284@0-1.5 b1541@0.1-1.05 b0460@0.3-1.75", "b0287@0-0.6 b1543@0-0.7*1.1", "b1541@0.1-1.05*1.2 b0863@0.1-1.65*1.15", "b1217@0.1-1.55*0.78 b1215@0.1-1.65*0.75"],
    # журавль
    "crane": ["crane@13.2-14.05*0.8 crane@14.05-14.6*0.75", "crane@6.0-7.2 crane@4.6-5.75", "crane@9.0-11.35*0.82 crane@11.4-12.95*0.8", "ptarmigan@6.18-6.45 ptarmigan@5.84-6.08", "ptarmigan@5.05-5.45*0.8 ptarmigan@5.84-6.08*0.75",
        "crane@10.35-11.35*1.2 crane@11.4-12.2*1.25", "crane@9.0-10.3 crane@11.4-12.95 crane@7.5-8.75", "raven@3.85-4.2*0.8 raven@4.9-5.25*0.8", "crane@10.35-10.95*1.35 crane@11.4-11.95*1.4", "ptarmigan@2.45-3.5*0.55 ptarmigan@3.6-4.6*0.55"],
    # куропатка: кудахчет россыпью
    "fowl": ["ptarmigan@5.05-5.75*0.85 ptarmigan@5.84-6.45*0.85", "ptarmigan@1.98-2.38 ptarmigan@6.18-6.95", "ptarmigan@2.45-4.9*0.75 b0276@0.3-2.0*0.8", "ptarmigan@5.84-6.08 ptarmigan@6.18-6.45", "ptarmigan@5.84-6.08*0.75 ptarmigan@6.18-6.45*0.75",
        "b0276@0.3-0.75*1.25 b0276@0.8-1.25*1.3", "ptarmigan@2.45-4.0 ptarmigan@3.4-4.95 b0276@0.3-2.9", "raven@3.85-4.2 raven@4.9-5.25", "ptarmigan@1.98-2.38*1.35 ptarmigan@2.45-3.2*1.4", "ptarmigan@3.4-4.4*0.6 ptarmigan@2.45-3.3*0.6"],
    # суслик: свистит и стрекочет
    "squirrel": ["chatter@1.45-1.85*0.8 cute_08@0-0.45*1.3", "cute_02@0-0.4*1.5 cute_06@0-0.4*1.6 cute_10@0-0.45*1.6", "chatter@2.2-3.4*0.7 squirrel@3.12-4.5*0.6", "cute_07@0-0.25*1.5 cute_07@0-0.25*1.7", "cute_01@0-0.35*1.2 cute_03@0.1-0.5*1.3",
        "squirrel@12.9-13.5*0.75 cute_05@0-0.55*1.7", "squirrel@3.12-3.8*0.7 squirrel@12.9-13.8*0.66 chatter@7.9-8.6*0.85", "chatter@2.2-2.7 chatter@8.2-8.65", "squirrel@3.12-3.6*0.85 squirrel@12.9-13.4*0.85", "chatter@3-4*0.6 chatter@8.4-9.3*0.55"],
    # мелкий хищник: лиса и койот
    "fox": ["cute_08@0-0.45*0.9 cute_03@0.1-0.5*0.8", "cute_09@0-0.65 coyote@69.1-69.7*1.1", "fox@0.6-1.45 b1061@12.2-13.0*1.1", "b1060@6.05-6.35 b1060@4.55-4.85", "grunt_05@0.1-0.55 cute_03@0.1-0.5*0.7",
        "coyote@27.5-28.2*1.15 hurt_01@0-0.45", "fox@0.6-1.45*0.95 fox@7.55-8.25 fox@4.2-4.7", "b1061@12.2-13.0 b1061@31.4-32.2", "coyote@16.55-17.15*1.25 coyote@27.5-28.2*1.35", "growl2@0.3-1.75*1.6 growl1@1.9-2.8*1.7"],
    "dog": ["growl2@0.3-1.2*1.25 grunt_03@0.08-0.55", "b1545@12.75-13.05*1.1 b1544@0.4-0.66*1.1", "b2353@1.15-1.9*0.85 b2354@0.05-1.1*0.85", "b2352@2.7-2.95 b2352@3.8-4.05", "grunt_03@0.08-0.55*0.9 grunt_05@0.1-0.55*0.8",
        "b1544@6.9-7.15*1.35 coyote@27.5-28.2*0.9", "wolf@0.2-3.4 wolf@1.0-4.5*1.1", "b1061@4.2-4.95*0.8 b1061@31.4-32.2*0.78", "coyote@16.55-17.15 coyote@27.5-28.2*1.05", "growl2@0.3-1.75 growl1@1.9-2.8"],
    # крупный хищник
    "beast": ["growl@0.15-1.0 grunt_03@0.08-0.55*0.7", "bear@0.4-1.6*0.6 bear@5.3-6.0*0.6", "monster_06@0-0.75*0.75+monster_07@0.2-1.0*0.8 roar_02@0-0.8*0.75+monster_03@0-0.5*0.6 voice@0.05-1.35*0.9+bear@3.05-3.95*0.5", "grunt_03@0.08-0.55*0.75 grunt_04@0-0.5*0.7", "grunt_01@0-0.75*0.8 grunt_03@0.08-0.55*0.62",
        "bear@4.3-5.0*0.75 bear@3.05-3.95*0.8", "bear@3.05-3.95*0.5 bear@0.4-1.6*0.5", "roar_03@0-0.42*0.8 monster_03@0-0.5*0.8", "bear@4.3-5.0*0.9 bear@1.7-2.15*0.9", "growl1@0.3-2.0 growl2@0.3-1.8*0.85 gator@15.0-17.3"],
    "frog": ["b0819@2.3-2.6*0.9 b0819@6.05-6.35*0.9", "b0819@2.65-3.45 b0819@5.65-6.35", "b0819@8.1-9.75*0.65 b0819@6.8-8.0*0.65", "pigfrog@0.5-0.9*1.2 pigfrog@0.8-1.25*1.2", "pigfrog@0.5-0.9*0.9 pigfrog@0.8-1.25*0.9",
        "b0819@2.65-3.0*1.35 b0819@3.1-3.45*1.35", "b0819@6.8-8.0 b0819@8.1-9.0", "pigfrog@0.5-1.25 pigfrog@0.5-1.25*1.1", "b0819@5.65-5.95*1.45 b0819@2.3-2.6*1.5", "pigfrog@0.5-1.25*0.7 gator@22.4-24.3*1.2"],
    # тюлень: лает и каркает низко, на мокром
    "seal": ["pigfrog@0.5-1.25*0.9 anhinga@5.0-5.65*0.5", "b2352@1.48-1.75*0.75 b2352@0.25-0.5*0.75", "anhinga@0.3-2.15*0.55 anhinga@4.0-5.65*0.52", "pigfrog@0.5-0.9 pigfrog@0.8-1.25", "pigfrog@0.5-0.9*0.75 pigfrog@0.8-1.25*0.75",
        "anhinga@7.45-8.2*0.85 anhinga@0.3-0.85*0.9", "anhinga@7.45-9.0*0.62 anhinga@4.0-5.2*0.62 b2353@4.25-4.55*0.7", "anhinga@0.3-0.85*0.6 anhinga@4.0-4.4*0.6", "anhinga@4.0-4.4 anhinga@7.45-7.95*0.95", "gator@22.4-24.4 pigfrog@0.5-1.25*0.6"],
    # с хоботом: трубит, как осёл и олень сразу, только ниже
    "trunk": ["bison3@33.1-34.35 b2386@0.45-2.4*0.75", "b1550@1.75-2.35*0.8 b1549@3.45-3.95*0.8", "elk@129.4-132.2*0.62 elk@78.7-81.0*0.6", "b0287@0-0.6*0.65 b0285@0.05-0.55*0.65", "b1543@0-0.7*0.6 bison3@2.7-3.42*0.9",
        "elk@156.4-158.9*0.85 b1549@1.5-3.05", "b1549@1.5-3.05*0.72 b1551@1.7-3.0*0.7", "b0287@0-0.6*0.6 b1543@0-0.7*0.6", "b1549@1.5-3.05*1.05 elk@159.1-160.5*0.9", "gator@22.4-24.4*0.8 bison3@43.8-45.9*0.75"],
}

# Остальное: имя -> (громкость, куски)
ONCE = {
    "far": (-22, ["gull@2.1-4.1", "b1667@0.2-2.1", "b3503@0.65-2.55", "anhinga@0.3-2.15*0.8", "raven@3.8-5.3", "b1670@0.15-1.4", "b3087@0.1-2.9", "loon@75.5-78.5"]),
    "dark": (-23, ["b1763@0.15-6.5", "b1764@0.1-6.5", "b3459@0.2-1.2", "b1400@0.0-2.5", "b1665@1.5-2.0", "wolves@21.3-29.1"]),
    "step_grass": (-21, ["b1254@STEPS8"]), "step_sand": (-20, ["fsand"]), "step_stone": (-22, ["fstone"]),
    "step_wet": (-20, ["b0495@STEPS8"]), "step_water": (-21, ["b0690@STEPS8"]),
    "hit_body": (-17, ["b2460@0.08-0.5+kick", "b2461@0.08-0.5+kick", "b2463@0.08-0.5+kick", "b2468@0.08-0.45+kick", "b2465@0.08-0.45+kick"]),
    "splash": (-18, ["b1519@BIG", "b1521@BIG", "b1520@BIG", "b1530@BIG"]),
    "swing": (-20, ["b1797@0.12-0.45*1.3", "b1802@0.03-0.35*1.2", "b1798@0.1-0.45*1.2"]), "swing_big": (-18, ["b1795@0.15-0.6", "b1800@0.15-0.6", "b1801@0.15-0.65"]),
    "wing_feather": (-20, ["b2891@FLAP4", "b2893@FLAP4"]),
    "eat": (-25, ["b0990@3.1-4.5", "b0990@6.5-7.9", "b0990@12.7-14.1"]), "munch": (-24, ["b0720@GNAW4"]),
    "thunder": (-18, ["b3113@0-6", "b3114@0-11", "b3115@0-14", "b3179@0-12"]),
    "drip": (-25, ["b1384@DROPS6"]),
    "twig": (-22, ["b1300@0-1.5", "b1299@BIG"]),
}
# Кольца: запись, с какой секунды, сколько длится, громкость, срез низа
RINGS = {
    "surf": [("b0266", 3, 46, -18, 50)], "lap": [("b1447", 10, 30, -23, 60)], "wind": [("b0908", 18, 40, -23, 70)], "rain": [("b1290", 3, 40, -22, 60)],
    "insects": [("b1781", 3, 34, -30, 1500), ("b1020", 1, 34, -33, 1500)], "night": [("b3187", 1, 23, -31, 900), ("chorus", 1, 23, -35, 300)],
}


def fetch(src, name):
    """Достаёт запись: из папки или с сайта."""
    for ext in (".mp3", ".ogg"):
        p = os.path.join(src, name + ext)
        if os.path.exists(p) and os.path.getsize(p):
            return p
    p = os.path.join(src, name + ".mp3")
    url = (PARK[name] if PARK[name].startswith("http") else NPS + PARK[name]) + ".mp3" if name in PARK else f"https://bigsoundbank.com/UPLOAD/mp3/{name[1:]}.mp3"
    subprocess.run(["curl", "-sfL", "-m", "120", "-A", "Mozilla/5.0", url, "-o", p], check=True)
    return p


@functools.lru_cache(4)
def load(src, name, ch=1, hp=45):
    b = subprocess.run(["ffmpeg", "-v", "error", "-i", fetch(src, name), "-af", f"highpass=f={hp}", "-ac", str(ch), "-ar", str(R), "-f", "f32le", "-"], capture_output=True, check=True).stdout
    return np.frombuffer(b, np.float32).reshape(-1, ch).copy() if ch > 1 else np.frombuffer(b, np.float32).copy()


def clean(x, part):
    """Убирает ровный фон: что он такое, узнаёт по самым тихим местам той же записи."""
    from_ = max(part[0] - 12, 0)  # весь час записи чистить незачем
    x = x[int(from_ * R):int((part[1] + 12) * R)]
    part = (part[0] - from_, part[1] - from_)
    f, t, Z = S.stft(x, R, nperseg=1024, noverlap=768)
    quiet = np.percentile(abs(Z), 12, axis=1, keepdims=True) * 1.6
    a, b = part
    Y = Z[:, int(a * R / 256):int(b * R / 256) + 5]
    k = np.clip((abs(Y) - quiet) / (abs(Y) + 1e-9), 0, 1) ** 1.3
    k = S.convolve2d(np.pad(k, ((1, 1), (2, 2)), "edge"), np.ones((3, 5)) / 15, "valid")
    return S.istft(Y * np.maximum(k, 0.03), R, nperseg=1024, noverlap=768)[1][:int((b - a) * R)]


def level(x):
    """Громкость громкой половины, дБ. Низ ухо слышит хуже, его не считаем."""
    y = S.sosfilt(S.butter(2, 150, "high", fs=R, output="sos"), x)
    h = 882
    e = (y[:len(y) // h * h].reshape(-1, h) ** 2).mean(1)
    return 10 * np.log10(np.sort(e)[len(e) // 2:].mean() + 1e-12)


def finish(x, loud):
    x = x - x.mean()
    e = np.abs(x)
    on = np.flatnonzero(np.convolve(e, np.ones(220) / 220, "same") > e.max() * 0.02)
    x = x[max(on[0] - 200, 0):on[-1] + 1200].copy()
    n, m = min(260, len(x) // 8), min(int(0.06 * R), len(x) // 3)
    x[:n] *= np.linspace(0, 1, n) ** 2
    x[-m:] *= np.linspace(1, 0, m) ** 2
    x *= 10 ** ((loud - level(x)) / 20)
    top = np.abs(x).max()
    return np.tanh(x / 0.9) * 0.9 if top > 0.85 else x


def piece(src, spec):
    """Один кусок, а через «+» два вместе."""
    parts = []
    for one in spec.split("+"):
        if one == "kick":  # глухой низ под хлопок: тело тяжёлое
            t = np.arange(int(0.16 * R)) / R
            parts.append(np.sin(2 * np.pi * (70 * t + 2.2 * (1 - np.exp(-t * 30)))) * np.exp(-t * 26) * 0.5)
            parts[-1] = np.concatenate([np.zeros(int(0.05 * R)), parts[-1]])
            continue
        name, _, rest = one.partition("@")
        span, _, tone = rest.partition("*")
        a, b = map(float, span.split("-"))
        x = load(src, name)
        y = clean(x, (a, min(b, len(x) / R)))
        if tone:
            y = np.interp(np.arange(0, len(y) - 1, float(tone)), np.arange(len(y)), S.sosfilt(S.butter(6, min(20000, 20000 / float(tone)), fs=R, output="sos"), y))
        parts.append(y / (np.abs(y).max() + 1e-9))
    z = np.zeros(max(map(len, parts)))
    for p in parts:
        z[:len(p)] += p
    return z


def hits(x, many, least, span, before=0.03):
    """Самые чёткие отдельные удары в записи: шаги, хлопки, капли."""
    h = 441
    e = np.sqrt((x[:len(x) // h * h].reshape(-1, h) ** 2).mean(1))
    e = np.convolve(e, np.ones(3) / 3, "same")
    peaks, _ = S.find_peaks(e, distance=int(least * 100))
    peaks = [p for p in peaks if before * 100 < p < len(e) - span * 100]
    usual = np.percentile(e[peaks], 75)
    peaks.sort(key=lambda p: abs(np.log(e[p] / usual)))  # не самые громкие, а обычные
    out = []
    for p in sorted(peaks[:many]):
        q = p
        while q > 0 and q > p - 15 and e[q - 1] < e[q]:
            q -= 1
        out.append(x[max(int(q * h - before * R), 0):int(q * h + span * R)])
    return out


def write(x, path, rate=R, ch=1):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    codec = ["-c:a", "libvorbis", "-q:a", "5"] if path.endswith(".ogg") else ["-c:a", "pcm_s16le"]
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(R), "-ac", str(ch), "-i", "-", "-ar", str(rate), *codec, "-bitexact", "-map_metadata", "-1", path], input=x.astype(np.float32).tobytes(), check=True)


def voice(job):
    src, who, cry, i, spec = job
    write(finish(piece(src, spec), LOUD[cry]), f"{OUT}/voice/{who}_{CRIES[cry]}_{i}.ogg")


def once(job):
    src, name = job
    loud, specs = ONCE[name]
    got = []
    for s in specs:
        what, _, how = s.partition("@")
        if what in ("fsand", "fstone"):
            kind = "Sand" if what == "fsand" else "Stone"
            got += [load(src, f"Fantozzi-{kind}{side}{i}") for side in "LR" for i in (1, 2, 3)]
        elif how.startswith("STEPS"):
            x = load(src, what)
            got += hits(clean(x, (0, len(x) / R)), int(how[5:]), 0.3, 0.33)
        elif how.startswith("FLAP"):
            got += hits(load(src, what), int(how[4:]) // 2, 0.14, 0.2)
        elif how.startswith("DROPS"):
            x = load(src, what)
            got += hits(clean(x, (0, len(x) / R)), int(how[5:]), 0.25, 0.2, 0.01)
        elif how.startswith("GNAW"):
            x = load(src, what)
            got += hits(x, int(how[4:]), 1.2, 0.9)
        elif how == "BIG":
            x = load(src, what)
            p = np.argmax(np.abs(x)) / R
            got.append(x[int(max(p - 0.12, 0) * R):int((p + 1.5) * R)])
        else:
            got.append(piece(src, s))
    for i, x in enumerate(got[:8]):
        write(finish(x, loud), f"{OUT}/{name}_{i}.wav")


def ring(job):
    src, name = job
    z = None
    for what, a, long, loud, hp in RINGS[name]:
        x = load(src, what, 2, hp)
        over = 3 * R  # конец перетекает в начало
        x = x[int(a * R):int(a * R) + long * R + over]
        if len(x) < long * R + over:
            over = R
            x = x[:long * R + over] if len(x) > long * R + over else x
        n = len(x) - over
        k = np.linspace(0, np.pi / 2, over)[:, None]
        y = x[:n].copy()
        y[:over] = x[:over] * np.sin(k) + x[n:n + over] * np.cos(k)
        y *= 10 ** ((loud - level(y.mean(1))) / 20)
        z = y if z is None else z + np.resize(y, z.shape)
    write(np.tanh(z), f"{OUT}/{name}.ogg", ch=2)


def main():
    src = os.path.abspath(sys.argv[1])
    os.makedirs(src, exist_ok=True)
    names = {p.partition("@")[0] for v in VOICES.values() for c in v for s in c.split() for p in s.split("+")} | {p.partition("@")[0] for _, l in ONCE.values() for s in l for p in s.split("+")} | {r[0] for l in RINGS.values() for r in l}
    web = [n for n in names if n in PARK or (n[0] == "b" and n[1:].isdigit())]
    with ThreadPoolExecutor(8) as pool:
        list(pool.map(lambda n: fetch(src, n), web))
    jobs = [(src, w, c, i, s) for w, v in VOICES.items() for c, l in enumerate(v) for i, s in enumerate(l.split())]
    with ProcessPoolExecutor(min(os.cpu_count(), 10)) as pool:
        all_ = [pool.submit(voice, j) for j in jobs] + [pool.submit(once, (src, n)) for n in ONCE] + [pool.submit(ring, (src, n)) for n in RINGS]
        bad = [e for e in (a.exception() for a in all_) if e]
    print(f"готово: {len(all_) - len(bad)}, не вышло: {len(bad)}")
    for e in bad[:12]:
        print(" ", repr(e)[:300])


if __name__ == "__main__":
    main()
