class_name KeyStrip
extends Control
# Подсказка клавиш: контур клавиши или мыши и слово рядом. Строкой внизу берега или столбиком в настройках.
# Вместо клавиши бывает значок: «*leaf». «#WASD» это четыре клавиши рядом, «мышь» без тёплой кнопки: её двигают.

const CAP := 38.0
const GAP := 12.0 # от клавиши до слова
const STEP := 30.0 # между парами в строке

## Пары [клавиша, что делает]. Клавиши «ЛКМ» и «ПКМ» рисуются мышью.
var pairs: Array[Array] = []
## 0: строкой, иначе столько столбиков.
var columns := 0
var text_size := Look.SMALL
## Своя тёмная плашка: когда строка лежит прямо на берегу.
var plate := false


static func shore(wings: bool) -> Array[Array]:
	var all: Array[Array] = [["WASD", "бег"], ["Shift", "рывок"], ["Пробел", "прыжок, ещё раз: полёт" if wings else "прыжок"]]
	if wings:
		all.append(["Ctrl", "пике"])
	all.append_array([["ЛКМ", "удар, в полёте: хватать" if wings else "удар"], ["ПКМ", "укус"], ["R", "голос"], ["E", "есть, угостить, сесть верхом"], ["F", "взять еду"], ["Q", "друзья"], ["1 2 3", "знаки"], ["J", "дневник"], ["T", "время"], ["Y", "погода"], ["Tab", "лепка"]])
	return all


## Главное одной строкой, пока только вышел на берег.
static func brief(wings: bool) -> Array[Array]:
	return [["WASD", "бег"], ["Пробел", "взлёт" if wings else "прыжок"], ["ЛКМ", "удар"], ["ПКМ", "укус"], ["E", "еда"], ["1 2 3", "знаки"], ["Q", "друзья"], ["J", "дневник"], ["Tab", "лепка"]]


func lay(list: Array[Array]) -> void:
	pairs = list
	var line := CAP + 14.0
	if columns:
		custom_minimum_size = Vector2(0, line * ceili(pairs.size() / float(columns)))
	else:
		var w := -STEP
		for p in pairs:
			w += _cap(p[0]) + GAP + _wide(p[1], Look.font(), text_size) + STEP
		custom_minimum_size = Vector2(w, line)
	queue_redraw()


func _init() -> void:
	mouse_filter = MOUSE_FILTER_IGNORE


static func _wide(t: String, f: Font, s: int) -> float:
	return f.get_string_size(t, HORIZONTAL_ALIGNMENT_LEFT, -1, s).x


func _cap(key: String) -> float:
	if key[0] == "*": return 26.0
	if key[0] == "#": return (key.length() - 1) * (CAP + 5.0) - 5.0
	return 28.0 if key in ["ЛКМ", "ПКМ", "мышь"] else maxf(_wide(key, Look.font(true), text_size - 4) + 22.0, CAP)


func _draw() -> void:
	var line := CAP + 14.0
	if plate and pairs: Look.plate(self, Rect2(Vector2.ZERO, size).grow_individual(18, 4, 18, 4))
	var x := 0.0
	for i in pairs.size():
		var at := Vector2(x, 7.0)
		if columns:
			at = Vector2(size.x / columns * (i % columns), line * (i / columns) + 7.0)
		x += _pair(at, pairs[i][0], pairs[i][1]) + STEP


## Рисует одну пару и отдаёт её ширину.
func _pair(at: Vector2, key: String, what: String) -> float:
	var w := _cap(key)
	if key[0] == "*":
		Look.icon(self, key.substr(1), at + Vector2(w, CAP) * 0.5, w, Look.PAPER)
	elif key[0] == "#":
		for i in key.length() - 1: _box(Rect2(at + Vector2(i * (CAP + 5.0), 0), Vector2(CAP, CAP)), key[i + 1])
	elif key in ["ЛКМ", "ПКМ", "мышь"]:
		_mouse(Rect2(at + Vector2(0, -1), Vector2(w, CAP + 2)), key)
	else:
		_box(Rect2(at, Vector2(w, CAP)), key)
	_say(Look.font(), Vector2(at.x + w + GAP, at.y), what, text_size, Look.PAPER)
	return w + GAP + _wide(what, Look.font(), text_size)


func _box(r: Rect2, key: String) -> void:
	var s := StyleBoxFlat.new()
	s.bg_color = Color(Look.NIGHT, 0.42)
	s.border_color = Color(Look.PAPER, 0.62)
	s.set_border_width_all(2)
	s.set_corner_radius_all(8)
	s.shadow_color = Color(Look.NIGHT, 0.35)
	s.shadow_size = 3
	draw_style_box(s, r)
	var f := Look.font(true)
	_say(f, Vector2(r.position.x + (r.size.x - _wide(key, f, text_size - 4)) * 0.5, r.position.y), key, text_size - 4, Look.PAPER)


func _say(f: Font, at: Vector2, t: String, s: int, c: Color) -> void:
	var p := Vector2(at.x, at.y + CAP * 0.5 + (f.get_ascent(s) - f.get_descent(s)) * 0.5)
	draw_string_outline(f, p, t, HORIZONTAL_ALIGNMENT_LEFT, -1, s, 7, Color(Look.NIGHT, 0.55))
	draw_string(f, p, t, HORIZONTAL_ALIGNMENT_LEFT, -1, s, c)


## Мышь: нужная кнопка тёплая.
func _mouse(r: Rect2, key: String) -> void:
	var left := key == "ЛКМ"
	var body := StyleBoxFlat.new()
	body.bg_color = Color(Look.NIGHT, 0.42)
	body.border_color = Color(Look.PAPER, 0.62)
	body.set_border_width_all(2)
	body.set_corner_radius_all(int(r.size.x * 0.5))
	var c := r.get_center().x
	var low := r.position.y + r.size.y * 0.44
	draw_style_box(body, r)
	var hot := StyleBoxFlat.new()
	hot.bg_color = Look.OCHRE
	var round := int(r.size.x * 0.5) - 4
	if key == "мышь":
		pass
	elif left:
		hot.corner_radius_top_left = round
		draw_style_box(hot, Rect2(r.position + Vector2(4, 4), Vector2(c - r.position.x - 5, low - r.position.y - 5)))
	else:
		hot.corner_radius_top_right = round
		draw_style_box(hot, Rect2(Vector2(c + 1, r.position.y + 4), Vector2(r.end.x - c - 5, low - r.position.y - 5)))
	var line := Color(Look.PAPER, 0.62)
	draw_line(Vector2(r.position.x + 1, low), Vector2(r.end.x - 1, low), line, 2.0)
	draw_line(Vector2(c, r.position.y + 1), Vector2(c, low), line, 2.0)
