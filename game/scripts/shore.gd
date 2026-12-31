class_name Shore
extends Node3D
# Берег лагуны: небо, свет, вода, земля, камни и растения. Где что стоит, решает Rust (crates/world).
# Каждый твёрдый предмет сразу получает столкновение той же формы.

var _env := Environment.new()
var _sun := DirectionalLight3D.new()
var traces := Traces.new()
## Земля и растения: рядом подробно, вдали просто.
var valley: Valley
## Кости, водопад, источники, арка и иглы.
var landmarks: Landmarks
var _motes := MultiMeshInstance3D.new()
var _shafts := MeshInstance3D.new()
## Подробное вблизи и простое вдали: [узел вблизи, узел вдали, узел для тени, граница, докуда тень].
var _pairs: Array[Array] = []
var _level := 2
var _green: Array[ShaderMaterial] = []
var _knocks: Array[Vector4] = []


static func place(slot: int) -> Vector3:
	return Land.place(slot)


func _ready() -> void:
	Land.begin_marks()
	_light()
	_water()
	_stones()
	valley = Valley.new(_material("land"))
	add_child(valley)
	_green = valley.green
	landmarks = Landmarks.new()
	add_child(landmarks)
	valley.picked.connect(func(at: Vector3) -> void: _sway(at, 0.35))
	valley.orchard.shed.connect(func(at: Vector3, way: Vector3, much: int, wide: float) -> void: traces.leaves(at, way, much, wide))
	_air()
	add_child(traces)


func _material(which: String) -> ShaderMaterial:
	var m := ShaderMaterial.new()
	m.shader = load("res://shaders/%s.gdshader" % which)
	return m


func _light() -> void:
	_sun.look_at_from_position(Vector3(-0.75, 0.72, 0.80), Vector3.ZERO)
	_sun.light_color = Color(1.0, 0.905, 0.79)
	_sun.light_energy = 3.5
	_sun.light_angular_distance = 0.55
	_sun.shadow_enabled = true
	_sun.directional_shadow_max_distance = 60.0
	_sun.directional_shadow_split_1 = 0.12
	_sun.directional_shadow_split_2 = 0.28
	_sun.directional_shadow_split_3 = 0.55
	_sun.shadow_normal_bias = 1.0
	_sun.shadow_bias = 0.04
	add_child(_sun)

	var sky := Sky.new()
	sky.sky_material = _material("sky")
	sky.process_mode = Sky.PROCESS_MODE_INCREMENTAL # небо меняется весь день, и считать его разом было бы заметно
	sky.radiance_size = Sky.RADIANCE_SIZE_256
	var env := _env
	env.background_mode = Environment.BG_SKY
	env.sky = sky
	env.ambient_light_source = Environment.AMBIENT_SOURCE_SKY
	env.ambient_light_energy = 0.86
	env.tonemap_mode = Environment.TONE_MAPPER_ACES
	env.tonemap_white = 6.0
	env.tonemap_exposure = 1.0
	env.ssao_enabled = true
	env.ssao_radius = 0.40
	env.ssao_intensity = 2.4
	env.ssao_detail = 0.8
	# и на солнце под камнем и стеблем темно: иначе всё будто приклеено к песку
	env.ssao_light_affect = 0.22
	env.ssil_enabled = true
	env.ssil_radius = 2.5
	env.fog_enabled = true
	env.fog_light_color = Color(0.56, 0.70, 0.86)
	env.fog_sun_scatter = 0.12
	env.fog_density = 0.0026
	env.fog_aerial_perspective = 0.55
	env.fog_sky_affect = 0.0
	env.volumetric_fog_enabled = true
	env.volumetric_fog_density = 0.0014
	env.volumetric_fog_albedo = Color(0.92, 0.95, 1.0)
	env.volumetric_fog_anisotropy = 0.6
	env.volumetric_fog_length = 80.0
	env.volumetric_fog_sky_affect = 0.0
	env.glow_enabled = true
	env.glow_intensity = 0.45
	env.glow_bloom = 0.03
	env.glow_hdr_threshold = 1.1
	env.adjustment_enabled = true
	env.adjustment_color_correction = _grade()
	var w := WorldEnvironment.new()
	w.environment = env
	add_child(w)


## Киношный цвет: тени чуть уходят в сине-зелёный, свет в тёплый, середина плотнее.
static func _grade() -> ImageTexture3D:
	const N := 24
	var layers: Array[Image] = []
	for b in N:
		var img := Image.create_empty(N, N, false, Image.FORMAT_RGB8)
		for g in N:
			for r in N:
				var c := Vector3(r, g, b) / (N - 1.0)
				var l := c.dot(Vector3(0.2126, 0.7152, 0.0722))
				# зелень и синева спокойнее, тёплое сочнее: взгляд держится на звере
				var cold := clampf((maxf(c.y, c.z) - c.x) * 2.2, 0.0, 1.0)
				c = Vector3.ONE * l + (c - Vector3.ONE * l) * lerpf(1.06, 0.88, cold)
				c.x += 0.035 * clampf((c.y - maxf(c.x, c.z)) * 3.0, 0.0, 1.0) * smoothstep(0.03, 0.25, l)
				# мягкая S-кривая вокруг середины, чёрное остаётся чёрным
				var s := func(x: float) -> float: return lerpf(clampf(x, 0.0, 1.0), smoothstep(0.0, 1.0, clampf(x, 0.0, 1.0)), 0.30)
				c = Vector3(s.call(c.x), s.call(c.y), s.call(c.z))
				var dark := (1.0 - smoothstep(0.0, 0.45, l)) * smoothstep(0.0, 0.08, l)
				var bright := smoothstep(0.45, 0.95, l)
				c += Vector3(-0.014, 0.006, 0.022) * dark + Vector3(0.014, 0.004, -0.014) * bright
				img.set_pixel(r, g, Color(clampf(c.x, 0, 1), clampf(c.y, 0, 1), clampf(c.z, 0, 1)))
		layers.append(img)
	var t := ImageTexture3D.new()
	t.create(Image.FORMAT_RGB8, N, N, N, false, layers)
	return t


## Пыльца вокруг камеры и лучи от солнца.
func _air() -> void:
	var to_sun := _sun.global_basis.z
	var q := QuadMesh.new()
	q.material = _material("motes")
	q.material.set_shader_parameter("sun", to_sun)
	q.material.render_priority = 4
	var mm := MultiMesh.new()
	mm.transform_format = MultiMesh.TRANSFORM_3D
	mm.mesh = q
	mm.instance_count = 420
	var rng := RandomNumberGenerator.new()
	rng.seed = 7
	for i in mm.instance_count:
		mm.set_instance_transform(i, Transform3D(Basis.IDENTITY, Vector3(rng.randf() * 15.0, rng.randf() * 5.0, rng.randf() * 15.0)))
	_motes.multimesh = mm
	_motes.custom_aabb = AABB(Vector3.ONE * -500.0, Vector3.ONE * 1000.0)
	_motes.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(_motes)
	var full := QuadMesh.new()
	full.size = Vector2(2, 2)
	full.material = _material("shafts")
	full.material.set_shader_parameter("sun", to_sun)
	full.material.render_priority = 20
	_shafts.mesh = full
	_shafts.custom_aabb = AABB(Vector3.ONE * -500.0, Vector3.ONE * 1000.0)
	_shafts.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(_shafts)


## Качество картинки: 2 полное, 1 среднее, 0 простое. Подробность вдали, тени, туман и размер, в котором рисуем.
func grade(level: int) -> void:
	_level = level
	Beast.grade = level
	RenderingServer.global_shader_parameter_set("rich", 1.0 if level == 2 else 0.0)
	_env.ssil_enabled = level == 2
	_env.ssao_enabled = level >= 1
	_env.volumetric_fog_enabled = level >= 1
	_shafts.visible = level >= 1
	_motes.visible = level >= 1
	traces.plenty = [0.35, 0.7, 1.0][level]
	_soften()
	# тень от каждой травинки и от песка под камнем, которую карта теней не видит
	_sun.shadow_contact_shadows_allow = level == 2
	_sun.directional_shadow_max_distance = [28.0, 42.0, 60.0][level]
	RenderingServer.directional_shadow_atlas_set_size([2048, 4096, 4096][level], true)
	var near: float = [0.45, 0.7, 1.0][level]
	for p: Array in _pairs:
		p[0].visibility_range_end = p[3] * near
		p[1].visibility_range_begin = p[3] * near
		if p[2]:
			p[2].visibility_range_end = p[4] * [0.4, 0.7, 1.0][level]
	valley.grade(level)
	landmarks.grade(level)
	_sharpen()


## Перенести мир туда, где сейчас окажется камера: всё вокруг готово до первого кадра.
func arrive(at: Vector3) -> void:
	valley.arrive(at)


## За лепкой картинка всегда в полном размере: рисовать там мало, а зверь крупный, и на мехе видно каждую точку.
var desk := false:
	set(v):
		desk = v
		_sharpen()


func _sharpen() -> void:
	var v := get_viewport()
	var level := 2 if desk else _level
	v.scaling_3d_mode = Viewport.SCALING_3D_MODE_BILINEAR if level == 2 else Viewport.SCALING_3D_MODE_FSR
	v.scaling_3d_scale = [0.67, 0.85, 1.0][level]
	# без сглаживания по кадрам мех и трава мерцают, а лишняя резкость обводит их белым
	v.use_taa = true
	v.fsr_sharpness = [1.4, 0.8, 0.2][level]
	v.screen_space_aa = Viewport.SCREEN_SPACE_AA_DISABLED


var _soft := 0.55


func _soften() -> void:
	_sun.light_angular_distance = _soft if _level == 2 else 0.0


## Время суток и погода: всё, что от них зависит на берегу. Числа считает Weather.
func paint(s: Dictionary) -> void:
	_sun.look_at_from_position(s.way, Vector3.ZERO)
	_sun.light_color = s.light
	_sun.light_energy = s.power
	_sun.visible = s.power > 0.01
	_soft = s.soft
	_soften()
	_env.ambient_light_energy = s.ambient
	_env.tonemap_exposure = s.open
	_env.fog_light_color = s.fog
	_env.fog_density = s.thick
	_env.fog_aerial_perspective = lerpf(0.55, 0.0, s.veil)
	_env.volumetric_fog_density = s.air
	var sky: ShaderMaterial = _env.sky.sky_material
	for p: Array in [["zenith", s.zenith], ["middle", s.middle], ["haze", s.haze], ["sun_color", s.glow], ["cover_", s.cover], ["mist", s.mist], ["stars", s.stars], ["moon", float(s.moon)]]:
		sky.set_shader_parameter(p[0], p[1])
	# у облаков своя яркость, и она бывает больше единицы
	sky.set_shader_parameter("lit_color", Vector3(s.lit.r, s.lit.g, s.lit.b))
	sky.set_shader_parameter("dark_color", Vector3(s.shade.r, s.shade.g, s.shade.b))
	var sea: ShaderMaterial = traces.water
	for p: Array in [["horizon", s.sea], ["zenith", s.top], ["hills", s.hills], ["light", s.deep]]:
		sea.set_shader_parameter(p[0], p[1])
	valley.paint(s)
	var to_sun: Vector3 = s.way.normalized()
	landmarks.sun(to_sun)
	var motes := _motes.multimesh.mesh.surface_get_material(0) as ShaderMaterial
	motes.set_shader_parameter("sun", to_sun)
	motes.set_shader_parameter("night", s.night)
	motes.set_shader_parameter("power", 1.0 - s.cover)
	var shafts := _shafts.mesh.surface_get_material(0) as ShaderMaterial
	shafts.set_shader_parameter("sun", to_sun)
	shafts.set_shader_parameter("tint", s.glow)
	shafts.set_shader_parameter("power", s.shafts)


func simple(on: bool) -> void:
	grade(0 if on else 2)


## Одно и то же место в двух видах. Камера ближе `edge`: подробный, дальше: простой. Тень всегда от простого.
func _pair(near: GeometryInstance3D, far: GeometryInstance3D, shade: GeometryInstance3D, edge: float, dark := 0.0) -> void:
	# граница считается от середины коробки, поэтому коробка у обоих одна
	var box := near.get_aabb().merge(far.get_aabb()).grow(0.15)
	for n: GeometryInstance3D in [near, far, shade]:
		if n == null: continue
		n.custom_aabb = box
		n.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_SHADOWS_ONLY if n == shade else GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	near.visibility_range_end = edge
	far.visibility_range_begin = edge
	if shade:
		shade.visibility_range_end = dark
	_pairs.append([near, far, shade, edge, dark])


func _water() -> void:
	var p := PlaneMesh.new()
	p.size = Vector2(1500, 1500)
	var s := MeshInstance3D.new()
	s.mesh = p
	s.position = Vector3(Land.bounds().x, Land.water(), Land.bounds().z)
	s.material_override = _material("water")
	traces.water = s.material_override
	s.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	s.layers = 4 # следы и тени под лапами ложатся на дно, а не на саму воду
	add_child(s)


## Кто где стоит: трава под ним приминается. По списку из `CreatureView.footing` на каждого, не больше четырёх.
func trample(who: Array[PackedVector4Array]) -> void:
	var near := PackedVector4Array()
	var pads := PackedVector4Array()
	var trunks := PackedVector4Array()
	for f in who.slice(0, 4):
		near.append(f[0])
		pads.append_array(f.slice(1, 9))
		trunks.append_array(f.slice(9, 19))
	near.resize(4)
	pads.resize(32)
	trunks.resize(40)
	valley.passed(who.slice(0, 4))
	for m in valley.bent:
		m.set_shader_parameter("beasts", mini(who.size(), 4))
		m.set_shader_parameter("beast", near)
		m.set_shader_parameter("pad", pads)
		m.set_shader_parameter("trunk", trunks)


## Листва пальм тает между камерой и зверем: иначе лист у самого объектива закрывает весь экран.
func part_leaves(from: Vector3, to: Vector3, much: float) -> void:
	for m in valley.melting:
		m.set_shader_parameter("eye", Vector4(from.x, from.y, from.z, much))
		m.set_shader_parameter("prey", to)


## Растения рядом с местом удара качнулись.
func shake(at: Vector3, force: float) -> void:
	_sway(at, force)
	valley.knocked(at, force)
	# с травы и цветов поднимается пыльца
	var land := Land.height(at.x, at.z)
	if at.y < land + 0.8 and Land.grass(at.x, at.z) > 0.5:
		traces.burst(Vector3(at.x, land + 0.35, at.z), Vector3.UP, 2 + int(4 * force), 0.16, Color(0.72, 0.66, 0.38, 0.22))


func _sway(at: Vector3, force: float) -> void:
	_knocks.push_front(Vector4(at.x, at.z, 0.0, force))
	if _knocks.size() > 4:
		_knocks.pop_back()


func _process(dt: float) -> void:
	if _knocks.is_empty():
		return
	for i in _knocks.size():
		_knocks[i].z += dt
	_knocks = _knocks.filter(func(k: Vector4) -> bool: return k.z < 2.6)
	var all := PackedVector4Array(_knocks)
	all.resize(4)
	for m in _green:
		m.set_shader_parameter("knocks", _knocks.size())
		m.set_shader_parameter("knock", all)


func _body(mesh: Mesh, form: Shape3D, material: Material) -> StaticBody3D:
	var body := StaticBody3D.new()
	var look := MeshInstance3D.new()
	look.mesh = mesh
	look.material_override = material
	body.add_child(look)
	var shape := CollisionShape3D.new()
	shape.shape = form
	body.add_child(shape)
	add_child(body)
	return body


func _mesh(arrays: Array) -> ArrayMesh:
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh


## Камень: подробный вблизи, простой вдали и в тени, столкновение по простому.
func _stone(near: Mesh, far: Mesh, form: Shape3D, material: Material, edge: float) -> StaticBody3D:
	var b := _body(near, form, material)
	var all: Array[MeshInstance3D] = [b.get_child(0)]
	for i in 2:
		var n := MeshInstance3D.new()
		n.mesh = far
		n.material_override = material
		b.add_child(n)
		all.append(n)
	_pair(all[0], all[1], all[2], edge, 70.0)
	return b


## Большие камни: тело, твёрдая глыба и высота над землёй.
var boulders: Array[Dictionary] = []


func _stones() -> void:
	var m := _material("rock")
	var made := {}
	for s: Array in Land.stones():
		var size: Vector3 = s[1]
		var key: Variant = s[3]
		var b: StaticBody3D
		if size.x < 0.7:
			# мелкие камни это двенадцать форм, повёрнутых и растянутых по-разному
			if key not in made:
				var form := Vector3(1.3, 0.8, 1.0)
				var mesh := _mesh(Land.rock(key, form, 12))
				made[key] = [mesh, _mesh(Land.rock(key, form, 5)), mesh.create_convex_shape()]
			b = _stone(made[key][0], made[key][1], made[key][2], m, 9.0)
			b.collision_layer = 4 # через такой зверь перешагивает: о нём знают только лапы
			b.transform = Transform3D(Basis(Vector3.UP, s[2]).scaled(Vector3.ONE * size.z), s[0])
		else:
			# камни у лагуны вылеплены каждый сам, по долине лежат десять форм разного размера
			var shared: bool = key >= 60 and key < 100
			var grow := size.z if shared else 1.0
			var far: ArrayMesh
			var whole := CollisionShape3D.new()
			if shared:
				if key not in made:
					var form := Vector3(1.3, 0.95, 1.0)
					var rough := _mesh(Land.rock(key, form, 11))
					made[key] = [_mesh(Land.rock(key, form, 40)), rough, rough.create_trimesh_shape(), rough.create_convex_shape(true, true)]
				far = made[key][1]
				b = _stone(made[key][0], far, made[key][2], m, 7.0 + size.x * 2.5)
				whole.shape = made[key][3]
				(b.get_child(2) as MeshInstance3D).visibility_range_end = 50.0 + 90.0 * size.x
			else:
				far = _mesh(Land.rock(key, size, 22))
				b = _stone(_mesh(Land.rock(key, size, 60)), far, far.create_trimesh_shape(), m, 5.0 + size.x * 2.5)
				whole.shape = far.create_convex_shape(true, true)
			# лапы стоят на настоящей поверхности, а бок и лоб упираются в выпуклую глыбу: из неё есть только один выход, наружу
			var lump := StaticBody3D.new()
			lump.collision_layer = Hull.ROCK
			lump.add_child(whole)
			b.add_child(lump)
			b.transform = Transform3D(Basis(Vector3.UP, s[2]).scaled(Vector3.ONE * grow), s[0])
			# насколько он торчит из земли: считаем от самого низкого места вокруг, оттуда он выше всего
			var ground: float = Land.height(s[0].x, s[0].z)
			for k in 8:
				var rim: Vector3 = s[0] + Vector3(sin(TAU * k / 8.0), 0, cos(TAU * k / 8.0)) * size.x * 0.5
				ground = minf(ground, Land.height(rim.x, rim.z))
			boulders.append({body = b, lump = lump, high = s[0].y + far.get_aabb().end.y * grow - ground})
		for n in b.get_children():
			if n is MeshInstance3D:
				n.set_instance_shader_parameter("ground", Land.height(s[0].x, s[0].z))
