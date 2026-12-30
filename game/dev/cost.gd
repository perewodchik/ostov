extends Node
# Сколько рисует видеокарта: треугольники и вызовы, отдельно на экран и в тени.
#   tools/robot.sh cost=1 [grade=0..2]
var main: Node3D
var args := {}


func _ready() -> void:
	main.hud.visible = false
	main.set_process(false)
	var c: Orbit = main.camera
	c.set_process(false)
	for i in 6:
		var n := []
		for rough: bool in [false, true]: n.append((Land.plant_mesh(i, rough)[Mesh.ARRAY_INDEX] as PackedInt32Array).size() / 3)
		print("кадр растение ", i, " штук ", Land.plant(i).size() / 16, " подробное ", n[0], " простое ", n[1])
	while not main.mine.body.settled(): await get_tree().process_frame
	if "grade" in args and main.shore.has_method("grade"): main.shore.grade(int(args.grade))
	var by := {}
	for m: MeshInstance3D in get_tree().root.find_children("*", "MeshInstance3D", true, false):
		if m.mesh == null or not m.visible: continue
		var mat := m.material_override if m.material_override else m.mesh.surface_get_material(0) if m.mesh.get_surface_count() else null
		var key: String = mat.shader.resource_path.get_file() if mat is ShaderMaterial else "прочее"
		var n := 0
		for i in m.mesh.get_surface_count():
			n += RenderingServer.mesh_get_surface(m.mesh.get_rid(), i).get("index_count", 0) / 3
		var w: Array = by.get(key, [0, 0, 0])
		by[key] = [w[0] + n / 1000.0, w[1] + (n / 1000.0 if m.cast_shadow else 0.0), w[2] + 1]
	for k: String in by: print("кадр %-18s %5.0f тыс., из них с тенью %5.0f, сеток %d" % [k, by[k][0], by[k][1], by[k][2]])
	if DisplayServer.get_name() == "headless": get_tree().quit(); return
	var views := {"редактор": [0.95, 0.10, 5.0], "бег": [2.9, 0.13, 4.0], "к берегу": [0.0, 0.06, 6.0], "вбок": [-1.3, 0.08, 6.0]}
	if "full" in args: # как было: всё подробное, и тень от подробного
		for p: Array in main.shore._pairs:
			p[0].visibility_range_end = 0.0
			p[1].visible = false
			if p[2]:
				if p[2] is MeshInstance3D: p[2].mesh = p[0].mesh
				else: p[2].multimesh = p[0].multimesh
				p[2].visibility_range_end = 0.0
	if "panel" in args: main.meter._panel.visible = true
	var vp := get_viewport().get_viewport_rid()
	for name_: String in views:
		var a: Array = views[name_]
		c.yaw = a[0]; c.pitch = a[1]; c.dist = a[2]
		c.target = main.mine.position + Vector3(0, 0.9, 0)
		c.snap()
		for i in 3: await get_tree().process_frame
		var s := "кадр %-9s" % name_
		for pass_: int in [RenderingServer.VIEWPORT_RENDER_INFO_TYPE_VISIBLE, RenderingServer.VIEWPORT_RENDER_INFO_TYPE_SHADOW]:
			s += "%s %6d тыс. треуг., %4d вызовов; " % ["экран" if pass_ == 0 else "тени", RenderingServer.viewport_get_render_info(vp, pass_, RenderingServer.VIEWPORT_RENDER_INFO_PRIMITIVES_IN_FRAME) / 1000,
				RenderingServer.viewport_get_render_info(vp, pass_, RenderingServer.VIEWPORT_RENDER_INFO_DRAW_CALLS_IN_FRAME)]
		print(s)
		if "film" in args:
			for i in 6: await get_tree().process_frame
			await RenderingServer.frame_post_draw
			get_viewport().get_texture().get_image().save_jpg("%s/%s_%s.jpg" % [args.film, args.get("tag", "a"), a[0]], 0.95)
	get_tree().quit()
