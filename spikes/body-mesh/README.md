# Пробник: тело из описания

Проверяет цепочку «описание → кости → поле расстояний → сетка → веса → кадр в Godot» и обмен существом по домашней сети. Это не код игры: в игру он не переходит. Выводы в [docs/04-tech.md](../../docs/04-tech.md).

```
cargo test --release                                  # замкнутость, веса, чужие байты
cargo run --release -p body-core --example bench      # скорость и размер
cargo build --release -p body-gd                      # расширение для Godot 4.8
godot --headless --path godot --import                # один раз
OUT=$PWD/shot.png godot --path godot                  # снимает кадр и закрывается
godot --headless --path godot -s net.gd -- host       # в одном окне
godot --headless --path godot -s net.gd -- join       # в другом
```
