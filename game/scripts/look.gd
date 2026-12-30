class_name Look
# Полевой дневник: тёплая бумага, карандаш, охра. Слов мало, картинок много.
const PAPER := Color(0.945, 0.910, 0.830)
const WELL := Color(0.858, 0.806, 0.700)
const INK := Color(0.169, 0.165, 0.157)
const PENCIL := Color(0.169, 0.165, 0.157, 0.55)
const OCHRE := Color(0.835, 0.365, 0.150)
const HAND := preload("res://fonts/neucha-Neucha.ttf")
const TEXT := preload("res://fonts/ptserif-PT_Serif-Web-Regular.ttf")

const PARTS: Array[String] = [
	"Янтарный глаз", "Змеиный глаз", "Козий глаз", "Жабий глаз", "Глаз на стебле", "Сонный глаз", "Глаз-бусина",
	"Мягкая морда", "Зубастая пасть", "Длинная морда", "Широкий рот", "Саблезубая пасть", "Крючковатый клюв", "Длинный клюв", "Хобот",
	"Острое ухо", "Круглое ухо", "Заячье ухо", "Висячее ухо", "Ухо веером",
	"Прямой рог", "Изогнутый рог", "Бараний рог", "Ветвистый рог", "Короткий рог",
	"Пружинистая нога", "Лапа", "Нога с копытом", "Нога-столб", "Птичья нога", "Паучья нога",
	"Рука", "Клешня", "Хваткая лапка",
	"Лапа", "Копыто", "Подошва", "Птичьи пальцы", "Кисть", "Клешня",
	"Шипы", "Пластины", "Бугры", "Плавник", "Булава", "Жало", "Рог на носу",
]


static func thumb(which: String) -> Texture2D:
	var p := "res://thumbs/%s.png" % which
	return load(p) if ResourceLoader.exists(p) else null


static func part_name(look: int) -> String:
	return PARTS[look] if look >= 0 and look < PARTS.size() else ""


static func paper(alpha := 0.95, pad := 14.0, round_ := 22) -> StyleBoxFlat:
	var s := StyleBoxFlat.new()
	s.bg_color = Color(PAPER, alpha)
	s.set_corner_radius_all(round_)
	s.corner_detail = 12
	s.set_content_margin_all(pad)
	s.shadow_color = Color(0.10, 0.08, 0.05, 0.30)
	s.shadow_size = 12
	s.shadow_offset = Vector2(0, 5)
	return s


static func pill(bg: Color, pad := 12.0) -> StyleBoxFlat:
	var s := StyleBoxFlat.new()
	s.bg_color = bg
	s.set_corner_radius_all(14)
	s.content_margin_left = pad
	s.content_margin_right = pad
	s.content_margin_top = 6
	s.content_margin_bottom = 7
	return s


static func theme() -> Theme:
	var t := Theme.new()
	t.default_font = TEXT
	t.default_font_size = 17
	t.set_stylebox("panel", "PanelContainer", paper())
	for kind in ["Label", "Button", "LineEdit"]:
		t.set_color("font_color", kind, INK)
	t.set_stylebox("normal", "Button", pill(Color(INK, 0.09)))
	t.set_stylebox("hover", "Button", pill(Color(OCHRE, 0.22)))
	t.set_stylebox("pressed", "Button", pill(Color(OCHRE, 0.40)))
	t.set_stylebox("disabled", "Button", pill(Color(INK, 0.04)))
	t.set_stylebox("focus", "Button", StyleBoxEmpty.new())
	for c in ["font_hover_color", "font_pressed_color", "font_focus_color"]:
		t.set_color(c, "Button", INK)
	t.set_color("font_disabled_color", "Button", Color(INK, 0.35))
	t.set_stylebox("normal", "LineEdit", pill(Color(1, 1, 1, 0.35)))
	t.set_stylebox("focus", "LineEdit", pill(Color(1, 1, 1, 0.65)))
	t.set_color("caret_color", "LineEdit", INK)
	t.set_color("font_placeholder_color", "LineEdit", Color(INK, 0.45))
	return t


static func press(text: String, act: Callable) -> Button:
	var b := Button.new()
	b.text = text
	b.focus_mode = Control.FOCUS_NONE
	b.pressed.connect(act)
	return b


static func hand(text: String, size := 24, color := INK) -> Label:
	var l := Label.new()
	l.text = text
	l.add_theme_font_override("font", HAND)
	l.add_theme_font_size_override("font_size", size)
	l.add_theme_color_override("font_color", color)
	return l


static func note(text: String, size := 15) -> Label:
	var l := Label.new()
	l.text = text
	l.add_theme_font_size_override("font_size", size)
	l.add_theme_color_override("font_color", Color(INK, 0.75))
	l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	return l


## Значок карандашом в клетке 24 на 24 вокруг точки `c`.
static func icon(on: CanvasItem, which: String, c: Vector2, size: float, color: Color) -> void:
	var k := size / 24.0
	var w := maxf(1.8, 2.3 * k)
	var at := func(x: float, y: float) -> Vector2: return c + Vector2(x - 12.0, y - 12.0) * k
	var line := func(p: Array) -> void:
		var v := PackedVector2Array()
		for i in range(0, p.size(), 2):
			v.append(at.call(p[i], p[i + 1]))
		on.draw_polyline(v, color, w, true)
		for q in [v[0], v[-1]]:
			on.draw_circle(q, w * 0.5, color, true, -1.0, true)
	match which:
		"undo", "redo":
			var m := 1.0 if which == "undo" else -1.0
			var v := PackedVector2Array()
			for i in 17:
				var a := lerpf(-PI * 0.86, PI * 0.42, i / 16.0)
				v.append(c + Vector2(cos(a) * 7.0 * m, sin(a) * 7.0 + 1.0) * k)
			on.draw_polyline(v, color, w, true)
			on.draw_colored_polygon(PackedVector2Array([v[0] + Vector2(-5.0 * m, -1.0) * k, v[0] + Vector2(5.5 * m, -1.5) * k, v[0] + Vector2(-0.8 * m, 6.5) * k]), color)
		"dice":
			line.call([5, 7, 5, 18, 16, 18, 16, 7, 5, 7, 8.5, 4, 19.5, 4, 16, 7])
			line.call([19.5, 4, 19.5, 15, 16, 18])
			for p: Array in [[8, 10], [13, 15], [10.5, 12.5]]:
				on.draw_circle(at.call(p[0], p[1]), 1.4 * k, color, true, -1.0, true)
		"tune":
			for r: Array in [[7, 15], [12, 8], [17, 13]]:
				line.call([4, r[0], 20, r[0]])
				on.draw_circle(at.call(r[1], r[0]), 3.0 * k, color, true, -1.0, true)
		"trash":
			line.call([5, 7, 19, 7])
			line.call([9.5, 7, 10, 4.5, 14, 4.5, 14.5, 7])
			line.call([6.8, 7, 8, 20, 16, 20, 17.2, 7])
			line.call([10.5, 11, 10.8, 16.5])
			line.call([13.5, 11, 13.2, 16.5])
		"copy":
			line.call([4, 9, 4, 20, 15, 20, 15, 9, 4, 9])
			line.call([9, 9, 9, 4, 20, 4, 20, 15, 15, 15])
		"net":
			line.call([4, 11.5, 12, 4.5, 20, 11.5])
			line.call([6.2, 10, 6.2, 19.5, 17.8, 19.5, 17.8, 10])
			on.draw_circle(at.call(9.7, 14.5), 1.9 * k, color, true, -1.0, true)
			on.draw_circle(at.call(14.6, 14.5), 1.9 * k, color, true, -1.0, true)
		"gear":
			on.draw_arc(c, 4.6 * k, 0, TAU, 32, color, w, true)
			for i in 8:
				var d := Vector2.from_angle(i * TAU / 8.0)
				on.draw_line(c + d * 6.6 * k, c + d * 9.0 * k, color, w * 1.5, true)
		"drop":
			var v := PackedVector2Array()
			for i in 33:
				var a := i * TAU / 32.0
				var r := 6.4
				var p := Vector2(sin(a) * r, -cos(a) * r + 3.0)
				if p.y < 0.0:
					p = Vector2(p.x * (1.0 - pow(-p.y / 3.4, 1.0) * 0.55), p.y * 2.6)
				v.append(c + p * k)
			on.draw_polyline(v, color, w, true)
		"paw":
			for p: Array in [[5.6, 10.6, 2.0], [9.6, 6.6, 2.2], [14.4, 6.6, 2.2], [18.4, 10.6, 2.0]]:
				on.draw_circle(at.call(p[0], p[1]), p[2] * k, color, true, -1.0, true)
			for p: Array in [[12, 15.0, 4.0], [9.6, 17.0, 2.6], [14.4, 17.0, 2.6]]:
				on.draw_circle(at.call(p[0], p[1]), p[2] * k, color, true, -1.0, true)
		"minus":
			line.call([6, 12, 18, 12])
		"plus":
			line.call([6, 12, 18, 12])
			line.call([12, 6, 12, 18])
