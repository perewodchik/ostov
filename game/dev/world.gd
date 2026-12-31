extends Node
# Кадры мира с любой точки, без зверя или со зверем.
#   tools/robot.sh world=папка at=x,z,выше земли,куда x,куда z,куда выше земли,угол[;ещё] [sky=час/погода,...] [grade=2] [melt=1] [who=0 stand=x,z,поворот[;ещё]]
var main: Node3D
var args := {}


## Твёрдая земля там же, где нарисована и посчитана, и на все места можно взойти.
#   tools/robot.sh world=check
func _check() -> void:
	main.set_process(false)
	var sites := Land.sites()
	seed(3)
	for name_: String in sites:
		var at: Vector3 = sites[name_][0]
		main.shore.arrive(at)
		await get_tree().physics_frame
		await get_tree().physics_frame
		var worst := 0.0
		var missed := 0
		for i in 200:
			var p := at + Vector3(randf_range(-20, 20), 0, randf_range(-20, 20))
			var h := Land.height(p.x, p.z)
			var ray := PhysicsRayQueryParameters3D.create(Vector3(p.x, h + 0.6, p.z), Vector3(p.x, h - 1.5, p.z), 1)
			var hit := main.get_world_3d().direct_space_state.intersect_ray(ray)
			if hit.is_empty(): missed += 1
			elif hit.collider.get_child(0) is CollisionShape3D and hit.collider.get_child(0).shape is HeightMapShape3D: worst = maxf(worst, absf(hit.position.y - h) * hit.normal.y)
		print("верно   " if worst < 0.26 and missed < 6 else "НЕВЕРНО ", name_, ": твёрдое расходится с нарисованным до ", snappedf(worst, 0.001), " м, пусто под ", missed, " из 200")
	get_tree().quit()


## Дёргается ли мир, пока бежишь: камера летит по тропам со скоростью рывка, меряем, сколько занимает подгрузка в кадре.
#   tools/robot.sh world=dash
func _dash() -> void:
	main.set_process(false)
	main.walk.set_process(false)
	main.camera.set_process(false)
	main._studio(false)
	var v: Valley = main.shore.valley
	v.set_process(false)
	main.shore.arrive(Vector3.ZERO)
	var way: Array[Vector2] = [Vector2(4, 6), Vector2(8, 52), Vector2(34, 74), Vector2(76, 2), Vector2(100, -96), Vector2(-20, -92)]
	var took := PackedFloat32Array()
	var late := 0
	for i in way.size() - 1:
		var far := way[i].distance_to(way[i + 1])
		var gone := 0.0
		while gone < far:
			gone += 10.0 / 60.0
			var p := way[i].lerp(way[i + 1], gone / far)
			main.camera.global_position = Vector3(p.x, Land.height(p.x, p.y) + 1.6, p.y)
			var t := Time.get_ticks_usec()
			v._process(1.0 / 60.0)
			took.append((Time.get_ticks_usec() - t) / 1000.0)
			# под ногами всегда должна быть твёрдая земля
			for c: Vector2i in v._soil:
				if Valley._gap(p, Land.patch_middle(c.x, c.y), Valley.SIDE) == 0.0 and v._hard.get(c) == null: late += 1
			await get_tree().process_frame
	took.sort()
	var top := took[-1]
	print("кадров ", took.size(), ", подгрузка в среднем ", snappedf(Array(took).reduce(func(a: float, b: float) -> float: return a + b) / took.size(), 0.01), " мс, 99 из 100 до ", snappedf(took[int(took.size() * 0.99)], 0.01), ", худший ", snappedf(top, 0.01))
	print("верно   " if late == 0 else "НЕВЕРНО ", "кадров без твёрдой земли под ногами: ", late)
	get_tree().quit()


## Ролик: зверь бежит по местам долины, камера за ним, как в игре.
#   FPS=24 SIZE=960x540 tools/robot.sh world=film out=папка [scene=0,1,2,3] [who=1] [secs=4]
const SCENES := [ # откуда, куда, который час
	[Vector2(-3, 33), Vector2(8, 47), 10.0],
	[Vector2(118, -99.5), Vector2(92, -97), 11.0],
	[Vector2(58, 5), Vector2(100, 7), 16.5],
	[Vector2(1, 18), Vector2(-7, -14), 18.7],
]

func _film() -> void:
	DirAccess.make_dir_recursive_absolute(args.out)
	main.hud.visible = false
	main.mine.body.preset(int(args.get("who", "1")))
	while not main.mine.body.settled(): await get_tree().process_frame
	main.shore.grade(int(args.get("grade", "2")))
	main.go(true)
	var w: Walk = main.walk
	for which: String in args.get("scene", "0,1,2,3").split(","):
		var s: Array = SCENES[int(which)]
		var from: Vector2 = s[0]
		var to: Vector2 = s[1]
		main.weather.set_now(s[2], 0)
		var at := Vector3(from.x, Land.height(from.x, from.y), from.y)
		var turn := atan2(to.x - from.x, to.y - from.y)
		main.shore.arrive(at)
		w.start(at, turn)
		main.camera.start_chase(main.mine.body.frame(), turn, -main.mine.box().position.z)
		main.camera.yaw = turn + PI + 0.35
		main.camera.snap()
		for i in 40:
			w.puppet = Vector4.ZERO
			await get_tree().process_frame
		var shots := int(float(args.get("secs", "4")) * 24.0)
		for i in shots:
			var go := to - Vector2(w.position.x, w.position.z)
			var aim := atan2(go.x, go.y)
			main.camera.yaw = lerp_angle(main.camera.yaw, aim + PI + 0.35 * cos(i * 0.02), 0.08)
			var off := angle_difference(main.camera.yaw + PI, aim)
			w.puppet = Vector4(-sin(off), cos(off), float(i > shots / 2), 0.0) if go.length() > 1.5 else Vector4.ZERO
			await get_tree().process_frame
			await RenderingServer.frame_post_draw
			get_viewport().get_texture().get_image().save_jpg("%s/%s_%04d.jpg" % [args.out, which, i], 0.93)
	get_tree().quit()


func _ready() -> void:
	if args.world == "film":
		_film()
		return
	if args.world == "dash":
		_dash()
		return
	if args.world == "check":
		_check()
		return
	DirAccess.make_dir_recursive_absolute(args.world)
	main.hud.visible = false
	main.set_process(false)
	main.walk.set_process(false)
	var c: Orbit = main.camera
	c.set_process(false)
	c.attributes.dof_blur_far_enabled = false
	c.h_offset = 0.0
	c.v_offset = 0.0
	main.shore.grade(int(args.get("grade", "2")))
	main._studio(false)
	if "who" in args: main.mine.body.preset(int(args.who))
	while not main.mine.body.settled(): await get_tree().process_frame
	var shot := 0
	for spot: String in args.at.split(";"):
		var n := spot.split_floats(",")
		var from := Vector3(n[0], maxf(Land.height(n[0], n[1]), Land.water()) + n[2], n[1])
		var to := Vector3(n[3], maxf(Land.height(n[3], n[4]), Land.water()) + n[5], n[4])
		c.fov = n[6] if n.size() > 6 else 55.0
		c.look_at_from_position(from, to)
		main.shore.arrive(from)
		if "stand" in args:
			var all: PackedStringArray = args.stand.split(";")
			var m := all[mini(shot, all.size() - 1)].split_floats(",")
			var at := Vector3(m[0], Land.height(m[0], m[1]), m[1])
			main.mine.set_process(true)
			for i in 60: main.mine.stride(0.03, at, m[2], Vector3.ZERO, false)
			main.shore.trample([main.mine.footing()] as Array[PackedVector4Array])
		if "melt" in args: main.shore.part_leaves(from, to, 1.0) # как в игре: между камерой и зверем листва и стволы тают
		for i in int(args.get("frames", "16")): await get_tree().process_frame
		for sky: String in args.get("sky", "").split(","):
			if sky:
				main.weather.set_now(float(sky.get_slice("/", 0)), int(sky.get_slice("/", 1)))
				for i in 16: await get_tree().process_frame
			await RenderingServer.frame_post_draw
			get_viewport().get_texture().get_image().save_jpg("%s/%s%02d%s.jpg" % [args.world, args.get("tag", ""), shot, "_" + sky.replace("/", "_") if sky else ""], 0.92)
			print("кадр %d %s: видеопамять %d МБ, из них картинки %d, сетки %d" % [shot, sky, Performance.get_monitor(Performance.RENDER_VIDEO_MEM_USED) / 1048576.0, Performance.get_monitor(Performance.RENDER_TEXTURE_MEM_USED) / 1048576.0, Performance.get_monitor(Performance.RENDER_BUFFER_MEM_USED) / 1048576.0])
		shot += 1
	get_tree().quit()
