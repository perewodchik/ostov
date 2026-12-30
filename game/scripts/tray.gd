class_name Tray
extends PanelContainer
# Лоток внизу: девять ящиков с частями и ящик с красками.

signal taken(look: int, tile: Tile, at: Vector2)
signal coat_wanted
signal opened(drawer: int)

const PAINT := 9
## Какая часть нарисована на ящике.
const FACES := [0, 7, 15, 22, 25, 31, 38, 40, 43]
const NAMES := ["Глаза", "Рты", "Уши", "Рога", "Ноги", "Руки", "Стопы и кисти", "Шипы", "Хвосты и плавники", "Краски"]
const COLORS := ["#f4ead8", "#d8cdb8", "#a79a86", "#5f5a55", "#2a2a33", "#7a4a2c", "#b0713a", "#e0a03a", "#f2cf4a", "#c9d24a", "#7fae3f", "#3d7d4a", "#1f5a55", "#2f9a94", "#58c8c0", "#7fb6e6", "#3f73c4", "#27407e", "#5a3a8c", "#9a5ac0", "#d86aa8", "#e8536a", "#c23a30", "#7c1f2a"]

var body: Sculptor
var drawer := -1
var over: Control # слой для подписей поверх всего
var _tabs: Array[RoundButton] = []
var _row := HBoxContainer.new()
var _tag := Look.hand("", 22)
var _sync: Array[Callable] = []
var _pots: Control


func _ready() -> void:
	add_theme_stylebox_override("panel", Look.paper(0.95, 14.0, 30))
	var all := VBoxContainer.new()
	all.add_theme_constant_override("separation", 10)
	add_child(all)
	var tabs := HBoxContainer.new()
	tabs.alignment = BoxContainer.ALIGNMENT_CENTER
	tabs.add_theme_constant_override("separation", 8)
	for i in NAMES.size():
		if i == PAINT:
			var gap := Control.new()
			gap.custom_minimum_size.x = 14
			tabs.add_child(gap)
		var b := RoundButton.new(56)
		b.flat = true
		if i == PAINT:
			b.icon = "drop"
		else:
			b.picture = Look.thumb("part%02d" % FACES[i])
			b.zoom = 0.86
		b.pressed.connect(open.bind(i))
		b.hovered.connect(func(on: bool) -> void: tag(NAMES[i] if on else "", b))
		_tabs.append(b)
		tabs.add_child(b)
	all.add_child(tabs)
	_row.alignment = BoxContainer.ALIGNMENT_CENTER
	_row.add_theme_constant_override("separation", 10)
	_row.custom_minimum_size = Vector2(1000, 112)
	all.add_child(_row)
	var paper := Look.paper(0.97, 10, 12)
	paper.content_margin_top = 2
	paper.content_margin_bottom = 4
	paper.shadow_size = 5
	_tag.add_theme_stylebox_override("normal", paper)
	_tag.visible = false
	_tag.mouse_filter = MOUSE_FILTER_IGNORE
	over.add_child(_tag)
	open(0)


## Подпись над клеткой.
func tag(text: String, at: Control) -> void:
	_tag.visible = text != ""
	if text:
		_tag.text = text
		_tag.reset_size()
		var r := at.get_global_rect()
		_tag.position = Vector2(r.get_center().x - _tag.size.x * 0.5, r.position.y - _tag.size.y - 12)


func open(i: int) -> void:
	if i == drawer:
		return
	drawer = i
	opened.emit(i)
	for k in _tabs.size():
		_tabs[k].on = k == i
	for c in _row.get_children():
		_row.remove_child(c)
		c.queue_free()
	_sync.clear()
	_tag.visible = false
	if i == PAINT:
		_paints()
	else:
		for look in Sculptor.designs():
			if Sculptor.design_group(look) == i:
				_part(look)
	# ящик выезжает
	for k in _row.get_child_count():
		var c: Control = _row.get_child(k)
		c.modulate.a = 0.0
		var t := create_tween()
		t.tween_interval(0.018 * k)
		t.tween_property(c, "modulate:a", 1.0, 0.14)


func _part(look: int) -> void:
	var t := Tile.new(Look.thumb("part%02d" % look), Look.part_name(look))
	t.name = "part%d" % look
	t.taken.connect(func(at: Vector2) -> void:
		_tag.visible = false
		taken.emit(look, t, at))
	# почему деталь не берётся, видно сразу, а не после десятой попытки
	t.hovered.connect(func(on: bool) -> void:
		var full := "Уже шесть пар рук и ног, больше не поместится" if Sculptor.design_group(look) in [4, 5] and body.parts() < 48 else "Уже 48 деталей, больше не поместится"
		tag("" if not on else full if t.off else t.title, t))
	_sync.append(func() -> void: t.off = not body.room_for(look))
	_row.add_child(t)


## Образец: навёл, и зверь его примеряет; нажал, и он остался.
func _sample(b: Control, what: String, i: int, name_: String) -> void:
	b.hovered.connect(func(on: bool) -> void:
		tag(name_ if on else "", b)
		if on:
			body.grab()
			body.dye(what, i, Color.BLACK)
		else:
			body.revert())
	var keep := func(_at := Vector2.ZERO) -> void:
		body.dye(what, i, Color.BLACK)
		body.release()
		body.grab()
	if b is Tile:
		b.taken.connect(keep)
	else:
		b.pressed.connect(keep)


func _paints() -> void:
	for i in 3:
		var t := Tile.new(Look.thumb("cover%d" % i), "", 92)
		t.size_flags_vertical = SIZE_SHRINK_CENTER
		t.name = "cover%d" % i
		_sample(t, "cover", i, ["Гладкая кожа", "Чешуя", "Шерсть"][i])
		_sync.append(func() -> void: t.on = body.hide().cover == i)
		_row.add_child(t)
	_gap()
	for i in 4:
		var t := Tile.new(Look.thumb("pattern%d" % i), "", 92)
		t.size_flags_vertical = SIZE_SHRINK_CENTER
		t.name = "pattern%d" % i
		_sample(t, "pattern", i, ["Без узора", "Полосы", "Пятна", "Сетка"][i])
		_sync.append(func() -> void: t.on = body.hide().pattern == i)
		_row.add_child(t)
	_gap()
	var grid := GridContainer.new()
	grid.columns = 4
	grid.size_flags_vertical = SIZE_SHRINK_CENTER
	grid.add_theme_constant_override("h_separation", 4)
	grid.add_theme_constant_override("v_separation", 4)
	var all := Sculptor.palettes()
	for i in all.size() / 4:
		var b := RoundButton.new(52)
		b.flat = true
		b.name = "palette%d" % i
		b.paint = all.slice(i * 4, i * 4 + 4)
		_sample(b, "palette", i, "")
		grid.add_child(b)
	_row.add_child(grid)
	_gap()
	var pots := GridContainer.new()
	pots.columns = 2
	pots.size_flags_vertical = SIZE_SHRINK_CENTER
	pots.add_theme_constant_override("h_separation", 4)
	pots.add_theme_constant_override("v_separation", 4)
	for w: Array in [["back", "Спина"], ["belly", "Живот"], ["mark", "Узор"], ["accent", "Яркие места"]]:
		var b := RoundButton.new(52)
		b.flat = true
		b.name = "pot_" + w[0]
		b.hovered.connect(func(on: bool) -> void: tag(w[1] if on else "", b))
		b.pressed.connect(func() -> void: _colors(w[0], b))
		_sync.append(func() -> void:
			b.paint = PackedColorArray([body.hide()[w[0]]])
			b.queue_redraw())
		pots.add_child(b)
	_row.add_child(pots)
	var more := RoundButton.new(48)
	more.icon = "tune"
	more.flat = true
	more.pressed.connect(func() -> void: coat_wanted.emit())
	more.hovered.connect(func(on: bool) -> void: tag("Подстроить" if on else "", more))
	_row.add_child(more)


func _gap() -> void:
	var g := Control.new()
	g.custom_minimum_size.x = 14
	_row.add_child(g)


## Готовые краски для одной баночки.
func _colors(what: String, at: Control) -> void:
	swatches(at, func(c: Color) -> void: body.dye(what, 0, c))


## Веер красок над кнопкой: навёл, примерил; нажал, оставил.
func swatches(at: Control, use: Callable) -> void:
	close_swatches()
	_pots = Control.new()
	_pots.set_anchors_and_offsets_preset(PRESET_FULL_RECT)
	_pots.gui_input.connect(func(e: InputEvent) -> void:
		if e is InputEventMouseButton and e.pressed:
			close_swatches())
	over.add_child(_pots)
	var paper := PanelContainer.new()
	paper.add_theme_stylebox_override("panel", Look.paper(1.0, 12, 20))
	var g := GridContainer.new()
	g.columns = 8
	g.add_theme_constant_override("h_separation", 2)
	g.add_theme_constant_override("v_separation", 2)
	for k in COLORS.size():
		var c := Color(COLORS[k])
		var b := RoundButton.new(42)
		b.flat = true
		b.name = "color%d" % k
		b.paint = PackedColorArray([c])
		b.hovered.connect(func(on: bool) -> void:
			if on:
				use.call(c))
		b.pressed.connect(func() -> void:
			use.call(c)
			body.release()
			close_swatches())
		g.add_child(b)
	paper.add_child(g)
	_pots.add_child(paper)
	paper.reset_size()
	var r := at.get_global_rect()
	paper.position = Vector2(clampf(r.get_center().x - paper.size.x * 0.5, 10, get_viewport_rect().size.x - paper.size.x - 10), maxf(r.position.y - paper.size.y - 14, 10))
	body.grab()


func close_swatches() -> void:
	if _pots:
		body.revert()
		_pots.queue_free()
		_pots = null


func _process(_dt: float) -> void:
	for f in _sync:
		f.call()
