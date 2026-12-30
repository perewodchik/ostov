extends Node3D
# Пробник: тело из Rust, кожа шейдером, свет и туман, кадр в PNG.
func _ready() -> void:
	var sk := BodySpike.new()
	add_child(sk)
	var t := Time.get_ticks_usec()
	var src: ArrayMesh = sk.build(0.015)
	print("Rust+передача сетки, мс: ", (Time.get_ticks_usec() - t) / 1000.0)
	# координаты покоя кладём в CUSTOM0, чтобы узор кожи не плыл при движении
	var a := src.surface_get_arrays(0)
	var p: PackedVector3Array = a[Mesh.ARRAY_VERTEX]
	var c := PackedFloat32Array(); c.resize(p.size() * 3)
	for i in p.size():
		c[i * 3] = p[i].x; c[i * 3 + 1] = p[i].y; c[i * 3 + 2] = p[i].z
	a[Mesh.ARRAY_CUSTOM0] = c
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, a, [], {}, Mesh.ARRAY_CUSTOM_RGB_FLOAT << Mesh.ARRAY_FORMAT_CUSTOM0_SHIFT)
	var mi := MeshInstance3D.new()
	mi.mesh = mesh
	var mat := ShaderMaterial.new(); mat.shader = load("res://skin.gdshader")
	mi.material_override = mat
	sk.add_child(mi)
	mi.skin = sk.make_skin(); mi.skeleton = NodePath("..")
	# поза: шаг, поворот шеи и хвоста
	for i in range(0, 5): sk.set_bone_pose_rotation(i, Quaternion(Vector3.UP, 0.0))
	for i in range(11, 16): sk.set_bone_pose_rotation(i, Quaternion(Vector3.UP, 0.16))
	var swing := [0.38, -0.30, -0.30, 0.38]
	for l in 4:
		var b := 16 + l * 4
		sk.set_bone_pose_rotation(b, Quaternion(Vector3.RIGHT, swing[l]))
		sk.set_bone_pose_rotation(b + 1, Quaternion(Vector3.RIGHT, absf(swing[l]) * 0.5))

	var g := MeshInstance3D.new(); var pl := PlaneMesh.new(); pl.size = Vector2(60, 60); g.mesh = pl
	var gm := StandardMaterial3D.new(); gm.albedo_color = Color(0.30, 0.25, 0.18); gm.roughness = 0.95
	var nt := NoiseTexture2D.new(); nt.seamless = true; nt.as_normal_map = true; nt.bump_strength = 6.0
	nt.noise = FastNoiseLite.new(); nt.noise.frequency = 0.02
	gm.normal_enabled = true; gm.normal_texture = nt; gm.uv1_scale = Vector3(24, 24, 24)
	g.material_override = gm; g.position.y = -0.02; add_child(g)
	var sun := DirectionalLight3D.new(); sun.shadow_enabled = true; sun.light_energy = 2.6
	sun.light_color = Color(1.0, 0.86, 0.68); sun.light_angular_distance = 0.8
	sun.rotation_degrees = Vector3(-32, 128, 0); add_child(sun)
	var env := Environment.new(); var sky := Sky.new(); var psm := ProceduralSkyMaterial.new()
	psm.sky_top_color = Color(0.28, 0.40, 0.55); psm.sky_horizon_color = Color(0.72, 0.68, 0.60)
	psm.ground_horizon_color = Color(0.60, 0.54, 0.44); sky.sky_material = psm
	env.background_mode = Environment.BG_SKY; env.sky = sky
	env.ambient_light_source = Environment.AMBIENT_SOURCE_SKY; env.ambient_light_energy = 0.8
	env.tonemap_mode = Environment.TONE_MAPPER_ACES; env.tonemap_white = 6.0
	env.ssao_enabled = true; env.ssil_enabled = true
	env.volumetric_fog_enabled = true; env.volumetric_fog_density = 0.018
	env.glow_enabled = true
	var we := WorldEnvironment.new(); we.environment = env; add_child(we)
	var cam := Camera3D.new(); cam.fov = 38; add_child(cam)
	cam.look_at_from_position(Vector3(4.0, 1.75, 2.9), Vector3(0, 0.88, -0.25))
	for i in 24: await get_tree().process_frame
	await RenderingServer.frame_post_draw
	var out := OS.get_environment("OUT")
	get_viewport().get_texture().get_image().save_png(out if out else "user://shot.png")
	print("видеоустройство: ", RenderingServer.get_video_adapter_name())
	get_tree().quit()
