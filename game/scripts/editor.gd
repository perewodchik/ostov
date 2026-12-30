class_name Editor
extends Control
# Руки скульптора: мышь превращается в действия над телом, карандаш показывает, за что взялись.

signal used

const GRIP := 17.0

var view: CreatureView
var camera: Orbit
var skeleton := false

enum { IDLE, NODE, SKIN, TURN }
var _mode := IDLE
var _node := -1
var _spot := {}
var _from := Vector3.ZERO # точка тела, за которую взялись, в координатах тела
var _mouse := Vector2.ZERO
var _wheel := 0.0
var _wheel_at := 0.0
var _wheel_flat := false
var _wheel_quiet := 0.0
var _seen := 0.0 # насколько проявились ручки


func _ready() -> void:
	set_anchors_and_offsets_preset(PRESET_FULL_RECT)
	mouse_filter = MOUSE_FILTER_STOP


func _ray(at: Vector2) -> Array:
	var inv := view.global_transform.affine_inverse()
	return [inv * camera.project_ray_origin(at), (inv.basis * camera.project_ray_normal(at)).normalized()]


func _screen(p: Vector3) -> Vector2:
	return camera.unproject_position(view.global_transform * p)


func _grip_at(at: Vector2) -> int:
	var best := -1
	var near := GRIP
	var nodes := view.body.nodes()
	for i in nodes.size():
		var d := _screen(nodes[i]).distance_to(at)
		if d < near:
			near = d
			best = i
	return best


func busy() -> bool:
	return _mode in [NODE, SKIN]


func _gui_input(e: InputEvent) -> void:
	if view == null:
		return
	if e is InputEventMouseButton:
		_button(e)
	elif e is InputEventMouseMotion:
		_mouse = e.position
		match _mode:
			TURN: camera.turn(e.relative)
			NODE: _drag_node()
			SKIN: _drag_skin()
			_: _hover()


func _button(e: InputEventMouseButton) -> void:
	_mouse = e.position
	match e.button_index:
		MOUSE_BUTTON_LEFT when e.pressed:
			_end_wheel()
			_hover()
			if _node >= 0:
				_mode = NODE
				_from = view.body.nodes()[_node]
				_from_node = _node
				view.body.grab()
			elif _spot:
				_mode = SKIN
				_from = _spot.pos
				view.body.grab()
			else:
				_mode = TURN
		MOUSE_BUTTON_LEFT:
			if busy():
				view.body.release()
				used.emit()
			_mode = IDLE
			_hover()
		MOUSE_BUTTON_RIGHT:
			if not busy():
				_mode = TURN if e.pressed else IDLE
		MOUSE_BUTTON_WHEEL_UP when e.pressed:
			_roll(e.factor if e.factor > 0.0 else 1.0, e.shift_pressed)
		MOUSE_BUTTON_WHEEL_DOWN when e.pressed:
			_roll(-(e.factor if e.factor > 0.0 else 1.0), e.shift_pressed)
		# с зажатым Shift некоторые мыши и Mac крутят колесо вбок
		MOUSE_BUTTON_WHEEL_LEFT when e.pressed and e.shift_pressed:
			_roll(1.0, true)
		MOUSE_BUTTON_WHEEL_RIGHT when e.pressed and e.shift_pressed:
			_roll(-1.0, true)
	accept_event()


var _from_node := 0


func _hover() -> void:
	_node = _grip_at(_mouse)
	var r := _ray(_mouse)
	_spot = view.body.hit(r[0], r[1])


## Точка под мышью на плоскости через `p`.
func _on_plane(p: Vector3, normal: Vector3) -> Vector3:
	var r := _ray(_mouse)
	var hit: Variant = Plane(normal, p).intersects_ray(r[0], r[1])
	if hit == null:
		return p
	return p + (hit - p).limit_length(6.0)


func _drag_node() -> void:
	var look := _ray(_mouse)[1] as Vector3
	var to: Vector3
	if absf(look.x) > 0.3:
		to = _on_plane(_from, Vector3.RIGHT)
	else:
		# смотрим вдоль тела: глубину мышью не показать, поэтому двигаем только вверх и вниз
		to = _on_plane(_from, look)
		to.z = _from.z
	_node = view.body.drag(_from_node, to)


func _drag_skin() -> void:
	var eye := -(_ray(_mouse)[1] as Vector3)
	var n: Vector3 = _spot.normal
	var d := _on_plane(_from, eye) - _from
	var facing := smoothstep(0.55, 0.95, n.dot(eye))
	# Бок смотрит прямо в камеру: вытянуть его «на себя» мышью нельзя, поэтому вверх = толще.
	var up_screen := (view.global_transform.basis.inverse() * camera.global_basis.y).normalized()
	var push := d.dot(up_screen) * facing * 0.8
	var side := d.x * signf(_from.x if absf(_from.x) > 0.01 else eye.x) * (1.0 - facing) + push
	view.body.pull(_spot.node, _spot.up, d.y, side)


func _roll(steps: float, flat: bool) -> void:
	if busy():
		return
	if _wheel_quiet <= 0.0:
		_hover()
		if _spot.is_empty() and _node < 0:
			camera.zoom(steps)
			return
		_wheel_at = float(_node) if _node >= 0 else float(_spot.node)
		_wheel = 0.0
		view.body.grab()
	elif flat != _wheel_flat:
		view.body.release()
		view.body.grab()
		_wheel = 0.0
	_wheel_flat = flat
	_wheel_quiet = 0.45
	_wheel = clampf(_wheel + steps, -30.0, 30.0)
	if flat:
		view.body.flatten(_wheel_at, _wheel)
	else:
		view.body.swell(_wheel_at, _wheel)


func _end_wheel() -> void:
	if _wheel_quiet > 0.0:
		_wheel_quiet = 0.0
		view.body.release()
		used.emit()
		_hover()


func _process(dt: float) -> void:
	if _wheel_quiet > 0.0:
		_wheel_quiet -= dt
		if _wheel_quiet <= 0.0:
			_wheel_quiet = 0.01
			_end_wheel()
	skeleton = Input.is_physical_key_pressed(KEY_X) and get_viewport().gui_get_focus_owner() is not LineEdit
	var want := 1.0 if skeleton or busy() or _wheel_quiet > 0.0 or _spot or _node >= 0 else 0.0
	_seen = move_toward(_seen, want, dt * 5.0)
	queue_redraw()


func _draw() -> void:
	if view == null or _seen <= 0.01 or _mode == TURN:
		return
	var body := view.body
	var nodes := body.nodes()
	var sections := body.sections()
	var ink := Color(Look.PAPER, 0.85 * _seen)
	var line := PackedVector2Array()
	for p in nodes:
		line.append(_screen(p))
	_pencil(line, Color(ink, ink.a * (1.0 if skeleton else 0.45)), 2.0 if skeleton else 1.4)
	if skeleton:
		for i in nodes.size():
			_ring(nodes, sections, i, Color(ink, ink.a * 0.7), 1.2)
	var held := _node >= 0
	if held:
		_ring(nodes, sections, _node, Color(Look.OCHRE, _seen), 2.0)
	elif _spot:
		_ring(nodes, sections, _wheel_at if _wheel_quiet > 0.0 else float(_spot.node), Color(Look.OCHRE, _seen), 2.0)
	for i in line.size():
		var hot := i == _node
		var r := 6.5 if hot else 4.5
		var end := i == 0 or i == line.size() - 1
		draw_circle(line[i], r + 1.6, Color(Look.INK, 0.55 * _seen), true, -1.0, true)
		draw_circle(line[i], r, Color(Look.OCHRE if hot or end else Look.PAPER, _seen), true, -1.0, true)


func _pencil(points: PackedVector2Array, color: Color, width: float) -> void:
	draw_polyline(points, Color(Look.INK, color.a * 0.5), width + 2.0, true)
	draw_polyline(points, color, width, true)


## Кольцо вокруг тела в месте `at`. Дальняя половина бледнее.
func _ring(nodes: PackedVector3Array, sections: PackedVector3Array, at: float, color: Color, width: float) -> void:
	var i := clampi(int(at), 0, nodes.size() - 2)
	var t := at - i
	var s := sections[i].lerp(sections[i + 1], t)
	var way := (nodes[mini(i + 1 + int(t > 0.5), nodes.size() - 1)] - nodes[maxi(i - int(t <= 0.5), 0)]).normalized()
	var up := Vector3(0, -way.z, way.y)
	var c := nodes[i].lerp(nodes[i + 1], t) + Vector3.UP * s.z
	var eye := view.global_transform.affine_inverse() * camera.global_position
	var front := PackedVector2Array()
	var back := PackedVector2Array()
	var dots: Array[Vector2] = []
	var facing: Array[bool] = []
	const N := 48
	for k in N + 1:
		var a := k * TAU / N
		var o := Vector3.RIGHT * sin(a) * s.x * 1.09 + up * cos(a) * s.y * 1.09
		dots.append(_screen(c + o))
		facing.append(o.dot(eye - c - o) > 0.0)
	for k in N:
		var into := front if facing[k] else back
		into.append(dots[k])
		into.append(dots[k + 1])
	if back.size() >= 2:
		draw_multiline(back, Color(color, color.a * 0.28), width)
	if front.size() >= 2:
		draw_multiline(front, Color(Look.INK, color.a * 0.35), width + 1.6)
		draw_multiline(front, color, width)
