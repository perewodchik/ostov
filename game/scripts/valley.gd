class_name Valley
extends Node3D
# Долина большая, поэтому земля и растения стоят не все сразу: рядом с камерой подробные, дальше простые, а трава
# только там, где её видно. Куски готовит Gardener в своих потоках, здесь их расставляют понемногу за кадр.
# Что где растёт, решает Rust (crates/world), поэтому у всех игроков долина одна.

const SIDE := 40.0
const ROW := 10
## Ближе этого, м, земля самая подробная, потом средняя и простая.
const NEAR := [9.0, 46.0, 125.0]

## Растения: сторона квадрата, до скольких метров подробные, докуда видно (0: отовсюду), докуда тень, материал.
const BEDS := [
	{side = 8.0, near = 9.0, reach = 42.0, dark = 0.0},
	{side = 10.0, near = 13.0, reach = 80.0, dark = 24.0},
	{side = 10.0, near = 10.0, reach = 44.0, dark = 0.0},
	{side = 10.0, near = 15.0, reach = 85.0, dark = 30.0},
	{side = 20.0, near = 20.0, reach = 0.0, dark = 80.0},
	{side = 20.0, near = 16.0, reach = 0.0, dark = 65.0},
	{side = 8.0, near = 11.0, reach = 64.0, dark = 22.0},
]
## Травы: вдали стеблей меньше, но каждый крупнее, поэтому поляна не редеет.
const GRASS := [0, 2, 6]

var hands := Gardener.new()
var green: Array[ShaderMaterial] = []
## Кусты, по которым попадает удар: клетка 2 на 2 м -> [место и размер].
var bushes := {}
## Кого ещё держит земля, кроме камеры: зверь игрока, если камера далеко.
var guests: Callable = func() -> Array[Vector3]: return []

var _level := 2
var _soil := {} # кусок -> {node, level, asked}
var _hard := {} # кусок -> тело или null, пока готовится
var _beds := {} # Vector3i(вид, x, z) -> {near, far, shade, count, mid} или {} пока готовится
var _meshes: Array[Array] = []
var _land: ShaderMaterial
var _eye := Vector3.INF
var _seen := Vector3.INF
var _tick := 0


func _init(land: ShaderMaterial) -> void:
	_land = land


func _ready() -> void:
	for i in BEDS.size():
		_meshes.append([_mesh(Land.plant_mesh(i, false)), _mesh(Land.plant_mesh(i, true))])
		var m := ShaderMaterial.new()
		m.shader = load("res://shaders/%s.gdshader" % ("palm" if i in [3, 4, 5] else "plant"))
		green.append(m)
		m.set_shader_parameter("reach", BEDS[i].reach)
		m.set_shader_parameter("thin", 1.0 if i in GRASS else 0.0)
		match i:
			1: m.set_shader_parameter("light", Color(0.385, 0.440, 0.210))
			6:
				m.set_shader_parameter("dark", Color(0.10, 0.115, 0.045))
				m.set_shader_parameter("light", Color(0.50, 0.46, 0.25))
				m.set_shader_parameter("sway", 0.11)
			3, 4, 5:
				m.set_shader_parameter("dark", Color(0.022, 0.066, 0.024))
				m.set_shader_parameter("light", Color(0.215, 0.310, 0.095))
				m.set_shader_parameter("stiff", 1.0)
				m.set_shader_parameter("sway", 0.05 if i == 3 else 0.010)
	var rim := MeshInstance3D.new()
	rim.mesh = _mesh(Land.rim())
	rim.material_override = _land
	rim.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(rim)
	for j in ROW:
		for i in ROW:
			_soil[Vector2i(i, j)] = {node = null, level = 9, asked = 3}
			hands.soil(i, j, 3)
	# деревья видны издалека, поэтому стоят сразу во всей долине
	var b := Land.bounds()
	for k in [4, 5]:
		var s: float = BEDS[k].side
		for j in range(floori((b.z - b.y) / s) - 1, ceili((b.z + b.y) / s) + 1):
			for i in range(floori((b.x - b.y) / s) - 1, ceili((b.x + b.y) / s) + 1):
				if Vector2((i + 0.5) * s - b.x, (j + 0.5) * s - b.z).length() < b.y + s:
					_plant(k, i, j)
	arrive(Vector3.ZERO)


static func _mesh(arrays: Array) -> ArrayMesh:
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh


func grade(level: int) -> void:
	_level = level
	for key: Vector3i in _beds: _reach(key)
	_seen = Vector3.INF


## Всё вокруг этого места должно быть готово сейчас: в начале игры, при переносе и для съёмки.
func arrive(at: Vector3) -> void:
	_eye = at
	_ask()
	while hands.left() > 0:
		var got := hands.take(true)
		if got.is_empty():
			push_error("долина не дождалась кусков: %d" % hands.left())
			break
		_put(got)
	_seen = Vector3.INF
	_ask()
	while hands.left() > 0: _put(hands.take(true))
	_thin()


func _process(_dt: float) -> void:
	var c := get_viewport().get_camera_3d()
	if c == null or not is_visible_in_tree():
		return
	_eye = c.global_position
	_tick += 1
	# готового за кадр ставим немного, чтобы кадр не дёрнулся
	var till := Time.get_ticks_usec() + 1500
	while hands.left() > 0:
		var got := hands.take(false)
		if got.is_empty(): break
		_put(got)
		if Time.get_ticks_usec() > till: break
	if _tick % 4 == 0 and _seen.distance_to(_eye) > 1.0:
		_ask()
		_thin()
	if _tick % 16 == 0: _ground()


func _ask() -> void:
	_seen = _eye
	var at := Vector2(_eye.x, _eye.z)
	var k: float = [0.55, 0.8, 1.0][_level]
	for c: Vector2i in _soil:
		var s: Dictionary = _soil[c]
		var off := _gap(at, Land.patch_middle(c.x, c.y), SIDE)
		var want := 3
		for l in 3:
			# обратно к простому только отойдя подальше, иначе кусок мигал бы на границе
			if off < NEAR[l] * k + (5.0 if s.level <= l else 0.0):
				want = l
				break
		if s.asked != want and s.level != 9:
			s.asked = want
			if s.level != want: hands.soil(c.x, c.y, want)
	_ground()
	for kind in BEDS.size():
		var b: Dictionary = BEDS[kind]
		if b.reach == 0.0: continue
		var side: float = b.side
		var far: float = b.reach * [0.6, 0.8, 1.0][_level]
		var n := ceili(far / side)
		var mid := Vector2i(floori(at.x / side), floori(at.y / side))
		var want: Array[Vector2i] = []
		for j in range(-n, n + 1):
			for i in range(-n, n + 1):
				var c := mid + Vector2i(i, j)
				if Vector3i(kind, c.x, c.y) not in _beds and _gap(at, (Vector2(c) + Vector2(0.5, 0.5)) * side, side) < far:
					want.append(c)
		want.sort_custom(func(p: Vector2i, q: Vector2i) -> bool: return (p - mid).length_squared() < (q - mid).length_squared())
		for c in want: _plant(kind, c.x, c.y)
	for key: Vector3i in _beds.keys():
		var b: Dictionary = BEDS[key.x]
		if b.reach == 0.0 or _beds[key].is_empty(): continue
		if _gap(at, (Vector2(key.y, key.z) + Vector2(0.5, 0.5)) * b.side, b.side) > b.reach + 12.0:
			for n: Node in _beds[key].nodes: n.queue_free()
			for c: Vector2i in _beds[key].bushes: bushes.erase(c)
			_beds.erase(key)


## Твёрдая земля и стволы нужны только там, где есть кому на них наступить.
func _ground() -> void:
	var feet: Array[Vector3] = guests.call()
	feet.append(_eye)
	for c: Vector2i in _soil:
		var mid := Land.patch_middle(c.x, c.y)
		var off := INF
		for f in feet: off = minf(off, _gap(Vector2(f.x, f.z), mid, SIDE))
		if off < 26.0 and c not in _hard:
			_hard[c] = null
			hands.soil(c.x, c.y, -1)
		elif off > 70.0 and _hard.get(c):
			_hard[c].queue_free()
			_hard.erase(c)
	for key: Vector3i in _beds:
		var bed: Dictionary = _beds[key]
		if bed.is_empty() or bed.hard.is_empty(): continue
		var s: float = BEDS[key.x].side
		var off := INF
		for f in feet: off = minf(off, _gap(Vector2(f.x, f.z), (Vector2(key.y, key.z) + Vector2(0.5, 0.5)) * s, s))
		if off < 26.0 and bed.body == null:
			bed.body = _trunks(bed.hard)
		elif off > 60.0 and bed.body:
			bed.body.queue_free()
			bed.body = null


## Сколько от точки до квадрата: внутри ноль.
static func _gap(p: Vector2, mid: Vector2, side: float) -> float:
	var d := (p - mid).abs() - Vector2.ONE * side * 0.5
	return Vector2(maxf(d.x, 0.0), maxf(d.y, 0.0)).length()


func _plant(kind: int, x: int, z: int) -> void:
	_beds[Vector3i(kind, x, z)] = {}
	hands.bed(kind, x, z, BEDS[kind].side)


func _put(got: Array) -> void:
	match got[0]:
		-1: _put_soil(Vector2i(got[1], got[2]), got[3], got[4])
		-2: _put_hard(Vector2i(got[1], got[2]), got[3])
		_: _put_bed(Vector3i(got[0], got[1], got[2]), got[3], got[4])


func _put_soil(c: Vector2i, level: int, arrays: Array) -> void:
	var s: Dictionary = _soil[c]
	if level != s.asked and s.level != 9: return # пока готовили, понадобился другой
	if s.node == null:
		s.node = MeshInstance3D.new()
		s.node.material_override = _land
		add_child(s.node)
	s.node.mesh = _mesh(arrays)
	s.node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_ON if level < 3 else GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	s.level = level


func _put_hard(c: Vector2i, heights: PackedFloat32Array) -> void:
	var n := roundi(sqrt(heights.size()))
	var form := HeightMapShape3D.new()
	form.map_width = n
	form.map_depth = n
	# у этой формы шаг сетки всегда метр: сжимаем её саму, а высоты заранее растягиваем
	var k := SIDE / (n - 1)
	for i in heights.size(): heights[i] /= k
	form.map_data = heights
	var shape := CollisionShape3D.new()
	shape.shape = form
	shape.scale = Vector3.ONE * k
	var mid := Land.patch_middle(c.x, c.y)
	var body := StaticBody3D.new()
	body.position = Vector3(mid.x, 0, mid.y)
	body.add_child(shape)
	add_child(body)
	_hard[c] = body


func _put_bed(key: Vector3i, look: PackedFloat32Array, hard: PackedFloat32Array) -> void:
	var kind := key.x
	var b: Dictionary = BEDS[kind]
	var n := look.size() / 16
	var bed := {nodes = [] as Array[MultiMeshInstance3D], count = n, hard = hard, body = null, bushes = [] as Array[Vector2i]}
	_beds[key] = bed
	if n == 0: return
	for mesh: Mesh in _meshes[kind] + ([_meshes[kind][1]] if b.dark > 0.0 else []):
		var mm := MultiMesh.new()
		mm.transform_format = MultiMesh.TRANSFORM_3D
		mm.use_custom_data = true
		mm.mesh = mesh
		mm.instance_count = n
		mm.buffer = look
		var node := MultiMeshInstance3D.new()
		node.multimesh = mm
		node.material_override = green[kind]
		bed.nodes.append(node)
	var box: AABB = bed.nodes[0].get_aabb().merge(bed.nodes[1].get_aabb()).grow(0.15)
	for i in bed.nodes.size():
		var node: MultiMeshInstance3D = bed.nodes[i]
		# граница считается от середины коробки, поэтому коробка у всех одна
		node.custom_aabb = box
		node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_SHADOWS_ONLY if i == 2 else GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		add_child(node)
	_reach(key)
	if kind == 1 or kind == 3:
		for k in range(0, look.size(), 16):
			var c := Vector2i(floori(look[k + 3] * 0.5), floori(look[k + 11] * 0.5))
			if c not in bushes:
				bushes[c] = []
				bed.bushes.append(c)
			bushes[c].append(Vector4(look[k + 3], look[k + 7], look[k + 11], look[k + 13] * (0.75 if kind == 3 else 0.35)))


## Граница между подробным и простым и докуда тень.
func _reach(key: Vector3i) -> void:
	if _beds[key].is_empty(): return
	var b: Dictionary = BEDS[key.x]
	var nodes: Array[MultiMeshInstance3D] = _beds[key].nodes
	if nodes.is_empty(): return
	var edge: float = (b.near + b.side * 0.5) * [0.45, 0.7, 1.0][_level]
	nodes[0].visibility_range_end = edge
	nodes[1].visibility_range_begin = edge
	if nodes.size() > 2: nodes[2].visibility_range_end = b.dark * [0.4, 0.7, 1.0][_level]


## Вдали рисуем не каждый стебель: копии стоят по очереди, и лишние с конца просто не показываем.
func _thin() -> void:
	var at := Vector2(_eye.x, _eye.z)
	for key: Vector3i in _beds:
		if key.x not in GRASS or _beds[key].is_empty(): continue
		var bed: Dictionary = _beds[key]
		var s: float = BEDS[key.x].side
		var off := _gap(at, (Vector2(key.y, key.z) + Vector2(0.5, 0.5)) * s, s)
		var n := ceili(bed.count * minf(1.0, crowd(off) + 0.02))
		for node: MultiMeshInstance3D in bed.nodes: node.multimesh.visible_instance_count = n


## Какая доля стеблей видна на этом расстоянии. То же самое считает plant.gdshaderinc.
static func crowd(off: float) -> float:
	return lerpf(1.0, 0.26, smoothstep(7.0, 22.0, off))


## Стволы твёрдые и гнутся так же, как нарисованы. Камера их не боится: они тонкие, и сквозь них не страшно пролететь.
func _trunks(t: PackedFloat32Array) -> StaticBody3D:
	var body := StaticBody3D.new()
	body.collision_layer = Hull.TREE
	for k in range(0, t.size(), 7):
		var a := Vector3(t[k], t[k + 1], t[k + 2])
		var b := Vector3(t[k + 3], t[k + 4], t[k + 5])
		var c := CapsuleShape3D.new()
		c.radius = t[k + 6]
		c.height = a.distance_to(b) + c.radius * 2.0
		var s := CollisionShape3D.new()
		s.shape = c
		s.transform = Transform3D(Basis(Quaternion(Vector3.UP, (b - a).normalized())), (a + b) * 0.5)
		body.add_child(s)
	add_child(body)
	return body


## Для проверок: без травы видно ноги.
func bald(on := true) -> void:
	for key: Vector3i in _beds:
		if not _beds[key].is_empty():
			for n: Node3D in _beds[key].nodes: n.visible = not on
	set_process(not on)
