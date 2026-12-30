extends Node3D
# Собирает всё вместе: берег, своё тело, тела соседей, камеру, сеть и бумагу поверх.

const SAVE := "user://last.zver"

var shore := Shore.new()
var camera := Orbit.new()
var net := Net.new()
var hud: Hud
var views := {} # камень -> CreatureView
var mine: CreatureView


func _ready() -> void:
	add_child(shore)
	add_child(camera)
	add_child(net)
	hud = Hud.new(net)
	mine = _view(0)
	hud.body = mine.body
	add_child(hud)
	if FileAccess.file_exists(SAVE):
		mine.body.show(FileAccess.get_file_as_bytes(SAVE))
	hud.editor.view = mine
	hud.editor.camera = camera
	hud.simple_changed.connect(shore.simple)
	net.joined.connect(_take_place)
	net.left.connect(func(_why: String) -> void: _take_place(0))
	net.body_came.connect(func(slot: int, bytes: PackedByteArray) -> void:
		if slot not in views:
			_view(slot)
		views[slot].body.show(bytes))
	net.player_gone.connect(func(slot: int) -> void:
		if views.get(slot) and views[slot] != mine:
			views[slot].queue_free()
			views.erase(slot))
	_take_place(0)
	camera.snap()
	if "--" in OS.get_cmdline_args() or OS.get_cmdline_user_args():
		var robot: Node = load("res://dev/robot.gd").new() if ResourceLoader.exists("res://dev/robot.gd") else null
		if robot:
			robot.main = self
			add_child(robot)


func _view(slot: int) -> CreatureView:
	var v := CreatureView.new()
	v.position = Shore.place(slot)
	add_child(v)
	views[slot] = v
	return v


## Переносит своё тело на его камень и ставит камеру так, чтобы сосед был на фоне.
func _take_place(slot: int) -> void:
	var was: Variant = views.find_key(mine)
	if was != null:
		views.erase(was)
	if slot in views:
		views[slot].queue_free()
	views[slot] = mine
	mine.position = Shore.place(slot)
	camera.home = mine.position + Vector3(0, 0.95, -0.1)
	camera.target = camera.home
	hud.editor.look_whole()
	camera.yaw = 1.02
	net.offer(mine.body.bytes())


func _process(_dt: float) -> void:
	camera.covered = hud.tray.size.y + 30.0 if hud.visible else 0.0
	net.offer(mine.body.bytes())


func _unhandled_key_input(e: InputEvent) -> void:
	if not e.pressed:
		return
	# physical_keycode: буквы на своих местах и в русской раскладке
	var key: int = e.physical_keycode
	if e.is_command_or_control_pressed():
		if key == KEY_Z and not e.shift_pressed:
			hud.back()
		elif key == KEY_Y or key == KEY_Z:
			hud.forth()
	elif key in [KEY_DELETE, KEY_BACKSPACE]:
		hud.editor.throw_away()
	elif key == KEY_ESCAPE:
		hud.editor.let_go()
	elif key == KEY_F11 and not e.echo:
		var full := DisplayServer.window_get_mode() == DisplayServer.WINDOW_MODE_FULLSCREEN
		DisplayServer.window_set_mode(DisplayServer.WINDOW_MODE_WINDOWED if full else DisplayServer.WINDOW_MODE_FULLSCREEN)


func _notification(what: int) -> void:
	if what == NOTIFICATION_WM_CLOSE_REQUEST and mine:
		net.leave("")
		var f := FileAccess.open(SAVE, FileAccess.WRITE)
		if f:
			f.store_buffer(mine.body.bytes())
