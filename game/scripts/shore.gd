class_name Shore
extends Node3D
# Кусок берега вокруг подставок: свет, песок, камни, море вдалеке.
# Каждый твёрдый предмет сразу получает столкновение той же формы.

## Где стоят подставки. Соседи смотрят друг на друга через проход,
## поэтому сосед всегда виден за своим зверем.
const PLACES: Array[Vector3] = [Vector3(0, 0, 0), Vector3(-5.2, 0, 0.4), Vector3(0.3, 0, -7.6), Vector3(-5.0, 0, -7.2)]
const STAND_TOP := 0.42

var _rock := ShaderMaterial.new()
var _env := Environment.new()
var _sun := DirectionalLight3D.new()


func _ready() -> void:
	_rock.shader = preload("res://shaders/rock.gdshader")
	_light()
	_sand()
	_sea()
	for i in PLACES.size():
		var r := _stone(31 + i * 7, Vector3(2.3, 1.15, 3.3), true)
		r.position = PLACES[i] + Vector3(0, STAND_TOP, 0)
		r.rotation.y = [0.12, PI - 0.1, 0.05, PI + 0.16][i]
	_scatter()


func _light() -> void:
	var sun := _sun
	sun.rotation_degrees = Vector3(-27, 17, 0)
	sun.light_color = Color(1.0, 0.87, 0.71)
	sun.light_energy = 3.0
	sun.light_angular_distance = 0.9
	sun.shadow_enabled = true
	sun.shadow_blur = 1.0
	sun.directional_shadow_max_distance = 45.0
	sun.directional_shadow_split_1 = 0.16
	sun.shadow_normal_bias = 1.2
	add_child(sun)

	var env := _env
	var sky := Sky.new()
	var m := ProceduralSkyMaterial.new()
	m.sky_top_color = Color(0.20, 0.34, 0.50)
	m.sky_horizon_color = Color(0.72, 0.71, 0.66)
	m.sky_curve = 0.14
	m.ground_horizon_color = Color(0.66, 0.57, 0.45)
	m.ground_bottom_color = Color(0.32, 0.26, 0.19)
	m.sun_angle_max = 24.0
	m.sun_curve = 0.10
	sky.sky_material = m
	env.background_mode = Environment.BG_SKY
	env.sky = sky
	env.ambient_light_source = Environment.AMBIENT_SOURCE_SKY
	env.ambient_light_sky_contribution = 1.0
	env.ambient_light_energy = 0.85
	env.tonemap_mode = Environment.TONE_MAPPER_ACES
	env.tonemap_white = 7.0
	env.tonemap_exposure = 1.0
	env.ssao_enabled = true
	env.ssao_radius = 0.7
	env.ssao_intensity = 2.0
	env.ssil_enabled = true
	env.ssil_radius = 3.0
	env.volumetric_fog_enabled = true
	env.volumetric_fog_density = 0.0065
	env.volumetric_fog_albedo = Color(0.88, 0.89, 0.90)
	env.volumetric_fog_sky_affect = 0.35
	env.volumetric_fog_anisotropy = 0.55
	env.volumetric_fog_length = 90.0
	env.fog_enabled = true
	env.fog_light_color = Color(0.66, 0.67, 0.66)
	env.fog_density = 0.0042
	env.fog_sky_affect = 0.05
	env.glow_enabled = true
	env.glow_intensity = 0.35
	env.glow_bloom = 0.02
	var w := WorldEnvironment.new()
	w.environment = env
	add_child(w)


## Для слабого второго компьютера: выключаем самое дорогое и рисуем в меньшем размере.
func simple(on: bool) -> void:
	_env.ssil_enabled = not on
	_env.ssao_enabled = not on
	_env.volumetric_fog_enabled = not on
	_sun.light_angular_distance = 0.0 if on else 0.9
	var v := get_viewport()
	v.scaling_3d_mode = Viewport.SCALING_3D_MODE_FSR if on else Viewport.SCALING_3D_MODE_BILINEAR
	v.scaling_3d_scale = 0.6 if on else 1.0
	v.use_taa = not on
	v.screen_space_aa = Viewport.SCREEN_SPACE_AA_FXAA if on else Viewport.SCREEN_SPACE_AA_DISABLED


## Высота песка. Вокруг подставок ровно, дальше дюны, к морю вниз.
func ground(x: float, z: float) -> float:
	var near := Vector2(x + 2.5, z + 3.5).length()
	var n := _dunes.get_noise_2d(x, z)
	var h := n * 1.6 * smoothstep(8.0, 34.0, near) + _dunes.get_noise_2d(x * 6.0, z * 6.0) * 0.05
	h += smoothstep(16.0, 70.0, x) * 5.0
	return h - smoothstep(-19.0, -34.0, x) * 1.7


var _dunes := FastNoiseLite.new()


func _sand() -> void:
	_dunes.seed = 4
	_dunes.frequency = 0.018
	const N := 150
	const SIZE := 220.0
	var pos := PackedVector3Array()
	var normal := PackedVector3Array()
	var index := PackedInt32Array()
	for j in N + 1:
		for i in N + 1:
			# к середине сетка гуще
			var u := i * 2.0 / N - 1.0
			var v := j * 2.0 / N - 1.0
			var x := (u * 0.25 + u * u * u * 0.75) * SIZE * 0.5
			var z := (v * 0.25 + v * v * v * 0.75) * SIZE * 0.5
			pos.push_back(Vector3(x, ground(x, z), z))
			normal.push_back(Vector3(ground(x - 0.2, z) - ground(x + 0.2, z), 0.4, ground(x, z - 0.2) - ground(x, z + 0.2)).normalized())
	for j in N:
		for i in N:
			var q := i + j * (N + 1)
			index.append_array([q, q + 1, q + N + 1, q + 1, q + N + 2, q + N + 1])
	var a := []
	a.resize(Mesh.ARRAY_MAX)
	a[Mesh.ARRAY_VERTEX] = pos
	a[Mesh.ARRAY_NORMAL] = normal
	a[Mesh.ARRAY_INDEX] = index
	var m := ShaderMaterial.new()
	m.shader = preload("res://shaders/sand.gdshader")
	_solid(a, m)


func _sea() -> void:
	var p := PlaneMesh.new()
	p.size = Vector2(900, 1600)
	var s := MeshInstance3D.new()
	s.mesh = p
	s.position = Vector3(-476, -0.75, 0)
	var m := ShaderMaterial.new()
	m.shader = preload("res://shaders/sea.gdshader")
	s.material_override = m
	s.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(s)


func _solid(arrays: Array, material: Material) -> Node3D:
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	var body := StaticBody3D.new()
	var look := MeshInstance3D.new()
	look.mesh = mesh
	look.material_override = material
	body.add_child(look)
	var shape := CollisionShape3D.new()
	shape.shape = mesh.create_trimesh_shape()
	body.add_child(shape)
	add_child(body)
	return body


func _stone(number: int, size: Vector3, stand := false, detail := 56) -> Node3D:
	return _solid(Rocks.build(number, size, stand, detail), _rock)


func _scatter() -> void:
	var rng := RandomNumberGenerator.new()
	rng.seed = 12
	var put := func(x: float, z: float, size: Vector3, sink: float) -> void:
		var r := _stone(rng.randi() % 100000, size, false, 40 if size.x > 0.8 else 14)
		r.rotation.y = rng.randf() * TAU
		# садим по самой низкой точке земли под камнем, чтобы край не повисал
		var low := INF
		for k in 8:
			var o := Vector2.from_angle(k * TAU / 8.0) * maxf(size.x, size.z) * 0.45
			low = minf(low, ground(x + o.x, z + o.y))
		r.position = Vector3(x, minf(low, ground(x, z)) - size.y * sink, z)
	# скалы вдалеке держат горизонт
	for c: Array in [[-38, -44, 15.0, 9.0], [-52, -58, 20.0, 17.0], [-31, 52, 13.0, 8.0], [-46, 66, 18.0, 13.0], [44, -34, 20.0, 12.0], [52, 14, 22.0, 10.0], [36, 48, 16.0, 9.0], [12, -58, 18.0, 9.0]]:
		put.call(c[0], c[1], Vector3(c[2], c[3], c[2] * 0.8), 0.16)
	# глыбы среднего размера
	for c: Array in [[-10.5, -3.6, 2.4, 1.5], [-11.8, 4.6, 1.7, 0.9], [6.8, -5.2, 2.2, 1.2], [-2.6, -13.5, 3.0, 1.9], [5.4, 6.8, 1.6, 0.8], [-13.6, -10.5, 3.2, 2.2], [8.8, 2.4, 1.3, 0.7], [-6.4, 8.4, 1.5, 0.8]]:
		put.call(c[0], c[1], Vector3(c[2], c[3], c[2] * 0.75), 0.22)
	# мелочь кучкуется у больших камней
	for i in 90:
		var home := Vector2(-2.5, -3.5) + Vector2.from_angle(rng.randf() * TAU) * rng.randf_range(2.0, 17.0)
		var clear := true
		for p in PLACES:
			clear = clear and Vector2(p.x, p.z).distance_to(home) > 1.75
		if clear:
			var s := rng.randf_range(0.07, 0.34) * rng.randf_range(0.5, 1.0)
			put.call(home.x, home.y, Vector3(s * 1.3, s * 0.8, s), 0.25)
