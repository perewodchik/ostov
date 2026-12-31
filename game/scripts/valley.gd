class_name Valley
extends Node3D
# Долина большая, поэтому земля и растения стоят не все сразу: рядом с камерой подробные, дальше простые, а трава
# только там, где её видно. Куски готовит Gardener в своих потоках, здесь их расставляют понемногу за кадр.
# Что где растёт, решает Rust (crates/world), поэтому у всех игроков долина одна.

## С куста сорвали плод: Shore его качнёт.
signal picked(at: Vector3)

const SIDE := 40.0
const ROW := 10
## Ближе этого, м, земля самая подробная, потом средняя и простая.
const NEAR := [9.0, 46.0, 125.0]

## Растения по порядку из `land::KINDS`: сторона квадрата, до скольких метров подробные, докуда средние (у деревьев дальше
## совсем простые), докуда видно (0: отовсюду), докуда тень, чем рисуется и что своего в шейдере.
const BEDS := [
	{side = 8.0, near = 9.0, reach = 42.0, dark = 0.0, look = "plant", own = {}},
	{side = 10.0, near = 13.0, reach = 80.0, dark = 24.0, look = "plant", own = {light = Color(0.385, 0.440, 0.210)}},
	{side = 10.0, near = 10.0, reach = 44.0, dark = 0.0, look = "plant", own = {}},
	{side = 10.0, near = 15.0, reach = 85.0, dark = 30.0, look = "palm", own = {sway = 0.05}},
	{side = 20.0, near = 20.0, mid = 70.0, reach = 0.0, dark = 80.0, look = "palm", own = {}},
	{side = 20.0, near = 16.0, mid = 62.0, reach = 0.0, dark = 65.0, look = "palm", own = {}},
	{side = 8.0, near = 11.0, reach = 64.0, dark = 22.0, look = "plant", own = {dark = Color(0.10, 0.115, 0.045), light = Color(0.50, 0.46, 0.25), sway = 0.11}},
	# лес: с досками корней, стройные, корявые, поваленные
	{side = 20.0, near = 20.0, mid = 68.0, reach = 0.0, dark = 90.0, look = "flora", own = {wide = 3.4, grain = 1.5, gloom = 1.0, sway = 0.45, bark = Color(0.47, 0.43, 0.38), dark = Color(0.10, 0.19, 0.09), light = Color(0.36, 0.45, 0.21)}},
	{side = 20.0, near = 18.0, mid = 62.0, reach = 0.0, dark = 90.0, look = "flora", own = {wide = 2.6, gloom = 1.0, sway = 0.55, bark = Color(0.40, 0.33, 0.27), dark = Color(0.11, 0.22, 0.12), light = Color(0.34, 0.46, 0.25)}},
	{side = 20.0, near = 18.0, mid = 62.0, reach = 0.0, dark = 90.0, look = "flora", own = {wide = 3.0, gloom = 1.0, sway = 0.35, bark = Color(0.33, 0.27, 0.23), dark = Color(0.09, 0.16, 0.10), light = Color(0.31, 0.39, 0.20)}},
	{side = 20.0, near = 14.0, mid = 45.0, reach = 0.0, dark = 60.0, look = "flora", own = {bark = Color(0.33, 0.26, 0.21), dark = Color(0.10, 0.18, 0.09)}},
	{side = 20.0, near = 16.0, mid = 60.0, reach = 0.0, dark = 75.0, look = "flora", own = {wide = 2.4, sway = 0.22, bark = Color(0.42, 0.35, 0.30), dark = Color(0.13, 0.22, 0.10), light = Color(0.38, 0.46, 0.21)}},
	{side = 10.0, near = 9.0, reach = 46.0, dark = 14.0, look = "flora", own = {bark = Color(0.36, 0.30, 0.25)}},
	{side = 10.0, near = 13.0, reach = 72.0, dark = 34.0, look = "flora", own = {low = 1.0, gloom = 1.0, sway = 0.10, dark = Color(0.07, 0.17, 0.08), light = Color(0.33, 0.47, 0.19)}},
	{side = 10.0, near = 7.0, reach = 40.0, dark = 14.0, look = "flora", own = {}},
	{side = 10.0, near = 9.0, reach = 56.0, dark = 22.0, look = "flora", own = {}},
	{side = 20.0, near = 12.0, mid = 40.0, reach = 110.0, dark = 40.0, look = "flora", own = {}},
	{side = 10.0, near = 8.0, reach = 60.0, dark = 24.0, look = "flora", own = {}},
	{side = 10.0, near = 8.0, reach = 56.0, dark = 24.0, look = "flora", own = {low = 1.0, sway = 0.06, bark = Color(0.42, 0.34, 0.27), dark = Color(0.22, 0.22, 0.12), light = Color(0.52, 0.50, 0.32)}},
	{side = 20.0, near = 14.0, mid = 50.0, reach = 0.0, dark = 50.0, look = "flora", own = {low = 1.0, sway = 0.12, bark = Color(0.40, 0.32, 0.26), dark = Color(0.13, 0.23, 0.08), light = Color(0.38, 0.48, 0.20)}},
]
const PALMS := [4, 5]
const BERRY := 19
## Кусты, которые шелестят от удара и от бегущего мимо: вид -> размах при росте 1.
const RUSTLE := {1: 0.35, 3: 0.75, 13: 0.95, 18: 0.5, 19: 1.05}
## Травы: вдали стеблей меньше, но каждый крупнее, поэтому поляна не редеет.
const GRASS := [0, 2, 6]

var hands := Gardener.new()
var green: Array[ShaderMaterial] = []
## Кусты, по которым попадает удар: клетка 2 на 2 м -> [место и размер].
var bushes := {}
## Чему ставить зверей рядом (гнётся) и чему глаз камеры (тает на пути к зверю).
var bent: Array[ShaderMaterial] = []
var melting: Array[ShaderMaterial] = []
var orchard := Orchard.new()
## Кого ещё держит земля, кроме камеры: зверь игрока, если камера далеко.
var guests: Callable = func() -> Array[Vector3]: return []

var _level := 2
var _soil := {} # кусок -> {node, level, asked}
var _hard := {} # кусок -> тело или null, пока готовится
var _beds := {} # Vector3i(вид, x, z) -> {near, far, shade, count, mid} или {} пока готовится
var _meshes: Array[Array] = []
var _land: ShaderMaterial
var _woody: Array[Vector3i] = [] # где есть твёрдые стволы
var _shy: Array[Vector3i] = [] # кусты, которых ещё нет в bushes
var _gone: Array[Vector3i] = [] # убрать, когда будет время
var _feet: Array[Vector3] = []
var _mids := {} # кусок -> его середина
var _sides := PackedFloat32Array()
var _reaches := PackedFloat32Array()
var _eye := Vector3.INF
var _seen := Vector3.INF
var _tick := 0
var _wakes: Array[Vector4] = [] # где пробежали: место xz, сколько прошло и сила
var _paths: Array[Vector4] = [] # где зверь был и где в последний раз качнул траву
var _giant: Array[MeshInstance3D] = []
var _dusk := ReflectionProbe.new()
var _mist := FogVolume.new()
var _beams := MultiMeshInstance3D.new()


func _init(land: ShaderMaterial) -> void:
	_land = land


func _ready() -> void:
	for i in BEDS.size():
		var b: Dictionary = BEDS[i]
		var all := []
		for level in (3 if "mid" in b else 2): all.append(_mesh(Land.plant_mesh(i, level)))
		_meshes.append(all)
		var m := ShaderMaterial.new()
		m.shader = load("res://shaders/%s.gdshader" % b.look)
		green.append(m)
		m.set_shader_parameter("reach", b.reach)
		m.set_shader_parameter("thin", 1.0 if i in GRASS else 0.0)
		if b.look == "palm":
			m.set_shader_parameter("dark", Color(0.022, 0.066, 0.024))
			m.set_shader_parameter("light", Color(0.215, 0.310, 0.095))
			m.set_shader_parameter("stiff", 1.0)
			m.set_shader_parameter("sway", 0.010)
		for key: String in b.own: m.set_shader_parameter(key, b.own[key])
		# стволы и листва пальм высоко, их зверь не гнёт
		if b.look == "plant" or i == 3 or b.own.get("low", 0.0) > 0.0: bent.append(m)
		if b.look != "plant": melting.append(m)
	orchard.material = green[BERRY]
	add_child(orchard)
	_stand_giant()
	_grove()
	var rim := MeshInstance3D.new()
	rim.mesh = _mesh(Land.rim())
	rim.material_override = _land
	rim.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(rim)
	for b: Dictionary in BEDS:
		_sides.append(b.side)
		_reaches.append(b.reach)
	for j in ROW:
		for i in ROW:
			_mids[Vector2i(i, j)] = Land.patch_middle(i, j)
			_soil[Vector2i(i, j)] = {node = null, level = 9, asked = 3}
			hands.soil(i, j, 3)
	# деревья видны издалека, поэтому стоят сразу во всей долине
	var b := Land.bounds()
	for k in BEDS.size():
		if BEDS[k].reach > 0.0: continue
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
	_reach_giant()
	_seen = Vector3.INF


## Всё вокруг этого места должно быть готово сейчас: в начале игры, при переносе и для съёмки.
func arrive(at: Vector3) -> void:
	_eye = at
	for pass_ in 2: # сперва самое простое на всю долину, потом подробное вокруг
		_ask()
		while hands.left() > 0:
			var got := hands.take(true)
			if got.is_empty(): break
			_put(got)
		if hands.left() > 0: push_error("долина не дождалась кусков: %d" % hands.left())
	_thin()
	while _firm(): pass


func _process(dt: float) -> void:
	var c := get_viewport().get_camera_3d()
	if c == null or not is_visible_in_tree():
		return
	_eye = c.global_position
	_tick += 1
	# готового за кадр ставим немного, и заботы тоже по одной в кадр: тогда ни один не дёрнется
	var till := Time.get_ticks_usec() + 1200
	while hands.left() > 0:
		var got := hands.take(false)
		if got.is_empty(): break
		_put(got)
		if Time.get_ticks_usec() > till: break
	match _tick % 6:
		0: if _seen.distance_to(_eye) > 1.0: _ask()
		2: if _seen.distance_to(_eye) > 0.0: _thin()
		4: _ground()
		_: _firm()
	while _gone and Time.get_ticks_usec() < till + 300: _drop(_gone.pop_back())
	_settle_wakes(dt)


func _ask() -> void:
	_seen = _eye
	var at := Vector2(_eye.x, _eye.z)
	var k: float = [0.55, 0.8, 1.0][_level]
	for c: Vector2i in _soil:
		var s: Dictionary = _soil[c]
		var off := _gap(at, _mids[c], SIDE)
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
	var gone := hands.survey(at, _sides, _reaches, [0.6, 0.8, 1.0][_level])
	for i in range(0, gone.size(), 3): _gone.append(Vector3i(gone[i], gone[i + 1], gone[i + 2]))


func _drop(key: Vector3i) -> void:
	if key not in _beds: return
	for n: Node in _beds[key].nodes: n.queue_free()
	for c: Vector2i in _beds[key].bushes: bushes.erase(c)
	_beds.erase(key)


## Твёрдая земля нужна только там, где есть кому на неё наступить.
func _ground() -> void:
	_feet = guests.call()
	_feet.append(_eye)
	for c: Vector2i in _soil:
		var off := INF
		for f in _feet: off = minf(off, _gap(Vector2(f.x, f.z), _mids[c], SIDE))
		if off < 26.0 and c not in _hard:
			_hard[c] = null
			hands.soil(c.x, c.y, -1)
		elif off > 70.0 and _hard.get(c):
			_hard[c].queue_free()
			_hard.erase(c)


## Стволы рядом становятся твёрдыми, а кустам пора знать, что их заденут. За раз одно дело. Правда, если было что делать.
func _firm() -> bool:
	for key: Vector3i in _woody:
		var bed: Dictionary = _beds[key]
		var s: float = BEDS[key.x].side
		var off := INF
		for f in _feet: off = minf(off, _gap(Vector2(f.x, f.z), (Vector2(key.y, key.z) + Vector2(0.5, 0.5)) * s, s))
		if off < 28.0 and bed.body == null:
			bed.body = _trunks(bed.hard)
			return true
		elif off > 60.0 and bed.body:
			bed.body.queue_free()
			bed.body = null
			return true
	for key: Vector3i in _shy:
		if key not in _beds:
			_shy.erase(key)
			return true
		var s: float = BEDS[key.x].side
		if _gap(Vector2(_eye.x, _eye.z), (Vector2(key.y, key.z) + Vector2(0.5, 0.5)) * s, s) < 14.0:
			_shy.erase(key)
			_know(key)
			return true
	return false


func _know(key: Vector3i) -> void:
	var look: PackedFloat32Array = _beds[key].look
	_beds[key].look = PackedFloat32Array()
	for k in range(0, look.size(), 16):
		var c := Vector2i(floori(look[k + 3] * 0.5), floori(look[k + 11] * 0.5))
		if c not in bushes:
			bushes[c] = []
			_beds[key].bushes.append(c)
		bushes[c].append(Vector4(look[k + 3], look[k + 7], look[k + 11], look[k + 13] * RUSTLE[key.x]))


## Сколько от точки до квадрата: внутри ноль.
static func _gap(p: Vector2, mid: Vector2, side: float) -> float:
	var d := (p - mid).abs() - Vector2.ONE * side * 0.5
	return Vector2(maxf(d.x, 0.0), maxf(d.y, 0.0)).length()


func _plant(kind: int, x: int, z: int) -> void:
	hands.bed(kind, x, z, BEDS[kind].side)


func _put(got: Array) -> void:
	match got[0]:
		-1: _put_soil(Vector2i(got[1], got[2]), got[3], got[4])
		-2: _put_hard(Vector2i(got[1], got[2]), got[3])
		_: _put_bed(Vector3i(got[0], got[1], got[2]), got[3], got[4], got[5], got[6])


func _put_soil(c: Vector2i, level: int, surface: Dictionary) -> void:
	var s: Dictionary = _soil[c]
	if level != s.asked and s.level != 9: return # пока готовили, понадобился другой
	if s.node == null:
		s.node = MeshInstance3D.new()
		s.node.material_override = _land
		add_child(s.node)
	var mesh := ArrayMesh.new()
	RenderingServer.mesh_add_surface(mesh.get_rid(), surface)
	mesh.custom_aabb = surface.aabb
	s.node.mesh = mesh
	s.node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_ON if level < 3 else GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	s.level = level


func _put_hard(c: Vector2i, heights: PackedFloat32Array) -> void:
	var n := roundi(sqrt(heights.size()))
	var form := HeightMapShape3D.new()
	form.map_width = n
	form.map_depth = n
	# у этой формы шаг сетки всегда метр: сжимаем её саму, а высоты Gardener уже растянул
	var k := SIDE / (n - 1)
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


func _put_bed(key: Vector3i, look: PackedFloat32Array, hard: PackedFloat32Array, box: AABB, big: float) -> void:
	var kind := key.x
	var b: Dictionary = BEDS[kind]
	var n := look.size() / 16
	if n == 0: return
	var bed := {nodes = [] as Array[MultiMeshInstance3D], count = n, hard = hard, body = null, bushes = [] as Array[Vector2i], shade = 99, look = look if kind in RUSTLE else PackedFloat32Array()}
	_beds[key] = bed
	if hard: _woody.append(key)
	if kind in RUSTLE: _shy.append(key)
	# граница считается от середины коробки, поэтому коробка у всех одна
	var own: AABB = _meshes[kind][0].get_aabb()
	var wide := maxf(maxf(-own.position.x, own.end.x), maxf(-own.position.z, own.end.z)) * big * 1.1 + 0.15
	box = AABB(box.position - Vector3(wide, 0.6, wide), box.size + Vector3(wide * 2.0, own.end.y * big * 1.1 + 1.0, wide * 2.0))
	bed.shade = _meshes[kind].size() if b.dark > 0.0 else 99
	var share := 1.0
	if kind in GRASS: share = crowd(_gap(Vector2(_eye.x, _eye.z), (Vector2(key.y, key.z) + Vector2(0.5, 0.5)) * b.side, b.side))
	for mesh: Mesh in _meshes[kind] + ([_meshes[kind][1]] if b.dark > 0.0 else []):
		var mm := MultiMesh.new()
		mm.transform_format = MultiMesh.TRANSFORM_3D
		mm.use_custom_data = true
		mm.mesh = mesh
		mm.instance_count = n
		mm.buffer = look
		if share < 1.0: mm.visible_instance_count = ceili(n * minf(1.0, share + 0.02))
		var node := MultiMeshInstance3D.new()
		node.multimesh = mm
		node.material_override = green[kind]
		node.custom_aabb = box
		node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_SHADOWS_ONLY if bed.nodes.size() == bed.shade else GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		bed.nodes.append(node)
		add_child(node)
	_reach(key)


## Граница между подробным и простым и докуда тень.
func _reach(key: Vector3i) -> void:
	if _beds[key].is_empty(): return
	var b: Dictionary = BEDS[key.x]
	var nodes: Array[MultiMeshInstance3D] = _beds[key].nodes
	if nodes.is_empty(): return
	var edge: float = (b.near + b.side * 0.5) * [0.45, 0.7, 1.0][_level]
	nodes[0].visibility_range_end = edge
	nodes[1].visibility_range_begin = edge
	if "mid" in b:
		var far: float = (b.mid + b.side * 0.5) * [0.5, 0.75, 1.0][_level]
		nodes[1].visibility_range_end = far
		nodes[2].visibility_range_begin = far
	var shade: int = _beds[key].shade
	if nodes.size() > shade: nodes[shade].visibility_range_end = b.dark * [0.4, 0.7, 1.0][_level]


## Вдали рисуем не каждый стебель: копии стоят по очереди, и лишние с конца просто не показываем.
func _thin() -> void:
	var now := hands.thin(Vector2(_eye.x, _eye.z), _sides, GRASS)
	for i in range(0, now.size(), 4):
		var bed: Dictionary = _beds.get(Vector3i(int(now[i]), int(now[i + 1]), int(now[i + 2])), {})
		if bed.is_empty(): continue # поставится сразу с нужной долей
		var n := ceili(bed.count * minf(1.0, now[i + 3] + 0.02))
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


# ---- великан на лугу ----

## Дерево-великан одно, поэтому стоит само, а не копией: корни вылеплены по здешнему склону.
func _stand_giant() -> void:
	var at: Vector3 = Land.sites()["дерево"][0]
	var m := ShaderMaterial.new()
	m.shader = load("res://shaders/flora.gdshader")
	for p: Array in [["wide", 6.0], ["grain", 2.2], ["sway", 0.5], ["bark", Color(0.46, 0.41, 0.35)], ["dark", Color(0.12, 0.19, 0.08)], ["light", Color(0.40, 0.46, 0.21)]]:
		m.set_shader_parameter(p[0], p[1])
	green.append(m)
	melting.append(m)
	var meshes: Array[ArrayMesh] = []
	for level in 3: meshes.append(_mesh(Land.giant(level)))
	for i in 4:
		var node := MeshInstance3D.new()
		node.mesh = meshes[[0, 1, 2, 0][i]] # тень от той же витой коры: от простой на ней были бы пятна
		node.material_override = m
		node.position = at
		node.custom_aabb = meshes[0].get_aabb().grow(0.5)
		node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_SHADOWS_ONLY if i == 3 else GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		add_child(node)
		_giant.append(node)
	_reach_giant()
	# в ствол упираются всем телом, а корни это земля: на них взбираются. Между ними, как в клине, тело застревало бы
	var hard := Land.giant_solid()
	_trunks(hard.slice(0, 35))
	_trunks(hard.slice(35)).collision_layer = 1


func _reach_giant() -> void:
	var k: float = [0.55, 0.8, 1.0][_level]
	_giant[0].visibility_range_end = 42.0 * k
	_giant[1].visibility_range_begin = 42.0 * k
	_giant[1].visibility_range_end = 130.0 * k
	_giant[2].visibility_range_begin = 130.0 * k
	_giant[3].visibility_range_end = 95.0 * k


# ---- сумрак в лесу ----

## Под пологом неба не видно, поэтому и рассеянного света там меньше: без этого лес внутри плоский и светлый.
## И там же висит туман, в нём видно лучи.
func _grove() -> void:
	var s: Array = Land.sites()["лес"]
	var r: float = s[1]
	_dusk.size = Vector3(r * 2.1, 34.0, r * 2.1)
	_dusk.position = s[0] + Vector3.UP * 9.0
	_dusk.interior = true
	_dusk.box_projection = false
	_dusk.cull_mask = 0
	_dusk.intensity = 0.0
	_dusk.blend_distance = 14.0
	_dusk.update_mode = ReflectionProbe.UPDATE_ONCE
	_dusk.ambient_mode = ReflectionProbe.AMBIENT_COLOR
	add_child(_dusk)
	_mist.shape = RenderingServer.FOG_VOLUME_SHAPE_ELLIPSOID
	_mist.size = Vector3(r * 2.3, 20.0, r * 2.3)
	_mist.position = s[0] + Vector3.UP * 3.0
	var f := FogMaterial.new()
	f.density = 0.030
	f.albedo = Color(0.80, 0.90, 0.88)
	f.height_falloff = 0.10
	f.edge_fade = 0.6
	_mist.material = f
	add_child(_mist)
	_shine(s[0], r)


## Лучи сквозь листву: стоят там, где между деревьями просветы.
func _shine(mid: Vector3, r: float) -> void:
	var q := QuadMesh.new()
	q.material = ShaderMaterial.new()
	q.material.shader = load("res://shaders/beam.gdshader")
	q.material.render_priority = 3
	var rng := RandomNumberGenerator.new()
	rng.seed = 14
	var mm := MultiMesh.new()
	mm.transform_format = MultiMesh.TRANSFORM_3D
	mm.use_custom_data = true
	mm.mesh = q
	mm.instance_count = 64
	for i in mm.instance_count:
		var a := rng.randf() * TAU
		var p := mid + Vector3(cos(a), 0, sin(a)) * r * sqrt(rng.randf()) * 0.95
		p.y = Land.height(p.x, p.z) - 0.3
		mm.set_instance_transform(i, Transform3D(Basis.IDENTITY, p))
		mm.set_instance_custom_data(i, Color(rng.randf(), rng.randf_range(0.7, 2.6), rng.randf_range(13.0, 19.0), 0))
	_beams.multimesh = mm
	_beams.custom_aabb = AABB(mid - Vector3(r * 1.6, 5, r * 1.6), Vector3(r * 3.2, 40, r * 3.2))
	_beams.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(_beams)


## Время суток и погода: их же получает Shore.paint.
func paint(s: Dictionary) -> void:
	for m in green: m.set_shader_parameter("night", s.night)
	var up: Color = s.middle.lerp(s.haze, 0.35)
	_dusk.ambient_color = up.lerp(Color(0.42, 0.55, 0.30) * up.get_luminance() * 1.7, 0.55)
	# ночью под деревьями всё равно видно, куда идёшь
	_dusk.ambient_color_energy = s.ambient * lerpf(1.9, 3.4, s.night)
	_beams.visible = s.shafts > 0.01 and _level >= 1
	var m := _beams.multimesh.mesh.surface_get_material(0) as ShaderMaterial
	m.set_shader_parameter("sun", s.way.normalized())
	m.set_shader_parameter("tint", s.light)
	m.set_shader_parameter("power", 0.22 * smoothstep(0.0, 0.2, s.shafts))
	(_mist.material as FogMaterial).density = lerpf(0.030, 0.010, s.night)


# ---- отклик на зверя ----

## Кто где сейчас, по списку из `CreatureView.footing`: за крупным и быстрым трава и кусты ещё качаются.
func passed(who: Array[PackedVector4Array]) -> void:
	_paths.resize(who.size())
	for i in who.size():
		var now := who[i][0]
		var was := _paths[i]
		var step := Vector2(now.x - was.x, now.z - was.z)
		var dt := (Time.get_ticks_usec() - was.w) / 1e6
		if step.length() > 4.0 or dt > 1.5:
			_paths[i] = Vector4(now.x, now.y, now.z, Time.get_ticks_usec())
			continue
		if step.length() < 0.7: continue
		_paths[i] = Vector4(now.x, now.y, now.z, Time.get_ticks_usec())
		# мелкий и тот, кто идёт шагом, почти ничего не качнёт
		var force := smoothstep(1.2, 7.0, step.length() / maxf(dt, 0.01)) * clampf(now.w * 0.75, 0.15, 1.3)
		if force < 0.08: continue
		_wakes.push_front(Vector4(now.x, now.z, 0.0, force))
		if _wakes.size() > 10: _wakes.pop_back()
		if force > 0.4: _brush(Vector3(now.x, now.y, now.z), Vector3(step.x, 0, step.y).normalized(), now.w, force)


## Крупный продрался сквозь кусты: с них летят листья.
func _brush(at: Vector3, way: Vector3, wide: float, force: float) -> void:
	var c := Vector2i(floori(at.x * 0.5), floori(at.z * 0.5))
	for i in 9:
		for b: Vector4 in bushes.get(c + Vector2i(i % 3 - 1, i / 3 - 1), []):
			if Vector2(b.x - at.x, b.z - at.z).length() < b.w * 0.6 + wide * 0.5:
				orchard.shed.emit(Vector3(b.x, b.y + b.w * 0.6, b.z), way * force, 1 + int(3.0 * force), b.w * 0.8)
				return


func _settle_wakes(dt: float) -> void:
	if _wakes.is_empty(): return
	for i in _wakes.size(): _wakes[i].z += dt
	_wakes = _wakes.filter(func(k: Vector4) -> bool: return k.z < 2.5)
	var all := PackedVector4Array(_wakes)
	all.resize(10)
	for m in bent:
		m.set_shader_parameter("wakes", _wakes.size())
		m.set_shader_parameter("wake", all)


## Удар рядом: плоды и кокосы падают, с дерева сыплются листья.
func knocked(at: Vector3, force: float) -> void:
	orchard.knock(at, force)
	var ground := Land.height(at.x, at.z)
	if at.y > ground + 0.25:
		for key: Vector3i in _beds:
			var b: Dictionary = BEDS[key.x]
			if b.reach > 0.0 or key.x == BERRY or _beds[key].is_empty(): continue
			if _gap(Vector2(at.x, at.z), (Vector2(key.y, key.z) + Vector2(0.5, 0.5)) * b.side, b.side) < 0.5:
				orchard.shed.emit(Vector3(at.x, ground + 3.4, at.z), Vector3.ZERO, 3 + int(9.0 * force), 2.2)
				return


## Ближайший куст со спелым плодом не дальше `reach` метров: {id, at: где плод, left: сколько осталось, root: где куст} или пусто.
func fruit_near(at: Vector3, reach: float) -> Dictionary:
	return orchard.near(at, reach)


## Плод съеден: он исчез, куст качнулся, посыпались листья. Ложь, если плодов уже нет.
func pick(id: int) -> bool:
	var ok := orchard.pick(id)
	if ok: picked.emit(orchard._bush[id].origin)
	return ok


## Для сети: сколько плодов на каждом кусте, и поправить один.
func fruit_state() -> PackedInt32Array:
	return orchard.left.duplicate()


func set_fruit(id: int, left: int) -> void:
	orchard.put(id, left)


## Упавшие плоды и кокосы: {slot, sort: 0 плод или 1 кокос, at} или пусто. Они у каждого игрока свои.
func fallen_near(at: Vector3, reach: float) -> Dictionary:
	return orchard.fallen(at, reach)


func take_fallen(slot: int, sort: int) -> bool:
	return orchard.take(slot, sort)


## Для проверок: без травы видно ноги.
func bald(on := true) -> void:
	for key: Vector3i in _beds:
		if not _beds[key].is_empty():
			for n: Node3D in _beds[key].nodes: n.visible = not on
	set_process(not on)
