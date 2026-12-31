class_name Hull
extends RefCounted
# Твёрдое тело зверя: капсулы от морды до крестца (форму считает crates/motion/src/hull.rs).
# Земля его не касается, ею занят столбик под брюхом у Walk. Здесь только то, во что упираются боком и лбом:
# камни, стволы и другие звери. Задетый боком зверь чуть доворачивает и скользит вдоль, а не прилипает.

const ROCK := 16
const TREE := 8
const SOLID := ROCK | TREE

## Капсулы в осях зверя: начало, конец, радиус.
var bones: Array[Array] = []
## Докуда достаёт от своей середины.
var reach := 0.0
var kilos := 100.0
## Где он и куда едет: по этому его видят другие.
var at := Vector3.ZERO
var yaw := 0.0
var vel := Vector3.ZERO
## Стоит на столе редактора: его не сдвинуть.
var fixed := false
## Сдвиг соседа на моём экране: он узнает о толчке через полсети, а расступиться должен сейчас.
var nudge := Vector3.ZERO
## Не делать шаг, после которого тело окажется в твёрдом. Кто застрял, тому можно протиснуться.
var firm := true
## Застрявший втягивает бока: 1 обычный, 0,75 протискивается.
var slim := 1.0
## Во что упёрся за последний кадр: место, куда отталкивает, скорость удара, что это.
var hits: Array[Dictionary] = []

var _pill := CapsuleShape3D.new()
var _ask := PhysicsShapeQueryParameters3D.new()
var _wide := SphereShape3D.new()
var _around := PhysicsShapeQueryParameters3D.new()


func _init() -> void:
	_ask.shape = _pill
	_ask.collision_mask = SOLID
	_around.shape = _wide
	_around.collision_mask = SOLID


## Камни, которые проходят под брюхом: о них не спотыкаются.
func pass_over(low: Array[RID]) -> void:
	_ask.exclude = low
	_around.exclude = low


func shape(body: Sculptor) -> void:
	var c := body.hull()
	bones.clear()
	reach = 0.0
	kilos = maxf(body.measures().z, 10.0)
	for i in range(0, c.size(), 7):
		var a := Vector3(c[i], c[i + 1], c[i + 2])
		var b := Vector3(c[i + 3], c[i + 4], c[i + 5])
		reach = maxf(reach, maxf(Vector2(a.x, a.z).length(), Vector2(b.x, b.z).length()) + c[i + 6])
		bones.append([a, b, c[i + 6]])


## Куда зверь на самом деле уйдёт за кадр, если хочет пройти `way` и повернуться на `spin`. Отдаёт путь, поворот и есть ли рядом твёрдое.
func slide(space: PhysicsDirectSpaceState3D, way: Vector3, spin: float, dt: float, others: Array[Hull]) -> Array:
	hits.clear()
	var flat := Vector3(way.x, 0, way.z)
	var up := Vector3(0, way.y, 0)
	_wide.radius = reach + flat.length() + 0.1
	_around.transform.origin = at + Vector3(0, minf(reach, 1.0), 0)
	var solid := bones.size() > 0 and not space.intersect_shape(_around, 1).is_empty()
	var near: Array[Hull] = []
	for o in others:
		if o.bones and Vector2(o.at.x - at.x, o.at.z - at.z).length() < reach + o.reach + flat.length() + 0.1:
			near.append(o)
	if not solid and near.is_empty():
		return [way, spin, false]
	# за один шажок тело не проходит больше трети своей толщины: так ничего не проскочит насквозь
	var thin := 1.0
	for b: Array in bones:
		thin = minf(thin, b[2])
	var sweep := flat.length() + absf(spin) * reach
	var steps := clampi(ceili(sweep / (thin * 0.7)), 1, 12)
	var gone := Vector3.ZERO
	var turned := 0.0
	var most := 4.0 * dt
	# чем длиннее зверь, тем охотнее он доворачивает, а не отъезжает
	var arm2 := maxf(reach * reach * 0.30, 0.04)
	for s in steps:
		gone += (flat + up) / steps
		turned += spin / steps
		for again in (3 if s < steps - 1 else 6):
			var free := true
			var turn := Basis(Vector3.UP, yaw + turned)
			for b: Array in bones:
				var a := at + gone + turn * (b[0] as Vector3)
				var z := at + gone + turn * (b[1] as Vector3)
				if solid:
					var c := _touch(space, a, z, b[2] * slim)
					if c:
						free = false
						var r := (c.point as Vector3) - at - gone
						var n: Vector3 = c.normal
						var lever := r.z * n.x - r.x * n.z
						var much: float = c.deep / (1.0 + lever * lever / arm2)
						# быстрее зверя не раскрутить: чего не дал поворот, то добирает сдвиг
						var twist := much * lever / arm2
						var able := clampf(turned + twist, minf(spin, 0.0) - most, maxf(spin, 0.0) + most) - turned
						turned += able
						gone += n * (much + (twist - able) * lever)
						hits.append({at = c.point, normal = n, deep = c.deep, speed = -way.dot(n) / maxf(dt, 0.001), what = 1 if c.tree else 0})
			if free:
				break
	# выталкивает живо, но не выстреливает
	var back := Vector3(gone.x - flat.x, 0, gone.z - flat.z)
	gone = Vector3(flat.x, gone.y, flat.z) + back.limit_length(sweep + 3.0 * dt)
	# зажало с двух сторон, и вытолкнуть некуда: этот шаг не делаем вовсе
	if solid and firm and gone != flat + up:
		var left := _depth(space, gone, turned)
		if left > 0.02 and left > _depth(space, Vector3.ZERO, 0.0) + 0.004:
			gone = up
			turned = 0.0
			if spin != 0.0:
				# может, мешает только разворот: тогда шагнёт не поворачиваясь
				var plain := slide(space, way, 0.0, dt, [])
				gone = plain[0]
				turned = plain[1]
	for o in near:
		gone += _shoulder(o, gone, turned, way, dt)
		_make_room(o, gone, turned, dt)
	return [gone, turned, solid]


## Насколько капсула сидит в твёрдом и куда её вытолкнуть, только вбок.
func _touch(space: PhysicsDirectSpaceState3D, a: Vector3, b: Vector3, r: float) -> Dictionary:
	var long := a.distance_to(b)
	_pill.radius = r
	_pill.height = long + r * 2.0
	_ask.transform = Transform3D(Basis(Quaternion(Vector3.UP, (b - a) / long)) if long > 0.001 else Basis.IDENTITY, (a + b) * 0.5)
	var c := space.get_rest_info(_ask)
	if c.is_empty():
		return c
	var p: Vector3 = c.point
	var axis := Geometry3D.get_closest_point_to_segment(p, a, b)
	var off := axis - p
	var n: Vector3 = c.normal
	if off.dot(n) < 0.0 and off.length() > 0.01:
		n = off.normalized()
	# на пологий верх камня зверь ложится брюхом, это не стена
	if n.y > 0.80:
		return {}
	n = Vector3(n.x, 0, n.z).normalized()
	if n == Vector3.ZERO:
		return {}
	# сколько пройти вбок, чтобы точка касания вышла из капсулы
	var side := off.dot(n)
	var deep := sqrt(maxf(side * side - off.length_squared() + r * r, 0.0)) - side
	if deep < 0.001:
		return {}
	return {point = p, normal = n, deep = minf(deep, r), tree = (instance_from_id(c.collider_id) as CollisionObject3D).collision_layer & TREE != 0}


## Насколько тело внутри твёрдого, если сдвинуть его на `gone` и повернуть.
func _depth(space: PhysicsDirectSpaceState3D, gone: Vector3, turned: float) -> float:
	var turn := Basis(Vector3.UP, yaw + turned)
	var most := 0.0
	for b: Array in bones:
		var c := _touch(space, at + gone + turn * (b[0] as Vector3), at + gone + turn * (b[1] as Vector3), b[2] * slim)
		if c:
			most = maxf(most, c.deep)
	return most


## Уже после шага: стоит ли тело чисто на новом месте. Земля могла его поднять, а изогнутый ствол выше толще.
func settle(space: PhysicsDirectSpaceState3D, dt: float) -> Array:
	var kept := hits
	hits = []
	var go := slide(space, Vector3.ZERO, 0.0, dt, [])
	hits = kept
	return go


## Чего не хватило, чтобы не заходить друг в друга, тем отодвигается сосед, но не дальше чем на полметра.
func _make_room(o: Hull, gone: Vector3, turned: float, dt: float) -> void:
	if o.fixed:
		return
	var c := _clash(o, gone, turned)
	if c and c.deep > 0.01:
		o.nudge = (o.nudge - c.normal * minf((c.deep - 0.01) * 0.7, 5.0 * dt)).limit_length(0.6)


## Настоящее место соседа догоняет показанное, и сдвиг тает.
func calm(dt: float) -> Vector3:
	nudge *= exp(-dt * 3.0)
	return nudge


## Самое глубокое место, где двое заходят друг в друга.
func _clash(o: Hull, gone: Vector3, turned: float) -> Dictionary:
	var turn := Basis(Vector3.UP, yaw + turned)
	var its := Basis(Vector3.UP, o.yaw)
	var deep := 0.0
	var n := Vector3.ZERO
	var spot := Vector3.ZERO
	var there := o.at
	for b: Array in bones:
		for c: Array in o.bones:
			var p := Geometry3D.get_closest_points_between_segments(at + gone + turn * b[0], at + gone + turn * b[1], there + its * c[0], there + its * c[1])
			var off := p[0] - p[1]
			var d: float = b[2] + c[2] - off.length()
			if d > deep:
				deep = d
				n = Vector3(off.x, 0, off.z)
				spot = (p[0] + p[1]) * 0.5
	if deep <= 0.0:
		return {}
	if n.length() < 0.02:
		n = Vector3(at.x - o.at.x, 0, at.z - o.at.z) if at.distance_to(o.at) > 0.02 else Vector3(1, 0, 0)
	return {deep = deep, normal = n.normalized(), at = spot}


## Плечом в другого зверя. У себя на экране каждый двигает только себя: тяжёлый почти не замечает лёгкого,
## а лёгкий едет вместе с ним. Сосед на экране опаздывает, поэтому чуть зайти друг в друга можно, а глубоко нельзя.
func _shoulder(o: Hull, gone: Vector3, turned: float, way: Vector3, dt: float) -> Vector3:
	var c := _clash(o, gone, turned)
	if c.is_empty():
		return Vector3.ZERO
	var deep: float = c.deep
	var n: Vector3 = c.normal
	var mine := way.dot(n) / maxf(dt, 0.001)
	var theirs := 0.0 if o.fixed else o.vel.dot(n)
	var share := 1.0 if o.fixed else o.kilos / (kilos + o.kilos)
	hits.append({at = c.at, normal = n, speed = maxf(theirs - mine, 0.0), what = 2})
	var together := lerpf(mine, theirs, share)
	# разойтись: чем глубже, тем живее
	var want := maxf(mine, together + minf(deep * 9.0, 2.4) * share)
	if deep > 0.10:
		want = maxf(want, theirs + 0.5 * share)
	return n * (want - mine) * dt
