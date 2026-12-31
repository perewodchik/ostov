extends Node
# Вещи на берегу крупно и с восьми метров.
#   tools/robot.sh things=/папка [what=bush,fruit,shell,bone,meat,held,home,nest] [far=0] [hour=9.5]
# `what`: что снимать; у bone, meat и nest можно назвать виды: nest0/6. `far=1`: ещё кадр с восьми метров.
var main: Node3D
var args := {}
var cam: Camera3D
var spot := Vector3.ZERO
var n := 0


func _ready() -> void:
	DirAccess.make_dir_recursive_absolute(args.things)
	RenderingServer.render_loop_enabled = false
	main.set_process(false)
	main.walk.set_process(false)
	main.hud.visible = false
	main.mine.visible = false
	main.weather.set_now(float(args.get("hour", "9.5")), 0)
	cam = main.camera
	cam.set_process(false)
	cam.attributes.dof_blur_far_enabled = false
	cam.h_offset = 0.0
	cam.v_offset = 0.0
	Things.prepare()
	main.life._nests()
	var from := Time.get_ticks_msec()
	while not Things.ready():
		Things.tend(20000)
		await get_tree().process_frame
	print(">> все сетки готовы за %d мс" % (Time.get_ticks_msec() - from))
	_count()
	# ровный песок с травой по краю недалеко от начала
	var s: PackedFloat64Array = args.get("at", "-3,12").split_floats(",")
	spot = Vector3(s[0], 0, s[1])
	for what: String in args.get("what", "bush,fruit,shell,bone,meat,held,home,nest").split(","):
		await _show(what)
	print("ИТОГ: всё верно")
	get_tree().quit()


func _count() -> void:
	var worst := {}
	for name_: String in Things._meshes:
		var key := name_.rstrip("0123456789-")
		var two := [0, 0]
		for i in 2:
			for k in Things._meshes[name_][i].get_surface_count(): two[i] += Things._meshes[name_][i].surface_get_array_index_len(k) / 3
		if "-" in name_: key += "-кусок"
		var was: Array = worst.get(key, [0, 0])
		worst[key] = [maxi(was[0], two[0]), maxi(was[1], two[1])]
	print(">> треугольников, самое большее [подробно, просто]: ", worst)


func lay(node: Node3D, x: float, z: float, turn := 0.0, left := 9) -> Node3D:
	var p := spot + Vector3(x, 0, z)
	node.position = Vector3(p.x, Land.height(p.x, p.z), p.z)
	node.rotation.y = turn
	main.add_child(node)
	for c in node.get_children():
		if c.has_meta("portion"): c.visible = c.get_meta("portion") < left
	return node


func _show(what: String) -> void:
	var kinds := Array(what.lstrip("abcdefghijklmnopqrstuvwxyz").split("/", false)).map(func(k: String) -> int: return int(k))
	var all := kinds if kinds else range(8)
	var made: Array[Node3D] = []
	var near := Vector3(0, 0.9, 2.6)
	var look := Vector3(0, 0.35, 0)
	match what.rstrip("0123456789/"):
		"bush":
			for i in 3: made.append(lay(Things.make(0, 255, i), (i - 1) * 1.45, 0.0, i * 1.1, [4, 2, 0][i]))
			near = Vector3(0.2, 1.05, 3.4)
			look = Vector3(0, 0.42, 0)
		"fruit":
			for i in 3: made.append(lay(Things.make(1, 255, i), (i - 1) * 0.36, 0.1 * (i % 2), i * 1.7))
			near = Vector3(0, 0.45, 0.85)
			look = Vector3(0, 0.07, 0)
		"shell":
			for i in 4: made.append(lay(Things.make(2, 255, i), (i - 1.5) * 0.25, 0.08 * (i % 2), i * 1.3))
			near = Vector3(0, 0.40, 0.62)
			look = Vector3(0, 0.03, 0)
		"held":
			for i in 4:
				var h := lay(Things.held([0, 1, 2, 3][i]), (i - 1.5) * 0.4, 0.0, 0.5)
				h.position.y += 0.35
				made.append(h)
			near = Vector3(0, 0.6, 1.3)
			look = Vector3(0, 0.35, 0)
		"bone":
			for i in all.size():
				var row := i / 4
				made.append(lay(Things.make(4, all[i]), (i % 4 - (mini(all.size(), 4) - 1) * 0.5) * 1.25 + 0.3 * row, -1.35 * row, 0.7 + 0.35 * (i % 3)))
			near = Vector3(0, 1.35, 2.6) if all.size() > 2 else Vector3(0, 0.6, 1.25)
			look = Vector3(0, 0.0, -0.45 if all.size() > 4 else 0.0)
		"meat":
			for i in all.size():
				made.append(lay(Things.make(3, all[i]), (i - (all.size() - 1) * 0.5) * 2.6, -0.6 * (i % 2), 1.9, 99 if i % 2 == 0 else 2))
			near = Vector3(0.3, 1.0 + 0.3 * all.size(), 1.5 + 1.1 * all.size())
			look = Vector3(0, 0.15, 0)
		"home":
			made.append(null)
			await _shoot("home", Shore.place(0) + Vector3(0.4, 1.35, 2.7), Shore.place(0) + Vector3(0, 0.05, 0))
			if args.get("far", "0") == "1": await _shoot("home_far", Shore.place(0) + Vector3(1.4, 1.7, 8.0), Shore.place(0))
			return
		"nest":
			for k: int in all:
				var one: Array = Fauna.nests().filter(func(d: Dictionary) -> bool: return d.kind == k)
				if one.is_empty(): continue
				var d: Dictionary = one[0]
				var side := Vector3(0.45, 0, 0.9).normalized()
				# логово смотрит устьем от горы
				if k in [4, 5]: side = -Vector3(cos(d.turn + 0.5), 0, sin(d.turn + 0.5))
				var at: Vector3 = d.at + side * (d.r * 2.3 + 0.5)
				at.y = maxf(Land.height(at.x, at.z), Land.water()) + 0.75 + d.r * 0.55
				main.shore.arrive(at)
				await _shoot("nest%d" % k, at, d.at + Vector3(0, 0.03, 0))
				if args.get("far", "0") == "1":
					at = d.at + side * 8.0
					at.y = maxf(Land.height(at.x, at.z), Land.water()) + 1.6
					await _shoot("nest%d_far" % k, at, d.at)
			return
	var at := spot + Vector3(0, Land.height(spot.x, spot.z), 0)
	main.shore.arrive(at)
	await _shoot(what.replace("/", ""), at + near, at + look)
	if args.get("far", "0") == "1": await _shoot(what.replace("/", "") + "_far", at + Vector3(0.6, 1.6, 8.0), at + look)
	for m in made: m.queue_free()


func _shoot(name_: String, from: Vector3, to: Vector3) -> void:
	main.shore.trample([] as Array[PackedVector4Array])
	from.y = maxf(from.y, Land.height(from.x, from.z) + 0.25)
	cam.fov = 42
	cam.look_at_from_position(from, to)
	for z in 10: await get_tree().process_frame
	RenderingServer.render_loop_enabled = true
	for z in 3: await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_jpg("%s/%s.jpg" % [args.things, name_], 0.93)
	RenderingServer.render_loop_enabled = false
	print("кадр ", name_)
	n += 1
