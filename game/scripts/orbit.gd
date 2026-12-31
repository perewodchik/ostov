class_name Orbit
extends Camera3D
# Камера ходит вокруг зверя, как оператор с длинным объективом.

var target := Vector3.ZERO
var home := Vector3.ZERO
var yaw := 0.0
var pitch := 0.12
var dist := 6.2
## Сколько точек экрана снизу занято лотком: зверь стоит посередине того, что осталось.
var covered := 0.0
## А столько сверху занято кнопками.
var roof := 0.0
## И столько слева занято деталями.
var aside := 0.0
## Объектив редактора длинный: зверь в нём не искажён.
const LENS := 24.0
## Бежит следом за зверем, а не стоит у стола.
var chase := false
## Зверь летит: камера отъезжает и не отстаёт по высоте.
var flying := false
var soar := 0.0
var _idle := 9.0 # сколько секунд мышь не трогали
var _rush := 0.0
var _rest := 0.0
var _kick := 0.0
var _kick_v := 0.0
var _tall := 1.0
var _slow := 0.0 # поворачивается сама: не спешит
var _over := 0.0 # насколько приподнялась над препятствием
var _arm := 6.2
var _now := Vector3(0, 0.12, 6.2)
var _look := Vector3.ZERO


func _init() -> void:
	fov = LENS
	near = 0.05
	far = 1200
	var a := CameraAttributesPractical.new()
	a.dof_blur_far_enabled = true
	a.dof_blur_far_distance = 22.0
	a.dof_blur_far_transition = 90.0
	a.dof_blur_amount = 0.025
	attributes = a


func turn(by: Vector2) -> void:
	yaw -= by.x * (0.0035 if chase else 0.006)
	pitch = clampf(pitch + by.y * (0.003 if chase else 0.005), -0.10, 1.2 if chase else 1.35)
	_idle = 0.0


func _lens(wide: bool) -> void:
	var a: CameraAttributesPractical = attributes
	a.dof_blur_far_distance = 60.0 if wide else 22.0
	a.dof_blur_far_transition = 200.0 if wide else 90.0


## Встаёт за спиной и начинает бежать следом. `tail` это сколько метров зверя позади его середины:
## за длинным хвостом камера отходит дальше и поднимается, иначе весь кадр занял бы хвост.
func start_chase(size: Vector3, behind: float, tail := 0.0) -> void:
	chase = true
	_idle = 9.0
	_tall = size.z
	yaw = behind + PI
	var long := tail - size.z * 0.6
	pitch = 0.13 + 0.26 * smoothstep(0.0, 1.1, long)
	dist = clampf(maxf(1.18 + size.z * 1.55, tail + 1.9), 1.9, 6.8)
	_lens(true)


func stop_chase() -> void:
	chase = false
	flying = false
	_rush = 0.0
	_lens(false)


## Каждый кадр: где зверь, куда смотрит и какая доля полной скорости.
func follow(at: Vector3, face: float, rush: float, size: Vector3, vel: Vector3) -> void:
	var dt := get_process_delta_time()
	_rush = lerpf(_rush, rush, 1.0 - exp(-dt * 2.5))
	target = at + Vector3(0, size.z * 0.82, 0) + Vector3(vel.x, 0, vel.z) * 0.10
	# если мышь не трогать, камера сама неспешно заходит за спину
	_idle += dt
	var side := angle_difference(yaw, face + PI)
	yaw += side * (1.0 - exp(-dt * 1.3 * rush * smoothstep(0.6, 1.6, _idle) * (1.0 - smoothstep(2.2, 3.0, absf(side)))))
	# постоял немного, и камера обходит его кругом: посмотреть в морду
	_rest = _rest + dt if rush < 0.02 and _idle > 1.0 else 0.0
	if _rest > 2.5:
		var turn := angle_difference(yaw, face + (0.55 if angle_difference(face, yaw) > 0.0 else -0.55))
		yaw += clampf(turn * 0.8, -0.55, 0.55) * smoothstep(2.5, 4.5, _rest) * dt
		pitch = lerpf(pitch, 0.06, 1.0 - exp(-dt * 0.8))


## Приземление чуть просаживает камеру.
func bump(speed: float) -> void:
	_kick_v -= clampf(speed, 0.0, 9.0) * 0.16


## Приближает к точке под мышью: навёл на голову, покрутил, и голова во весь экран.
func zoom(steps: float, to: Variant = null) -> void:
	var was := dist
	dist = clampf(dist * pow(0.9, steps), 1.0, 24.0)
	if to != null:
		target = to + (target - to) * dist / was
	target = home + (target - home).limit_length(clampf(4.0 - dist * 0.28, 0.0, 2.6))


## Показывает место `at` целиком: `r` метров вверх и вниз от него, над лотком.
func frame(at: Vector3, r: float) -> void:
	target = at
	var high := maxf(get_viewport().get_visible_rect().size.y, 1.0)
	dist = clampf(r / (tan(deg_to_rad(fov * 0.5)) * (1.0 - (covered + roof) / high)), 1.0, 24.0)


func slide(by: Vector2) -> void:
	var k := 2.0 * tan(deg_to_rad(fov * 0.5)) * dist / maxf(get_viewport().get_visible_rect().size.y, 1.0)
	target += (-global_basis.x * by.x + global_basis.y * by.y) * k
	target = home + (target - home).limit_length(2.6)


## Сама поворачивает к другому боку, плавно.
func swing(to: float) -> void:
	yaw = _now.x + angle_difference(_now.x, to)
	_slow = 1.0


func snap() -> void:
	_now = Vector3(yaw, pitch, dist)
	_look = target
	if not chase:
		fov = LENS
	v_offset = _shift(roof - covered)
	h_offset = _shift(-aside)
	_place()


## На сколько метров сдвинуть кадр, чтобы `px` точек экрана с краю остались не у дел.
func _shift(px: float) -> float:
	return px * tan(deg_to_rad(fov * 0.5)) * dist / maxf(get_viewport().get_visible_rect().size.y, 1.0) if is_inside_tree() else 0.0


func _process(dt: float) -> void:
	dt = minf(dt, 0.04) # пропущенный кадр не должен раскачать пружины
	_slow = maxf(_slow - dt * 0.9, 0.0)
	var k := 1.0 - exp(-dt * lerpf(14.0, 4.0, _slow))
	_now = _now.lerp(Vector3(yaw, pitch, dist * (1.0 + 0.16 * _rush + 0.45 * soar)), k)
	soar = move_toward(soar, float(flying and chase), dt * 0.9)
	v_offset = lerpf(v_offset, _shift(roof - covered), k)
	h_offset = lerpf(h_offset, _shift(-aside), k)
	fov = lerpf(fov, 50.0 + 9.0 * smoothstep(0.55, 1.0, _rush) if chase else LENS, 1.0 - exp(-dt * 4.0))
	if chase:
		# вдоль земли камера держится крепче, чем вверх и вниз: прыжки и кочки её не трясут
		var flat := 1.0 - exp(-dt * 9.0)
		var up := 1.0 - exp(-dt * lerpf(4.0, 9.0, soar))
		_look = Vector3(lerpf(_look.x, target.x, flat), lerpf(_look.y, target.y, up), lerpf(_look.z, target.z, flat))
		_kick_v += (-_kick * 130.0 - _kick_v * 14.0) * dt
		_kick += _kick_v * dt
	else:
		_kick = 0.0
		_look = _look.lerp(target, 1.0 - exp(-dt * 5.0))
	_place(dt)


## Место камеры, если поднять её на `up` радиан, и сколько до неё свободно.
func _free(up: float) -> Array:
	var tilt := minf(_now.y + up, 1.35)
	var arm := Vector3(sin(_now.x) * cos(tilt), sin(tilt), cos(_now.x) * cos(tilt))
	# в редакторе берега нет: камни на пути не мешают
	if not is_inside_tree() or not chase:
		return [arm, _now.z]
	var q := PhysicsRayQueryParameters3D.create(_look, _look + arm * (_now.z + 0.3), 1)
	var hit := get_world_3d().direct_space_state.intersect_ray(q)
	return [arm, _now.z if hit.is_empty() else maxf(_look.distance_to(hit.position) - 0.3, 0.1)]


func _place(dt := 1.0) -> void:
	var want := 0.0
	if chase:
		# камень заслонил зверя: камера поднимается над камнем, а не лезет зверю в спину
		while want < 1.1 and _free(want)[1] < _now.z * 0.85:
			want += 0.22
		_over = lerpf(_over, want, 1.0 - exp(-dt * (7.0 if want > _over else 1.8)))
	else:
		_over = 0.0
	var f := _free(_over)
	# к зверю подъезжает быстро, отъезжает не спеша
	var room: float = maxf(f[1], minf(_tall * 1.15, _now.z)) if chase else f[1]
	_arm = lerpf(_arm, room, 1.0 - exp(-dt * (14.0 if room < _arm else 4.0))) if chase else room
	var p: Vector3 = _look + f[0] * _arm
	if chase:
		p.y = maxf(p.y, maxf(Land.height(p.x, p.z) + 0.30, Land.water() + 0.25)) + _kick
	look_at_from_position(p, _look + Vector3(0, _kick * 1.4, 0))
