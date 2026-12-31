//! Подмена файлов. Либо встают все новые, либо остаются все старые, даже если посреди дела выключили свет.

use std::fs;
use std::io::{Error, Result};
use std::path::{Component, Path};

/// Столько раз новой версии дают открыться, прежде чем вернуть старую.
const TRIES: u32 = 2;

/// Делает всё, что нужно перед запуском: доводит прерванное, ставит новое или возвращает прежнее.
pub fn prepare(root: &Path) -> Result<()> {
    let old = root.join("old");
    let begun = old.join("list").exists();
    if !begun && !root.join("update/ready").exists() {
        return Ok(());
    }
    if runs(root) {
        // под открытой игрой ничего не меняем. Если она как раз проверяет новую версию, ждать нечего
        return if begun { Ok(()) } else { Err(Error::other("игра уже открыта")) };
    }
    if begun {
        match fs::read_to_string(old.join("tries")).ok().map(|t| t.trim().parse::<u32>().unwrap_or(0)) {
            // подмена не дошла до конца
            None => undo(root)?,
            // игра удаляет `old`, когда нормально открылась. Не удалила: не открылась
            Some(n) if n >= TRIES => {
                let build = fs::read_to_string(old.join("build")).unwrap_or_default();
                undo(root)?;
                fs::write(root.join("bad"), build)?;
                let _ = fs::remove_dir_all(root.join("update"));
                return Ok(());
            }
            Some(n) => return fs::write(old.join("tries"), (n + 1).to_string()),
        }
    }
    let ready = root.join("update/ready");
    let Ok(text) = fs::read_to_string(&ready) else { return Ok(()) };
    match read(root, &text) {
        Some((build, files)) => put(root, build, &files),
        // список негодный: выбросить, игра скачает заново
        None => fs::remove_file(ready),
    }
}

/// Открыта ли игра. Переименовать её файлы система даст и тогда, но открытая игра читает их по ходу дела
/// и наткнулась бы на чужие. А вот открыть на запись запущенную программу нельзя.
fn runs(root: &Path) -> bool {
    let game = root.join(crate::GAME);
    game.exists() && fs::OpenOptions::new().write(true).open(game).is_err()
}

/// `ready`: номер версии, дальше по строке на файл, размер и путь через табуляцию.
fn read<'a>(root: &Path, text: &'a str) -> Option<(&'a str, Vec<&'a str>)> {
    let mut lines = text.lines();
    let build = lines.next()?;
    build.parse::<u64>().ok()?;
    let mut files = vec![];
    for l in lines {
        let (size, path) = l.split_once('\t')?;
        let whole = safe(path) && fs::metadata(root.join("update/new").join(path)).is_ok_and(|m| m.is_file() && m.len().to_string() == size);
        if !whole {
            return None;
        }
        files.push(path);
    }
    (!files.is_empty()).then_some((build, files))
}

/// Путь не выводит за папку игры и не задевает служебные файлы.
fn safe(path: &str) -> bool {
    let own = path.split('/').next().is_some_and(|d| !["old", "update", "bad"].iter().any(|s| d.eq_ignore_ascii_case(s)));
    own && !path.contains(['\\', ':']) && Path::new(path).components().all(|c| matches!(c, Component::Normal(_)))
}

fn shift(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to.parent().ok_or_else(|| Error::other("нет папки"))?)?;
    fs::rename(from, to)
}

fn put(root: &Path, build: &str, files: &[&str]) -> Result<()> {
    let (old, new) = (root.join("old"), root.join("update/new"));
    if old.exists() {
        fs::remove_dir_all(&old)?;
    }
    fs::create_dir_all(&old)?;
    fs::write(old.join("build"), build)?;
    // журнал пишется раньше первой подмены. Плюс у файлов, которых прежде не было
    let list: String = files.iter().map(|f| format!("{}{f}\n", if root.join(f).exists() { ' ' } else { '+' })).collect();
    fs::write(old.join("list.new"), list)?;
    fs::rename(old.join("list.new"), old.join("list"))?;
    let all = || -> Result<()> {
        for f in files {
            if root.join(f).exists() {
                shift(&root.join(f), &old.join("files").join(f))?;
            }
            shift(&new.join(f), &root.join(f))?;
        }
        fs::write(old.join("tries"), "1")
    };
    if let Err(why) = all() {
        undo(root)?;
        return Err(why);
    }
    let _ = fs::remove_dir_all(root.join("update"));
    Ok(())
}

/// Возвращает прежние файлы, а новые кладёт обратно к скачанным. Можно повторять сколько угодно раз.
fn undo(root: &Path) -> Result<()> {
    let old = root.join("old");
    for l in fs::read_to_string(old.join("list"))?.lines() {
        let Some((fresh, f)) = l.split_at_checked(1).filter(|(_, f)| safe(f)) else { continue };
        let (here, was, new) = (root.join(f), old.join("files").join(f), root.join("update/new").join(f));
        if was.exists() || (fresh == "+" && !new.exists()) {
            if here.exists() {
                shift(&here, &new)?;
            }
            if was.exists() {
                shift(&was, &here)?;
            }
        }
    }
    fs::remove_file(old.join("list"))?;
    let _ = fs::remove_dir_all(old);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn put_file(p: PathBuf, text: &str) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }

    /// Папка со старой версией и скачанной новой.
    fn home(name: &str) -> PathBuf {
        let r = std::env::temp_dir().join(format!("ostov-swap-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&r);
        put_file(r.join("game/a"), "old a");
        put_file(r.join("game/same"), "same");
        put_file(r.join("game/b"), "old b");
        put_file(r.join("update/new/game/a"), "new a!");
        put_file(r.join("update/new/game/b"), "new b!");
        put_file(r.join("update/new/game/c"), "new c!");
        put_file(r.join("update/ready"), "7\n6\tgame/a\n6\tgame/b\n6\tgame/c");
        r
    }

    fn see(r: &Path) -> [String; 3] {
        ["a", "b", "c"].map(|f| fs::read_to_string(r.join("game").join(f)).unwrap_or_default())
    }

    const OLD: [&str; 3] = ["old a", "old b", ""];
    const NEW: [&str; 3] = ["new a!", "new b!", "new c!"];

    #[test]
    fn the_new_version_takes_the_place() {
        let r = home("put");
        prepare(&r).unwrap();
        assert_eq!(see(&r), NEW);
        assert_eq!(fs::read_to_string(r.join("game/same")).unwrap(), "same");
        assert!(!r.join("update").exists());
        // игра открылась и убрала прежнее
        fs::remove_dir_all(r.join("old")).unwrap();
        prepare(&r).unwrap();
        assert_eq!(see(&r), NEW);
        fs::remove_dir_all(r).unwrap();
    }

    #[test]
    fn a_dead_version_gives_way_to_the_old_one() {
        let r = home("bad");
        for _ in 0..TRIES {
            prepare(&r).unwrap();
            assert_eq!(see(&r), NEW);
        }
        prepare(&r).unwrap();
        assert_eq!(see(&r), OLD);
        assert_eq!(fs::read_to_string(r.join("bad")).unwrap(), "7");
        prepare(&r).unwrap();
        assert_eq!(see(&r), OLD);
        fs::remove_dir_all(r).unwrap();
    }

    /// Свет выключили после любого из переносов: дальше либо всё старое, либо всё новое.
    #[test]
    fn a_cut_in_the_middle_leaves_a_whole_version() {
        for stop in 0..=5 {
            let r = home(&format!("cut{stop}"));
            put_file(r.join("old/build"), "7");
            put_file(r.join("old/list"), " game/a\n game/b\n+game/c\n");
            let steps = [("game/a", "old/files/game/a"), ("update/new/game/a", "game/a"), ("game/b", "old/files/game/b"), ("update/new/game/b", "game/b"), ("update/new/game/c", "game/c")];
            for (from, to) in &steps[..stop] {
                shift(&r.join(from), &r.join(to)).unwrap();
            }
            // откат сам по себе приводит к старому, а целая подготовка заново ставит новое
            undo(&r).unwrap();
            assert_eq!(see(&r), OLD, "после {stop} переносов");
            prepare(&r).unwrap();
            assert_eq!(see(&r), NEW, "после {stop} переносов");
            fs::remove_dir_all(r).unwrap();
        }
    }

    #[test]
    fn a_half_loaded_or_sly_list_is_thrown_away() {
        for bad in ["", "x\n6\tgame/a", "7", "7\n5\tgame/a", "7\n6\tgame/none", "7\n6\t../a", "7\n6\tC:/a", "7\n6\t/a", "7\n6\tgame\\a", "7\n6\told/list", "7\n6\tOLD/list"] {
            let r = home("sly");
            fs::write(r.join("update/ready"), bad).unwrap();
            prepare(&r).unwrap();
            assert_eq!(see(&r), OLD, "{bad:?}");
            assert!(!r.join("update/ready").exists());
            fs::remove_dir_all(r).unwrap();
        }
    }

    #[test]
    fn an_open_game_is_left_alone() {
        let r = home("runs");
        // сама проверка и есть запущенная программа
        let game = r.join(crate::GAME);
        fs::copy(std::env::current_exe().unwrap(), &game).unwrap();
        let mut p = std::process::Command::new(&game).args(["--ignored", "--exact", "swap::tests::sleeper"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let answer = prepare(&r);
        let seen = see(&r);
        p.kill().unwrap();
        p.wait().unwrap();
        assert!(answer.is_err());
        assert_eq!(seen, OLD);
        prepare(&r).unwrap();
        assert_eq!(see(&r), NEW);
        fs::remove_dir_all(r).unwrap();
    }

    #[test]
    #[ignore = "его запускает соседняя проверка"]
    fn sleeper() {
        std::thread::sleep(std::time::Duration::from_secs(20));
    }

    /// Файл держит другая программа: ничего не поменялось, и позже всё получится.
    #[cfg(windows)]
    #[test]
    fn a_held_file_changes_nothing() {
        use std::os::windows::fs::OpenOptionsExt;
        let r = home("held");
        let hold = fs::OpenOptions::new().read(true).share_mode(1).open(r.join("game/b")).unwrap();
        assert!(prepare(&r).is_err());
        assert_eq!(see(&r), OLD);
        drop(hold);
        prepare(&r).unwrap();
        assert_eq!(see(&r), NEW);
        fs::remove_dir_all(r).unwrap();
    }
}
