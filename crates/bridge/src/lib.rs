//! Мост в Godot. Здесь нет правил игры: только перевод чисел и рабочий поток.
mod critters;
mod layer;
mod life;
mod pack;
mod props;
mod sculptor;
mod voices;
mod rocks;
mod wires;

use godot::prelude::*;

struct Ostov;

#[gdextension]
unsafe impl ExtensionLibrary for Ostov {
    fn on_stage_init(stage: InitStage) {
        if stage == InitStage::Core {
            stay();
        }
    }
}

/// Godot на выходе выгружает библиотеку, а рабочие потоки ещё досчитывают в ней тело, и игра падала бы уже после закрытия.
/// Поэтому библиотека остаётся в памяти, пока не кончится сама программа.
#[cfg(windows)]
fn stay() {
    const FROM_ADDRESS: u32 = 4;
    const PIN: u32 = 1;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleExW(flags: u32, at: *const u8, out: *mut usize) -> i32;
    }
    let mut own = 0;
    unsafe { GetModuleHandleExW(FROM_ADDRESS | PIN, stay as fn() as *const u8, &mut own) };
}

#[cfg(not(windows))]
fn stay() {}
