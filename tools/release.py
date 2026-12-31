#!/usr/bin/env python3
"""Собирает выпуск: папку для первой установки и отдельные файлы для обновлений.

  python tools/release.py --version 0.2.0 --source https://github.com/кто/где/releases

Кладёт в build/:
  Ostov/              готовая игра
  Ostov-windows.zip   она же одним файлом
  site/               latest.json и сжатые файлы: игра качает из них только изменившиеся
Всё из site/ и архив выкладываются в один выпуск с меткой v<версия>. Подробно: docs/11-updates.md.
"""
import argparse, datetime, gzip, hashlib, json, os, re, shutil, subprocess, sys, zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def run(*what, **more):
    print(">", *what, flush=True)
    subprocess.run([str(w) for w in what], check=True, cwd=ROOT, **more)


# вывод бывает в файл, а там у Windows своя кодировка
sys.stdout.reconfigure(encoding="utf8")


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("--version", required=True)
    a.add_argument("--source", required=True, help="откуда игра будет брать обновления, адрес до /releases включительно")
    a.add_argument("--godot", default=os.environ.get("GODOT_BIN", "godot"))
    a.add_argument("--engine", help="взять этот движок вместо шаблона выпуска, только для проверок")
    a.add_argument("--build", type=int, help="номер сборки, обычно ставится сам по времени")
    a.add_argument("--out", type=Path, default=ROOT / "build")
    a.add_argument("--skip-rust", action="store_true", help="мост и запускалка уже собраны")
    a = a.parse_args()
    if not re.fullmatch(r"\d+\.\d+\.\d+", a.version):
        raise SystemExit("Версия пишется тремя числами: 0.2.0")
    if not re.match(r"https://|http://127\.0\.0\.1:", a.source):
        raise SystemExit("Адрес раздачи должен начинаться с https://")
    # время всегда растёт, поэтому новая сборка всегда старше прежней
    build = a.build or int(datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%d%H%M"))

    ship = ROOT / "target/ship"
    if not a.skip_rust:
        # crt-static: не нужно ставить Visual C++ на компьютере игрока
        run("cargo", "build", "--release", "-p", "bridge", "-p", "launcher", "--target-dir", ship,
            env={**os.environ, "RUSTFLAGS": "-C target-feature=+crt-static"})

    home, site = a.out / "Ostov", a.out / "site"
    for d in (home, site):
        shutil.rmtree(d, ignore_errors=True)
    game = home / "game"
    game.mkdir(parents=True)
    site.mkdir(parents=True)
    if a.engine:
        run(a.godot, "--headless", "--path", "game", "--export-pack", "Windows", (game / "Ostov.pck").resolve())
        shutil.copyfile(a.engine, game / "Ostov.exe")
    else:
        run(a.godot, "--headless", "--path", "game", "--export-release", "Windows", (game / "Ostov.exe").resolve())
    shutil.copyfile(ship / "release/bridge.dll", game / "bridge.dll")
    shutil.copyfile(ship / "release/Ostov.exe", home / "Ostov.exe")
    shutil.copyfile(ROOT / "tools/Прочти меня.txt", home / "Прочти меня.txt")
    for f in (ROOT / "game/fonts").glob("*OFL.txt"):
        shutil.copyfile(f, game / f.name)
    (game / "version.json").write_text(json.dumps({"version": a.version, "build": build, "source": a.source}), encoding="utf8")
    for f in ("Ostov.exe", "Ostov.pck", "bridge.dll"):
        if not (game / f).stat().st_size:
            raise SystemExit(f"Пустой файл: {f}")

    files = []
    for f in sorted(p for p in home.rglob("*") if p.is_file()):
        raw = f.read_bytes()
        pack = gzip.compress(raw, 9, mtime=0)
        sum_ = hashlib.sha256(raw).hexdigest()
        name = sum_[:24] + ".gz"
        (site / name).write_bytes(pack)
        files.append({"path": f.relative_to(home).as_posix(), "name": name, "size": len(raw), "pack": len(pack), "sha256": sum_})
    news = (ROOT / "tools/news.txt").read_text(encoding="utf8").strip()
    about = {"version": a.version, "build": build, "tag": f"v{a.version}", "news": news, "files": files}
    (site / "latest.json").write_text(json.dumps(about, ensure_ascii=False, indent=1), encoding="utf8")
    whole = a.out / "Ostov-windows.zip"
    with zipfile.ZipFile(whole, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for f in files:
            z.write(home / f["path"], "Ostov/" + f["path"])
    print(f"Готово: {whole}, {whole.stat().st_size / 1e6:.0f} МБ, версия {a.version}, сборка {build}")


main()
