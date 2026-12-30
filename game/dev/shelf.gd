extends "res://dev/bake.gd"
# Набросок «Камень»: край плиты и настоящие части на нём, отдельным слоем поверх берега.
# godot --path game -s res://dev/shelf.gd -- out=папка parts=7,8,9 colors=0

const S := 4.0

func _run(args: Dictionary) -> void:
	vp.size = Vector2i(1920, 1080)
	vp.msaa_3d = Viewport.MSAA_4X
	vp.render_target_update_mode = SubViewport.UPDATE_DISABLED
	view.visible = false
	await process_frame
	cam.fov = 30
	cam.look_at_from_position(Vector3(0, 1.05, 2.3) * S, Vector3(0, 0.40, 0) * S)
	cam.far = 40.0
	var suns: Array[DirectionalLight3D] = []
	for n in vp.get_children():
		if n is DirectionalLight3D: suns.append(n)
	suns[0].look_at_from_position(Vector3(-1.0, 0.95, 0.35), Vector3.ZERO)
	suns[0].light_energy = 3.0
	suns[0].light_angular_distance = 1.2
	suns[0].directional_shadow_max_distance = 20.0
	suns[1].look_at_from_position(Vector3(0.9, 0.5, -0.8), Vector3.ZERO)
	suns[1].light_energy = 0.7
	cam.environment.ambient_light_energy = 0.42
	cam.environment.ssao_enabled = true
	cam.environment.ssao_radius = 0.4
	cam.environment.ssao_intensity = 3.0
	var m := MeshInstance3D.new()
	m.mesh = _ledge()
	var stone := ShaderMaterial.new()
	stone.shader = load("res://shaders/rock.gdshader")
	stone.set_shader_parameter("water", 0.02)
	stone.set_shader_parameter("stone", Color(0.24, 0.27, 0.31))
	stone.set_shader_parameter("pale", Color(0.46, 0.48, 0.50))
	stone.set_shader_parameter("lichen", Color(0.34, 0.35, 0.33))
	stone.set_shader_parameter("moss", Color(0.10, 0.16, 0.08))
	m.material_override = stone
	vp.add_child(m)
	var looks := Array(args.get("parts", "7,8,9,10,11,12,13,14").split(",")).map(func(s: String) -> int: return int(s))
	var hide := Sculptor.new()
	hide.preset(int(args.get("colors", "0")))
	var h0 := hide.hide()
	for i in looks.size():
		var look: int = looks[i]
		var v := CreatureView.new()
		v.gaze = Vector3(0.6, 0.6, 6)
		v.calm = true
		vp.add_child(v)
		v.body.sample(look)
		for w: String in ["back", "belly", "accent", "mark"]: v.body.dye(w, 0, h0[w])
		v.body.dye("cover", 0, Color.BLACK)
		while not v.body.settled(): await process_frame
		v._blink_in = 100.0
		v._walks = true
		var h := v.body.handles(0, false)
		var g := Sculptor.design_group(look)
		for part: String in ["skin", "hard", "fur"]:
			v._mats[part].set_shader_parameter("only", 1.0)
			v._mats[part].set_shader_parameter("crop", Vector4(h.at.x, h.at.y, h.at.z, {0: h.wide * 0.9, 1: h.reach * (0.42 if look > 11 else 0.0)}.get(g, 0.0)))
		var way: Vector3 = {0: Vector3(1.0, 0.18, 0.55), 1: Vector3(0.95, 0.30, 0.80), 2: Vector3(0.75, 0.25, 0.85), 3: Vector3(0.9, 0.2, 0.8)}.get(g, Vector3(1, 0.2, 0.6)).normalized()
		var box := v.body.parts_box()
		var side := Vector3.UP.cross(way).normalized()
		var from := Basis(side, way.cross(side), way)
		var k := S * 0.142 / (box.size.length() * 0.5)
		var x := (i - (looks.size() - 1) * 0.5) * 0.262 * S
		# лежит на камне: нижняя точка на поверхности
		var t := Basis(Vector3.RIGHT, -0.18) * from.inverse()
		var low := 9.0
		for j in 8: low = minf(low, (t * (box.get_endpoint(j) - box.get_center())).y * k)
		var at := Vector3(x, 0.02 * S - low * 0.72, (0.15 + 0.04 * (i % 2)) * S)
		v.global_transform = Transform3D(t.scaled(Vector3.ONE * k), at - t * box.get_center() * k)
	vp.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	for i in 4: await process_frame
	await RenderingServer.frame_post_draw
	vp.get_texture().get_image().save_png("%s/shelf.png" % out)
	print("кадр полки")
	quit()


## Край плиты: спереди уходит за экран, сзади закругляется.
func _ledge() -> Mesh:
	var n := FastNoiseLite.new()
	n.frequency = 1.4
	n.fractal_octaves = 4
	var st := SurfaceTool.new()
	st.begin(Mesh.PRIMITIVE_TRIANGLES)
	var W := 220
	var H := 70
	for j in H + 1:
		for i in W + 1:
			var u := i / float(W) * 2.0 - 1.0
			var v := j / float(H) * 2.0 - 1.0
			var x := u * 1.75
			var z := v * 0.60 + 0.30
			var lip := smoothstep(0.65, 1.0, -v)
			var y := n.get_noise_2d(x * 1.5, z * 1.5) * 0.032 + n.get_noise_2d(x * 9.0 + 7.0, z * 9.0) * 0.010 - lip * lip * 0.16
			z += n.get_noise_2d(x * 2.2, 40.0) * 0.07 * smoothstep(0.0, 1.0, -v)
			st.add_vertex(Vector3(x, y, z) * S)
	for j in H:
		for i in W:
			var a := j * (W + 1) + i
			for k in [a, a + 1, a + W + 1, a + 1, a + W + 2, a + W + 1]: st.add_index(k)
	st.generate_normals()
	return st.commit()
