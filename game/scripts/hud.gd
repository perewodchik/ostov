class_name Hud
extends CanvasLayer

signal simple_changed(on: bool)

var net: Net
var editor := Editor.new()

var bench := Bench.new()
var _fps := Label.new()
var _quality := Button.new()
var _simple := false
var _net_box := VBoxContainer.new()
var _message := ""
var _address := ""


func _init(n: Net) -> void:
	net = n


func _ready() -> void:
	var root := Control.new()
	root.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	root.mouse_filter = Control.MOUSE_FILTER_IGNORE
	root.theme = Look.theme()
	add_child(root)
	root.add_child(editor)

	var left := _card(root, Control.PRESET_TOP_LEFT, 0)
	left.add_child(bench)
	editor.picked.connect(func(part: int) -> void: bench.open(1) if part == 0 else bench.open(2, part - 1))

	var right := _card(root, Control.PRESET_TOP_RIGHT, 330)
	right.add_child(Look.hand("Домашняя сеть", 28))
	_net_box.add_theme_constant_override("separation", 8)
	right.add_child(_net_box)

	var hints := PanelContainer.new()
	hints.mouse_filter = Control.MOUSE_FILTER_IGNORE
	hints.add_theme_stylebox_override("panel", Look.paper(0.80, 9.0))
	var words := HBoxContainer.new()
	words.add_theme_constant_override("separation", 22)
	for h: Array in [["Левая кнопка", "тянуть тело, голову, ноги"], ["Колесо", "толще, тоньше"], ["Shift + колесо", "сплющить"], ["Правая кнопка", "повернуть"], ["X", "скелет"], ["Ctrl+Z", "отменить"]]:
		var pair := HBoxContainer.new()
		pair.add_theme_constant_override("separation", 6)
		pair.add_child(Look.hand(h[0], 19))
		var what := Look.note(h[1], 15)
		what.autowrap_mode = TextServer.AUTOWRAP_OFF
		pair.add_child(what)
		words.add_child(pair)
	hints.add_child(words)
	root.add_child(hints)
	hints.set_anchors_and_offsets_preset(Control.PRESET_CENTER_BOTTOM, Control.PRESET_MODE_MINSIZE, 18)
	hints.grow_horizontal = Control.GROW_DIRECTION_BOTH

	var corner := VBoxContainer.new()
	corner.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_fps.add_theme_font_size_override("font_size", 15)
	_fps.add_theme_color_override("font_color", Look.PAPER)
	_fps.add_theme_color_override("font_shadow_color", Color(Look.INK, 0.8))
	_fps.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	corner.add_child(_fps)
	_quality = Look.press("", func() -> void:
		_simple = not _simple
		simple_changed.emit(_simple)
		_name_quality())
	_quality.add_theme_stylebox_override("normal", Look.paper(0.80, 7.0))
	_quality.add_theme_font_size_override("font_size", 15)
	_name_quality()
	corner.add_child(_quality)
	root.add_child(corner)
	corner.set_anchors_and_offsets_preset(Control.PRESET_BOTTOM_RIGHT, Control.PRESET_MODE_MINSIZE, 18)
	corner.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	corner.grow_vertical = Control.GROW_DIRECTION_BEGIN

	net.games_changed.connect(refresh_net)
	net.players_changed.connect(refresh_net)
	net.left.connect(func(why: String) -> void:
		_message = why
		refresh_net())
	refresh_net()


func _card(root: Control, where: Control.LayoutPreset, width: float) -> VBoxContainer:
	var p := PanelContainer.new()
	p.custom_minimum_size = Vector2(width, 0)
	root.add_child(p)
	p.set_anchors_and_offsets_preset(where, Control.PRESET_MODE_MINSIZE, 18)
	if where == Control.PRESET_TOP_RIGHT:
		p.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", 7)
	p.add_child(box)
	return box


func _name_quality() -> void:
	_quality.text = "Графика: простая" if _simple else "Графика: полная"


func _say(why: String) -> void:
	_message = why
	refresh_net()


func refresh_net() -> void:
	for c in _net_box.get_children():
		_net_box.remove_child(c)
		c.queue_free()
	if _message:
		var l := Look.note(_message, 16)
		l.add_theme_color_override("font_color", Color(0.60, 0.20, 0.08))
		_net_box.add_child(l)
	match net.state:
		Net.ALONE:
			for a: String in net.games:
				var g: Dictionary = net.games[a]
				_net_box.add_child(Look.note("%s, игроков: %d из 4" % [g.name, g.players], 16))
				_net_box.add_child(Look.press("Войти", func() -> void: _say(net.join(a))))
			if net.games.is_empty():
				_net_box.add_child(Look.note("Ищу игры в домашней сети. Пока никого."))
			for a: String in net.strangers:
				_net_box.add_child(Look.note("По адресу %s другая версия игры." % a))
			_net_box.add_child(Look.press("Открыть игру для других", func() -> void: _say(net.host())))
			var row := HBoxContainer.new()
			var field := LineEdit.new()
			field.placeholder_text = "или адрес: 192.168.1.20"
			field.text = _address
			field.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			field.text_changed.connect(func(t: String) -> void: _address = t)
			var go := func() -> void: _say(net.join(_address.strip_edges()))
			field.text_submitted.connect(func(_t: String) -> void: go.call())
			row.add_child(field)
			row.add_child(Look.press("Войти", go))
			_net_box.add_child(row)
		Net.HOST:
			_net_box.add_child(Look.note("Игра открыта. Игроков: %d из 4." % net.players(), 17))
			var mine := Net.home_addresses()
			if mine:
				_net_box.add_child(Look.note("Второй компьютер увидит её сам. Если нет, введи там адрес: " + " или ".join(mine)))
			if net.players() == 1:
				_net_box.add_child(Look.note("Windows может спросить про доступ к сети: разреши для частных сетей, иначе игру не найдут."))
			_net_box.add_child(Look.press("Закрыть игру", func() -> void: _leave()))
		Net.JOINING:
			_net_box.add_child(Look.note("Вхожу…", 17))
			_net_box.add_child(Look.press("Не ждать", func() -> void: _leave()))
		Net.GUEST:
			_net_box.add_child(Look.note("Вы в одной игре. Игроков: %d из 4." % net.players(), 17))
			_net_box.add_child(Look.press("Выйти", func() -> void: _leave()))


func _leave() -> void:
	_message = ""
	net.leave("")


func _process(_dt: float) -> void:
	_fps.text = "%d кадров/с" % Engine.get_frames_per_second()
