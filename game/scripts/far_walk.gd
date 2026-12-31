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
## Лепит, а зверь спит на берегу там, где его оставили.
var abed := false
## Смотрю ли я на берег: в студии он всегда стоит рядом с моим.
var outdoors := false
## В прыжке ли он и как быстро бежит: по ним его слышно.
var air := false
var fly := false
var pace := 0.0
## Его несут: место тогда не из сети, а в лапах того, кто держит.
var pin := Vector3.INF
var snug := 0.0
## На ком он едет верхом и где стоят лапы под ним.
var steed: Beast = null
var spot := Vector3.ZERO
var _path: Array[Dictionary] = []
var _events: Array[Dictionary] = []
var _clock := INF # насколько наши часы впереди его, с учётом дороги
## Его твёрдое тело: в него упирается мой зверь, и в него же метит удар.
var hull := Hull.new()
var _cols: Array[CollisionShape3D] = []


func _init() -> void:
	sync_to_physics = false
	collision_layer = 2
	collision_mask = 0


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
	if a.how in [0, 4] or b.how in [0, 4] or long > 1.0 or a.at.distance_to(b.at) > 4.0:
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
	home = s.how in [0, 4]
	abed = s.how == 4
	air = s.how in [2, 3]
	fly = s.how == 3
	pace = Vector2(s.vel.x, s.vel.z).length()
	spot = s.at
	if steed and (home or not is_instance_valid(steed)): off()
	if home:
		# весть о том, что он сейчас появится, приходит раньше первого шага
		_events = _events.filter(func(m: Dictionary) -> bool: return m.kind == "rise")
		if abed and outdoors: view.stride(minf(dt, 0.05), s.at, s.yaw, Vector3.ZERO, false)
		else: view.at_home()
	elif steed:
		steed.bear(minf(dt, 0.05), s.at, s.yaw, s.vel, s.how in [2, 3], view)
	else:
		view.body.set_flying(s.how == 3)
		view.stride(minf(dt, 0.05), pin if pin.is_finite() else s.at + hull.calm(dt), s.yaw, s.vel, s.how in [2, 3])
	hull.at = view.position
	hull.yaw = view.rotation.y
	hull.vel = Vector3.ZERO if home else s.vel
	hull.fixed = home
	hull.shape(view.body)
	global_position = view.position
	rotation.y = view.rotation.y
	_wear()
	while _events and now() - _clock - LATE >= _events[0].ms / 1000.0:
		due.emit(_events.pop_front())


## Слез или его ссадили.
func off() -> void:
	steed = null
	view.remove_meta("sits")
	view.stand_up(spot, view.rotation.y)


## Те же капсулы для лучей и ударов.
func _wear() -> void:
	while _cols.size() < hull.bones.size():
		var c := CollisionShape3D.new()
		c.shape = CapsuleShape3D.new()
		add_child(c)
		_cols.append(c)
	for i in _cols.size():
		_cols[i].disabled = i >= hull.bones.size()
		if _cols[i].disabled:
			continue
		var a: Vector3 = hull.bones[i][0]
		var b: Vector3 = hull.bones[i][1]
		var pill: CapsuleShape3D = _cols[i].shape
		pill.radius = hull.bones[i][2]
		pill.height = a.distance_to(b) + pill.radius * 2.0
		_cols[i].transform = Transform3D(Basis(Quaternion(Vector3.UP, (b - a).normalized())) if a.distance_to(b) > 0.001 else Basis.IDENTITY, (a + b) * 0.5)
