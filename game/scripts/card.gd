class_name Card
extends Control
# Строка про выбранную деталь или позвонок: имя и что с ними можно сделать. Точная подстройка спрятана за значком.

signal throw_wanted
signal copy_wanted

const TUNES := {
	eye = ["Раскрыть", "Стебель", "Надбровье"], jaws = ["Длина", "Ширина", "Пасть", "Зубы"], ear = ["Ширина"], horn = ["Завиток", "Толщина"],
	trunk = ["Завиток", "Толщина"], beak = ["Длина", "Высота"], row = ["Вдоль тела", "Чаще"], fin = ["Длина"],
	ruff = ["Ширина", "Гуще"], shell = ["Вдоль тела", "Обхват"], fan = ["Размах", "Гуще"], fluke = ["Размах"],
}

var body: Sculptor
var tray: Tray
var part := -1
var editor: Editor # сосед по экрану: он знает, какой позвонок выбран
var _node := false
var open := "" # tune или tint
var _built := []
var _sync: Array[Callable] = []
var _held := false


func _ready() -> void:
	mouse_filter = MOUSE_FILTER_IGNORE
	for c in get_parent().get_children():
		if c is Editor: editor = c


static func kind(look: int) -> String:
	if look >= 61: return ["ear", "beak", "shell", "limb", "jaws", "horn", "fan", ""][look - 61]
	if look in range(0, 7): return "eye"
	if look in range(7, 12): return "jaws"
	if look in [12, 13]: return "beak"
	if look == 14: return "trunk"
	if look in range(15, 20): return "ear"
	if look in range(20, 25) or look == 46: return "horn"
	if look in range(25, 34): return "limb"
	if look in range(40, 43): return "row"
	if look == 43: return "fin"
	if look in [48, 49]: return "row"
	if look in [50, 51]: return "ruff"
	if look in [53, 54]: return "shell"
	if look in [52, 55, 56, 57]: return "fan"
	if look == 58: return "fluke"
	if look in [47, 59, 60]: return "limb"
	return ""


func show_part(i: int) -> void:
	part = i


func _fill() -> void:
	if _held:
		_held = false
		body.release()
	for c in get_children():
		remove_child(c)
		c.queue_free()
	_sync.clear()
	if _node:
		var end := _stepper("vertebrae", 0.0, 176, func() -> String: return "Позвонки %d" % body.nodes().size(), func(by: int) -> void: editor.change_vertebra(by > 0), func(by: int) -> bool: return body.can_vertebra(by > 0))
		size = Vector2(end, 60)
	if part < 0:
		return
	var look := body.part_look(part)
	var k := kind(look)
	var x := 0.0
	var name_ := Look.over(Look.word(Look.part_name(look), Look.MID, Look.PAPER, true))
	add_child(name_)
	name_.position = Vector2(0, 30 - name_.get_minimum_size().y * 0.5)
	x += name_.get_minimum_size().x + 22
	if k == "eye":
		var dye := _button("tint", x, func() -> void: open = "" if open == "tint" else "tint")
		dye.icon = ""
		_sync.append(func() -> void:
			var c := PackedColorArray([body.tint(part)])
			if c != dye.paint:
				dye.paint = c
				dye.queue_redraw())
		dye.on = open == "tint"
		x += 62
	if k == "limb":
		# у ноги счётчиков два, поэтому они строкой выше: внизу им тесно рядом с «Лепить»
		var up := _stepper("joints", -16.0, 122, func() -> String: return "Суставы %d" % body.joints(part), func(by: int) -> void: body.set_joints(part, body.joints(part) + by),
			func(by: int) -> bool: return body.joints(part) + by in range(1, Sculptor.most_joints() + 1), -62.0) + 14
		_stepper("toes", up, 116, func() -> String: return "%d пальца" % body.toes(part) if body.toes(part) in [2, 3, 4] else "%d палец" % body.toes(part) if body.toes(part) == 1 else "%d пальцев" % body.toes(part), func(by: int) -> void: body.set_toes(part, body.toes(part) + by),
			func(by: int) -> bool: return body.toes(part) + by in range(1, 6), -62.0)
	if k in TUNES:
		_button("tune", x, func() -> void: open = "" if open == "tune" else "tune").on = open == "tune"
		x += 62
	_button("copy", x, func() -> void: copy_wanted.emit())
	x += 62
	_button("trash", x, func() -> void: throw_wanted.emit())
	x += 62
	size = Vector2(x, 60)
	if open == "tune" and k in TUNES:
		var list := []
		for i in TUNES[k].size():
			if k != "eye" or i != 1 or look == 4:
				list.append(i)
		for n in list.size():
			var i: int = list[n]
			var d := Dial.new(TUNES[k][i], 270)
			d.position = Vector2(300 * (n % 2), -78 * (ceili(list.size() / 2.0) - n / 2) - 6)
			d.grabbed.connect(func() -> void:
				_held = true
				body.grab())
			d.moved.connect(func(v: float) -> void: body.set_tune(part, i, v))
			d.let_go.connect(func() -> void:
				_held = false
				body.release())
			_sync.append(func() -> void: d.show_value(body.tune(part, i)))
			add_child(d)
	elif open == "tint" and k == "eye":
		tray.palette_grid(self, Vector2(28, -104), 12, Tray.COLORS.size(), func() -> String: return "", func(c: Color) -> void: body.set_tint(part, c))


## Минус, число и плюс. На пределе кнопка гаснет. Возвращает, где строка кончилась.
func _stepper(which: String, x: float, wide: float, text: Callable, step: Callable, can: Callable, y := 0.0) -> float:
	for by: int in [-1, 1]:
		var b := _button(which + ("_minus" if by < 0 else "_plus"), x, func() -> void: step.call(by))
		b.icon = "minus" if by < 0 else "plus"
		b.position.y = y
		_sync.append(func() -> void: b.disabled = not can.call(by))
		x += 58
		if by < 0:
			var many := Look.over(Look.word("", Look.SMALL))
			add_child(many)
			many.position = Vector2(x + 2, y + 16)
			many.custom_minimum_size.x = wide - 4
			many.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
			_sync.append(func() -> void: many.text = text.call())
			x += wide
	return x


func _button(which: String, x: float, act: Callable) -> RoundButton:
	var b := RoundButton.new(60)
	b.icon = which if which in Look.ICONS else ""
	b.glyph = 36
	b.name = which
	b.position = Vector2(x, 0)
	b.size = b.custom_minimum_size
	b.pressed.connect(act)
	add_child(b)
	return b


func _process(_dt: float) -> void:
	if body == null:
		return
	if part >= body.parts():
		part = -1
	_node = part < 0 and editor != null and editor.vertebra() >= 0
	var now := [part, body.part_look(part) if part >= 0 else -1, open, _node]
	if now != _built:
		_built = now
		_fill()
	for f in _sync:
		f.call()


## Тонкая линия с точкой, имя над ней.
class Dial:
	extends Control
	signal grabbed
	signal moved(v: float)
	signal let_go
	var word := Look.over(Look.word("", 22, Look.SOFT))
	var _v := 0.5
	var _down := false
	var _over := false

	func _init(text := "", wide := 270.0) -> void:
		word.text = text
		custom_minimum_size = Vector2(wide, 64)
		size = custom_minimum_size
		mouse_default_cursor_shape = CURSOR_POINTING_HAND
		add_child(word)
		mouse_entered.connect(func() -> void:
			_over = true
			queue_redraw())
		mouse_exited.connect(func() -> void:
			_over = false
			queue_redraw())

	func show_value(v: float) -> void:
		if not _down and not is_equal_approx(v, _v):
			_v = v
			queue_redraw()

	func _gui_input(e: InputEvent) -> void:
		if e is InputEventMouseButton and e.button_index == MOUSE_BUTTON_LEFT:
			_down = e.pressed
			if e.pressed:
				grabbed.emit()
				_to(e.position.x)
			else:
				let_go.emit()
			accept_event()
		elif e is InputEventMouseMotion and _down:
			_to(e.position.x)

	func _to(x: float) -> void:
		_v = clampf((x - 10.0) / (size.x - 20.0), 0.0, 1.0)
		moved.emit(_v)
		queue_redraw()

	func _draw() -> void:
		var y := size.y - 18.0
		var x := 10.0 + _v * (size.x - 20.0)
		draw_line(Vector2(10, y), Vector2(size.x - 10, y), Color(Look.PAPER, 0.38), 3.0, true)
		draw_line(Vector2(10, y), Vector2(x, y), Look.OCHRE, 3.0, true)
		draw_circle(Vector2(x, y), 11.0 if _over or _down else 9.0, Look.PAPER, true, -1.0, true)
