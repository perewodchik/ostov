class_name Card
extends Control
# Строка про выбранную деталь: имя и что с ней можно сделать. Точная подстройка спрятана за значком.

signal throw_wanted
signal copy_wanted

const TUNES := {
	eye = ["Раскрыть", "Стебель", "Надбровье"], jaws = ["Длина", "Ширина", "Пасть", "Зубы"], ear = ["Ширина"], horn = ["Завиток", "Толщина"],
	trunk = ["Завиток", "Толщина"], beak = ["Длина", "Высота"], row = ["Вдоль тела", "Чаще"], fin = ["Длина"],
}

var body: Sculptor
var tray: Tray
var part := -1
var open := "" # tune или tint
var _built := []
var _sync: Array[Callable] = []
var _held := false


func _ready() -> void:
	mouse_filter = MOUSE_FILTER_IGNORE


static func kind(look: int) -> String:
	if look in range(0, 7): return "eye"
	if look in range(7, 12): return "jaws"
	if look in [12, 13]: return "beak"
	if look == 14: return "trunk"
	if look in range(15, 20): return "ear"
	if look in range(20, 25) or look == 46: return "horn"
	if look in range(25, 34): return "limb"
	if look in range(40, 43): return "row"
	if look == 43: return "fin"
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
		for step: Array in [["minus", -1], ["plus", 1]]:
			var b := _button("toes_" + step[0], x, func() -> void: body.set_toes(part, body.toes(part) + step[1]))
			b.icon = step[0]
			x += 58
			if step[1] < 0:
				var many := Look.over(Look.word("", Look.SMALL))
				add_child(many)
				many.position = Vector2(x + 2, 16)
				_sync.append(func() -> void: many.text = "%d пальца" % body.toes(part) if body.toes(part) in [2, 3, 4] else "%d палец" % body.toes(part) if body.toes(part) == 1 else "%d пальцев" % body.toes(part))
				x += 116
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
	var now := [part, body.part_look(part) if part >= 0 else -1, open]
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
