class_name Hud
extends CanvasLayer

signal simple_changed(on: bool)
signal walk_wanted(on: bool)

var net: Net
var body: Sculptor
var editor := Editor.new()
var tray := Tray.new()
var card := Card.new()

var _fps := Look.hand("", 22)
var _quality := Button.new()
var _simple := false
var _net_card: PanelContainer
var _gear_card: PanelContainer
var _net_box := VBoxContainer.new()
var _undo: RoundButton
var _redo: RoundButton
var _tip := Look.hand("", 21)
var _sheet := [] # всё, что нужно только за лепкой
var _keys := Look.hand("WASD бежать     Shift рывок     Ctrl шагом     Пробел прыжок     Tab обратно к лепке", 24, Look.PAPER)
var _keys_left := 0.0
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
	var over := Control.new()
	over.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	over.mouse_filter = Control.MOUSE_FILTER_IGNORE
	over.z_index = 10
	editor.over = over
	editor.tray = tray
	tray.over = over
	tray.body = body
	card.body = body
	root.add_child(editor)
	root.add_child(tray)
	root.add_child(over)
	tray.set_anchors_and_offsets_preset(Control.PRESET_CENTER_BOTTOM, Control.PRESET_MODE_MINSIZE, 16)
	tray.grow_horizontal = Control.GROW_DIRECTION_BOTH
	tray.grow_vertical = Control.GROW_DIRECTION_BEGIN
	tray.taken.connect(editor.take)
	tray.opened.connect(editor.look_for)
	tray.coat_wanted.connect(func() -> void:
		editor.select(-1)
		card.show_coat())

	# слева вверху: назад, вперёд, готовые звери и случай
	var left := _bar(root, Control.PRESET_TOP_LEFT)
	_undo = _round(left, "undo", back)
	_redo = _round(left, "redo", forth)
	_space(left)
	for i in 3:
		var b := _round(left, "", func() -> void:
			_fresh()
			body.preset(i)
			_refit())
		b.picture = Look.thumb("beast%d" % i)
		b.zoom = 0.92
		b.name = "beast%d" % i
	_round(left, "dice", func() -> void:
		_fresh()
		body.surprise(randi())
		_refit())

	_space(left)
	_round(left, "paw", func() -> void: walk_wanted.emit(true)).tip = "Tab"

	# справа вверху: сосед по сети и картинка
	var right := _bar(root, Control.PRESET_TOP_RIGHT)
	var house := _round(right, "net", func() -> void: _toggle(_net_card))
	var gear := _round(right, "gear", func() -> void: _toggle(_gear_card))
	net.players_changed.connect(func() -> void: house.on = net.players() > 1)
	# число кадров всегда на виду, мелко под шестерёнкой
	_fps.add_theme_color_override("font_color", Look.PAPER)
	_fps.add_theme_color_override("font_shadow_color", Color(Look.INK, 0.9))
	_fps.add_theme_constant_override("shadow_offset_y", 1)
	_fps.autowrap_mode = TextServer.AUTOWRAP_OFF
	_fps.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	_fps.mouse_filter = Control.MOUSE_FILTER_IGNORE
	root.add_child(_fps)
	_fps.set_anchors_and_offsets_preset(Control.PRESET_TOP_RIGHT, Control.PRESET_MODE_MINSIZE, 20)
	_fps.offset_top = 74
	_fps.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	gear.name = "gear"
	house.name = "house"
	_net_card = _paper(root, 340)
	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", 8)
	box.add_child(Look.hand("Играть вместе", 28))
	_net_box.add_theme_constant_override("separation", 8)
	box.add_child(_net_box)
	_net_card.add_child(box)
	_gear_card = _paper(root, 220)
	var more := VBoxContainer.new()
	_quality = Look.press("", func() -> void:
		_simple = not _simple
		simple_changed.emit(_simple)
		_name_quality())
	_name_quality()
	more.add_child(_quality)
	_gear_card.add_child(more)

	# карточка выбранной части
	root.add_child(card)
	card.set_anchors_and_offsets_preset(Control.PRESET_CENTER_RIGHT, Control.PRESET_MODE_MINSIZE, 20)
	card.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	card.grow_vertical = Control.GROW_DIRECTION_BOTH
	card.throw_wanted.connect(editor.throw_away)
	card.tint_wanted.connect(func(at: Control) -> void: tray.swatches(at, func(c: Color) -> void: body.set_tint(card.part, c)))
	editor.selected.connect(card.show_part)

	# одна строка подсказки над лотком, только когда она к месту
	var paper := Look.paper(0.92, 12, 14)
	paper.content_margin_top = 3
	paper.content_margin_bottom = 5
	paper.shadow_size = 5
	_tip.add_theme_stylebox_override("normal", paper)
	_tip.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_tip.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	root.add_child(_tip)
	_tip.modulate.a = 0.0

	_keys.add_theme_color_override("font_shadow_color", Color(Look.INK, 0.9))
	_keys.add_theme_constant_override("shadow_offset_y", 1)
	_keys.add_theme_constant_override("shadow_outline_size", 5)
	_keys.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_keys.mouse_filter = Control.MOUSE_FILTER_IGNORE
	root.add_child(_keys)
	_keys.set_anchors_and_offsets_preset(Control.PRESET_CENTER_BOTTOM, Control.PRESET_MODE_MINSIZE, 34)
	_keys.grow_horizontal = Control.GROW_DIRECTION_BOTH
	_keys.modulate.a = 0.0
	_sheet = [editor, tray, left, right, over]

	net.games_changed.connect(refresh_net)
	net.players_changed.connect(refresh_net)
	net.left.connect(func(why: String) -> void:
		_message = why
		_net_card.visible = _net_card.visible or why != ""
		refresh_net())
	refresh_net()


## Убирает лоток и кнопки, пока зверь бегает. Клавиши напоминает первые секунды.
func walking(on: bool) -> void:
	_fresh()
	for p: PanelContainer in [_net_card, _gear_card]:
		p.visible = false
	for c: Control in _sheet:
		c.visible = not on
	_keys_left = 7.0 if on else 0.0


func _bar(root: Control, where: Control.LayoutPreset) -> HBoxContainer:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 6)
	row.mouse_filter = Control.MOUSE_FILTER_IGNORE
	root.add_child(row)
	row.set_anchors_and_offsets_preset(where, Control.PRESET_MODE_MINSIZE, 16)
	if where == Control.PRESET_TOP_RIGHT:
		row.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	return row


func _round(row: Control, icon: String, act: Callable) -> RoundButton:
	var b := RoundButton.new(58)
	b.icon = icon
	b.name = icon if icon else "b"
	b.pressed.connect(act)
	row.add_child(b)
	return b


func _space(row: Control) -> void:
	var gap := Control.new()
	gap.custom_minimum_size.x = 12
	gap.mouse_filter = Control.MOUSE_FILTER_IGNORE
	row.add_child(gap)


func _paper(root: Control, width: float) -> PanelContainer:
	var p := PanelContainer.new()
	p.custom_minimum_size.x = width
	p.visible = false
	root.add_child(p)
	p.set_anchors_and_offsets_preset(Control.PRESET_TOP_RIGHT, Control.PRESET_MODE_MINSIZE, 16)
	p.offset_top = 102
	p.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	return p


func _toggle(which: PanelContainer) -> void:
	for p: PanelContainer in [_net_card, _gear_card]:
		p.visible = p == which and not p.visible


## Другой зверь на столе: прежний выбор ни к чему.
func _fresh() -> void:
	editor.let_go()
	editor.select(-1)


## Новый зверь может быть вдвое выше прежнего: дождаться его и отойти.
func _refit() -> void:
	await editor.view.changed
	editor.look_whole()


func back() -> void:
	_fresh()
	body.undo()


func forth() -> void:
	_fresh()
	body.redo()


## Что сказать прямо сейчас. Пусто, если и так понятно.
func _hint() -> String:
	match editor.mode:
		Editor.CARRY:
			if editor._look >= 0 and not editor._landed:
				return "Неси на зверя"
			return "Shift: только с одной стороны" if editor._landed else "Отпусти, и часть исчезнет"
		Editor.END:
			return "Приложи к ноге или руке" if editor._limb < 0 else ""
		Editor.IDLE:
			if editor._grip.begins_with("node"):
				return "Тяни: изогнуть.  Колесо: толще, тоньше"
			if editor._grip.begins_with("joint"):
				return "Тяни сустав.  Колесо: толще, тоньше"
			if editor._grip == "tip":
				return "Тяни: повернуть и вырастить"
			if editor._grip == "ring":
				return "Крути кольцо"
	return ""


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


func _process(dt: float) -> void:
	_keys_left -= dt
	_keys.modulate.a = move_toward(_keys.modulate.a, 1.0 if _keys_left > 0.0 else 0.0, dt * 2.0)
	_fps.text = "%d кадров/с" % Engine.get_frames_per_second()
	_undo.disabled = not body.can_undo()
	_redo.disabled = not body.can_redo()
	_undo.queue_redraw()
	_redo.queue_redraw()
	var say := _hint() if tray.visible else ""
	if say:
		_tip.text = say
		_tip.reset_size()
		_tip.position = Vector2((_tip.get_viewport_rect().size.x - _tip.size.x) * 0.5, tray.position.y - _tip.size.y - 12)
	_tip.modulate.a = move_toward(_tip.modulate.a, 1.0 if say else 0.0, dt * 6.0)
