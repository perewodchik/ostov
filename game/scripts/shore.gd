class_name Shore
extends Node3D
# Берег лагуны: небо, свет, вода, земля, камни и растения. Где что стоит, решает Rust (crates/world).
# Каждый твёрдый предмет сразу получает столкновение той же формы.

var _env := Environment.new()
var _sun := DirectionalLight3D.new()
var _green: Array[MultiMeshInstance3D] = []


static func place(slot: int) -> Vector3:
	return Land.place(slot)


func _ready() -> void:
	_light()
	_solid(Land.terrain(300), _material("land"))
	_water()
	_stones()
	_plants()


func _material(which: String) -> ShaderMaterial:
	var m := ShaderMaterial.new()
	m.shader = load("res://shaders/%s.gdshader" % which)
	return m


func _light() -> void:
	_sun.look_at_from_position(Vector3(-0.75, 0.72, 0.80), Vector3.ZERO)
	_sun.light_color = Color(1.0, 0.89, 0.74)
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
	sky.process_mode = Sky.PROCESS_MODE_QUALITY
	sky.radiance_size = Sky.RADIANCE_SIZE_256
	var env := _env
	env.background_mode = Environment.BG_SKY
	env.sky = sky
	env.ambient_light_source = Environment.AMBIENT_SOURCE_SKY
	env.ambient_light_energy = 0.72
	env.tonemap_mode = Environment.TONE_MAPPER_ACES
	env.tonemap_white = 6.0
	env.tonemap_exposure = 1.0
	env.ssao_enabled = true
	env.ssao_radius = 0.55
	env.ssao_intensity = 1.8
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
	env.adjustment_saturation = 1.13
	env.adjustment_contrast = 1.10
	var w := WorldEnvironment.new()
	w.environment = env
	add_child(w)


## Для слабого второго компьютера: выключаем самое дорогое и рисуем в меньшем размере.
func simple(on: bool) -> void:
	_env.ssil_enabled = not on
	_env.ssao_enabled = not on
	_env.volumetric_fog_enabled = not on
	_sun.light_angular_distance = 0.0 if on else 0.55
	for g in _green:
		g.visibility_range_end = (14.0 if on else 0.0) if g.name in ["g0", "g2"] else 0.0
	var v := get_viewport()
	v.scaling_3d_mode = Viewport.SCALING_3D_MODE_FSR if on else Viewport.SCALING_3D_MODE_BILINEAR
	v.scaling_3d_scale = 0.6 if on else 1.0
	v.use_taa = not on
	v.screen_space_aa = Viewport.SCREEN_SPACE_AA_FXAA if on else Viewport.SCREEN_SPACE_AA_DISABLED


func _water() -> void:
	var p := PlaneMesh.new()
	p.size = Vector2(520, 520)
	var s := MeshInstance3D.new()
	s.mesh = p
	s.position.y = Land.water()
	s.material_override = _material("water")
	s.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(s)


func _solid(arrays: Array, material: Material) -> Node3D:
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return _body(mesh, mesh.create_trimesh_shape(), material)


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


func _stones() -> void:
	var m := _material("rock")
	var made := {}
	for s: Array in Land.stones():
		var small: bool = s[1].x < 0.7
		var key: Variant = s[3]
		if small:
			# мелкие камни это двенадцать форм, повёрнутых и растянутых по-разному
			if key not in made:
				var mesh := ArrayMesh.new()
				mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, Land.rock(key, Vector3(1.3, 0.8, 1.0), 12))
				made[key] = [mesh, mesh.create_convex_shape()]
			var b := _body(made[key][0], made[key][1], m)
			b.collision_layer = 4 # через такой зверь перешагивает: о нём знают только лапы
			b.transform = Transform3D(Basis(Vector3.UP, s[2]).scaled(Vector3.ONE * (s[1].z as float)), s[0])
		else:
			var b := _solid(Land.rock(key, s[1], 72), m)
			b.transform = Transform3D(Basis(Vector3.UP, s[2]), s[0])


func _plants() -> void:
	for i in 5:
		var mesh := ArrayMesh.new()
		mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, Land.plant_mesh(i))
		var m := _material("plant")
		if i == 1:
			m.set_shader_parameter("light", Color(0.50, 0.58, 0.22))
		elif i >= 3:
			m.set_shader_parameter("dark", Color(0.02, 0.085, 0.035))
			m.set_shader_parameter("light", Color(0.22, 0.46, 0.12))
			m.set_shader_parameter("stiff", 1.0)
			m.set_shader_parameter("sway", 0.05 if i == 3 else 0.012)
		var buffer := Land.plant(i)
		var mm := MultiMesh.new()
		mm.transform_format = MultiMesh.TRANSFORM_3D
		mm.use_custom_data = true
		mm.mesh = mesh
		mm.instance_count = buffer.size() / 16
		mm.buffer = buffer
		var node := MultiMeshInstance3D.new()
		node.name = "g%d" % i
		node.multimesh = mm
		node.material_override = m
		if i == 0:
			node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		add_child(node)
		_green.append(node)
