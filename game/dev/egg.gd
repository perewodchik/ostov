extends Node
# Яйцо в гнезде игрока.
#   tools/robot.sh egg=/папка [who=0..11] [size=1.4] [time=0,1.2] [only=whole,far,crack,near,burst,rest,back] [hour=9.5] [seed=0] [grade=1]
#     whole целое, far с пяти метров, near крупно, crack в трещинах, burst развал (time: на каких секундах), rest улеглось, back против солнца, skin скорлупа крупно, row яйца разных зверей
#   tools/robot.sh egg=check                                  без картинки: осколки лежат на земле, сетка в норме, узел можно убрать когда угодно
var main: Node3D
var args := {}
var cam: Camera3D
var home := Vector3.ZERO
var bad := 0


func _ready() -> void:
	main.set_process(false)
	main.walk.set_process(false)
	main.hud.visible = false
	main.mine.visible = false
	home = Shore.place(0)
	if args.egg == "check":
		await _check()
		return
	DirAccess.make_dir_recursive_absolute(args.egg)
	RenderingServer.render_loop_enabled = false
	main.shore.grade(int(args.get("grade", "2")))
	main.weather.set_now(float(args.get("hour", "9.5")), 0)
	cam = main.camera
	cam.set_process(false)
	cam.attributes.dof_blur_far_enabled = false
	cam.h_offset = 0.0
	cam.v_offset = 0.0
	main.life._nests()
	while not Things.ready():
		Things.tend(20000)
		await get_tree().process_frame
	main.shore.arrive(home)
	var size := float(args.get("size", "1.4"))
	var e := await _egg(size)
	var only: PackedStringArray = args.get("only", "whole,far,crack,near,burst,rest,back").split(",")
	var mid := home + Vector3.UP * size * 0.42
	var front := Vector3(0.55, 0, 0.85).normalized()
	var stand := home + front * (size * 1.25 + 1.1) + Vector3.UP * (size * 0.55 + 0.35)
	if "whole" in only: await _shoot("whole", stand, mid)
	if "far" in only: await _shoot("far", home + front * 5.0 + Vector3.UP * 1.5, mid)
	if "skin" in only: await _shoot("skin", mid + front * size * 0.95 + Vector3.UP * 0.1, mid)
	if "back" in only:
		main.weather.set_now(18.7, 0)
		var sun: Vector3 = main.weather._sun_way
		sun.y = 0.0
		sun = sun.normalized().rotated(Vector3.UP, 0.35)
		await _shoot("back", home - sun * (size * 1.25 + 1.0) + Vector3.UP * (size * 0.5 + 0.2), mid)
		main.weather.set_now(float(args.get("hour", "9.5")), 0)
	if "row" in only: await _row()
	for k: float in [0.35, 0.8]:
		e.crack(k)
		await _run(e, 0.8)
		if "crack" in only: await _shoot("crack%d" % int(k * 100), stand, mid)
		if "near" in only: await _shoot("near%d" % int(k * 100), mid + Vector3(0.1, 0.5, 0.9).normalized() * size * 1.0, mid + Vector3(0.0, 0.14, 0.2) * size)
	var way := Vector3(0, 0, 1)
	e.open(way, float(args.get("power", "1.0")))
	var t := 0.0
	var wide := home + front * (size * 1.3 + 2.0) + Vector3.UP * (size * 0.8 + 0.7)
	for at: String in args.get("time", "0.12,0.35,0.7").split(",", false):
		await _run(e, float(at) - t)
		t = float(at)
		if "burst" in only: await _shoot("burst%s" % at, wide, home + Vector3.UP * size * 0.3)
	await _run(e, 3.0)
	print(">> улеглось: ", e.settled)
	if "rest" in only: await _shoot("rest", wide, home + Vector3.UP * 0.1)
	if "shard" in only: await _shoot("shard", home + Vector3(0.7, 0.9, 2.6), home + Vector3(0.1, 0.05, 1.2))
	print("ИТОГ: всё верно")
	get_tree().quit()


## Яйца разных зверей рядом на песке.
func _row() -> void:
	var at := Vector3(-4.6, 0, 4.4)
	var all: Array[Egg] = []
	for i in 8:
		var e := Egg.make(1.0, _hide(i), i)
		e.position = at + Vector3((i % 4 - 1.5) * 1.05, 0, -1.3 * (i / 4) + 0.2 * (i % 2))
		e.position.y = Land.height(e.position.x, e.position.z)
		main.add_child(e)
		while not e.ready_(): await get_tree().process_frame
		all.append(e)
	at.y = Land.height(at.x, at.z)
	main.shore.arrive(at)
	await _shoot("row", at + Vector3(0, 1.7, 4.6), at + Vector3(0, 0.40, -0.4))
	for e in all: e.queue_free()
	main.shore.arrive(home)


func _hide(who := -1) -> Dictionary:
	var b := Sculptor.new()
	b.preset(who if who >= 0 else int(args.get("who", "0")))
	return b.hide()


func _egg(size: float) -> Egg:
	var e := Egg.make(size, _hide(), int(args.get("seed", "0")))
	e.position = home
	main.add_child(e)
	while not e.ready_(): await get_tree().process_frame
	e.set_process(false)
	return e


## Без картинки гоняет время само: робот на сервере рисует кадр по несколько секунд.
func _run(e: Egg, secs: float, dt := 1.0 / 60.0) -> void:
	e.set_process(false)
	while secs > 0.0:
		e._process(minf(dt, secs))
		secs -= dt
	e.set_process(false)
	await get_tree().process_frame


func _shoot(name_: String, from: Vector3, to: Vector3) -> void:
	main.shore.trample([] as Array[PackedVector4Array])
	from.y = maxf(from.y, Land.height(from.x, from.z) + 0.25)
	cam.fov = 42
	cam.look_at_from_position(from, to)
	for z in 8: await get_tree().process_frame
	RenderingServer.render_loop_enabled = true
	for z in int(args.get("frames", "3")): await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_jpg("%s/%s.jpg" % [args.egg, name_], 0.93)
	RenderingServer.render_loop_enabled = false
	print("кадр ", name_)


func _say(ok: bool, what: String) -> void:
	print("верно    " if ok else "НЕВЕРНО  ", what)
	bad += int(not ok)


func _check() -> void:
	for sort in Egg.SORTS:
		for size: float in [0.5, 1.4, 2.0]:
			args.seed = str(sort)
			for dt: float in [1.0 / 60.0, 0.1]:
				var e := await _egg(size)
				if size == 0.5 and dt < 0.05:
					var n: Array = e._hull.map(func(m: MeshInstance3D) -> int: return m.mesh.surface_get_array_index_len(0) / 3)
					_say(n[0] <= 14000 and n[1] <= 4800, "сорт %d: треугольников %s, осколков %d" % [sort, n, e._shards().size()])
				e.stir(1.0, Vector3.RIGHT)
				e.crack(0.7)
				await _run(e, 0.5, dt)
				e.open(Vector3(0.3, 0, 1).normalized())
				var sane := true
				var deep := 0.0
				var secs := 0.0
				while not e.settled and secs < 5.0:
					e._process(dt)
					secs += dt
					for i in e._shards().size():
						sane = sane and e._move[i].is_finite() and e._turn[i].is_finite()
				var gap := 0.0
				var middle := 0
				var out := 0.0
				for i in e._shards().size():
					var s: Dictionary = e._shards()[i]
					var q := Quaternion(e._turn[i].x, e._turn[i].y, e._turn[i].z, e._turn[i].w)
					var m := Vector3(e._move[i].x, e._move[i].y, e._move[i].z)
					var low := 9.0
					for h: Vector3 in s.hull:
						var w := e._body.global_transform * (q * h + m)
						low = minf(low, w.y - Egg.ground(w.x, w.z))
					gap = maxf(gap, absf(low))
					var c := e._body.global_transform * (q * (s.mid as Vector3) + m) - home
					middle += int(Vector2(c.x, c.z).length() < 0.6 * e.nest)
					out = maxf(out, Vector2(c.x, c.z).length())
				_say(sane and e.settled and gap < 0.03 and middle == 0, "сорт %d, %.1f м, шаг %.3f: легли за %.2f с, мимо земли до %.1f см, в середине %d, дальше всех %.1f м" % [sort, size, dt, secs, gap * 100.0, middle, out])
				e.free()
	# качаясь, яйцо не отрывается от гнезда и не проваливается
	var r := await _egg(1.4)
	var lo := 9.0
	var hi := -9.0
	var far := 0.0
	r.stir(1.0, Vector3(1, 0, 0.4))
	for z in 90:
		if z % 9 == 5 and z < 40: r.stir(1.0, Vector3.LEFT)
		r._process(1.0 / 60.0)
		var y := 9.0
		for s: Dictionary in r._shards():
			for h: Vector3 in s.hull: y = minf(y, (r._body.transform * h).y)
		lo = minf(lo, y)
		hi = maxf(hi, y)
		far = maxf(far, r._tilt.length())
	_say(hi - lo < 0.02 and hi < 0.0 and far > 0.05, "качание до %.0f°, низ на глубине %.1f..%.1f см" % [rad_to_deg(far), -hi * 100.0, -lo * 100.0])
	r.free()
	# убрать можно на любом шаге
	for step in 7:
		var e := Egg.make(1.0, _hide(), 40 + step)
		if step > 0:
			e.position = home
			main.add_child(e)
			e.resize(1.3)
			e.dress(_hide())
		if step > 1: while not e.ready_(): await get_tree().process_frame
		if step > 2: e.stir(1.0, Vector3.LEFT)
		if step > 3: e.crack(0.9)
		if step > 4: e.open(Vector3.BACK)
		for z in step * 3: await get_tree().process_frame
		if step == 6: e.sweep(0.2)
		if step < 6: e.free()
		else:
			var till := Time.get_ticks_msec() + 5000
			while is_instance_valid(e) and Time.get_ticks_msec() < till: await get_tree().process_frame
			_say(not is_instance_valid(e), "после уборки узла нет")
	# развалиться велели раньше, чем приехала сетка
	var e := Egg.make(1.0, _hide(), 3)
	e.open(Vector3.BACK)
	main.add_child(e)
	var till := Time.get_ticks_msec() + 9000
	while not e.settled and Time.get_ticks_msec() < till: await get_tree().process_frame
	_say(e.settled, "развал дождался сетки")
	e.free()
	print("ИТОГ: %s" % ("всё верно" if bad == 0 else "НЕВЕРНО %d" % bad))
	get_tree().quit()
