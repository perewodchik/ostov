class_name Hud
extends CanvasLayer
# Слова и кнопки поверх игры. Слева детали (tray.gd), внизу строка про выбранную (card.gd), справа вверху пять значков.

signal quality_wanted
signal walk_wanted(on: bool)

const EDGE := 56.0
const CARD := {tint = "Цвет глаза", tune = "Подстроить", copy = "Сделать ещё одну", trash = "Убрать", toes_minus = "Меньше пальцев", toes_plus = "Больше пальцев"}

var net: Net
var body: Sculptor
var editor := Editor.new()
var tray := Tray.new()
var card := Card.new()
var herd := Herd.new()

var _fps := Look.over(Look.word("", 18, Color(Look.PAPER, 0.62)))
var _quality := Button.new()
var _side := Control.new() # правая колонка: звери, сеть или настройки
var _pages := {}
var _page := ""
var _wash := TextureRect.new()
var _heading := Look.word("", Look.BIG, Look.PAPER, true)
var _net_box := VBoxContainer.new()
var updates: Updates
var weather: Weather
var diary: Diary
var first: FirstSteps
var _said := Look.word("", 32) # короткий ответ на клавишу на берегу
var _said_left := 0.0
var _sky_acts: Array[Button] = []
var _renew: RoundButton # видна, когда новая версия уже скачана
var _version := Look.note("", 21)
var _version_act: Button
var _undo: RoundButton
var _redo: RoundButton
var _icons := {}
var _ways := HBoxContainer.new()
var _under := Look.over(Look.word("", Look.SMALL)) # подпись под значком
var _sculpt: RoundButton
var _dye: RoundButton
var _tip := Look.over(Look.word("", 25))
var _sheet := [] # всё, что нужно только за лепкой
var _keys := KeyStrip.new() # что можно на берегу
var _keys_shade: TextureRect
var _list := KeyStrip.new() # то же в настройках
var _keys_left := 0.0
var _taught := false # внизу не весь список, а слова первых шагов
var _hello := 14.0 # столько секунд в начале подсказывает, как крутить
var _message := ""
var _dusk := ColorRect.new() # мягкая смена студии и берега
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
	tray.body = body
	tray.diary = diary
	herd.diary = diary
	card.body = body
	card.tray = tray
	root.add_child(editor)
	# низ экрана мягко темнеет: слова читаются и на белом мехе
	var low := _shade(root, 300.0, 0.88)
	root.add_child(tray)
	tray.taken.connect(editor.take)
	tray.opened.connect(editor.look_for)

	# строка про выбранную деталь
	root.add_child(card)
	card.set_anchors_and_offsets_preset(Control.PRESET_BOTTOM_LEFT)
	card.position = Vector2(Tray.WIDE + 24, -EDGE - 66)
	card.offset_top = -EDGE - 66
	card.throw_wanted.connect(editor.throw_away)
	card.copy_wanted.connect(editor.copy_part)
	editor.selected.connect(card.show_part)
	# значки у детали без слов: под мышью подпись говорит, что будет
	card.child_entered_tree.connect(func(c: Node) -> void:
		if c is RoundButton and c.name in CARD: _explain(c, CARD[c.name], true))

	# внизу справа: лепить, красить, побегать
	var ways := _ways
	ways.add_theme_constant_override("separation", 26)
	ways.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_sculpt = _word(ways, "sculpt", "Лепить", func() -> void: tray.turn(false))
	_dye = _word(ways, "dye", "Красить", func() -> void:
		editor.select(-1)
		tray.turn(true))
	var run := _word(ways, "paw", "В мир", func() -> void: walk_wanted.emit(true))
	run.solid = true
	run.text = "В мир"
	root.add_child(ways)
	ways.set_anchors_and_offsets_preset(Control.PRESET_BOTTOM_RIGHT, Control.PRESET_MODE_MINSIZE, int(EDGE))
	ways.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	ways.grow_vertical = Control.GROW_DIRECTION_BEGIN

	_column(root)

	# справа вверху
	var right := HBoxContainer.new()
	right.add_theme_constant_override("separation", 4)
	right.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_renew = _word(right, "renew", "Обновить", updates.restart)
	_renew.visible = false
	_undo = _round(right, "undo", "undo", "Отменить", back)
	_redo = _round(right, "redo", "redo", "Вернуть", forth)
	_round(right, "beasts", "beasts", "Звери", func() -> void: turn_page("beasts"))
	_round(right, "diary", "diary", "Дневник", func() -> void: turn_page("diary"))
	_round(right, "house", "people", "Играть вместе", func() -> void: turn_page("house"))
	_round(right, "gear", "menu", "Настройки", func() -> void: turn_page("gear"))
	root.add_child(right)
	right.set_anchors_and_offsets_preset(Control.PRESET_TOP_RIGHT, Control.PRESET_MODE_MINSIZE, int(EDGE) - 14)
	right.grow_horizontal = Control.GROW_DIRECTION_BEGIN
	root.add_child(_under)
	_under.visible = false

	_fps.autowrap_mode = TextServer.AUTOWRAP_OFF
	root.add_child(_fps)
	_fps.set_anchors_and_offsets_preset(Control.PRESET_BOTTOM_LEFT, Control.PRESET_MODE_MINSIZE, 22)
	_fps.grow_vertical = Control.GROW_DIRECTION_BEGIN

	var plate := StyleBoxFlat.new()
	plate.bg_color = Color(Look.NIGHT, Look.PLATE)
	plate.set_corner_radius_all(16)
	plate.set_content_margin_all(12)
	plate.content_margin_left = 22
	plate.content_margin_right = 22
	_said.add_theme_stylebox_override("normal", plate)
	root.add_child(_said)
	_said.modulate.a = 0.0
	root.add_child(_tip)
	_tip.modulate.a = 0.0
	_keys_shade = _shade(root, 150.0, 0.80)
	_keys_shade.modulate.a = 0.0
	_keys_shade.add_child(_keys)
	_keys.set_anchors_and_offsets_preset(Control.PRESET_CENTER_BOTTOM)
	_keys.grow_horizontal = Control.GROW_DIRECTION_BOTH
	_keys.grow_vertical = Control.GROW_DIRECTION_BEGIN
	_keys.offset_bottom = -34
	# слева внизу здоровье и сытость: строка стоит правее
	_keys.offset_left = 140
	_keys.offset_right = 140
	root.add_child(over)
	_dusk.color = Color(Look.NIGHT, 0.0)
	_dusk.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_dusk.z_index = 20
	root.add_child(_dusk)
	_dusk.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	_sheet = [editor, low, tray, card, ways, right, over]

	net.games_changed.connect(refresh_net)
	net.players_changed.connect(refresh_net)
	net.left.connect(func(why: String) -> void:
		_message = why
		if why != "" and tray.visible: turn_page("house", true)
		refresh_net())
	refresh_net()
	updates.changed.connect(_fresh_version)
	_fresh_version()


func _fresh_version() -> void:
	_renew.visible = updates.state == Updates.READY
	_version_act.visible = updates.state != Updates.OFF
	_version_act.disabled = updates.state in [Updates.ASKING, Updates.LOADING]
	_version_act.text = "Перезапустить и обновить" if _renew.visible else "Проверить обновления"
	_version.text = updates.words()


## Снизу мягко темнеет: светлые слова читаются и на песке, и на белом мехе.
func _shade(root: Control, high: float, much: float) -> TextureRect:
	var low := TextureRect.new()
	var g := GradientTexture2D.new()
	g.fill_from = Vector2(0, 0)
	g.fill_to = Vector2(0, 1)
	g.gradient = Gradient.new()
	g.gradient.interpolation_mode = Gradient.GRADIENT_INTERPOLATE_CUBIC
	g.gradient.set_color(0, Color(Look.NIGHT, 0.0))
	g.gradient.set_color(1, Color(Look.NIGHT, much))
	g.gradient.set_offset(1, 0.75)
	low.texture = g
	low.mouse_filter = Control.MOUSE_FILTER_IGNORE
	root.add_child(low)
	low.set_anchors_and_offsets_preset(Control.PRESET_BOTTOM_WIDE)
	low.offset_top = -high
	low.offset_bottom = 0
	return low


## Правая колонка без плашки: край экрана мягко темнеет, и слова лежат прямо на нём.
func _column(root: Control) -> void:
	_side.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	_side.visible = false
	_side.gui_input.connect(func(e: InputEvent) -> void:
		if e is InputEventMouseButton and e.pressed: shut())
	root.add_child(_side)
	var g := GradientTexture2D.new()
	g.gradient = Gradient.new()
	g.gradient.interpolation_mode = Gradient.GRADIENT_INTERPOLATE_CUBIC
	g.gradient.set_color(0, Color(Look.NIGHT, 0.0))
	g.gradient.set_color(1, Color(Look.NIGHT, 0.95))
	g.gradient.set_offset(1, 0.42)
	_wash.texture = g
	_wash.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_side.add_child(_wash)
	_wash.set_anchors_and_offsets_preset(Control.PRESET_RIGHT_WIDE)
	_wash.offset_left = -860
	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", 22)
	box.mouse_filter = Control.MOUSE_FILTER_STOP
	_side.add_child(box)
	box.set_anchors_and_offsets_preset(Control.PRESET_RIGHT_WIDE)
	box.offset_left = -EDGE - 440
	box.offset_right = -EDGE
	box.offset_top = 150
	box.offset_bottom = -170
	box.add_child(_heading)
	_net_box.add_theme_constant_override("separation", 14)
	herd.body = body
	herd.view = editor.view
	herd.size_flags_vertical = Control.SIZE_EXPAND_FILL
	herd.chosen.connect(func(act: Callable) -> void:
		_fresh()
		act.call()
		_refit())
	var more := VBoxContainer.new()
	more.add_theme_constant_override("separation", 18)
	var picture := VBoxContainer.new()
	picture.add_theme_constant_override("separation", 0)
	_quality = Look.press("", func() -> void: quality_wanted.emit())
	picture.add_child(_quality)
	picture.add_child(Look.note("Нажми, чтобы сменить. F3 показывает, сколько стоит кадр", 21))
	more.add_child(picture)
	var sky := VBoxContainer.new()
	sky.add_theme_constant_override("separation", 0)
	for time: bool in [true, false]:
		var b := Look.press(weather.words(time), Callable())
		b.pressed.connect(func() -> void: b.text = weather.turn(time))
		_sky_acts.append(b)
		sky.add_child(b)
	more.add_child(sky)
	more.add_child(SoundPanel.new())
	var about := VBoxContainer.new()
	about.add_theme_constant_override("separation", 0)
	_version_act = Look.press("", func() -> void:
		if updates.state == Updates.READY: updates.restart()
		else: updates.check())
	about.add_child(_version_act)
	about.add_child(_version)
	more.add_child(about)
	_list.columns = 2
	_list.text_size = 21
	more.add_child(_list)
	# клавиш стало больше, чем влезает: страница листается колесом
	var roll := ScrollContainer.new()
	roll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	roll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	more.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	roll.add_child(more)
	var page := DiaryPage.new()
	page.diary = diary
	diary.changed.connect(func(_kind: int, what: String) -> void:
		if what == "bone":
			herd.fill()
			tray.refresh())
	_pages = {diary = ["Дневник", page], beasts = ["Звери", herd], house = ["Играть вместе", _net_box], gear = ["Настройки", roll]}
	for p: Array in _pages.values():
		p[1].visible = false
		box.add_child(p[1])


## Открывает страницу правой колонки, а открытую закрывает.
func turn_page(which: String, stay := false) -> void:
	var was := _page
	_page = "" if _page == which and not stay else which
	_side.visible = _page != ""
	get_viewport().gui_release_focus() # иначе поле ввода и дальше забирало бы Tab
	_ways.visible = _page == "" and tray.visible
	card.visible = _page == "" and tray.visible
	# на берегу мышь крутит камеру, а над страницей снова нужна стрелка
	if not tray.visible and DisplayServer.get_name() != "headless":
		Input.mouse_mode = Input.MOUSE_MODE_VISIBLE if _page else Input.MOUSE_MODE_CAPTURED
	if _page and not tray.visible:
		_keys_left = 0.0 # низ страницы не спорит со строкой клавиш
	for k: String in _pages:
		_pages[k][1].visible = k == _page
		if k in _icons: _icons[k].on = k == _page
	if _page:
		_heading.text = _pages[_page][0]
	if _page == "gear":
		for i in 2: _sky_acts[i].text = weather.words(i == 0)
		_list.lay(KeyStrip.shore(_winged()) + ([["Ctrl", "шагом"], ["H", "подсказка"]] as Array[Array]))
	# список зверей показывает их целиком, а закрыв его, возвращаемся к начатому
	if _page == "beasts":
		editor.look_whole(true)
	elif was == "beasts" and editor.view.visible:
		editor.look_for(tray.drawer)


func paging() -> bool:
	return _page != ""


## Закрывает колонку. Правда, если было что закрывать.
func shut() -> bool:
	var was := _page != ""
	if was: turn_page(_page)
	return was


## Убирает всё от лепки, пока зверь бегает. В первый раз говорят первые шаги, потом хватает двух клавиш.
func walking(on: bool) -> void:
	_fresh()
	shut()
	for c: Control in _sheet:
		c.visible = not on
	_keys_left = 0.0


## Зверь уже слушается: напоминает, где смотреть клавиши.
func greet() -> void:
	if first == null or first.done():
		_taught = false
		_keys.lay([["H", "клавиши"], ["Tab", "лепка"]])
		_keys_left = 5.0


func _winged() -> bool:
	return body.has_method("wings") and body.call("wings")


## Показывает клавиши берега на несколько секунд, а видимые прячет.
func remind() -> void:
	var whole := _keys.pairs.size() > 3 and not _taught
	if _keys_left > 0.0 and whole:
		_keys_left = 0.0
		# H дважды подряд: дальше сам разберётся
		if first: first.dismiss()
		return
	_taught = false
	_keys.lay(KeyStrip.brief(_winged()) + ([["H", "хватит подсказок" if first and not first.done() else "убрать"]] as Array[Array]))
	_keys_left = 9.0


## Слова первых шагов на том же месте внизу. Зовут каждый кадр, пустой список их гасит. Правда, если их видно.
func teach(list: Array[Array]) -> bool:
	if _keys_left > 0.0 and not _taught:
		return false
	if list.is_empty() or _keys.pairs != list and _keys_shade.modulate.a > 0.0:
		_keys_left = 0.0 # прежние слова сперва гаснут
		return false
	if _keys.pairs != list: _keys.lay(list)
	_taught = true
	_keys_left = 0.2
	return true


## Одно слово вверху экрана на несколько секунд.
func tell(text: String, secs := 2.2) -> void:
	_said.text = text
	_said.reset_size()
	_said.position = Vector2((_said.get_viewport_rect().size.x - _said.size.x) * 0.5, 52)
	_said_left = secs


## H или F1: на берегу клавиши внизу, за лепкой они в настройках.
func _unhandled_key_input(e: InputEvent) -> void:
	var k := e as InputEventKey
	if k == null or not k.pressed or k.echo or k.ctrl_pressed or not (k.physical_keycode == KEY_H or k.keycode == KEY_F1):
		return
	if tray.visible:
		turn_page("gear")
	else:
		remind()
	get_viewport().set_input_as_handled()


## Экран на миг темнеет и мягко открывается.
func dusk(hold := 0.0) -> void:
	_dusk.color.a = 1.0 + hold


## Ctrl+S: под прежним именем сразу, а нового зверя сперва надо назвать.
func save() -> void:
	turn_page("beasts", true)
	if herd._name.text.strip_edges():
		herd.keep()
	else:
		herd._name.grab_focus()


func _round(row: Control, name_: String, icon: String, word: String, act: Callable) -> RoundButton:
	var b := RoundButton.new(68)
	b.icon = icon
	b.name = name_
	b.pressed.connect(act)
	_explain(b, word)
	_icons[name_] = b
	row.add_child(b)
	return b


## Подпись к значку, пока мышь на нём. `above`: над значком, если внизу экрана нет места.
func _explain(b: RoundButton, word: String, above := false) -> void:
	b.hovered.connect(func(on: bool) -> void:
		_under.visible = on
		if on:
			_under.text = word
			_under.reset_size()
			var r := b.get_global_rect()
			_under.position = Vector2(minf(r.get_center().x - _under.size.x * 0.5, _under.get_viewport_rect().size.x - EDGE - _under.size.x), r.position.y - _under.size.y + 4 if above else r.end.y + 2))
	# значок исчез прямо под мышью: с ним уходит и подпись
	b.tree_exiting.connect(func() -> void: if _under.text == word: _under.visible = false)


func _word(row: Control, name_: String, text: String, act: Callable) -> RoundButton:
	var b := RoundButton.new()
	b.name = name_
	b.text = text
	b.pressed.connect(act)
	row.add_child(b)
	return b


## Другой зверь на столе: прежний выбор ни к чему.
func _fresh() -> void:
	editor.let_go()
	editor.select(-1)


## Новый зверь может быть вдвое выше прежнего: дождаться его и отойти.
func _refit() -> void:
	await editor.view.changed
	editor.look_whole(_page == "beasts")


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
			return "Shift: только с одной стороны.  Колесо: размер" if editor._landed else "Отпусти, и деталь исчезнет"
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
			if _hello > 0.0:
				return "Правая кнопка: повернуть зверя.  Колесо: ближе, дальше"
	return ""


func quality(title: String) -> void:
	_quality.text = title


func _say(why: String) -> void:
	_message = why
	refresh_net()


func refresh_net() -> void:
	for c in _net_box.get_children():
		_net_box.remove_child(c)
		c.queue_free()
	if _message:
		var l := Look.note(_message)
		l.add_theme_color_override("font_color", Look.OCHRE)
		_net_box.add_child(l)
	match net.state:
		Net.ALONE:
			for a: String in net.games:
				var g: Dictionary = net.games[a]
				_net_box.add_child(Look.note("%s, игроков: %d из 4" % [g.name, g.players]))
				_net_box.add_child(Look.press("Войти", func() -> void: _say(net.join(a))))
			if net.games.is_empty():
				_net_box.add_child(Look.note("Ищу игры в домашней сети. Пока никого."))
			for a: String in net.strangers:
				_net_box.add_child(Look.note("По адресу %s другая версия игры. Обновите обе." % a))
			_net_box.add_child(Look.press("Открыть игру для других", func() -> void: _say(net.host())))
			var row := HBoxContainer.new()
			row.add_theme_constant_override("separation", 18)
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
			_net_box.add_child(Look.note("Игра открыта. Игроков: %d из 4." % net.players()))
			var mine := Net.home_addresses()
			if mine:
				_net_box.add_child(Look.note("Второй компьютер увидит её сам. Если нет, введи там адрес: " + " или ".join(mine)))
			if net.players() == 1:
				_net_box.add_child(Look.note("Windows может спросить про доступ к сети: разреши для частных сетей, иначе игру не найдут."))
			_net_box.add_child(Look.press("Закрыть игру", func() -> void: _leave()))
		Net.JOINING:
			_net_box.add_child(Look.note("Вхожу…"))
			_net_box.add_child(Look.press("Не ждать", func() -> void: _leave()))
		Net.GUEST:
			_net_box.add_child(Look.note("Вы в одной игре. Игроков: %d из 4." % net.players()))
			_net_box.add_child(Look.press("Выйти", func() -> void: _leave()))


func _leave() -> void:
	_message = ""
	net.leave("")


func _process(dt: float) -> void:
	# слово «Обновить» занимает то же место вверху
	_tip.self_modulate.a = 0.0 if _renew.visible and _tip.get_global_rect().end.x > _renew.get_global_rect().position.x else 1.0
	_keys_left -= dt
	_said_left -= dt
	_said.modulate.a = move_toward(_said.modulate.a, 1.0 if _said_left > 0.0 else 0.0, dt * 5.0)
	_hello -= dt
	_dusk.color.a = maxf(_dusk.color.a - dt * 2.8, 0.0)
	_keys_shade.modulate.a = move_toward(_keys_shade.modulate.a, 1.0 if _keys_left > 0.0 else 0.0, dt * 2.0)
	# подсказка клавиш занимает то же место внизу
	_fps.modulate.a = 1.0 - _keys_shade.modulate.a
	_fps.text = "%d кадров/с" % Engine.get_frames_per_second()
	if updates.state == Updates.LOADING:
		_version.text = updates.words()
	_undo.disabled = not body.can_undo()
	_redo.disabled = not body.can_redo()
	if _sculpt.on == tray.painting():
		_sculpt.on = not tray.painting()
	_dye.on = tray.painting()
	# вместе играют: значок людей тёплый
	_icons.house.on = _page == "house" or net.players() > 1
	var say := _hint() if tray.visible and _page == "" else ""
	if say:
		_tip.text = say
		_tip.reset_size()
		var wide := _tip.get_viewport_rect().size.x
		_tip.position = Vector2((Tray.WIDE + wide - 400.0) * 0.5 - _tip.size.x * 0.5, 62)
	_tip.modulate.a = move_toward(_tip.modulate.a, 1.0 if say else 0.0, dt * 6.0)
