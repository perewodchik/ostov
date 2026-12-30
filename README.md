# Остов

Рабочее название. Игра, в которой лепишь существо из костей, мышц и кожи, а потом живёшь им в настоящем на вид мире. Godot 4.8 и Rust, с первого дня по домашней сети. Вдохновлена стадиями 2–4 из Spore, но имена, существа и картинки здесь свои.

**Сейчас:** шаг 1 из пяти. Три живых зверя на берегу лагуны: пушистый с руками, чешуйчатый и голенастый. Тело можно лепить мышью. Ходить они ещё не умеют. Что готово и что нет, написано в [плане](docs/06-plan.md).

![Три зверя на берегу](docs/img/zveri.jpg)

## Запустить на Windows

**Один раз поставить:**

1. **Godot 4.8**, обычный, не .NET: [godotengine.org/download/windows](https://godotengine.org/download/windows/). Это один файл, устанавливать не нужно.
2. **Git, Rust и сборщик Visual C++.** В PowerShell:

   ```powershell
   winget install Git.Git
   winget install Rustlang.Rustup
   winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
   ```

   Сборщик весит несколько гигабайт. Если Visual Studio с C++ уже стоит, он не нужен. Потом закрой PowerShell и открой заново.

**Скачать и собрать:**

```powershell
git clone https://github.com/perewodchik/ostov.git
cd ostov
rustup update stable
cargo build --release -p bridge
New-Item -ItemType Directory -Force game\bin
Copy-Item target\release\bridge.dll game\bin\
```

Нужен Rust не старше 1.94, `rustup update` это обеспечит. Первая сборка идёт несколько минут.

**Открыть:** запусти Godot, нажми «Импорт» (Import), выбери файл `ostov\game\project.godot`, потом F5.

- Если Godot при первом открытии закрылся сам, открой проект ещё раз: шрифты и картинки к этому времени уже подготовлены.
- Пишет, что нет `bridge.dll` или класса `Sculptor`: не выполнены последние две команды.
- Медленно: кнопка «Графика» справа внизу.

**Обновить потом:** закрой Godot, затем

```powershell
git pull
cargo build --release -p bridge
Copy-Item target\release\bridge.dll game\bin\
```

На Linux то же делает `tools/build.sh`.

## Документы

1. [Анатомия](docs/01-anatomy.md): как было в Spore, как у настоящих животных и какие правила из этого следуют
2. [Редактор](docs/02-editor.md): что можно менять, управление, ограничения, как форма становится способностями
3. [Мир](docs/03-world.md): одна долина, три возраста и почему монстр не будет в ней чужим
4. [Техника](docs/04-tech.md): Godot и Rust, сеть, результаты пробника
5. [Графика](docs/05-graphics.md): стиль и 12 эффектов по итерациям
6. [План](docs/06-plan.md): границы MVP, шаги, проверки, риски

## Пять решений, на которых всё держится

- **Форма решает.** Способности считаются из тела, а не из очков на деталях.
- **Сломать нельзя.** Любое положение ручек даёт живое существо.
- **Один мир и одна камера** вместо пяти разных игр.
- **Дикие животные собраны тем же редактором,** поэтому твой зверь среди них свой.
- **По сети ходит описание, а не модель:** сотни байт вместо мегабайт.

## Разработка

Как собрать и проверить: [техника](docs/04-tech.md). Код в `crates/` (правила на Rust) и `game/` (Godot). Старый пробник лежит в `spikes/` и в игру не входит.
