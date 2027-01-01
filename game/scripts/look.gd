class_name Look
# Вид игры: ни плашек, ни рамок. Светлые слова и тонкие линии на приглушённом берегу, один тёплый цвет на всё.
# Хочется другой вид: цвета и шрифт меняются здесь, свет и задник в stage.gd, места на экране в tray.gd, card.gd и hud.gd.

## Светлое: слова и линии.
const PAPER := Color(0.965, 0.955, 0.93)
const SOFT := Color(0.965, 0.955, 0.93, 0.74)
const FAINT := Color(0.965, 0.955, 0.93, 0.30)
## Тёмное: обводка под светлым и слова на тёплом.
const INK := Color(0.09, 0.075, 0.06)
## Тёплое: выбранное и главное.
const OCHRE := Color(1.0, 0.60, 0.27)
const NIGHT := Color(0.058, 0.082, 0.100)
const FONT := preload("res://fonts/onest-Onest.ttf")
const PLATE := 0.78
const BIG := 44
const MID := 28
const SMALL := 23

const PARTS: Array[String] = [
	"Янтарный глаз", "Змеиный глаз", "Козий глаз", "Жабий глаз", "Глаз на стебле", "Сонный глаз", "Глаз-бусина",
	"Мягкая морда", "Зубастая пасть", "Длинная морда", "Широкий рот", "Саблезубая пасть", "Крючковатый клюв", "Длинный клюв", "Хобот",
	"Острое ухо", "Круглое ухо", "Заячье ухо", "Висячее ухо", "Ухо веером",
	"Прямой рог", "Изогнутый рог", "Бараний рог", "Ветвистый рог", "Короткий рог",
	"Пружинистая нога", "Лапа", "Нога с копытом", "Нога-столб", "Птичья нога", "Паучья нога",
	"Рука", "Клешня", "Хваткая лапка",
	"Лапа", "Копыто", "Подошва", "Птичьи пальцы", "Кисть", "Клешня",
	"Шипы", "Пластины", "Бугры", "Плавник", "Булава", "Жало", "Рог на носу", "Крыло",
	"Гребень из перьев", "Конская грива", "Львиная грива", "Воротник из перьев", "Хохолок", "Панцирь", "Броня из поясов",
	"Павлиний хвост", "Длинные перья", "Кисточка", "Китовый хвост", "Птичье крыло", "Драконье крыло",
	"Ухо-лопух", "Клюв-ложка", "Шипастый панцирь", "Нога прыгуна", "Узкая пасть", "Клык-сабля", "Корона", "Ласта",
]

const ICONS := {
	eye = '<path d="M4 24C11 13 18 9 24 9s13 4 20 15C37 35 30 39 24 39S11 35 4 24Z"/><circle cx="24" cy="24" r="7.5"/>',
	mouth = '<path d="M5 17c6 5 13 7 19 7s13-2 19-7c-1 14-9 23-19 23S6 31 5 17Z"/><path d="M13 22l2.5 7 3.5-5.5M35 22l-2.5 7-3.5-5.5"/>',
	ear = '<path d="M12 43C6 27 11 11 27 4c12 11 14 26 8 39"/><path d="M20 40c-3-10-1-18 6-24 6 7 7 15 4 24"/>',
	horn = '<path d="M12 43C5 24 18 7 42 5 30 13 26 25 30 40c-5 3-12 4-18 3Z"/><path d="M10 33c6 2 12 1 17.500-2M13 22c5 2.500 9 3 14 2"/>',
	leg = '<path d="M15 4c-3 10-1 16 6 21 3 3 1 8-2 13v5h18c-1-4-5-5-9-5 2-6 4-11 1-16-3-5-1-11 2-18"/>',
	hand = '<path d="M15 44c-1-6-6-10-9-16 3-2 6 0 8 3V12c0-4 5-4 5 0v11V7c0-4 5-4 5 0v16V9c0-4 5-4 5 0v15V14c0-4 5-4 5 0v17c0 6-2 9-3 13"/>',
	foot = '<path d="M24 23c7 0 13 8 13 14 0 6-7 6-13 4-6 2-13 2-13-4 0-6 6-14 13-14Z"/><ellipse cx="8.500" cy="20" rx="3.700" ry="5"/><ellipse cx="18" cy="11" rx="4" ry="5.500"/><ellipse cx="30" cy="11" rx="4" ry="5.500"/><ellipse cx="39.500" cy="20" rx="3.700" ry="5"/>',
	spike = '<path d="M4 40c1-9 3-15 7-20 1 6 2 10 4 14 1-12 4-20 9-28 5 8 8 16 9 28 2-4 3-8 4-14 4 5 6 11 7 20"/>',
	tail = '<path d="M4 24c9-7 17-8 24-2 3-8 8-13 16-15-3 11-3 23 0 34-8-2-13-7-16-15-7 6-15 5-24-2Z"/><path d="M36 19l-4 3M36 29l-4-3"/>',
	plume = '<path d="M8 42C10 22 20 8 41 5c1 17-8 29-26 31"/><path d="M8 42C15 29 23 20 33 13M18 28l-1-9M26 20l-1-8M20 33l9-1M27 26l9-2"/>',
	undo = '<path d="M16 9L6 19l10 10"/><path d="M7 19h22c7 0 13 5 13 11s-5 11-12 11H18"/>',
	redo = '<path d="M32 9l10 10-10 10"/><path d="M41 19H19C12 19 6 24 6 30s5 11 12 11h12"/>',
	people = '<circle cx="17" cy="16" r="7.500"/><path d="M4 41c0-9 5-14 13-14s13 5 13 14"/><path d="M31 9c5 0 8 3 8 7s-3 7-7 7.500M36 28c5 2 8 6 8 13"/>',
	menu = '<path d="M7 14h34M7 24h34M7 34h34"/>',
	stripe = '<circle cx="24" cy="24" r="19"/><path d="M14 9c5 9 5 21 0 30M25 5c4 12 4 26 0 38M35 9c3 9 3 21 0 30"/>',
	drop = '<path d="M24 4c9 11 14 18 14 26 0 8-6 14-14 14S10 38 10 30C10 22 15 15 24 4Z"/><path d="M17 31c0 4 3 7 7 7"/>',
	set = '<path d="M24 5l6 12 13 2-9.500 9 2.500 13-12-6.500L12 41l2.500-13L5 19l13-2Z"/>',
	cover = '<path d="M9 40C6 25 11 14 21 7c-2 11 0 21 5 33M22 40c1-12 6-21 16-27-2 9-1 18 3 27M9 40c4 2 8 2 11 0M22 40c6 2 13 2 19 0"/>',
	trash = '<path d="M8 13h32M19 13V7h10v6M13 13l2 28h18l2-28M21 21v12M27 21v12"/>',
	copy = '<path d="M17 17h23v23H17zM31 17V8H8v23h9"/>',
	tune = '<path d="M6 15h19M35 15h7M6 33h7M23 33h19"/><circle cx="30" cy="15" r="5"/><circle cx="18" cy="33" r="5"/>',
	heart = '<path d="M24 41C10 31 5 24 5 16c0-6 4-10 9.500-10 4 0 7.500 2.500 9.500 6.500C26 8.500 29.500 6 33.500 6 39 6 43 10 43 16c0 8-5 15-19 25Z"/>',
	leaf = '<path d="M9 40C6 20 16 7 41 7c1 24-11 35-28 29"/><path d="M9 41c3-10 10-17 19-22"/>',
	minus = '<path d="M11 24h26"/>',
	plus = '<path d="M11 24h26M24 11v26"/>',
	dice = '<rect x="8" y="8" width="32" height="32" rx="8"/><path d="M17 17h.01M31 17h.01M24 24h.01M17 31h.01M31 31h.01" stroke-width="5"/>',
	beasts = '<path d="M6 11h13l4 5h19v22H6Z"/>',
	close = '<path d="M12 12l24 24M36 12L12 36"/>',
	diary = '<path d="M10 7h25c2 0 3 1 3 3v31H13c-2 0-3-1-3-3Z"/><path d="M10 38c0-2 1-3 3-3h25M17 7v28"/><path d="M27 25c-3-2.200-4.500-4-4.500-6 0-1.600 1.100-2.600 2.400-2.600 1 0 1.700.5 2.100 1.400.4-.9 1.100-1.400 2.100-1.400 1.300 0 2.400 1 2.400 2.600 0 2-1.500 3.800-4.500 6Z"/>',
	claw = '<path d="M9 7c7 8 10 18 8 34M22 5c7 9 10 21 7 36M35 7c5 8 7 17 5 28"/>',
	bone = '<path d="M16 26l10-10c-2-5 1-9 5-8 1 0 2 1 2 3 2 0 4 1 5 3 1 4-3 8-8 6L20 30c2 5-1 9-5 9-2 0-3-1-3-3-2 0-4-1-4-3 0-5 4-8 8-7Z"/>',
	ball = '<circle cx="24" cy="24" r="19"/><path d="M24 5c-9 11-9 27 0 38M24 5c9 11 9 27 0 38M6 18c11 5 25 5 36 0"/>',
	crown = '<path d="M7 38h34l3-24-11 9-9-15-9 15-11-9 3 24Z"/>',
	keep = '<path d="M12 6h24v36L24 33 12 42Z"/>',
}

static var _bold: FontVariation
static var _plain: FontVariation
static var _drawn := {}


static func font(bold := false) -> FontVariation:
	if _bold == null:
		_bold = _weight(620)
		_plain = _weight(500)
	return _bold if bold else _plain


static func _weight(w: int) -> FontVariation:
	var v := FontVariation.new()
	v.base_font = FONT
	v.variation_opentype = {TextServerManager.get_primary_interface().name_to_tag("wght"): w}
	return v


static func thumb(which: String) -> Texture2D:
	var p := "res://thumbs/%s.png" % which
	return load(p) if ResourceLoader.exists(p) else null


static func part_name(look: int) -> String:
	return PARTS[look] if look >= 0 and look < PARTS.size() else ""


static func theme() -> Theme:
	var t := Theme.new()
	t.default_font = font()
	t.default_font_size = SMALL
	t.set_stylebox("panel", "PanelContainer", StyleBoxEmpty.new())
	for kind in ["Label", "Button", "LineEdit"]:
		t.set_color("font_color", kind, PAPER)
	for s in ["normal", "hover", "pressed", "disabled", "focus"]:
		var b := StyleBoxEmpty.new()
		b.content_margin_top = 6
		b.content_margin_bottom = 6
		t.set_stylebox(s, "Button", b)
	for c in ["font_hover_color", "font_pressed_color", "font_hover_pressed_color"]:
		t.set_color(c, "Button", OCHRE)
	t.set_color("font_focus_color", "Button", PAPER)
	t.set_color("font_disabled_color", "Button", FAINT)
	for s: Array in [["normal", 0.45], ["focus", 1.0]]:
		var line := StyleBoxFlat.new()
		line.bg_color = Color(0, 0, 0, 0)
		line.border_color = Color(OCHRE if s[0] == "focus" else PAPER, s[1])
		line.border_width_bottom = 2
		line.content_margin_top = 6
		line.content_margin_bottom = 8
		t.set_stylebox(s[0], "LineEdit", line)
	t.set_color("caret_color", "LineEdit", OCHRE)
	t.set_color("selection_color", "LineEdit", Color(OCHRE, 0.35))
	t.set_color("font_placeholder_color", "LineEdit", Color(PAPER, 0.55))
	return t


## Слово, которое можно нажать.
static func press(text: String, act: Callable) -> Button:
	var b := Button.new()
	b.text = text
	b.alignment = HORIZONTAL_ALIGNMENT_LEFT
	b.focus_mode = Control.FOCUS_NONE
	b.add_theme_font_override("font", font(true))
	b.add_theme_font_size_override("font_size", 26)
	b.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	if act.is_valid(): b.pressed.connect(act)
	return b


static func word(text: String, size := SMALL, color := PAPER, bold := false) -> Label:
	var l := Label.new()
	l.text = text
	l.add_theme_font_override("font", font(bold))
	l.add_theme_font_size_override("font_size", size)
	l.add_theme_color_override("font_color", color)
	l.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return l


## Слово прямо поверх зверя или берега: мягкая тень держит контраст.
static func over(l: Label) -> Label:
	l.add_theme_color_override("font_shadow_color", Color(NIGHT, 0.85))
	l.add_theme_constant_override("shadow_offset_x", 0)
	l.add_theme_constant_override("shadow_offset_y", 1)
	l.add_theme_constant_override("shadow_outline_size", 9)
	return l


static func note(text: String, size := SMALL) -> Label:
	var l := word(text, size, SOFT)
	l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	return l


## Линейный значок. Толщина линии одна при любом размере.
static func icon(on: CanvasItem, which: String, c: Vector2, size: float, color: Color) -> void:
	# под линией мягкая тёмная обводка: значок виден и на белом мехе
	_stroke(on, which, c, size, Color(NIGHT, 0.50 * color.a), 8.0)
	_stroke(on, which, c, size, color, 2.9)


static func _stroke(on: CanvasItem, which: String, c: Vector2, size: float, color: Color, thick: float) -> void:
	var key := "%s %d %d" % [which, int(size), int(thick)]
	if key not in _drawn:
		var svg := '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48" width="48" height="48"><g fill="none" stroke="#fff" stroke-width="%s" stroke-linecap="round" stroke-linejoin="round">%s</g></svg>' % [thick * 48.0 / size, ICONS[which]]
		var i := Image.new()
		i.load_svg_from_string(svg, size / 48.0 * 2.0)
		i.generate_mipmaps()
		_drawn[key] = ImageTexture.create_from_image(i)
	on.draw_texture_rect(_drawn[key], Rect2(c - Vector2.ONE * size * 0.5, Vector2.ONE * size), false, color)


## Кружок краски: светлый ободок виден и на тёмном цвете.
static func dot(on: CanvasItem, c: Vector2, r: float, color: Color) -> void:
	on.draw_circle(c, r + 1.5, Color(PAPER, 0.34), true, -1.0, true)
	on.draw_circle(c, r, color, true, -1.0, true)


## Тёмная плашка под словом поверх мира: одной обводки мало, песок и небо светлее букв.
static func plate(on: CanvasItem, r: Rect2, much := 1.0) -> void:
	var s := StyleBoxFlat.new()
	s.bg_color = Color(NIGHT, PLATE * much)
	s.set_corner_radius_all(int(minf(minf(r.size.x, r.size.y) * 0.5, 16.0)))
	on.draw_style_box(s, r)


static func bar(on: CanvasItem, r: Rect2, color: Color) -> void:
	var s := StyleBoxFlat.new()
	s.bg_color = color
	s.set_corner_radius_all(int(minf(r.size.x, r.size.y) * 0.5))
	on.draw_style_box(s, r)
