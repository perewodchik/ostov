class_name Tray
extends Control
# Левая сторона: столбик групп и живые детали одной группы. Тот же столбик для красок.

signal taken(look: int, tile: Tile, at: Vector2)
signal opened(drawer: int)

const PAINT := 10
const PATTERN := 11
const DYES := 12
const SETS := 13
const ICONS := ["eye", "mouth", "ear", "horn", "leg", "hand", "foot", "spike", "tail", "plume", "cover", "stripe", "drop", "set"]
const NAMES := ["Глаза", "Рот", "Уши", "Рога", "Ноги", "Руки", "Стопы и кисти", "Шипы и панцири", "Хвосты", "Перья и гривы", "Покров", "Рисунок", "Цвета", "Готовые"]
const COLORS := ["#f4ead8", "#d8cdb8", "#a79a86", "#6b5646", "#3a3a40", "#1c202c",
	"#7a4a2c", "#b0713a", "#ec7028", "#e9b23c", "#f2cf4a", "#c9d24a",
	"#7fae3f", "#3d7d4a", "#1f5a55", "#2f9a94", "#58c8c0", "#7fb6e6",
	"#3f73c4", "#27407e", "#5a3a8c", "#9a5ac0", "#d86aa8", "#c23a30"]
const POTS := [["back", "Спина"], ["belly", "Живот"], ["accent", "Гребень"], ["mark", "Метки"]]
const WIDE := 580.0
## Длинные лапы на полке крупнее круглых глаз.
const BOX := {4: 200.0, 5: 176.0, 7: 184.0, 8: 160.0, 9: 176.0}
const X := [250.0, 434.0]

var body: Sculptor
var diary: Diary
var drawer := -1
var shelf := Shelf.new()
var _tabs: Array[RoundButton] = []
var _row := Control.new()
var _title := Look.over(Look.word("", Look.BIG, Look.PAPER, true))
var _tag := Look.over(Look.word("", Look.MID, Look.SOFT))
var _sync: Array[Callable] = []
var _pot := 0
var _last := [0, PAINT] # что было открыто в лепке и в красках


func _ready() -> void:
	set_anchors_and_offsets_preset(PRESET_LEFT_WIDE)
	offset_right = WIDE
	custom_minimum_size.x = WIDE
	mouse_filter = MOUSE_FILTER_IGNORE
	shelf.body = body
	for c: Control in [shelf, _row]:
		c.mouse_filter = MOUSE_FILTER_IGNORE
		add_child(c)
	_row.name = "row"
	for i in ICONS.size():
		var b := RoundButton.new(76)
		b.icon = ICONS[i]
		b.glyph = 46
		b.line = "left"
		b.name = "tab%d" % i
		b.pressed.connect(open.bind(i))
		b.hovered.connect(func(on: bool) -> void:
			_title.text = NAMES[i] if on else NAMES[drawer]
			_title.add_theme_color_override("font_color", Look.SOFT if on and i != drawer else Look.PAPER))
		_tabs.append(b)
		add_child(b)
	add_child(_title)
	add_child(_tag)
	_title.position = Vector2(168, 54)
	_tag.position = Vector2(168, 114)
	resized.connect(_fit)
	open(0)


## Высота экрана бывает разной: столбик и полка всегда посередине.
func _fit() -> void:
	shelf.position = Vector2(120, 110)
	shelf.size = Vector2(WIDE - 120, size.y - 110)
	_row.size = size
	var from := PAINT if painting() else 0
	var list := _tabs.slice(from) if painting() else _tabs.slice(0, PAINT)
	for i in _tabs.size():
		_tabs[i].visible = (i >= PAINT) == painting()
	for i in list.size():
		list[i].size = list[i].custom_minimum_size
		list[i].position = Vector2(76 - 38, size.y * 0.5 + 84.0 * (i - (list.size() - 1) * 0.5) - 38)


func painting() -> bool:
	return drawer >= PAINT


## Лепить или красить: открывает то, что там было открыто в прошлый раз.
func turn(paint: bool) -> void:
	if paint != painting():
		open(_last[1 if paint else 0])


## В дневнике новое: набор красок мог прибавиться.
func refresh() -> void:
	if drawer == SETS:
		drawer = -1
		open(SETS)


## Имя того, на что навели: строкой под заголовком.
func tag(text: String) -> void:
	_tag.text = text


func open(i: int) -> void:
	if i == drawer:
		return
	drawer = i
	_last[1 if painting() else 0] = i
	opened.emit(i)
	for k in _tabs.size():
		_tabs[k].on = k == i
	for c in _row.get_children():
		_row.remove_child(c)
		c.queue_free()
	_sync.clear()
	tag("")
	_title.text = NAMES[i]
	_title.add_theme_color_override("font_color", Look.PAPER)
	_fit()
	match i:
		PAINT: _covers()
		PATTERN: _patterns()
		DYES: _dyes(size.y * 0.5 - 230.0, COLORS.size())
		SETS: _sets()
		_: _parts(i)


func _parts(i: int) -> void:
	var list := Array(range(Sculptor.designs())).filter(func(l: int) -> bool: return Sculptor.design_group(l) == i)
	var rows := ceili(list.size() / 2.0)
	var step := minf(206.0, (size.y - 256.0) / rows)
	var y := size.y * 0.5 - step * (rows - 1) * 0.5 + 22.0
	var tiles := {}
	for k in list.size():
		tiles[list[k]] = _part(list[k], Vector2(X[k % 2], y + step * (k / 2)))
	shelf.lay(tiles, BOX.get(i, 146.0))
	# остальные группы полка построит заранее, когда руки свободны
	shelf.later(Array(range(Sculptor.designs())))


func _part(look: int, at: Vector2) -> Tile:
	var t := Tile.new(Look.part_name(look))
	t.name = "part%d" % look
	t.position = at - t.size * 0.5
	t.taken.connect(func(where: Vector2) -> void:
		tag("")
		taken.emit(look, t, where))
	# почему деталь не берётся, видно сразу, а не после десятой попытки
	t.hovered.connect(func(on: bool) -> void:
		var full := "Больше шести пар лап не поместится" if Sculptor.design_group(look) in [4, 5] and body.parts() < 48 else "Больше 48 деталей не поместится"
		tag("" if not on else diary.hint(look) if t.locked else full if t.off else t.title))
	t.refused.connect(func() -> void: tag(diary.hint(look)))
	_sync.append(func() -> void:
		t.locked = diary.locked(look)
		t.off = not t.locked and not body.room_for(look))
	t.locked = diary.locked(look)
	_row.add_child(t)
	return t


## Образец: навёл, и зверь его примеряет; нажал, и он остался.
func _sample(b: Control, what: String, i: int, c := Color.BLACK) -> void:
	b.hovered.connect(func(on: bool) -> void:
		if on:
			body.grab()
			body.dye(what, i, c)
		else:
			body.revert())
	var keep := func(_at := Vector2.ZERO) -> void:
		body.dye(what, i, c)
		body.release()
		body.grab()
	if b is Tile:
		b.taken.connect(keep)
	else:
		b.pressed.connect(keep)


func _blob(what: String, i: int, label: String, at: Vector2, is_on: Callable) -> Tile:
	var t := Tile.new(label, 190)
	t.name = "%s%d" % [what, i]
	t.label = label
	t.position = at - t.size * 0.5
	_sample(t, what, i)
	_sync.append(func() -> void: t.on = is_on.call(i))
	_row.add_child(t)
	return t


func _covers() -> void:
	var tiles := {}
	var y := size.y * 0.5 - 250.0
	for i in 3:
		tiles[Shelf.COVER + i] = _blob("cover", i, ["Гладкая кожа", "Чешуя", "Шерсть"][i], Vector2(X[i % 2], y + 216 * (i / 2)), func(k: int) -> bool: return body.hide().cover == k)
	shelf.lay(tiles, 172)
	# покров точнее: длина шерсти, блеск, грива
	for k: int in [0, 2, 3]:
		var d := _dial(["", "", "Блеск", "Грива"][k], y + [400, 0, 478, 556][k], func() -> float: return body.coat_tune(k), func(v: float) -> void: body.set_coat_tune(k, v))
		if k == 0:
			_sync.append(func() -> void: d.word.text = ["Складки", "Размер чешуи", "Длина шерсти"][body.hide().cover])
		if k == 3:
			_sync.append(func() -> void: d.visible = body.hide().cover == 2)


func _patterns() -> void:
	var tiles := {}
	var y := size.y * 0.5 - 304.0
	for i in 4:
		tiles[Shelf.PATTERN + i] = _blob("pattern", i, ["Гладкий", "Полосы", "Пятна", "Сетка"][i], Vector2(X[i % 2], y + 216 * (i / 2)), func(k: int) -> bool: return body.hide().pattern == k)
	shelf.lay(tiles, 172)
	_pot = 3
	_dyes(y + 400.0, 12, false)
	_dial("Размер рисунка", y + 690.0, func() -> float: return body.coat_tune(1), func(v: float) -> void: body.set_coat_tune(1, v))


func _sets() -> void:
	# последние восемь это окрасы диких видов: открыты тем, кто изучил кость
	var list := range(Sculptor.palettes().size() / 4 - Diary.KINDS)
	for k in Diary.KINDS:
		if diary.studied(k): list.append(Sculptor.palettes().size() / 4 - Diary.KINDS + k)
	var many := list.size()
	var tiles := {}
	var rows := ceili(many / 2.0)
	var step := minf(168.0, (size.y - 250.0) / rows)
	for i in many:
		tiles[Shelf.SET + list[i]] = _blob("palette", list[i], "", Vector2(X[i % 2], size.y * 0.5 + 26.0 + step * (i / 2 - (rows - 1) * 0.5)), func(_k: int) -> bool: return false)
	shelf.lay(tiles, minf(170.0, step * 1.08))


## Четыре места на звере и краски для выбранного.
func _dyes(y: float, many: int, alone := true) -> void:
	if alone:
		shelf.lay({})
	for i in 4:
		var b := RoundButton.new(76)
		b.name = "pot_" + POTS[i][0]
		b.position = Vector2(200 + 100 * i - 38, y - 38)
		b.size = b.custom_minimum_size
		b.pressed.connect(func() -> void: _pot = i)
		_sync.append(func() -> void:
			var c := PackedColorArray([body.hide()[POTS[i][0]]])
			if c != b.paint:
				b.paint = c
				b.queue_redraw()
			if b.on != (_pot == i): b.on = _pot == i)
		_row.add_child(b)
		var l := Look.word(POTS[i][1], 22, Look.SOFT)
		_row.add_child(l)
		l.position = Vector2(200 + 100 * i - l.get_minimum_size().x * 0.5, y + 44)
		_sync.append(func() -> void: l.add_theme_color_override("font_color", Look.PAPER if _pot == i else Look.SOFT))
	palette_grid(_row, Vector2(188, y + 138), 6, many, func() -> String: return POTS[_pot][0], func(c: Color) -> void: body.dye(POTS[_pot][0], 0, c))


## Кружки красок. Навёл, примерил; нажал, оставил.
func palette_grid(on: Control, at: Vector2, columns: int, many: int, _what: Callable, use: Callable) -> void:
	for k in many:
		# половина набора берёт через одну, чтобы остались все оттенки
		var n := k if many == COLORS.size() else k * 2 + (k / 3) % 2
		var c := Color(COLORS[n])
		var b := RoundButton.new(60)
		b.name = "color%d" % n
		b.paint = PackedColorArray([c])
		b.position = at + Vector2(62 * (k % columns), 62 * (k / columns)) - Vector2.ONE * 30
		b.size = b.custom_minimum_size
		b.hovered.connect(func(over: bool) -> void:
			if over:
				body.grab()
				use.call(c)
			else:
				body.revert())
		b.pressed.connect(func() -> void:
			use.call(c)
			body.release()
			body.grab())
		on.add_child(b)


func _dial(text: String, y: float, now: Callable, use: Callable) -> Card.Dial:
	var d := Card.Dial.new(text, 372)
	d.position = Vector2(164, y)
	d.grabbed.connect(func() -> void: body.grab())
	d.moved.connect(func(v: float) -> void: use.call(v))
	d.let_go.connect(func() -> void: body.release())
	_sync.append(func() -> void: d.show_value(now.call()))
	_row.add_child(d)
	return d


func _process(_dt: float) -> void:
	for f in _sync:
		f.call()
