class_name Scent
extends Node3D
# Запах над землёй: прозрачные пряди и пушинки плывут от еды к зверю. Огибает глубокую воду, камни и стволы.
# Дорогу считает этот файл, плывёт всё на видеокарте (scent.gdshader, scent_mote.gdshader).

const POINTS := 64
const CELL := 1.5
## Глубже этого запах над водой не тянется, м.
const DEEP := 0.45
const LONG := 75.0
const LOW := 0.42 # высота над землёй

## Как сильно пахнет, от 0 до 1. Меняется плавно.
var wish := 0.0
var power := 0.0
## Дорога от еды к зверю, пусто: нет.
var way := PackedVector3Array()

var _pitch := 1.0
var _reach := 0.0
var _tint := Color.WHITE
var _rest := 0.0
var _swap := false # прежняя дорога гаснет, следом придёт новая
var _threads := MeshInstance3D.new()
var _motes := MultiMeshInstance3D.new()
var _paints: Array[ShaderMaterial] = []
var _ball := SphereShape3D.new()
var _ask := PhysicsShapeQueryParameters3D.new()


func _ready() -> void:
	_ball.radius = 0.45
	_ask.shape = _ball
	_ask.collision_mask = Hull.SOLID
	for n: String in ["scent", "scent_mote"]:
		var m := ShaderMaterial.new()
		m.shader = load("res://shaders/%s.gdshader" % n)
		m.render_priority = 3 # после воды, как брызги
		_paints.append(m)
	_threads.mesh = _strands(3)
	_threads.material_override = _paints[0]
	var q := QuadMesh.new()
	q.material = _paints[1]
	var mm := MultiMesh.new()
	mm.transform_format = MultiMesh.TRANSFORM_3D
	mm.use_custom_data = true
	mm.mesh = q
	mm.instance_count = 220
	var rng := RandomNumberGenerator.new()
	rng.seed = 11
	for i in mm.instance_count:
		mm.set_instance_transform(i, Transform3D.IDENTITY)
		mm.set_instance_custom_data(i, Color((i + rng.randf()) / mm.instance_count, rng.randf(), rng.randf(), rng.randf()))
	_motes.multimesh = mm
	for n: GeometryInstance3D in [_threads, _motes]:
		n.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		n.visible = false
		add_child(n)


## Ленты без формы: место каждой точке даёт шейдер.
static func _strands(many: int) -> Mesh:
	var st := SurfaceTool.new()
	st.begin(Mesh.PRIMITIVE_TRIANGLES)
	const N := 160
	for k in many:
		for i in N + 1:
			for y in 2:
				st.set_uv(Vector2(i / float(N), y))
				st.set_uv2(Vector2(k / float(many), 0))
				st.add_vertex(Vector3.ZERO)
		var o := k * (N + 1) * 2
		for i in N:
			for v: int in [0, 1, 2, 1, 3, 2]: st.add_index(o + i * 2 + v)
	return st.commit()


## Тянется от `from` к `to`. Зовут каждый кадр. Неправда, если дороги нет.
func lead(from: Vector3, to: Vector3, tint: Color) -> bool:
	_rest -= get_process_delta_time()
	if way and not _swap:
		var flat := Vector2(from.x - way[0].x, from.z - way[0].z).length()
		_reach = _nearest(to)
		var off := along(_reach) - to
		if _rest <= 0.0 and (flat > 3.0 or Vector2(off.x, off.z).length() > 4.5 or tint != _tint): _swap = true
	if way and _swap and power > 0.02:
		return true
	if way.is_empty() or _swap:
		if _rest > 0.0: return not way.is_empty()
		_rest = 1.5
		_swap = false
		way = find(from, to)
		if way.is_empty(): return false
		_reach = _nearest(to)
		_tint = tint
		var all := PackedVector4Array()
		for p in way: all.append(Vector4(p.x, p.y, p.z, 0))
		var box := AABB(way[0], Vector3.ZERO)
		for p in way: box = box.expand(p)
		_threads.custom_aabb = box.grow(2.0)
		_motes.custom_aabb = box.grow(2.0)
		for m in _paints:
			m.set_shader_parameter("path", all)
			m.set_shader_parameter("pitch", _pitch)
			m.set_shader_parameter("whole", _pitch * (POINTS - 1))
			m.set_shader_parameter("tint", tint)
	return true


## Другая цель: прежняя дорога погаснет, и сразу ляжет новая.
func drop() -> void:
	_rest = 0.0
	_swap = power > 0.02
	if not _swap: way.clear()


func _process(dt: float) -> void:
	power = move_toward(power, 0.0 if _swap else wish, dt * (2.5 if _swap else 0.55 if wish > power else 1.1))
	var seen := power > 0.004 and way.size() > 0
	_threads.visible = seen
	_motes.visible = seen
	if seen:
		for m in _paints:
			m.set_shader_parameter("power", power)
			m.set_shader_parameter("reach", _reach)


## Точка дороги в `s` метрах от еды.
func along(s: float) -> Vector3:
	var k := clampf(s / _pitch, 0.0, POINTS - 1.001)
	return way[int(k)].lerp(way[int(k) + 1], k - int(k))


## Сколько метров от еды до места на дороге, ближайшего к `at`.
func _nearest(at: Vector3) -> float:
	var best := INF
	var s := 0.0
	for i in POINTS - 1:
		var a := Vector2(way[i].x, way[i].z)
		var b := Vector2(way[i + 1].x, way[i + 1].z)
		var p := Vector2(at.x, at.z)
		var k := clampf((p - a).dot(b - a) / maxf((b - a).length_squared(), 1e-6), 0.0, 1.0)
		var d := p.distance_squared_to(a.lerp(b, k))
		if d < best:
			best = d
			s = (i + k) * _pitch
	return s


## Можно ли тут пройти: не глубоко, не обрыв и ничего твёрдого.
func clear(x: float, z: float) -> bool:
	var y := Land.height(x, z)
	if Land.water() - y > DEEP:
		return false
	if absf(Land.height(x + 0.7, z) - y) > 0.9 or absf(Land.height(x, z + 0.7) - y) > 0.9:
		return false
	_ask.transform.origin = Vector3(x, maxf(y, Land.water()) + 0.6, z)
	return get_world_3d().direct_space_state.intersect_shape(_ask, 1).is_empty()


func _straight(a: Vector2, b: Vector2) -> bool:
	var n := ceili(a.distance_to(b) / 0.6)
	for i in range(1, n):
		var p := a.lerp(b, i / float(n))
		# у самой еды и у зверя мешать нечему
		if p.distance_to(a) > 1.2 and p.distance_to(b) > 1.2 and not clear(p.x, p.y): return false
	return true


## Дорога по земле, ровно POINTS точек через равные отрезки, или пусто.
func find(from: Vector3, to: Vector3) -> PackedVector3Array:
	var a := Vector2(from.x, from.z)
	var b := Vector2(to.x, to.z)
	var line := PackedVector2Array([a, b])
	if a.distance_to(b) < 0.5: return PackedVector3Array()
	if not _straight(a, b):
		line = _around(a, b)
		if line.is_empty(): return PackedVector3Array()
	# углы скругляются
	for n in 3:
		var soft := PackedVector2Array([line[0]])
		for i in line.size() - 1:
			# длинный отрезок гнётся только у концов
			var cut := minf(0.25, 2.0 / maxf(line[i].distance_to(line[i + 1]), 0.01))
			if i > 0: soft.append(line[i].lerp(line[i + 1], cut))
			if i < line.size() - 2: soft.append(line[i + 1].lerp(line[i], cut))
		soft.append(line[-1])
		line = soft
	var whole := 0.0
	for i in line.size() - 1: whole += line[i].distance_to(line[i + 1])
	if whole > LONG: return PackedVector3Array()
	_pitch = whole / (POINTS - 1)
	var out := PackedVector3Array()
	var k := 0
	var gone := 0.0
	for i in POINTS:
		var s := minf(i * _pitch, whole)
		while k < line.size() - 2 and gone + line[k].distance_to(line[k + 1]) < s:
			gone += line[k].distance_to(line[k + 1])
			k += 1
		var p := line[k].lerp(line[k + 1], clampf((s - gone) / maxf(line[k].distance_to(line[k + 1]), 1e-6), 0.0, 1.0))
		# над бугорком проходит, а не ныряет в него
		var y := Land.water()
		for by: Vector2 in [Vector2.ZERO, Vector2(0.35, 0), Vector2(-0.35, 0), Vector2(0, 0.35), Vector2(0, -0.35)]: y = maxf(y, Land.height(p.x + by.x, p.y + by.y))
		out.append(Vector3(p.x, y + LOW, p.y))
	return out


func _around(a: Vector2, b: Vector2) -> PackedVector2Array:
	var g := AStarGrid2D.new()
	var box := Rect2(a, Vector2.ZERO).expand(b).grow(10.0)
	g.region = Rect2i(Vector2i((box.position / CELL).floor()), Vector2i((box.size / CELL).ceil()) + Vector2i.ONE)
	g.cell_size = Vector2(CELL, CELL)
	g.diagonal_mode = AStarGrid2D.DIAGONAL_MODE_ONLY_IF_NO_OBSTACLES
	g.update()
	for x in range(g.region.position.x, g.region.end.x):
		for z in range(g.region.position.y, g.region.end.y):
			var p := Vector2(x, z) * CELL
			if p.distance_to(a) > 1.5 and p.distance_to(b) > 1.5 and not clear(p.x, p.y): g.set_point_solid(Vector2i(x, z))
	var from := Vector2i((a / CELL).round())
	var to := Vector2i((b / CELL).round())
	g.set_point_solid(from, false)
	g.set_point_solid(to, false)
	var ids := g.get_point_path(from, to)
	if ids.size() < 2: return PackedVector2Array()
	ids[0] = a
	ids[ids.size() - 1] = b
	# лишние повороты убираем: от угла к углу напрямик
	var out := PackedVector2Array([a])
	var i := 0
	while i < ids.size() - 1:
		var j := ids.size() - 1
		while j > i + 1 and not _straight(ids[i], ids[j]): j -= 1
		out.append(ids[j])
		i = j
	return out
