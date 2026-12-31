class_name Landmarks
extends Node3D
# Приметы долины: кости великана, водопад с ручьём, горячие источники, арка, базальтовая лестница и каменные иглы.
# Формы строит Rust (crates/world/src/landmarks.rs), одинаково у всех игроков. Здесь материалы, твёрдое, вода и пар.

## Гейзер бьёт по настоящим часам, поэтому у всех в одно время, даже когда час в игре стоит.
const EVERY := 88.0
const BURST := 15.0

## До скольких метров подробный вид и докуда тень.
const EDGES := {"кости": [30.0, 95.0], "арка": [48.0, 110.0], "столбы": [38.0, 80.0], "иглы": [52.0, 120.0]}

var _pairs: Array[Array] = [] # [вблизи, вдали, тень, граница, докуда тень]
var _airy: Array[MultiMeshInstance3D] = [] # пар и брызги: на простом качестве их меньше
var _hard: Array[ShaderMaterial] = []
var _jet: MultiMeshInstance3D
var _steam: MultiMeshInstance3D
var _pose := -1.0 # для съёмки: гейзер замер на этой доле извержения


func _ready() -> void:
	for a in OS.get_cmdline_user_args():
		if a.begins_with("geyser="): _pose = float(a.get_slice("=", 1))
	_solids()
	_fall()
	_springs()


func _paint(which: String, set_ := {}, order := 0) -> ShaderMaterial:
	var m := ShaderMaterial.new()
	m.shader = load("res://shaders/%s.gdshader" % which)
	m.render_priority = order
	for k: String in set_: m.set_shader_parameter(k, set_[k])
	return m


func _show(mesh: Mesh, material: Material, shade := false) -> MeshInstance3D:
	var n := MeshInstance3D.new()
	n.mesh = mesh
	n.material_override = material
	n.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_ON if shade else GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(n)
	return n


func _solids() -> void:
	var rock := {rust = Color(0.27, 0.18, 0.12), stone = Color(0.115, 0.112, 0.110), pale = Color(0.25, 0.235, 0.215)}
	var paints := {
		"кости": _paint("bone"),
		"арка": _paint("crag", rock.merged({birds = 0.6})),
		"столбы": _paint("crag", rock.merged({birds = 0.25, green_ = 0.45, pale = Color(0.36, 0.345, 0.32)}, true)),
		"иглы": _paint("crag", {stone = Color(0.27, 0.25, 0.23), pale = Color(0.50, 0.46, 0.40), rust = Color(0.46, 0.29, 0.17), beds = 1.0}),
	}
	for m: ShaderMaterial in paints.values(): _hard.append(m)
	for s: Array in Land.marks():
		var m: Material = paints[s[0]]
		var near := _show(Valley._mesh(s[1]), m)
		var plain := Valley._mesh(s[2])
		var far := _show(plain, m)
		var shade := _show(Valley._mesh(s[6]), m)
		shade.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_SHADOWS_ONLY
		var box := near.get_aabb().merge(far.get_aabb()).grow(0.2)
		for n: MeshInstance3D in [near, far, shade]: n.custom_aabb = box
		_pairs.append([near, far, shade, EDGES[s[0]][0], EDGES[s[0]][1]])
		# лапы стоят на настоящей поверхности, на неё же садятся летуны
		var floor_ := CollisionShape3D.new()
		floor_.shape = Valley._mesh(s[3]).create_trimesh_shape()
		_body(1, [floor_])
		# бок и лоб упираются в выпуклые глыбы и в капсулы вдоль костей
		var forms: Array[CollisionShape3D] = []
		for cloud: PackedVector3Array in s[4]:
			var lump := ConvexPolygonShape3D.new()
			lump.points = cloud
			var c := CollisionShape3D.new()
			c.shape = lump
			forms.append(c)
		var t: PackedFloat32Array = s[5]
		for k in range(0, t.size(), 7):
			var a := Vector3(t[k], t[k + 1], t[k + 2])
			var b := Vector3(t[k + 3], t[k + 4], t[k + 5])
			var pill := CapsuleShape3D.new()
			pill.radius = t[k + 6]
			pill.height = a.distance_to(b) + pill.radius * 2.0
			var c := CollisionShape3D.new()
			c.shape = pill
			c.transform = Transform3D(Basis(Quaternion(Vector3.UP, (b - a).normalized())), (a + b) * 0.5)
			forms.append(c)
		_body(Hull.ROCK, forms)


func _body(layer: int, forms: Array[CollisionShape3D]) -> void:
	var b := StaticBody3D.new()
	b.collision_layer = layer
	b.collision_mask = 0
	for f in forms: b.add_child(f)
	add_child(b)


func _fall() -> void:
	var foot := Vector3.ZERO
	var ledge := Vector3.ZERO
	for i in 3:
		var arrays := Land.fall(i)
		var n := _show(Valley._mesh(arrays), _paint("fall", {seed = i * 5.3, thick = [0.95, 0.75, 0.6][i]}, 3 + i))
		n.custom_aabb = n.get_aabb().grow(0.6)
		if i == 0:
			# где вода встречает озеро и где бьётся об уступ, видно по самой сетке
			var dots: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
			var row := 65
			for k in range(row - 1, dots.size(), row): foot += dots[k] * row / dots.size()
			for k in range(row / 3, dots.size(), row): ledge += dots[k] * row / dots.size()
	foot.y = Land.water()
	var sea := PlaneMesh.new()
	sea.size = Vector2(20, 24)
	var foam := _show(sea, _paint("froth", {foot = Vector2(foot.x, foot.z)}, 2))
	foam.position = Vector3(foot.x - 3.0, Land.water() + 0.02, foot.z)
	_show(Valley._mesh(Land.brook()), _paint("brook", {}, 1))
	_cloud(foot + Vector3(-0.8, 0.2, 0), 34, {round = 3.2, high = 5.5, life = 5.0, size = Vector2(1.2, 4.6), wind = Vector3(-4.5, 0, 0.8), much = 0.30}, 8)
	_cloud(ledge, 8, {round = 1.6, high = 1.6, life = 2.6, size = Vector2(0.7, 2.4), wind = Vector3(-1.6, -1.0, 0.3), much = 0.26}, 7)
	_spray(foot, 150, {high = 2.3, spread = 3.4, base = Vector2(0.5, 2.5), size = 0.16}, 7)


func _springs() -> void:
	var rim := _paint("sinter")
	var hot := _paint("pool")
	var all := Land.pools()
	for i in all.size():
		var edge := Valley._mesh(all[i][0])
		_show(edge, rim, true)
		_show(Valley._mesh(all[i][1]), hot)
		# борт низкий, через него перешагивают: о нём знают только лапы
		var c := CollisionShape3D.new()
		c.shape = edge.create_trimesh_shape()
		_body(4, [c])
		var at: Vector3 = all[i][2]
		var wide: float = edge.get_aabb().size.x * 0.32
		if i < all.size() - 1:
			_cloud(at, 9, {round = wide, high = 3.0 + wide * 2.2, life = 8.0, size = Vector2(0.9, 2.0 + wide), wind = Vector3(2.6, 0, 1.2), much = 0.20}, 6)
		else:
			# столб пара видно с луга, над гейзером он стоит всегда
			_steam = _cloud(at, 26, {round = 0.5, high = 19.0, life = 11.0, size = Vector2(0.8, 6.5), wind = Vector3(7.0, 0, 3.0), much = 0.30}, 9)
			_jet = _spray(at, 320, {high = 12.0, spread = 2.4, base = Vector2(0.16, 0.16), size = 0.34}, 8)


## Клубы: пар над водой и водяная пыль.
func _cloud(at: Vector3, count: int, set_: Dictionary, order: int) -> MultiMeshInstance3D:
	var n := _swarm(at, count, _paint("vapor", set_, order))
	var r: float = set_.round + set_.size.y + (set_.wind as Vector3).length()
	n.custom_aabb = AABB(Vector3(-r, -3, -r), Vector3(r * 2.0, set_.high + set_.size.y + 4.0, r * 2.0))
	return n


func _spray(at: Vector3, count: int, set_: Dictionary, order: int) -> MultiMeshInstance3D:
	var n := _swarm(at, count, _paint("jet", set_, order))
	var r: float = set_.spread * 1.8 + (set_.base as Vector2).length()
	n.custom_aabb = AABB(Vector3(-r, -1, -r), Vector3(r * 2.0, set_.high + 3.0, r * 2.0))
	return n


func _swarm(at: Vector3, count: int, material: Material) -> MultiMeshInstance3D:
	var q := QuadMesh.new()
	q.material = material
	var mm := MultiMesh.new()
	mm.transform_format = MultiMesh.TRANSFORM_3D
	mm.use_custom_data = true
	mm.mesh = q
	mm.instance_count = count
	var rng := RandomNumberGenerator.new()
	rng.seed = count + int(at.x)
	for i in count:
		mm.set_instance_transform(i, Transform3D.IDENTITY)
		mm.set_instance_custom_data(i, Color(rng.randf(), rng.randf(), (i + rng.randf()) / count, rng.randf()))
	var n := MultiMeshInstance3D.new()
	n.multimesh = mm
	n.position = at
	n.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(n)
	_airy.append(n)
	return n


## Откуда светит солнце или луна.
func sun(way: Vector3) -> void:
	for m in _hard: m.set_shader_parameter("sun", way)


func grade(level: int) -> void:
	var near: float = [0.45, 0.7, 1.0][level]
	for p in _pairs:
		p[0].visibility_range_end = p[3] * near
		p[1].visibility_range_begin = p[3] * near
		p[2].visibility_range_end = p[4] * [0.5, 0.8, 1.0][level]
	for n in _airy:
		n.multimesh.visible_instance_count = ceili(n.multimesh.instance_count * [0.5, 0.75, 1.0][level])


## Насколько сильно сейчас бьёт гейзер, от 0 до 1.
static func geyser(clock: float) -> float:
	var t := fposmod(clock, EVERY)
	if t > BURST: return 0.0
	# сперва плюётся, потом бьёт в полную высоту толчками и опадает
	var full := smoothstep(0.0, 2.5, t) * smoothstep(BURST, BURST - 6.0, t)
	return full * (0.80 + 0.20 * sin(t * 2.6)) if t > 1.6 else 0.25 * absf(sin(t * 4.0))


func _process(_dt: float) -> void:
	if not is_visible_in_tree(): return
	var p := _pose if _pose >= 0.0 else geyser(Time.get_unix_time_from_system())
	_jet.visible = p > 0.01
	# высота струи меняется, а сами капли летят своим чередом
	_look(_jet).set_shader_parameter("power", p)
	_look(_steam).set_shader_parameter("power", 0.75 + 1.1 * p)


static func _look(n: MultiMeshInstance3D) -> ShaderMaterial:
	return n.multimesh.mesh.surface_get_material(0) as ShaderMaterial
