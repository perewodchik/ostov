extends SceneTree
# Снимает картинки лотка: godot --path game -s res://dev/bake.gd -- [only=1,2] [out=папка]
# Каждая часть это та же сетка и те же шейдеры, что в игре, только вырезанная с кусочком кожи.

const SIZE := 288
var vp := SubViewport.new()
var cam := Camera3D.new()
var view: CreatureView
var out := "res://thumbs"


func _initialize() -> void:
	var args := {}
	for a in OS.get_cmdline_user_args():
		args[a.get_slice("=", 0)] = a.get_slice("=", 1)
	out = args.get("out", out)
	vp.size = Vector2i(SIZE * 2, SIZE * 2)
	vp.transparent_bg = true
	vp.own_world_3d = true
	vp.msaa_3d = Viewport.MSAA_4X
	vp.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	root.add_child(vp)
	var env := Environment.new()
	env.background_mode = Environment.BG_COLOR
	env.background_color = Color(0.80, 0.84, 0.90)
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = Color(0.86, 0.90, 1.0)
	env.ambient_light_energy = 0.55
	env.reflected_light_source = Environment.REFLECTION_SOURCE_BG
	env.tonemap_mode = Environment.TONE_MAPPER_ACES
	env.tonemap_white = 6.0
	cam.environment = env
	cam.fov = 22
	cam.near = 0.01
	vp.add_child(cam)
	for l: Array in [[Vector3(0.9, 1.0, 0.9), 2.6, Color(1.0, 0.93, 0.82)], [Vector3(-0.9, 0.5, -0.8), 2.2, Color(0.75, 0.88, 1.0)]]:
		var sun := DirectionalLight3D.new()
		sun.light_energy = l[1]
		sun.light_color = l[2]
		sun.shadow_enabled = true
		sun.directional_shadow_max_distance = 6.0
		vp.add_child(sun)
		sun.look_at_from_position(l[0], Vector3.ZERO)
	view = CreatureView.new()
	view.gaze = Vector3(0.6, 0.6, 6)
	view.calm = true
	vp.add_child(view)
	_run(args)


func _run(args: Dictionary) -> void:
	await process_frame
	var which: Array = [] if "more" in args else range(Sculptor.designs())
	if "only" in args:
		which = Array(args.only.split(",")).map(func(s: String) -> int: return int(s))
	for look: int in which:
		view.body.sample(look)
		while not view.body.settled():
			await process_frame
		view._blink_in = 100.0
		view._blink = 0.0
		var b := _bounds()
		var h := view.body.handles(0, false)
		var g := Sculptor.design_group(look)
		var way: Vector3 = {0: Vector3(1.0, 0.18, 0.55), 1: Vector3(0.95, 0.22, 0.80), 2: Vector3(0.75, 0.25, 0.85), 3: Vector3(0.9, 0.2, 0.8),
			4: Vector3(1.0, 0.12, 0.45), 5: Vector3(0.8, 0.2, 0.8), 6: Vector3(0.9, 0.55, 0.75), 7: Vector3(1.0, 0.35, 0.35), 8: Vector3(1.0, 0.3, -0.35)}[g]
		if look == 43:
			way = Vector3(0.25, 1.0, 0.45)
		if g == 7:
			b = AABB(h.at, Vector3.ZERO).grow(0.21)
			b.position.y += 0.06
		var mid := b.get_center()
		var r := 0.0
		for i in 8:
			var q := b.get_endpoint(i) - mid
			var side := way.normalized().cross(Vector3.UP).normalized()
			var up := side.cross(way.normalized())
			r = maxf(r, maxf(absf(q.dot(side)), absf(q.dot(up))))
		if g == 6:
			# стопа и кисть крупно, без всей ноги
			var j: PackedVector3Array = h.joints
			mid = j[2].lerp(j[3], 0.7)
			r = maxf(h.reach * 1.25, j[2].distance_to(j[3]) * 0.9)
		for part: String in ["skin", "hard"]:
			view._mats[part].set_shader_parameter("only", 1.0)
			view._mats[part].set_shader_parameter("crop", Vector4(h.at.x, h.at.y, h.at.z, {0: h.wide * 0.9, 1: h.reach * (0.42 if look > 11 else 0.0), 2: h.reach * 0.16, 3: h.reach * 0.2, 7: 9.0, 8: h.reach * 0.12}.get(g, 0.0)))
		var dist := r * 1.12 / tan(deg_to_rad(cam.fov * 0.5))
		cam.look_at_from_position(mid + way.normalized() * dist, mid)
		cam.far = dist + 5.0
		for i in 3:
			await process_frame
		await RenderingServer.frame_post_draw
		var img := vp.get_texture().get_image()
		img.resize(SIZE, SIZE, Image.INTERPOLATE_LANCZOS)
		img.save_png("%s/part%02d.png" % [out, look])
	if "more" in args:
		await _more()
	print("картинок: ", which.size())
	quit()


## Комочки с покровами и узорами и портреты трёх зверей.
func _more() -> void:
	for part: String in ["skin", "hard"]:
		view._mats[part].set_shader_parameter("only", -1.0)
	for i in 7:
		view.body.sample(-1)
		if i < 3:
			view.body.dye("cover", i, Color.BLACK)
		else:
			view.body.dye("cover", 0, Color.BLACK)
			view.body.dye("pattern", i - 3, Color.BLACK)
		await _ready_()
		await _snap(view.box().get_center(), Vector3(1.0, 0.45, 0.35), 0.27, "cover%d" % i if i < 3 else "pattern%d" % (i - 3))
	for i in 3:
		view.body.preset(i)
		await _ready_()
		var h := view.body.handles(0, false)
		await _snap(h.at + h.axis * h.reach * [0.15, 0.35, 0.3][i] + Vector3(0, [0.10, 0.0, 0.06][i], 0), Vector3(0.85, 0.12, 1.0), [0.27, 0.36, 0.36][i], "beast%d" % i)


func _ready_() -> void:
	for i in 3:
		await process_frame
	while not view.body.settled():
		await process_frame


func _snap(mid: Vector3, way: Vector3, r: float, name_: String) -> void:
	view._blink = 0.0
	view._blink_in = 100.0
	var dist := r / tan(deg_to_rad(cam.fov * 0.5))
	cam.look_at_from_position(mid + way.normalized() * dist, mid)
	cam.far = dist + 5.0
	for i in 3:
		await process_frame
	await RenderingServer.frame_post_draw
	var img := vp.get_texture().get_image()
	img.resize(SIZE, SIZE, Image.INTERPOLATE_LANCZOS)
	img.save_png("%s/%s.png" % [out, name_])


func _bounds() -> AABB:
	var b := AABB()
	var first := true
	for m: MeshInstance3D in [view._skin, view._hard]:
		if m.mesh == null:
			continue
		var a := m.mesh.surface_get_arrays(0)
		var v: PackedVector3Array = a[Mesh.ARRAY_VERTEX]
		var o: PackedVector2Array = a[Mesh.ARRAY_TEX_UV2]
		for i in range(0, v.size(), 3):
			if o[i].x > 0.5:
				if first:
					b = AABB(v[i], Vector3.ZERO)
					first = false
				else:
					b = b.expand(v[i])
	return b
