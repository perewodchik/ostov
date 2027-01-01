extends Node3D
# Собирает всё вместе: берег, своё тело, тела соседей, камеру, сеть и бумагу поверх.

const SAVE := "user://last.zver"

var shore := Shore.new()
var stage := Stage.new()
var camera := Orbit.new()
var net := Net.new()
var hud: Hud
var views := {} # камень -> CreatureView
var mine: CreatureView
var walk := Walk.new()
var meter := Meter.new()
var strikes := Strikes.new()
var far := {} # камень -> FarWalk
var sounds := Sounds.new()
var updates := Updates.new()
var weather := Weather.new()
var prey := Prey.new()
var updraft := Updraft.new()
var mood := Mood.new()
var life := Life.new()
var critters := Critters.new()
var diary := Diary.new()
var birth := Birth.new()
var first := FirstSteps.new()
var tale := Tale.new()
var games := Games.new()


func _ready() -> void:
	sounds.main = self
	add_child(sounds)
	add_child(shore)
	add_child(stage)
	add_child(camera)
	add_child(net)
	weather.shore = shore
	weather.net = net
	add_child(weather)
	add_child(updates)
	hud = Hud.new(net)
	hud.updates = updates
	hud.weather = weather
	diary.main = self
	hud.diary = diary
	mine = _view(0)
	hud.body = mine.body
	add_child(hud)
	if FileAccess.file_exists(SAVE):
		mine.body.show(FileAccess.get_file_as_bytes(SAVE))
	hud.editor.view = mine
	hud.editor.camera = camera
	walk.view = mine
	walk.camera = camera
	walk.boulders = shore.boulders
	walk.others = func() -> Array[Hull]:
		var all: Array[Hull] = []
		for f: FarWalk in far.values():
			if f.view != prey.partner: all.append(f.hull)
		all.append_array(life.hulls())
		return all
	add_child(walk)
	shore.valley.guests = func() -> Array[Vector3]:
		var all: Array[Vector3] = []
		if walk.on: all.append(walk.position)
		return all
	strikes.main = self
	add_child(strikes)
	updraft.weather = weather
	shore.add_child(updraft)
	walk.updraft = updraft
	prey.main = self
	add_child(prey)
	mood.main = self
	add_child(mood)
	life.main = self
	add_child(life)
	critters.main = self
	critters.strangers = func() -> PackedVector3Array:
		var all := PackedVector3Array()
		for b: Beast in life.beasts.values():
			all.append(b.global_position)
			all.append(Vector3(b.body.frame().z if b.body else 0.6, 1.0, 0))
		return all
	add_child(critters)
	add_child(diary)
	first.main = self
	hud.first = first
	add_child(first)
	birth.main = self
	add_child(birth)
	tale.main = self
	add_child(tale)
	walk.tale = tale
	games.main = self
	add_child(games)
	walk.games = games
	hud.walk_wanted.connect(go)
	meter.still = not OS.get_cmdline_user_args().is_empty()
	meter.picked.connect(func(level: int) -> void:
		shore.grade(level)
		critters.grade(level)
		hud.quality(meter.title()))
	hud.quality_wanted.connect(meter.next)
	add_child(meter)
	net.joined.connect(_take_place)
	net.left.connect(func(_why: String) -> void: _take_place(0))
	net.body_came.connect(func(slot: int, bytes: PackedByteArray) -> void:
		if slot not in views:
			_view(slot)
		views[slot].body.show(bytes))
	net.step_came.connect(func(slot: int, m: Dictionary) -> void:
		if views.get(slot) and views[slot] != mine:
			if slot not in far:
				far[slot] = FarWalk.new()
				far[slot].view = views[slot]
				far[slot].due.connect(strikes.far_event)
				add_child(far[slot])
			far[slot].take(m))
	net.strike_came.connect(func(slot: int, m: Dictionary) -> void:
		if slot in far:
			m.who = slot
			far[slot].later(m))
	net.player_gone.connect(func(slot: int) -> void:
		if views.get(slot) and views[slot] != mine:
			_forget(slot))
	_take_place(0)
	_studio(true)
	_warm()
	camera.snap()
	_kick_up()
	if "--" in OS.get_cmdline_args() or OS.get_cmdline_user_args():
		var robot: Node = load("res://dev/robot.gd").new() if ResourceLoader.exists("res://dev/robot.gd") else null
		if robot:
			robot.main = self
			add_child(robot)


## Пыль и вода от ударов и столкновений. Брызги от удара по воде рисуются здесь, остальное добавляет сам удар.
func _kick_up() -> void:
	walk.bumped.connect(func(at: Vector3, speed: float, what: int) -> void:
		if what == 0:
			shore.traces.hit(at, Vector3.ZERO, clampf(speed / 9.0, 0.0, 1.0), 2))
	strikes.landed.connect(func(_who: CreatureView, at: Vector3, way: Vector3, power: float, what: int) -> void:
		# пыль от камня и песка удар поднимает сам, здесь только вода
		if what == Strikes.WATER:
			shore.traces.hit(at, way, power, 1))


func _view(slot: int) -> CreatureView:
	var v := CreatureView.new()
	v.home = Shore.place(slot)
	v.at_home()
	v.stepped.connect(shore.traces.step)
	v.lifted.connect(shore.traces.lift)
	v.fell.connect(shore.traces.fall)
	add_child(v)
	views[slot] = v
	return v


func _forget(slot: int) -> void:
	if slot in far:
		far[slot].queue_free()
		far.erase(slot)
	views[slot].queue_free()
	views.erase(slot)


## Берег один раз рисуется под занавесом: видеокарта готовит его заранее, и первый выход не дёргается.
func _warm() -> void:
	if DisplayServer.get_name() == "headless" or OS.get_cmdline_user_args():
		return
	_studio(false)
	for i in 6:
		hud.dusk(0.2)
		await get_tree().process_frame
	_studio(not walk.on)


## Студия вместо берега, пока лепят, и берег вместо студии на бегу.
func _studio(on: bool) -> void:
	stage.visible = on
	shore.visible = not on
	life.visible = not on
	shore.desk = on
	camera.environment = stage.env if on else null


## Со стола редактора на берег и обратно.
func go(on: bool) -> void:
	if on == walk.on:
		return
	hud.dusk()
	hud.walking(on)
	_studio(not on)
	mine.gaze = null
	mine.calm = false
	if on:
		birth.go_out()
		if not birth.busy: hud.greet()
	else:
		birth.go_in()
		walk.on = false
		camera.stop_chase()
		mine.at_home()
		camera.yaw = 1.02
		hud.editor.look_whole()
		camera.snap()
	if DisplayServer.get_name() != "headless":
		Input.mouse_mode = Input.MOUSE_MODE_CAPTURED if on else Input.MOUSE_MODE_VISIBLE


## Переносит своё тело на его камень и ставит камеру так, чтобы сосед был на фоне.
func _take_place(slot: int) -> void:
	var was: Variant = views.find_key(mine)
	if was != null:
		views.erase(was)
	if slot in views:
		_forget(slot)
	views[slot] = mine
	mine.home = Shore.place(slot)
	if walk.on:
		birth.moved_in(slot)
		return # пусть бежит, где бежал
	mine.at_home()
	camera.home = mine.position + Vector3(0, 0.95, -0.1)
	camera.target = camera.home
	hud.editor.look_whole()
	camera.yaw = 1.02
	net.offer(mine.body.bytes())


func _process(_dt: float) -> void:
	shore.part_leaves(camera.global_position, camera.target, 1.0 if walk.on else 0.0)
	var busy := hud.visible and not walk.on
	camera.covered = 172.0 if busy else 0.0
	camera.roof = 125.0 if busy else 0.0
	# зверь стоит рядом с полкой, а не посреди экрана: нести деталь недалеко
	camera.aside = 2.0 * (hud.editor.centre - (0.0 if hud._page in ["", "beasts"] else 60.0)) - get_viewport().get_visible_rect().size.x if busy else 0.0
	# в студии виден и сосед, пока он тоже лепит; убежал на берег, значит, его здесь нет
	var here: Array[CreatureView] = [mine]
	for v: CreatureView in views.values():
		if v != mine:
			if stage.visible or birth.plain: v.visible = not stage.visible or at_desk(v)
			if v.visible: here.append(v)
	if stage.visible:
		stage.follow(camera.yaw, here)
	var who: Array[PackedVector4Array] = []
	for v: CreatureView in views.values():
		if v.visible: who.append(v.footing())
	if life.visible:
		for b in life.near(4 - who.size(), 14.0): who.append(b.footing())
	shore.trample(who)
	net.offer(mine.body.bytes())
	if walk.on: net.walk(walk.steed.position if walk.steed else mine.position, walk.yaw, walk.velocity, 3 if walk.fly else 2 if walk.air else 1)
	else:
		var bed := birth.desk()
		net.walk(bed[0], bed[1], Vector3.ZERO, bed[2])
	if walk.on:
		# смотрит туда же, куда камера, а если она заглядывает ему в морду, то на неё
		var ahead := -camera.global_basis.z
		var to := camera.global_position + ahead * (camera.dist + 8.0)
		var face := Vector3(sin(walk.yaw), 0, cos(walk.yaw))
		mine.gaze = mine.global_transform.affine_inverse() * (to if ahead.dot(face) > -0.3 else camera.global_position)


## Лепит ли сосед сейчас: тогда он виден в студии.
func at_desk(v: CreatureView) -> bool:
	var f: FarWalk = far.get(views.find_key(v))
	return f == null or f.home


func _input(e: InputEvent) -> void:
	if e is InputEventKey and e.pressed and not e.echo and e.physical_keycode == KEY_TAB and not get_viewport().gui_get_focus_owner() is LineEdit:
		go(not walk.on)
		get_viewport().set_input_as_handled()
	elif birth.busy:
		# любая клавиша или кнопка мыши обрывает представление
		if e is InputEventKey and e.pressed and not e.echo and e.physical_keycode not in [KEY_ESCAPE, KEY_M, KEY_F3, KEY_ALT, KEY_PRINT] or e is InputEventMouseButton and e.pressed:
			birth.skip()
	elif hud.paging():
		return # над страницей мышь не крутит камеру и не бьёт
	elif walk.on and e is InputEventMouseMotion:
		birth.look_away()
		camera.turn(e.relative)
	elif walk.on and e is InputEventMouseButton and e.button_index == MOUSE_BUTTON_LEFT:
		strikes.press(e.pressed)
	elif walk.on and e is InputEventMouseButton and e.button_index == MOUSE_BUTTON_RIGHT:
		strikes.press(e.pressed, true)
	elif walk.on and e is InputEventMouseButton and e.pressed and e.button_index in [MOUSE_BUTTON_WHEEL_UP, MOUSE_BUTTON_WHEEL_DOWN]:
		camera.dist = clampf(camera.dist * (0.9 if e.button_index == MOUSE_BUTTON_WHEEL_UP else 1.11), 1.6, 12.0)


func _unhandled_key_input(e: InputEvent) -> void:
	if not e.pressed:
		return
	# physical_keycode: буквы на своих местах и в русской раскладке
	var key: int = e.physical_keycode
	if walk.on and key != KEY_F11:
		if key == KEY_ESCAPE:
			if not hud.shut(): go(false)
		elif key == KEY_J and not e.echo:
			for bite: bool in [false, true]: strikes.press(false, bite)
			hud.turn_page("diary")
		elif key in [KEY_T, KEY_Y] and not e.echo:
			hud.tell(weather.turn(key == KEY_T))
		return
	if e.is_command_or_control_pressed():
		if key == KEY_Z and not e.shift_pressed:
			hud.back()
		elif key == KEY_Y or key == KEY_Z:
			hud.forth()
		elif key == KEY_S:
			hud.save()
	elif key in [KEY_DELETE, KEY_BACKSPACE]:
		hud.editor.throw_away()
	elif key == KEY_J and not e.echo:
		hud.turn_page("diary")
	elif key == KEY_ESCAPE:
		if not hud.shut():
			hud.editor.let_go()
	elif key == KEY_F11 and not e.echo:
		var full := DisplayServer.window_get_mode() == DisplayServer.WINDOW_MODE_FULLSCREEN
		DisplayServer.window_set_mode(DisplayServer.WINDOW_MODE_WINDOWED if full else DisplayServer.WINDOW_MODE_FULLSCREEN)


func _notification(what: int) -> void:
	if what == NOTIFICATION_WM_CLOSE_REQUEST and mine:
		net.leave("")
		birth.write()
		tale.write()
		var f := FileAccess.open(SAVE, FileAccess.WRITE)
		if f:
			f.store_buffer(mine.body.bytes())
