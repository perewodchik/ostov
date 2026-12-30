class_name Walk
extends CharacterBody3D
# Ноги игрока: решает, куда и как быстро бежать. Самим шагом занята походка (crates/motion).
# WASD или стрелки, Shift рывок, Ctrl шагом, пробел прыжок. Геймпад тоже подходит.

signal landed(speed: float)
## Налетел на твёрдое: место, скорость удара в м/с, что это: 0 камень, 1 дерево, 2 другой зверь.
signal bumped(at: Vector3, speed: float, what: int)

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
## Твёрдое тело и чужие тела рядом.
var hull := Hull.new()
var others: Callable = func() -> Array[Hull]: return []

var _spin := 0.0
var _want_jump := 0.0
var _ground := 0.0
var _floor_y := 0.0
var _shape := CapsuleShape3D.new()
var _col := CollisionShape3D.new()
var _frame := Vector3.ZERO
var _was_space := false
var _push := Vector3.ZERO # куда несёт помимо своей воли: толчки, отдача, осыпь
var _grade := 0.0
var _quiet := 0.0
var _tossed := false # подбросило, хотя лапы ещё на земле
var _jam := 0.0 # сколько секунд хочет идти, а не выходит


func _init() -> void:
	collision_layer = 2
	collision_mask = 1 | 8 # в соседа упирается не столбик, а всё тело: см. Hull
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
	_push = Vector3.ZERO
	_grade = 0.0
	_jam = 0.0
	yaw = turn
	speed = 0.0
	_spin = 0.0
	_floor_y = at.y
	air = false
	face = NAN


## Толчок в м/с, каким он вышел бы для зверя в 150 кг: лёгкий отлетит дальше, тяжёлый едва качнётся.
func shove(v: Vector3) -> void:
	var k := clampf(pow(150.0 / maxf(hull.kilos, 10.0), 0.5), 0.30, 1.9)
	_push = (_push + Vector3(v.x, 0, v.z) * k).limit_length(9.0)
	if v.y > 0.0:
		velocity.y = maxf(velocity.y, minf(v.y * k, 6.0))
		if velocity.y > 1.0:
			_tossed = true
			_ground = 0.0
			floor_snap_length = 0.0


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
	# вес, вода и склон: всё это считает походка из тела, которое слепили
	hull.shape(view.body)
	var sunk := clampf((Land.water() - position.y) / maxf(f.z, 0.2), 0.0, 1.0)
	var fwd := Vector3(sin(yaw), 0, cos(yaw))
	var up := get_floor_normal() if is_on_floor() else Vector3.UP
	_grade = lerpf(_grade, clampf(-up.dot(fwd) / maxf(up.y, 0.3), -1.0, 1.0), 1.0 - exp(-dt * 8.0))
	var heft := view.body.heft(_grade, sunk)
	top *= heft.z

	var grip := 0.25 if air else 1.0
	speed = move_toward(speed, top, (13.0 * heft.x if top > speed else 16.0 * lerpf(heft.x, 1.0, 0.4)) * grip * dt * clampf(pace.y / 4.0, 0.7, 1.6))
	var limit := lerpf(5.5, 2.7, clampf(speed / pace.z, 0.0, 1.0)) * heft.y
	_spin = lerpf(_spin, clampf(off * 6.0, -limit, limit) * grip, 1.0 - exp(-dt * 11.0))
	var turn := _spin * dt
	yaw = wrapf(yaw + turn, -PI, PI)

	var space := w.w > 0.5
	_want_jump = 0.14 if space and not _was_space else _want_jump - dt
	_was_space = space
	_ground = 0.12 if is_on_floor() else _ground - dt
	fwd = Vector3(sin(yaw), 0, cos(yaw))
	# толчок гаснет о землю, а в воздухе почти нет
	_push *= exp(-dt * (0.5 if air else 5.5))
	# с крутого бока камня сползает
	if is_on_floor() and up.y < 0.79:
		_push += Vector3(up.x, 0, up.z) * GRAVITY * smoothstep(0.79, 0.62, up.y) * dt
	# зажатый между стволами длинный зверь не может развернуться: тогда он пятится или шагает боком, куда просят
	var out := Vector3(sin(toward), 0, cos(toward)) * maxf(pace.x * 0.8, 0.5) * smoothstep(0.3, 0.6, _jam) if way else Vector3.ZERO
	var fall := velocity.y
	velocity = fwd * speed + _push + out + Vector3(0, fall, 0)
	if _want_jump > 0.0 and _ground > 0.0:
		velocity.y = pace.w * sqrt(GRAVITY / 9.8) * (1.0 - 0.45 * sunk)
		_want_jump = 0.0
		_ground = 0.0
		floor_snap_length = 0.0
	elif is_on_floor() and not _tossed:
		velocity.y = -0.5
	else:
		# вода держит и тормозит падение
		velocity.y = (velocity.y - GRAVITY * (1.0 - 0.7 * sunk) * dt) * exp(-dt * 2.5 * sunk)
	_tossed = false
	velocity = _stay_ashore(velocity, f)
	if velocity.y <= 0.0:
		floor_snap_length = 0.35
	var falling := velocity.y
	hull.at = position
	hull.yaw = yaw - turn
	hull.vel = velocity
	hull.firm = _jam < 0.3
	hull.slim = 1.0 - 0.25 * smoothstep(0.4, 0.9, _jam)
	var go := hull.slide(get_world_3d().direct_space_state, velocity * dt, turn, dt, others.call())
	velocity = Vector3(go[0].x / dt, falling, go[0].z / dt)
	yaw = wrapf(hull.yaw + go[1], -PI, PI)
	_knock(dt)
	move_and_slide()
	if go[2]:
		hull.at = position
		hull.yaw = yaw
		var fix := hull.settle(get_world_3d().direct_space_state, dt)
		if (fix[0] as Vector3).length() > 0.001:
			move_and_collide(fix[0])
		yaw = wrapf(yaw + fix[1], -PI, PI)
	if position.y < Land.height(position.x, position.z) - 1.5:
		position.y = Land.height(position.x, position.z) + 0.3
	# упёрся в камень: скорость теряется, лапы не перебирают впустую
	var real := get_real_velocity()
	speed = minf(speed, maxf((Vector3(real.x, 0, real.z) - _push - out).dot(fwd), 0.0) + 14.0 * dt)
	# упёрся лбом туда, куда и смотрит, это не зажало: зажат тот, кому не дают развернуться
	var went := Vector2(real.x, real.z).length()
	var held := way and not air and went < 0.25 * minf(top, pace.x) + 0.05 and absf(angle_difference(yaw, toward)) > 0.35
	_jam = clampf(_jam + (dt if held else -dt * 0.6), 0.0, 1.0)
	var was := air
	air = not is_on_floor() and (_ground < 0.02 or velocity.y > 0.5)
	if was and not air:
		landed.emit(-falling)
		camera.bump(-falling * clampf(pow(hull.kilos / 150.0, 0.3), 0.6, 1.7))
		# после падения с высоты ноги подгибаются, и ход на миг теряется
		speed *= lerpf(1.0, 0.45, smoothstep(6.0, 12.0, -falling))
	# по кочкам тело идёт мягко, а в прыжке точно
	_floor_y = position.y if air or was else lerpf(_floor_y, position.y, 1.0 - exp(-dt * 16.0))
	view.stride(dt, Vector3(position.x, _floor_y, position.z), yaw, Vector3(velocity.x, falling if was != air else velocity.y, velocity.z) if air or was else fwd * speed + _push + out.limit_length(went), air)
	camera.follow(view.position, yaw, speed / pace.z, f, velocity)


## Удар о твёрдое: толчок в эту сторону пропадает, на бегу чуть отбрасывает назад.
func _knock(dt: float) -> void:
	_quiet -= dt
	var worst := {}
	for h in hull.hits:
		if worst.is_empty() or h.speed > worst.speed:
			worst = h
		if _push.dot(h.normal) < 0.0:
			_push -= h.normal * _push.dot(h.normal)
	if worst.is_empty() or worst.speed < 1.2 or _quiet > 0.0:
		return
	_quiet = 0.33
	_push += worst.normal * minf(worst.speed * 0.16, 1.2)
	camera.bump(worst.speed * 0.35)
	bumped.emit(worst.at, worst.speed, worst.what)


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
