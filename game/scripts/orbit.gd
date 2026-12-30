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
var _now := Vector3(0, 0.12, 6.2)
var _look := Vector3.ZERO


func _init() -> void:
	fov = 34
	near = 0.05
	far = 1200
	var a := CameraAttributesPractical.new()
	a.dof_blur_far_enabled = true
	a.dof_blur_far_distance = 22.0
	a.dof_blur_far_transition = 90.0
	a.dof_blur_amount = 0.025
	attributes = a


func turn(by: Vector2) -> void:
	yaw -= by.x * 0.006
	pitch = clampf(pitch + by.y * 0.005, -0.10, 1.35)


## Приближает к точке под мышью: навёл на голову, покрутил, и голова во весь экран.
func zoom(steps: float, to: Variant = null) -> void:
	var was := dist
	dist = clampf(dist * pow(0.9, steps), 0.9, 16.0)
	if to != null:
		target = to + (target - to) * dist / was
	target = home + (target - home).limit_length(clampf(4.0 - dist * 0.4, 0.0, 2.6))


## Показывает место `at` целиком: `r` метров вверх и вниз от него, над лотком.
func frame(at: Vector3, r: float) -> void:
	target = at
	var high := maxf(get_viewport().get_visible_rect().size.y, 1.0)
	dist = clampf(r / (tan(deg_to_rad(fov * 0.5)) * (1.0 - covered / high)), 0.9, 16.0)


func slide(by: Vector2) -> void:
	var k := 2.0 * tan(deg_to_rad(fov * 0.5)) * dist / maxf(get_viewport().get_visible_rect().size.y, 1.0)
	target += (-global_basis.x * by.x + global_basis.y * by.y) * k
	target = home + (target - home).limit_length(2.6)


func snap() -> void:
	_now = Vector3(yaw, pitch, dist)
	_look = target
	v_offset = _aside()
	_place()


func _aside() -> float:
	return -covered * tan(deg_to_rad(fov * 0.5)) * dist / maxf(get_viewport().get_visible_rect().size.y, 1.0) if is_inside_tree() else 0.0


func _process(dt: float) -> void:
	var k := 1.0 - exp(-dt * 14.0)
	_now = _now.lerp(Vector3(yaw, pitch, dist), k)
	v_offset = lerpf(v_offset, _aside(), k)
	_look = _look.lerp(target, 1.0 - exp(-dt * 5.0))
	_place()


func _place() -> void:
	var p := _look + Vector3(sin(_now.x) * cos(_now.y), sin(_now.y), cos(_now.x) * cos(_now.y)) * _now.z
	# не даём камере нырнуть в песок и камни
	if is_inside_tree():
		var q := PhysicsRayQueryParameters3D.create(_look, p + (p - _look).normalized() * 0.25)
		var hit := get_world_3d().direct_space_state.intersect_ray(q)
		if hit:
			p = hit.position + (_look - p).normalized() * 0.3
	look_at_from_position(p, _look)
