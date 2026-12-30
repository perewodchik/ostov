class_name Bench
extends VBoxContainer
# Стол скульптора: четыре вкладки ручек. Всё, что здесь крутят, сразу видно на звере и уходит соседу.

const WIDE := 342.0
const TABS := ["Тело", "Голова", "Ноги и руки", "Окрас"]
const ENDS := ["Лапы", "Копыта", "Руки"]

var body: Sculptor
var tab := -1
var limb := 0

var _facts := Look.note("", 16)
var _tabs: Array[Button] = []
var _scroll := ScrollContainer.new()
var _rows := VBoxContainer.new()
var _sync: Array[Callable] = []
var _held := false
var _limbs := PackedInt32Array()
var _undo: Button
var _redo: Button


func _ready() -> void:
	add_theme_constant_override("separation", 7)
	add_child(Look.hand("Мастерская", 32))
	add_child(_facts)
	var row := GridContainer.new()
	row.columns = 2
	row.add_theme_constant_override("h_separation", 6)
	row.add_theme_constant_override("v_separation", 6)
	for i in TABS.size():
		var b := Look.press(TABS[i], open.bind(i))
		b.toggle_mode = true
		b.size_flags_horizontal = SIZE_EXPAND_FILL
		_tabs.append(b)
		row.add_child(b)
	add_child(row)
	_scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	_scroll.custom_minimum_size = Vector2(WIDE, 120)
	_rows.size_flags_horizontal = SIZE_EXPAND_FILL
	_rows.add_theme_constant_override("separation", 5)
	# справа место под полосу прокрутки
	var pad := MarginContainer.new()
	pad.add_theme_constant_override("margin_right", 12)
	pad.size_flags_horizontal = SIZE_EXPAND_FILL
	pad.add_child(_rows)
	_scroll.add_child(pad)
	add_child(_scroll)
	var last := HBoxContainer.new()
	_undo = Look.press("Отменить", func() -> void: body.undo())
	_redo = Look.press("Вернуть", func() -> void: body.redo())
	for b: Button in [_undo, _redo]:
		b.size_flags_horizontal = SIZE_EXPAND_FILL
		last.add_child(b)
	add_child(last)
	open(0)


## Открывает вкладку. `which`: пара конечностей, если открыли её щелчком по зверю.
func open(i: int, which := -1) -> void:
	if which >= 0:
		limb = which
	tab = i
	for k in _tabs.size():
		_tabs[k].set_pressed_no_signal(k == i)
	_fill()


func _fill() -> void:
	_let_go()
	for c in _rows.get_children():
		_rows.remove_child(c)
		c.queue_free()
	_sync.clear()
	if body == null:
		return
	_limbs = body.limbs()
	limb = clampi(limb, 0, maxi(_limbs.size() - 1, 0))
	[_body_tab, _head_tab, _limb_tab, _coat_tab][tab].call()
	_fit.call_deferred()


func _fit() -> void:
	# вкладка растёт по содержимому, но не вылезает за экран
	var room := get_viewport_rect().size.y - 330.0
	_scroll.custom_minimum_size.y = clampf(_rows.get_combined_minimum_size().y, 60.0, maxf(room, 140.0))


func _body_tab() -> void:
	_slider("Сухое или рыхлое", "body.tone")
	_title("Начать с готового")
	var row := _line()
	for i in 3:
		_grow(row, Look.press(["Пушистый", "Чешуйчатый", "Рогатый"][i], func() -> void: body.preset(i)), 15)
	_rows.add_child(Look.press("Удиви меня", func() -> void: body.surprise(randi())))
	_rows.add_child(Look.note("Спину, живот, бока, шею и хвост тяни мышью прямо на звере."))


func _head_tab() -> void:
	_slider("Размер", "head.size")
	_slider("Наклон", "head.pitch")
	_slider("Ширина черепа", "head.wide")
	_slider("Длина морды", "head.snout")
	_slider("Нос", "head.muzzle")
	_slider("Челюсть", "head.jaw")
	_slider("Пасть открыта", "head.gape")
	_slider("Зубы", "head.teeth")
	_title("Глаза")
	_slider("Размер", "head.eye")
	_slider("По бокам", "head.eye_side")
	_slider("Надбровья", "head.brow")
	_choice(["Круглый", "Щель", "Полоса"], "head.pupil")
	_color("Цвет", "head.iris")
	_title("Уши и рога")
	_slider("Уши", "head.ear")
	_slider("Ширина ушей", "head.ear_wide")
	_slider("Опустить уши", "head.ear_low")
	_slider("Рога", "head.horn")
	_slider("Изгиб рогов", "head.horn_curl")


func _limb_tab() -> void:
	var pairs := _line()
	for i in _limbs.size():
		var b := Look.press("%d. %s" % [i + 1, ENDS[_limbs[i]]], open.bind(2, i))
		b.toggle_mode = true
		b.set_pressed_no_signal(i == limb)
		_grow(pairs, b, 15)
	if _limbs.size() < 4:
		_title("Добавить пару")
		var more := _line()
		for i in 3:
			_grow(more, Look.press(ENDS[i], func() -> void:
				if body.add_limb(i):
					open(2, body.limbs().size() - 1)), 15)
	var k := "limb%d." % limb
	var hand := _limbs[limb] == 2
	_title("Пара %d" % (limb + 1))
	_choice(ENDS, k + "end", [2] if body.last_leg(limb) else [])
	_slider("Место на теле", k + "at")
	_slider("Мышцы", k + "thick")
	_slider("Запястье" if hand else "Щиколотка", k + "thin")
	if hand:
		_slider("Длина", k + "len")
	_slider("Кисть" if hand else "Стопа", k + "foot")
	if _limbs[limb] != 1:
		_choice(["2", "3", "4", "5"], k + "toes", [0] if hand else [], 2, "Пальцы")
		_slider("Когти", k + "claw")
	_slider("Выпрямить", k + "straight")
	if not hand:
		_slider("На носочки", k + "heel")
		_slider("Плюсна", k + "meta")
		_slider("Расставить", k + "sprawl")
		_choice(["Колено назад", "Колено вперёд"], k + "hind")
	if not body.last_leg(limb):
		_rows.add_child(Look.press("Убрать эту пару", func() -> void: body.drop_limb(limb)))


func _coat_tab() -> void:
	_choice(["Кожа", "Чешуя", "Шерсть"], "hide.cover")
	var grain := _slider("", "hide.grain")
	var crest := _slider("", "hide.crest")
	_sync.append(func() -> void:
		var c := body.choice("hide.cover")
		grain.text = ["Складки", "Размер чешуек", "Длина шерсти"][c]
		crest.text = "Грива" if c == 2 else "Гребень")
	_slider("Блеск", "hide.gloss")
	_title("Рисунок")
	_choice(["Нет", "Полосы", "Пятна", "Сетка"], "hide.pattern")
	_slider("Размер", "hide.scale")
	_slider("Заметность", "hide.contrast")
	_title("Краски")
	var all := Sculptor.palettes()
	var grid := GridContainer.new()
	grid.columns = 8
	grid.add_theme_constant_override("h_separation", 5)
	for i in all.size() / 4:
		var b := Look.press("", func() -> void: body.palette(i))
		b.custom_minimum_size = Vector2(36, 36)
		b.draw.connect(func() -> void:
			var r := Rect2(Vector2.ZERO, b.size).grow(-3)
			b.draw_rect(Rect2(r.position, Vector2(r.size.x, r.size.y * 0.5)), all[i * 4])
			b.draw_rect(Rect2(r.position + Vector2(0, r.size.y * 0.5), Vector2(r.size.x, r.size.y * 0.5)), all[i * 4 + 1])
			b.draw_rect(Rect2(r.position + Vector2(0, r.size.y * 0.32), Vector2(r.size.x, r.size.y * 0.18)), all[i * 4 + 3])
			b.draw_circle(r.position + r.size * Vector2(0.72, 0.24), 4.5, all[i * 4 + 2]))
		grid.add_child(b)
	_rows.add_child(grid)
	_color("Спина", "hide.back")
	_color("Живот", "hide.belly")
	_color("Рисунок", "hide.mark")
	_color("Яркие места", "hide.accent")


func _title(text: String) -> void:
	_rows.add_child(Look.hand(text, 20, Look.PENCIL))


func _line() -> HBoxContainer:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 5)
	_rows.add_child(row)
	return row


func _grow(row: HBoxContainer, b: Button, size: int) -> void:
	b.size_flags_horizontal = SIZE_EXPAND_FILL
	b.add_theme_font_size_override("font_size", size)
	row.add_child(b)


func _hold() -> void:
	_held = true
	body.grab()


func _let_go() -> void:
	if _held:
		_held = false
		body.release()


func _slider(text: String, key: String) -> Label:
	var row := _line()
	var name_ := Look.note(text, 15)
	name_.custom_minimum_size = Vector2(142, 0)
	name_.autowrap_mode = TextServer.AUTOWRAP_OFF
	row.add_child(name_)
	var s := HSlider.new()
	s.name = key.replace(".", "_")
	s.max_value = 1.0
	s.step = 0.005
	s.focus_mode = FOCUS_NONE
	# колесо над ползунком листает вкладку, а не портит зверя
	s.scrollable = false
	s.custom_minimum_size = Vector2(0, 25)
	s.size_flags_horizontal = SIZE_EXPAND_FILL
	s.drag_started.connect(_hold)
	s.drag_ended.connect(func(_c: bool) -> void: _let_go())
	s.value_changed.connect(func(v: float) -> void: body.turn(key, v))
	row.add_child(s)
	_sync.append(func() -> void:
		if not _held:
			s.set_value_no_signal(body.knob(key)))
	return name_


## `shift`: чему равен первый вариант.
func _choice(names: Array, key: String, off := [], shift := 0, text := "") -> void:
	var row := _line()
	if text:
		var name_ := Look.note(text, 15)
		name_.custom_minimum_size = Vector2(142, 0)
		row.add_child(name_)
	var all: Array[Button] = []
	for i in names.size():
		var b := Look.press(names[i], func() -> void: body.choose(key, i + shift))
		b.toggle_mode = true
		b.disabled = i in off
		all.append(b)
		_grow(row, b, 15)
	_sync.append(func() -> void:
		var now := body.choice(key) - shift
		for i in all.size():
			all[i].set_pressed_no_signal(i == now))


func _color(text: String, key: String) -> void:
	var row := _line()
	var name_ := Look.note(text, 15)
	name_.custom_minimum_size = Vector2(142, 0)
	row.add_child(name_)
	var b := ColorPickerButton.new()
	b.focus_mode = FOCUS_NONE
	b.edit_alpha = false
	b.custom_minimum_size = Vector2(0, 28)
	b.size_flags_horizontal = SIZE_EXPAND_FILL
	var p := b.get_picker()
	p.presets_visible = false
	p.sampler_visible = false
	p.color_modes_visible = false
	p.sliders_visible = false
	p.hex_visible = false
	p.picker_shape = ColorPicker.SHAPE_HSV_WHEEL
	b.get_popup().about_to_popup.connect(_hold)
	b.popup_closed.connect(_let_go)
	b.color_changed.connect(func(c: Color) -> void: body.paint(key, c))
	row.add_child(b)
	_sync.append(func() -> void:
		if not _held:
			b.color = body.color(key))


func _process(_dt: float) -> void:
	if body == null:
		return
	if body.limbs() != _limbs and not _held:
		_fill()
	for f in _sync:
		f.call()
	var m := body.measures()
	_facts.text = "%s м в длину, %d кг" % [("%.1f" % m.x).replace(".", ","), roundi(m.z)]
	_undo.disabled = not body.can_undo()
	_redo.disabled = not body.can_redo()
