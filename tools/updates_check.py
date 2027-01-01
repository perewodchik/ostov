#!/usr/bin/env python3
"""Проверяет обновление целиком на готовой сборке: настоящая игра, настоящая запускалка, раздача на своём компьютере.

  python tools/release.py --version 0.1.1 --source http://127.0.0.1:47999/releases --out build/try
  python tools/updates_check.py build/try

Каждый случай идёт в своей папке. Чужие процессы не трогает: закрывает только те, что открыл сам.
"""
import gzip, hashlib, http.server, json, os, shutil, subprocess, sys, threading, time, traceback
from pathlib import Path

sys.stdout.reconfigure(encoding="utf8")
BASE = Path(sys.argv[1]).resolve()
WORK = BASE / "check"
# свои сохранения игрока проверка не видит и не трогает
os.environ["APPDATA"] = str(WORK / "appdata")
SITES = {}   # метка -> {имя: байты}
CASES = {}   # случай -> {"latest": метка, "mode": порча, "log": что скачали}
ok = True
# игры открываются не все разом: на слабой машине GitHub шесть сразу грузятся дольше минуты
DOORS = threading.Semaphore(3)


def expect(what, words):
    global ok
    ok &= bool(what)
    print("верно  " if what else "НЕВЕРНО", words, flush=True)
    if not what and os.environ.get("GITHUB_ACTIONS"):
        print(f"::error::{words}", flush=True)  # видно на странице сборки без входа


class Serve(http.server.BaseHTTPRequestHandler):
    """/<случай>/releases/latest/download/X отсылает к метке, как GitHub."""
    def log_message(self, *_): pass

    def do_GET(self):
        p = self.path.split("/")
        case, name = CASES.get(p[1]), p[-1]
        if case is None:  # подменённая version.json случая не знает
            return self.send_error(404)
        if p[3] == "latest":
            self.send_response(302)
            self.send_header("Location", f"/{p[1]}/releases/download/{case['latest']}/{name}")
            self.send_header("Content-Length", "0")
            return self.end_headers()
        body = SITES[p[4]].get(name)
        if body is None:
            self.send_response(404)
            self.send_header("Content-Length", "0")
            return self.end_headers()
        case["log"].append((name, len(body)))
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        if name.endswith(".gz") and case["mode"] == "обрыв" and len(body) > 100_000:
            self.wfile.write(body[:len(body) // 2])
            self.connection.close()
            return
        if name.endswith(".gz") and case["mode"] == "порча":
            body = body[:-60] + bytes(60)
        self.wfile.write(body)


def site(tag, build, change):
    """Выпуск из той же сборки, где часть файлов другая."""
    about = json.loads((BASE / "site/latest.json").read_text(encoding="utf8"))
    out = {}
    for f in about["files"]:
        raw = (BASE / "Ostov" / f["path"]).read_bytes()
        raw = change.get(f["path"], lambda r: r)(raw)
        pack, s = gzip.compress(raw, 1, mtime=0), hashlib.sha256(raw).hexdigest()
        f.update(name=s[:24] + ".gz", size=len(raw), pack=len(pack), sha256=s)
        out[f["name"]] = pack
    about.update(build=build, version=tag[1:], tag=tag)
    out["latest.json"] = json.dumps(about).encode()
    SITES[tag] = out


def number(build, version):
    def f(raw):
        m = json.loads(raw)
        return json.dumps({**m, "build": build, "version": version}).encode()
    return f


def home(case, latest, mode=""):
    r = WORK / case
    shutil.copytree(BASE / "Ostov", r)
    v = r / "game/version.json"
    m = json.loads(v.read_text(encoding="utf8"))
    v.write_text(json.dumps({**m, "build": 1, "source": f"http://127.0.0.1:47999/{case}/releases"}), encoding="utf8")
    CASES[case] = {"latest": latest, "mode": mode, "log": []}
    return r


def play(r, until, most=90):
    """Открывает игру прямо, ждёт события и закрывает. Говорит, дождалась ли."""
    with open(r / "run.txt", "ab") as log:
        p = subprocess.Popen([r / "game/Ostov.exe", "--headless"], cwd=r / "game", stdout=log, stderr=log)
        end = time.time() + most
        while time.time() < end and not until() and p.poll() is None:
            time.sleep(0.1)
        got = until()
        p.kill()
        p.wait()
    return got


def start(r, *args):
    """Открывает запускалкой. Игра сама закроется через 900 кадров."""
    subprocess.run([r / "Ostov.exe", *args, "--headless", "--quit-after", "900"], cwd=r, timeout=60)


def closed(r, force=False):
    """Ждёт, пока закроется игра из этой папки. `force`: закрывает сама, у сломанной висит окно с ошибкой."""
    exe = r / "game/Ostov.exe"
    if force:
        subprocess.run(["powershell", "-NoProfile", "-Command", f"Get-Process Ostov -ErrorAction SilentlyContinue | Where-Object Path -eq '{exe}' | Stop-Process -Force"])
    def free():
        try:
            open(exe, "r+b").close()
            return True
        except OSError:
            return False
    return wait(free, 90)


def build_of(r):
    return json.loads((r / "game/version.json").read_text(encoding="utf8"))["build"]


def wait(what, most=90):
    end = time.time() + most
    while time.time() < end and not what():
        time.sleep(0.1)
    return what()


def usual():
    r = home("обычное".encode().hex(), "v0.2.0")
    case = CASES[r.name]
    expect(play(r, (r / "update/ready").exists), "новая версия скачалась сама")
    all_ = sum(len(b) for n, b in SITES["v0.2.0"].items() if n.endswith(".gz"))
    got = sum(n for name, n in case["log"] if name.endswith(".gz"))
    expect(got < all_ * 0.3, f"скачано {got / 1e6:.1f} МБ из {all_ / 1e6:.1f}")
    expect(build_of(r) == 1, "до перезапуска стоит прежняя")
    start(r)
    expect(build_of(r) == 2, "после перезапуска стоит новая")
    expect(wait(lambda: not (r / "old").exists()), "новая открылась и убрала прежние файлы")
    expect(not (r / "update").exists(), "скачанное убрано")


def torn():
    r = home("обрыв".encode().hex(), "v0.2.0", "обрыв")
    case = CASES[r.name]
    play(r, lambda: any(n > 100_000 for _, n in case["log"]) and not (r / "update/part.gz").exists() or None)
    time.sleep(0.5)
    expect(not (r / "update/ready").exists(), "оборванное не ставится")
    start(r)
    expect(build_of(r) == 1, "игра с обрывком открывается прежней")
    closed(r)
    case["mode"] = ""
    expect(play(r, (r / "update/ready").exists), "связь вернулась, докачалось")
    start(r)
    expect(build_of(r) == 2, "и встало")


def rotten():
    r = home("порча".encode().hex(), "v0.2.0", "порча")
    case = CASES[r.name]
    # как скачает испорченное, даём ещё двенадцать секунд: не поставит ли. Снова спросит она только через две минуты
    came = []
    def enough():
        if not came and any(n.endswith(".gz") for n, _ in case["log"]): came.append(time.time())
        return (r / "update/ready").exists() or came and time.time() - came[0] > 12
    play(r, enough)
    expect(not (r / "update/ready").exists() and any(n.endswith(".gz") for n, _ in case["log"]), "испорченное в дороге не ставится")


def dead():
    r = home("сломана".encode().hex(), "v0.3.0")
    case = CASES[r.name]
    expect(play(r, (r / "update/ready").exists), "сломанная версия скачалась")
    start(r); time.sleep(2)
    expect(build_of(r) == 3, "сломанная встала")
    closed(r, True)
    start(r); time.sleep(2)
    closed(r, True)
    start(r)
    expect(build_of(r) == 1, "с третьего запуска вернулась прежняя")
    closed(r)
    case["log"].clear()
    # как спросит описание, ждём ещё восемь секунд: не потянется ли за файлами
    asked = []
    def more():
        if case["log"] and not asked: asked.append(time.time())
        return len(case["log"]) > 1 or asked and time.time() - asked[0] > 8
    play(r, more)
    expect([n for n, _ in case["log"]] == ["latest.json"] and not (r / "update").exists(), "сломанную больше не качает")
    case["latest"] = "v0.4.0"
    expect(play(r, (r / "update/ready").exists), "а следующую качает")


def held():
    r = home("открыта".encode().hex(), "v0.2.0")
    expect(play(r, (r / "update/ready").exists), "скачалось")
    other = subprocess.Popen([r / "game/Ostov.exe", "--headless"], cwd=r / "game", stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(3)
    start(r)
    expect(build_of(r) == 1 and (r / "update/ready").exists(), "пока открыта вторая игра, файлы не меняются")
    # вторую игру, что открыла запускалка, закрываем, остаётся только первая: её и ждёт перезапуск
    exe = r / "game/Ostov.exe"
    subprocess.run(["powershell", "-NoProfile", "-Command", f"Get-Process Ostov -ErrorAction SilentlyContinue | Where-Object {{ $_.Path -eq '{exe}' -and $_.Id -ne {other.pid} }} | Stop-Process -Force"])
    expect(other.poll() is None, "первая игра ещё открыта")
    t = threading.Timer(4, other.kill)
    t.start()
    start(r, "--again")
    expect(build_of(r) == 2, "перезапуск дождался закрытия и обновил")


def silent():
    r = home("тихо".encode().hex(), "v0.9.9")
    CASES[r.name]["latest"] = "v0.0.0"  # такой метки нет
    SITES["v0.0.0"] = {"latest.json": b'{"version":"9","build":99,"tag":"v0.0.0","files":[{"path":"../x","name":"a.gz","sha256":"' + b"0" * 64 + b'","size":1,"pack":1}]}'}
    play(r, lambda: CASES[r.name]["log"])
    time.sleep(1)
    expect(CASES[r.name]["log"] and not (r / "update").exists(), "описанию с чужими путями не верит")


shutil.rmtree(WORK, ignore_errors=True)
mark = lambda raw: raw + b"\0"
site("v0.2.0", 2, {"game/Ostov.pck": mark, "game/version.json": number(2, "0.2.0")})
site("v0.3.0", 3, {"game/Ostov.pck": lambda raw: b"\0" * 5000, "game/version.json": number(3, "0.3.0")})
site("v0.4.0", 4, {"Ostov.exe": mark, "game/Ostov.pck": mark, "game/version.json": number(4, "0.4.0")})
threading.Thread(target=http.server.ThreadingHTTPServer(("127.0.0.1", 47999), Serve).serve_forever, daemon=True).start()
def case_(f):
    with DOORS:
        try:
            f()
        except Exception:
            traceback.print_exc()
            expect(False, f"{f.__name__}: проверка оборвалась")


all_ = [threading.Thread(target=case_, args=(f,)) for f in (dead, held, torn, usual, rotten, silent)]
for t in all_: t.start()
for t in all_: t.join()
for r in WORK.iterdir():
    if (r / "game").exists(): closed(r, True)
print("ИТОГ:", "всё верно" if ok else "ЕСТЬ ОШИБКИ")
sys.exit(not ok)
