//! Запускалка. Игрок открывает её, а она подменяет файлы скачанной версией и открывает игру.
//! Сама игра этого не может: Windows не даёт заменить открытый файл.
//!
//! Рядом с запускалкой:
//! - `game/` сама игра;
//! - `update/new/` скачанные и сверенные файлы, `update/ready` их список. Его игра пишет последним;
//! - `old/` прежние файлы, пока новая версия не показала, что работает. `old/list` это журнал подмены;
//! - `bad` номер версии, которая не открылась.
#![windows_subsystem = "windows"]

mod swap;

use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

const GAME: &str = if cfg!(windows) { "game/Ostov.exe" } else { "game/Ostov" };

fn main() {
    let Some(root) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) else { return };
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    // игра попросила перезапуск: дождаться, пока она закроется и отпустит файлы
    let again = args.first().is_some_and(|a| a == "--again");
    if again {
        args.remove(0);
    }
    let end = Instant::now() + Duration::from_secs(if again { 20 } else { 2 });
    while let Err(why) = swap::prepare(&root) {
        if Instant::now() > end {
            // открыта вторая игра или папка только для чтения: обновимся в другой раз
            let _ = std::fs::write(root.join("update/why.txt"), why.to_string());
            break;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    if let Err(why) = Command::new(root.join(GAME)).args(&args).current_dir(root.join("game")).spawn() {
        say(&format!("Игра не открылась: {why}\n\nРаспакуй папку Ostov целиком и открой Ostov.exe из неё."));
    }
}

#[cfg(windows)]
fn say(text: &str) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(owner: *mut core::ffi::c_void, text: *const u16, title: *const u16, kind: u32) -> i32;
    }
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (text, title) = (wide(text), wide("Остов"));
    // SAFETY: обе строки живы до конца вызова и кончаются нулём
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), 0x10) };
}

#[cfg(not(windows))]
fn say(text: &str) {
    eprintln!("{text}");
}
