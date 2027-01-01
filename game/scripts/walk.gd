class_name Walk
extends CharacterBody3D
# Ноги игрока: решает, куда и как быстро бежать. Самим шагом занята походка (crates/motion).
# WASD или стрелки, Shift рывок, Ctrl шагом, пробел прыжок. Геймпад тоже подходит.
# С крыльями пробел в воздухе поднимает в полёт: держишь, и он машет и набирает высоту, отпустил, и планирует,
# Ctrl складывает крылья и пикирует. Садится сам, как только коснётся земли.

signal landed(speed: float)
## Налетел на твёрдое: место, скорость удара в м/с, что это: 0 камень, 1 дерево, 2 другой зверь.
signal bumped(at: Vector3, speed: float, what: int)
## Поднялся на крыло или сел.
signal flew(on: bool)
## Вырвался из чужих лап.
signal broke

const GRAVITY := 11.5
## Выше этого над землёй не поднимается, м.
const SKY := 26.0

var view: CreatureView
var camera: Orbit
var on := false
var yaw := 0.0
var air := false
## Летит на крыльях.
var fly := false
## Скорость вперёд, м/с.
var speed := 0.0
## Куда повернуться стоя, рад: так зверь доворачивается к тому, кого бьёт. NAN: никуда.
var face := NAN
## Робот водит зверя сам: x вправо, y вперёд, z рывок, w прыжок.
var puppet: Variant = null
## Твёрдое тело и чужие тела рядом.
var hull := Hull.new()
var others: Callable = func() -> Array[Hull]: return []

var updraft: Updraft
## Тянет лапы к воде: над ней летит ниже обычного.
var reaching := false
## Добыча совсем рядом: к ней чуть подтягивает, иначе с крыла в рыбу не попасть.
var lure := Vector3.INF
## Насколько тяжела ноша в лапах против своего веса.
var load := 0.0
## Кто-то несёт: отдаёт место, где его лапы. Пусто, если сам по себе.
var carrier := Callable()
var _tugs := 0
## Зверь, на котором едет верхом: бежит он, а я только правлю.
var steed: Beast = null
## История: с каждой ступенью бежит быстрее и прыгает выше.
var tale: Tale
var games: Games
var _up := 1.0 # насколько уже забрался ему на спину
var _from := Transform3D.IDENTITY

## Большие камни берега, их список держит Shore.
var boulders: Array[Dictionary] = []
var _clear := -1.0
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
var _aloft := 0.0 # сколько секунд уже не касается земли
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
	alight()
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
	fly = false
	face = NAN
	reaching = false
	load = 0.0
	carrier = Callable()


## Чьи лапы касаются земли: свои или того, на ком едет.
func legs() -> CreatureView:
	return steed if steed else view


## Садится на `b`: дальше место на берегу даёт он.
func mount(b: Beast) -> void:
	_from = view.global_transform
	_up = 0.0
	steed = b
	position = b.position
	yaw = b.rotation.y
	_stop()


## Слезает на землю рядом.
func alight() -> void:
	if steed == null: return
	var f := view.body.frame()
	var side := steed.body.frame().x if is_instance_valid(steed) else 0.3
	var was := position
	steed = null
	view.remove_meta("sits")
	# туда, где ниже уступ и не глубоко
	var best := INF
	for s: float in [1.0, -1.0]:
		var p := was + Vector3(cos(yaw), 0, -sin(yaw)) * s * (side + f.x + 0.35)
		var y := Land.height(p.x, p.z)
		var bad := absf(y - was.y) + (3.0 if y < Land.water() - 0.4 else 0.0)
		if bad < best:
			best = bad
			position = Vector3(p.x, maxf(y, was.y - 0.3) + 0.05, p.z)
	_stop()
	view.stand_up(position, yaw)


func _stop() -> void:
	velocity = Vector3.ZERO
	_push = Vector3.ZERO
	speed = 0.0
	_spin = 0.0
	_jam = 0.0
	_floor_y = position.y
	_frame = Vector3.ZERO
	_clear = -1.0
	air = false
	fly = false
	face = NAN


## Через камень ниже своего брюха зверь идёт, как через кочку: лапы ступают на него или рядом, а туловище проходит сверху.
func _step_over(clear: float) -> void:
	if absf(clear - _clear) < 0.02 or boulders.is_empty():
		return
	_clear = clear
	var low: Array[RID] = []
	for b in boulders:
		if b.high < clear:
			add_collision_exception_with(b.body)
			low.append(b.lump.get_rid())
		else:
			remove_collision_exception_with(b.body)
	hull.pass_over(low)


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
	if steed and not is_instance_valid(steed): alight()
	var own := legs().body
	var f := own.frame()
	if f != _frame:
		_frame = f
		fit(_shape, _col, f)
	_step_over(own.clear())
	var pace := own.paces()
	if tale and steed == null:
		pace *= Vector4(1.0, tale.pace() * games.pace(), tale.pace() * games.pace(), tale.spring())
	var w := _wish()
	if carrier.is_valid():
		_hang(dt, w, f)
		return
	var way := Vector2(w.x, w.y)
	var wing := own.wings()
	if not fly and wing > 0.0 and air and _aloft > 0.12 and w.w > 0.5 and (not _was_space or velocity.y < 1.5):
		fly = true
		# первый взмах подхватывает
		velocity.y = maxf(velocity.y, 1.5 + 1.5 * wing)
		flew.emit(true)
	camera.flying = fly
	own.set_flying(fly)
	if fly:
		_soar(dt, w, wing, f, pace)
		return
	# камера смотрит на зверя, значит «вперёд» от неё
	var toward := camera.yaw + PI - atan2(way.x, way.y) if way and is_nan(face) else yaw if is_nan(face) else face
	# шагом, бегом и рывком: насколько отклонён стик или зажат Ctrl
	var top := 0.0
	if way:
		top = pace.z if w.z > 0.5 else lerpf(pace.x * 0.6, pace.y, clampf((way.length() - 0.2) / 0.8, 0.0, 1.0))
	var off := angle_difference(yaw, toward)
	# разворачиваться на полном ходу нельзя: сначала притормозит
	top *= clampf(1.25 - absf(off) * 0.55, 0.12, 1.0)
	# вес, вода и склон: всё это считает походка из тела, которое слепили
	hull.shape(own)
	var sunk := clampf((Land.water() - position.y) / maxf(f.z, 0.2), 0.0, 1.0)
	var fwd := Vector3(sin(yaw), 0, cos(yaw))
	var up := get_floor_normal() if is_on_floor() else Vector3.UP
	_grade = lerpf(_grade, clampf(-up.dot(fwd) / maxf(up.y, 0.3), -1.0, 1.0), 1.0 - exp(-dt * 8.0))
	var heft := own.heft(_grade, sunk)
	top *= heft.z

	var grip := 0.25 if air else 1.0
	speed = move_toward(speed, top, (13.0 * heft.x if top > speed else 16.0 * lerpf(heft.x, 1.0, 0.4)) * grip * dt * clampf(pace.y / 4.0, 0.7, 1.6))
	var limit := lerpf(5.5, 2.7, clampf(speed / pace.z, 0.0, 1.0)) * heft.y
	# к удару разворачивается рывком
	var snap := 0.0 if is_nan(face) or air else 1.0
	limit = lerpf(limit, maxf(limit, 11.0 * clampf(heft.y, 0.6, 1.0)), snap)
	_spin = lerpf(_spin, clampf(off * lerpf(6.0, 11.0, snap), -limit, limit) * grip, 1.0 - exp(-dt * lerpf(11.0, 24.0, snap)))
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
	# упал со скалы в глубину: всплывает и гребёт к берегу
	var deep_ := Land.water() - clampf(f.y * 0.95, 0.25, 1.6)
	if position.y < deep_ and Land.height(position.x, position.z) < deep_ - 0.1:
		velocity.y = maxf(velocity.y, lerpf(velocity.y, clampf((deep_ + 0.05 - position.y) * 4.0, 0.0, 3.0), 1.0 - exp(-dt * 6.0)))
		_ground = 0.12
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
	# что бы ни толкнуло, под землю не уходит: столкновения ловят не всякий рывок, а высота земли известна точно
	var land := Land.height(position.x, position.z)
	if position.y < land - 0.06:
		position.y = land
		velocity.y = maxf(velocity.y, 0.0)
		falling = maxf(falling, -0.5)
	# упёрся в камень: скорость теряется, лапы не перебирают впустую
	var real := get_real_velocity()
	speed = minf(speed, maxf((Vector3(real.x, 0, real.z) - _push - out).dot(fwd), 0.0) + 14.0 * dt)
	# упёрся лбом туда, куда и смотрит, это не зажало: зажат тот, кому не дают развернуться
	var went := Vector2(real.x, real.z).length()
	var held := way and not air and went < 0.25 * minf(top, pace.x) + 0.05 and absf(angle_difference(yaw, toward)) > 0.35
	_jam = clampf(_jam + (dt if held else -dt * 0.6), 0.0, 1.0)
	var was := air
	air = not is_on_floor() and (_ground < 0.02 or velocity.y > 0.5)
	_aloft = _aloft + dt if air else 0.0
	if was and not air:
		landed.emit(-falling)
		camera.bump(-falling * clampf(pow(hull.kilos / 150.0, 0.3), 0.6, 1.7))
		# после падения с высоты ноги подгибаются, и ход на миг теряется
		speed *= lerpf(1.0, 0.45, smoothstep(6.0, 12.0, -falling))
	# по кочкам тело идёт мягко, а в прыжке точно
	_floor_y = position.y if air or was else lerpf(_floor_y, position.y, 1.0 - exp(-dt * 16.0))
	var at := Vector3(position.x, _floor_y, position.z)
	var go_ := Vector3(velocity.x, falling if was != air else velocity.y, velocity.z) if air or was else fwd * speed + _push + out.limit_length(went)
	if steed:
		_up = minf(_up + dt / 0.55, 1.0)
		steed.bear(dt, at, yaw, go_, air, view, _up, _from)
		camera.follow(at, yaw, speed / pace.z, f + Vector3(0, 0, view.body.frame().z * 0.75), velocity)
		return
	view.stride(dt, at, yaw, go_, air)
	camera.follow(view.position, yaw, speed / pace.z, f, velocity)


## Кадр полёта. `wing`: насколько крылья велики для этого веса, от 0 до 1: у тяжёлого с маленькими крыльями
## выходит только планировать.
func _soar(dt: float, w: Vector4, wing: float, f: Vector3, pace: Vector4) -> void:
	var way := Vector2(w.x, w.y)
	var toward := camera.yaw + PI - atan2(way.x, way.y) if way else yaw
	var flap := w.w > 0.5
	var dive := Input.is_physical_key_pressed(KEY_CTRL) if puppet == null else way.length() < 0.5 and w.z > 0.5
	var cruise := clampf(pace.z * 0.7 + 3.5 + 2.0 * wing, 6.0, 13.0)
	var top := cruise * (1.45 if w.z > 0.5 else 1.0) * way.length() if way else cruise * 0.35
	if dive:
		top = cruise * 1.7
	speed = move_toward(speed, top, (7.0 if top > speed else 3.5) * dt)
	# чем быстрее летит, тем шире разворот
	var off := angle_difference(yaw, toward)
	var limit := lerpf(2.6, 1.3, clampf(speed / (cruise * 1.5), 0.0, 1.0))
	_spin = lerpf(_spin, clampf(off * 3.0, -limit, limit), 1.0 - exp(-dt * 4.0))
	if reaching: # на охоте вертится круче
		_spin = lerpf(_spin, clampf(off * 4.0, -limit * 1.6, limit * 1.6), 1.0 - exp(-dt * 6.0))
	var turn := _spin * dt
	var hold := clampf(speed / cruise, 0.0, 1.0)
	# на крыле держит скорость: замер в воздухе, и начинает проседать
	var rise := -(0.55 + 1.4 * (1.0 - wing)) - 1.6 * (1.0 - hold)
	if flap:
		rise = lerpf(-0.4, 4.6, wing)
	if dive:
		rise = -9.0
	# тёплый воздух поднимает сам, крыльями можно не махать
	var warm := updraft.lift(position) if updraft and not dive and not reaching else 0.0
	rise += warm * lerpf(0.6, 1.0, wing)
	if flap and load > 0.0:
		rise -= 2.2 * load
	var land := Land.height(position.x, position.z)
	# под ним может быть скала: на неё садятся, даже если вокруг глубина
	var ray := PhysicsRayQueryParameters3D.create(position + Vector3.UP * 0.5, position + Vector3.DOWN * 40.0, 1)
	ray.exclude = [get_rid()]
	var under := get_world_3d().direct_space_state.intersect_ray(ray)
	var perch: float = under.position.y if under else land
	var deep := land < Land.water() - clampf(f.y * 0.95, 0.25, 1.6) and perch < Land.water() + 0.15
	var below := maxf(maxf(land, perch), Land.water())
	# выше не поднимает, а над глубиной сам держится над водой: садиться там некуда
	rise = minf(rise, (SKY - (position.y - below)) * 0.8)
	if reaching:
		# на охоте скользит лапами над самой водой или землёй и не садится
		if not flap: rise = -2.8
		rise = maxf(rise, (below + 0.12 - position.y) * 4.0)
		if lure.is_finite():
			var pull := Vector3(lure.x - position.x, 0, lure.z - position.z)
			_push += pull.limit_length(1.0) * 14.0 * dt
	elif deep:
		rise = maxf(rise, (0.9 + 0.3 * f.y - (position.y - Land.water())) * 3.0) if position.y - Land.water() < 2.5 + 0.3 * f.y else rise
	velocity.y = lerpf(velocity.y, rise, 1.0 - exp(-dt * (2.6 if rise > velocity.y else 2.0)))
	_push *= exp(-dt * 1.5)
	var fwd := Vector3(sin(yaw + turn), 0, cos(yaw + turn))
	var v := fwd * speed + _push + Vector3(0, velocity.y, 0)
	# край мира мягко заворачивает назад
	var out := outward(position)
	if v.dot(out) > 0.0:
		v -= out * v.dot(out) * smoothstep(-4.0, -14.0, Land.edge(position.x, position.z))
	hull.at = position
	hull.yaw = yaw
	hull.vel = v
	hull.firm = true
	hull.slim = 1.0
	var go := hull.slide(get_world_3d().direct_space_state, v * dt, turn, dt, others.call())
	velocity = Vector3(go[0].x / dt, v.y, go[0].z / dt)
	yaw = wrapf(yaw + go[1], -PI, PI)
	_knock(dt)
	floor_snap_length = 0.0
	var falling := velocity.y
	move_and_slide()
	land = Land.height(position.x, position.z)
	var touched := is_on_floor()
	if position.y < land:
		position.y = land
		touched = true
	var real := get_real_velocity()
	speed = minf(speed, maxf((Vector3(real.x, 0, real.z) - _push).dot(fwd), 0.0) + 14.0 * dt)
	_was_space = flap
	_want_jump = 0.0
	_floor_y = position.y
	air = true
	if touched and falling <= 0.2 and not reaching:
		fly = false
		air = false
		_ground = 0.12
		_aloft = 0.0
		_floor_y = position.y
		speed = minf(speed, pace.z)
		view.body.set_flying(false)
		landed.emit(clampf(-falling, 1.0, 9.0))
		flew.emit(false)
		camera.bump(clampf(-falling, 0.0, 6.0))
	else:
		velocity.y = falling
	view.stride(dt, position, yaw, velocity, air)
	camera.follow(view.position, yaw, clampf(speed / (cruise * 1.45), 0.0, 1.0), f, velocity)


## Висит в чужих лапах. Пробел несколько раз подряд: вырывается.
func _hang(dt: float, w: Vector4, f: Vector3) -> void:
	var space := w.w > 0.5
	if space and not _was_space: _tugs += 1
	_was_space = space
	var at: Vector3 = carrier.call()
	if _tugs >= 5 or not at.is_finite():
		drop()
		broke.emit()
		return
	if fly:
		fly = false
		flew.emit(false)
	air = true
	_aloft = 0.0
	view.body.set_flying(false)
	camera.flying = true
	var to := at - Vector3.UP * f.z * 0.95
	to.y = maxf(to.y, Land.height(to.x, to.z))
	velocity = velocity.lerp((to - position) / maxf(dt, 0.004), 0.3).limit_length(30.0)
	position = to
	_floor_y = to.y
	speed = 0.0
	view.stride(dt, position, yaw + 0.12 * sin(Time.get_ticks_msec() * 0.004), velocity, true)
	camera.follow(view.position, yaw, 0.5, f, velocity)


## Отпустили или вырвался: дальше летит по инерции.
func drop() -> void:
	carrier = Callable()
	_tugs = 0
	velocity = velocity.limit_length(9.0)
	_push = Vector3(velocity.x, 0, velocity.z) * 0.6
	_aloft = 0.0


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


## Куда отсюда край мира.
static func outward(p: Vector3) -> Vector3:
	return Vector3(Land.edge(p.x - 0.5, p.z) - Land.edge(p.x + 0.5, p.z), 0, Land.edge(p.x, p.z - 0.5) - Land.edge(p.x, p.z + 0.5)).normalized()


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
	var out := outward(p)
	if flat.dot(out) > 0.0:
		flat -= out * flat.dot(out) * smoothstep(6.0, 0.0, Land.edge(p.x, p.z))
	return Vector3(flat.x, v.y, flat.z)
