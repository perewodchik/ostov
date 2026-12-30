class_name Card
extends PanelContainer
# Карточка того, что выбрано: картинка, имя, копия, долой. Ползунки спрятаны за значком и нужны редко.

signal throw_wanted
signal tint_wanted(at: Control)

const TUNES := {
	eye = ["Раскрыть", "Стебель", "Надбровье"], jaws = ["Длина", "Ширина", "Пасть", "Зубы"], ear = ["Ширина"], horn = ["Завиток", "Толщина"],
	trunk = ["Завиток", "Толщина"], beak = ["Длина", "Высота"], row = ["Вдоль тела", "Чаще"], fin = ["Длина"],
}

var body: Sculptor
var what := "" # part, coat, trunk
var part := -1
var open := false
var _box := VBoxContainer.new()
var _built := []
var _sync: Array[Callable] = []
var _held := false


func _ready() -> void:
	add_theme_stylebox_override("panel", Look.paper(0.95, 12, 24))
	_box.add_theme_constant_override("separation", 6)
	add_child(_box)
	visible = false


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
	what = "part" if i >= 0 else ""


func show_coat() -> void:
	what = "" if what == "coat" else "coat"
	open = true


func _fill() -> void:
	if _held:
		_held = false
		body.release()
	for c in _box.get_children():
		_box.remove_child(c)
		c.queue_free()
	_sync.clear()
	visible = what != ""
	if what == "coat":
		var fur: int = body.hide().cover
		for k in ([0, 1, 2, 3] if fur == 2 else [0, 1, 2]):
			_slider([["Складки", "Чешуйки", "Длина шерсти"][fur], "Размер узора", "Блеск", "Грива"][k],
				func() -> float: return body.coat_tune(k), func(v: float) -> void: body.set_coat_tune(k, v))
	elif what == "part":
		var look := body.part_look(part)
		var top := HBoxContainer.new()
		top.add_theme_constant_override("separation", 6)
		var pic := RoundButton.new(64)
		pic.picture = Look.thumb("part%02d" % look)
		pic.zoom = 0.9
		pic.flat = true
		pic.mouse_filter = MOUSE_FILTER_IGNORE
		top.add_child(pic)
		var k := kind(look)
		if k == "eye":
			var dye := RoundButton.new(44)
			dye.flat = true
			dye.name = "tint"
			dye.pressed.connect(func() -> void: tint_wanted.emit(dye))
			_sync.append(func() -> void:
				dye.paint = PackedColorArray([body.tint(part)])
				dye.queue_redraw())
			top.add_child(dye)
		if k == "limb":
			for step: Array in [["minus", -1], ["plus", 1]]:
				var b := RoundButton.new(40)
				b.flat = true
				b.icon = step[0]
				b.name = "toes_" + step[0]
				b.pressed.connect(func() -> void: body.set_toes(part, body.toes(part) + step[1]))
				top.add_child(b)
		if k in TUNES:
			var tune := RoundButton.new(44)
			tune.icon = "tune"
			tune.flat = true
			tune.on = open
			tune.name = "tune"
			tune.pressed.connect(func() -> void: open = not open)
			top.add_child(tune)
		var trash := RoundButton.new(44)
		trash.icon = "trash"
		trash.flat = true
		trash.name = "trash"
		trash.pressed.connect(func() -> void: throw_wanted.emit())
		top.add_child(trash)
		_box.add_child(top)
		if open and k in TUNES:
			for i in TUNES[k].size():
				if k == "eye" and i == 1 and look != 4:
					continue
				_slider(TUNES[k][i], func() -> float: return body.tune(part, i), func(v: float) -> void: body.set_tune(part, i, v))
	reset_size()


func _slider(text: String, now: Callable, use: Callable) -> void:
	var row := HBoxContainer.new()
	var name_ := Look.hand(text, 19)
	name_.custom_minimum_size.x = 118
	row.add_child(name_)
	var s := Dial.new()
	s.custom_minimum_size = Vector2(150, 28)
	s.grabbed.connect(func() -> void:
		_held = true
		body.grab())
	s.moved.connect(func(v: float) -> void: use.call(v))
	s.let_go.connect(func() -> void:
		_held = false
		body.release())
	_sync.append(func() -> void: s.show_value(now.call()))
	row.add_child(s)
	_box.add_child(row)


func _process(_dt: float) -> void:
	if body == null:
		return
	var now := [what, part if what == "part" else -1, body.part_look(part) if what == "part" else -1, open, body.hide().cover if what == "coat" else 0]
	if now != _built:
		_built = now
		_fill()
	for f in _sync:
		f.call()


## Верёвочка с бусиной вместо серого ползунка.
class Dial:
	extends Control
	signal grabbed
	signal moved(v: float)
	signal let_go
	var _v := 0.5
	var _down := false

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
		_v = clampf((x - 12.0) / (size.x - 24.0), 0.0, 1.0)
		moved.emit(_v)
		queue_redraw()

	func _draw() -> void:
		var y := size.y * 0.5
		var x := 12.0 + _v * (size.x - 24.0)
		draw_line(Vector2(12, y), Vector2(size.x - 12, y), Color(Look.INK, 0.22), 4.0, true)
		draw_line(Vector2(12, y), Vector2(x, y), Color(Look.OCHRE, 0.8), 4.0, true)
		draw_circle(Vector2(x, y + 1.5), 9.5, Color(Look.INK, 0.25), true, -1.0, true)
		draw_circle(Vector2(x, y), 9.0, Look.OCHRE, true, -1.0, true)
		draw_circle(Vector2(x - 2.5, y - 3), 2.5, Color(1, 1, 1, 0.5), true, -1.0, true)
