class_name FarWalk
extends AnimatableBody3D
# Сосед по сети. Его место приходит двадцать раз в секунду, а бежит он на экране плавно:
# показываем его на десятую долю секунды позже и ведём по кривой между соседними точками.

const LATE := 0.11

## Дошла очередь показать его удар: он виден с той же задержкой, что и бег.
signal due(m: Dictionary)

var view: CreatureView
## Стоит ли он сейчас у себя на столе редактора.
var home := true
var _path: Array[Dictionary] = []
var _events: Array[Dictionary] = []
var _clock := INF # насколько наши часы впереди его, с учётом дороги
var _shape := CapsuleShape3D.new()
var _col := CollisionShape3D.new()


func _init() -> void:
	sync_to_physics = false
	collision_layer = 2
	collision_mask = 0
	_col.shape = _shape
	_col.disabled = true
	add_child(_col)


static func now() -> float:
	return Time.get_ticks_usec() / 1000000.0


func take(m: Dictionary) -> void:
	var t: float = m.ms / 1000.0
	if _path and t <= _path[-1].t:
		return # пришло не по порядку
	# самая быстрая посылка точнее всех говорит о разнице часов; сами часы понемногу расходятся
	_clock = minf(_clock + 0.0005, now() - t)
	_path.append({t = t, at = m.at, yaw = m.yaw, vel = m.vel, how = m.how})
	if _path.size() > 40:
		_path.pop_front()


func later(m: Dictionary) -> void:
	if _events.size() < 16:
		_events.append(m)


## Где он был в миг `t` своих часов.
func at(t: float) -> Dictionary:
	while _path.size() > 2 and _path[1].t <= t:
		_path.pop_front()
	var a := _path[0]
	if _path.size() == 1 or t <= a.t:
		# новостей нет: чуть дальше по прежней скорости и стоп
		var more := clampf(t - a.t, 0.0, 0.15)
		return {at = a.at + a.vel * more, yaw = a.yaw, vel = a.vel if t - a.t < 0.2 else Vector3.ZERO, how = a.how}
	var b := _path[1]
	var long: float = b.t - a.t
	if a.how == 0 or b.how == 0 or long > 1.0 or a.at.distance_to(b.at) > 4.0:
		return b if t >= b.t else a
	var k := clampf((t - a.t) / long, 0.0, 1.0)
	var k2 := k * k
	var k3 := k2 * k
	var p: Vector3 = a.at * (2 * k3 - 3 * k2 + 1) + a.vel * long * (k3 - 2 * k2 + k) + b.at * (3 * k2 - 2 * k3) + b.vel * long * (k3 - k2)
	if t > b.t:
		p = b.at + b.vel * clampf(t - b.t, 0.0, 0.15)
	return {at = p, yaw = lerp_angle(a.yaw, b.yaw, k), vel = (a.vel as Vector3).lerp(b.vel, k) if t < b.t + 0.2 else Vector3.ZERO, how = a.how if k < 0.5 else b.how}


func _process(dt: float) -> void:
	if _path.is_empty():
		return
	var s := at(now() - _clock - LATE)
	home = s.how == 0
	_col.disabled = home
	if home:
		_events.clear()
		view.at_home()
		return
	Walk.fit(_shape, _col, view.body.frame())
	view.stride(minf(dt, 0.05), s.at, s.yaw, s.vel, s.how == 2)
	global_position = view.position
	while _events and now() - _clock - LATE >= _events[0].ms / 1000.0:
		due.emit(_events.pop_front())
