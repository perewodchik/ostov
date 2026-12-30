class_name Walk
extends CharacterBody3D
# Ноги игрока: решает, куда и как быстро бежать. Самим шагом занята походка (crates/motion).
# WASD или стрелки, Shift рывок, Ctrl шагом, пробел прыжок. Геймпад тоже подходит.

signal landed(speed: float)

const GRAVITY := 11.5

var view: CreatureView
var camera: Orbit
var on := false
var yaw := 0.0
var air := false
## Скорость вперёд, м/с.
var speed := 0.0
## Куда повернуться стоя, рад: так зверь доворачивается к тому, кого бьёт. NAN: никуда.
var face := NAN
## Робот водит зверя сам: x вправо, y вперёд, z рывок, w прыжок.
var puppet: Variant = null

var _spin := 0.0
var _want_jump := 0.0
var _ground := 0.0
var _floor_y := 0.0
var _shape := CapsuleShape3D.new()
var _col := CollisionShape3D.new()
var _frame := Vector3.ZERO
var _was_space := false
var _push := Vector3.ZERO # чужой удар ещё несёт


func _init() -> void:
	collision_layer = 2
	collision_mask = 1 | 2 | 8
	floor_max_angle = deg_to_rad(52)
	floor_snap_length = 0.35
	_col.shape = _shape
	add_child(_col)


static func fit(shape: CapsuleShape3D, col: CollisionShape3D, f: Vector3) -> void:
	shape.radius = clampf(f.x * 0.95, 0.14, 0.55)
	shape.height = maxf(f.z * 0.9, shape.radius * 2.0 + 0.02)
	col.position.y = shape.height * 0.5


func start(at: Vector3, turn: float) -> void:
	on = true
	position = at + Vector3(0, 0.02, 0)
	velocity = Vector3.ZERO
	yaw = turn
	speed = 0.0
	_spin = 0.0
	_floor_y = at.y
	air = false
	face = NAN
	_push = Vector3.ZERO


## Толчок, м/с: каким он вышел бы для зверя в 150 кг.
func shove(v: Vector3) -> void:
	v *= clampf(300.0 / (150.0 + maxf(view.body.measures().z, 10.0)), 0.25, 1.8)
	_push = (_push + Vector3(v.x, 0, v.z)).limit_length(12.0)
	if v.y > 0.4 and is_on_floor():
		velocity.y = v.y
		floor_snap_length = 0.0
		_ground = 0.0


func _wish() -> Vector4:
	if puppet != null:
		return puppet
	var k := func(a: Key, b: Key) -> float: return float(Input.is_physical_key_pressed(a) or Input.is_physical_key_pressed(b))
	var v := Vector2(k.call(KEY_D, KEY_RIGHT) - k.call(KEY_A, KEY_LEFT), k.call(KEY_W, KEY_UP) - k.call(KEY_S, KEY_DOWN))
	var stick := Vector2(Input.get_joy_axis(0, JOY_AXIS_LEFT_X), -Input.get_joy_axis(0, JOY_AXIS_LEFT_Y))
	if stick.length() > 0.2:
		v += stick
	v = v.limit_length(1.0)
	if Input.is_physical_key_pressed(KEY_CTRL):
		v *= 0.4
	var dash := Input.is_physical_key_pressed(KEY_SHIFT) or Input.is_joy_button_pressed(0, JOY_BUTTON_LEFT_STICK) or Input.get_joy_axis(0, JOY_AXIS_TRIGGER_RIGHT) > 0.4
	return Vector4(v.x, v.y, float(dash), float(Input.is_physical_key_pressed(KEY_SPACE) or Input.is_joy_button_pressed(0, JOY_BUTTON_A)))


func _process(dt: float) -> void:
	if not on:
		return
	dt = minf(dt, 0.05)
	var f := view.body.frame()
	if f != _frame:
		_frame = f
		fit(_shape, _col, f)
	var pace := view.body.paces()
	var w := _wish()
	var way := Vector2(w.x, w.y)
	# камера смотрит на зверя, значит «вперёд» от неё
	var toward := camera.yaw + PI - atan2(way.x, way.y) if way else yaw if is_nan(face) else face
	# шагом, бегом и рывком: насколько отклонён стик или зажат Ctrl
	var top := 0.0
	if way:
		top = pace.z if w.z > 0.5 else lerpf(pace.x * 0.6, pace.y, clampf((way.length() - 0.2) / 0.8, 0.0, 1.0))
	var off := angle_difference(yaw, toward)
	# разворачиваться на полном ходу нельзя: сначала притормозит
	top *= clampf(1.25 - absf(off) * 0.55, 0.12, 1.0)
	top *= 1.0 - 0.55 * smoothstep(0.0, f.y, Land.water() - position.y)

	var grip := 0.25 if air else 1.0
	speed = move_toward(speed, top, (13.0 if top > speed else 16.0) * grip * dt * clampf(pace.y / 4.0, 0.7, 1.6))
	var limit := lerpf(5.5, 2.7, clampf(speed / pace.z, 0.0, 1.0))
	_spin = lerpf(_spin, clampf(off * 6.0, -limit, limit) * grip, 1.0 - exp(-dt * 11.0))
	yaw = wrapf(yaw + _spin * dt, -PI, PI)

	var space := w.w > 0.5
	_want_jump = 0.14 if space and not _was_space else _want_jump - dt
	_was_space = space
	_ground = 0.12 if is_on_floor() else _ground - dt
	var fwd := Vector3(sin(yaw), 0, cos(yaw))
	var fall := velocity.y
	_push = _push.move_toward(Vector3.ZERO, (3.0 if air else 14.0) * dt)
	velocity = fwd * speed + _push + Vector3(0, fall, 0)
	if _want_jump > 0.0 and _ground > 0.0:
		velocity.y = pace.w * sqrt(GRAVITY / 9.8)
		_want_jump = 0.0
		_ground = 0.0
		floor_snap_length = 0.0
	elif is_on_floor() and floor_snap_length > 0.0:
		velocity.y = -0.5
	else:
		velocity.y -= GRAVITY * dt
	velocity = _stay_ashore(velocity, f)
	if velocity.y <= 0.0:
		floor_snap_length = 0.35
	var falling := velocity.y
	move_and_slide()
	if position.y < Land.height(position.x, position.z) - 1.5:
		position.y = Land.height(position.x, position.z) + 0.3
	# упёрся в камень: скорость теряется, лапы не перебирают впустую
	var real := get_real_velocity()
	speed = minf(speed, maxf(Vector3(real.x, 0, real.z).dot(fwd), 0.0) + 14.0 * dt)
	var was := air
	air = not is_on_floor() and (_ground < 0.02 or velocity.y > 0.5)
	if was and not air:
		landed.emit(-falling)
		camera.bump(-falling)
	# по кочкам тело идёт мягко, а в прыжке точно
	_floor_y = position.y if air or was else lerpf(_floor_y, position.y, 1.0 - exp(-dt * 16.0))
	view.stride(dt, Vector3(position.x, _floor_y, position.z), yaw, Vector3(velocity.x, falling if was != air else velocity.y, velocity.z) if air or was else fwd * speed + _push, air)
	camera.follow(view.position, yaw, speed / pace.z, f, velocity)


## В глубину и за край мира не пускает: упирается мягко и скользит вдоль.
func _stay_ashore(v: Vector3, f: Vector3) -> Vector3:
	var p := position
	var deep := Land.water() - clampf(f.y * 0.95, 0.25, 1.6)
	var here := Land.height(p.x, p.z)
	var slope := Vector3(Land.height(p.x + 0.5, p.z) - Land.height(p.x - 0.5, p.z), 0, Land.height(p.x, p.z + 0.5) - Land.height(p.x, p.z - 0.5)).normalized()
	var flat := Vector3(v.x, 0, v.z)
	var press := smoothstep(deep + 0.25, deep, here)
	if flat.dot(slope) < 0.0:
		flat -= slope * flat.dot(slope) * press
	var r := Vector3(p.x + 1.0, 0, p.z + 4.0)
	var out := r.normalized()
	if flat.dot(out) > 0.0:
		flat -= out * flat.dot(out) * smoothstep(52.0, 58.0, r.length())
	return Vector3(flat.x, v.y, flat.z)
