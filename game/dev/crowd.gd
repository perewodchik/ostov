extends Node
# Стадо: сколько стоят дикие звери. Ходят кругами по берегу, двенадцать рядом с камерой, остальные дальше.
#   tools/robot.sh crowd=48 [secs=6] [tree=1]       время процессора на кадр, загрузка, не остаётся ли лишнего
#   tools/robot.sh crowd=48 film=папка [grade=0..2]  треугольники и вызовы с ними и без них, и кадр
#   tools/robot.sh crowd=1 levels=папка [who=0,1]    один зверь тремя подробностями рядом
var main: Node3D
var args := {}
var herd: Array[Beast] = []
var spots: Array[Vector3] = [] # середина круга и его радиус
var time := 0.0


func _ready() -> void:
	main.hud.visible = false
	main.set_process(false)
	main.camera.set_process(false)
	while not main.mine.body.settled(): await get_tree().process_frame
	main.shore.grade(int(args.get("grade", "2")))
	if "levels" in args: await _levels()
	elif "film" in args: await _film()
	else: await _cost()
	Beast.forget()
	get_tree().quit()


func _spawn(n: int) -> void:
	var rng := RandomNumberGenerator.new()
	rng.seed = 5
	for i in n:
		var b := Beast.make(i % 8, i / 8 % 2 == 1)
		add_child(b)
		herd.append(b)
		var a := rng.randf_range(-0.6, 0.6) - 0.6
		var far := rng.randf_range(3.0, 6.5) if i % 4 == 0 else rng.randf_range(16.0, 55.0)
		spots.append(Vector3(sin(a) * far, rng.randf_range(1.0, 3.0), cos(a) * far))


func _move(dt: float) -> void:
	time += dt
	for i in herd.size():
		var s := spots[i]
		var v := 1.0 + 0.1 * (i % 5)
		var a := time * v / s.y + i
		var p := Vector3(s.x + sin(a) * s.y, 0, s.z + cos(a) * s.y)
		p.y = Land.height(p.x, p.z)
		var way := Vector3(cos(a), 0, -sin(a))
		herd[i].drive(dt, p, atan2(way.x, way.z), way * v)


func _look() -> void:
	main.camera.fov = 60.0
	main.camera.look_at_from_position(Vector3(1.0, Land.height(1, -3) + 1.8, -3.0), Vector3(-6.0, 1.0, 8.0))


func _wait() -> float:
	var worst := 0.0
	var t := Time.get_ticks_usec()
	while not Beast.settled():
		Beast.tend()
		if (Time.get_ticks_usec() - t) > 4000: print("кадр долгий кусок: %.1f мс" % ((Time.get_ticks_usec() - t) / 1000.0))
		worst = maxf(worst, (Time.get_ticks_usec() - t) / 1000.0)
		if DisplayServer.get_name() == "headless": await get_tree().process_frame
		else: OS.delay_msec(2) # без видеокарты кадр рисуется секунду, а кусков сотни
		t = Time.get_ticks_usec()
	return worst


func _threads() -> int:
	return DirAccess.get_directories_at("/proc/self/task").size()


func _cost() -> void:
	_look()
	var orphans := Performance.get_monitor(Performance.OBJECT_ORPHAN_NODE_COUNT)
	var t := Time.get_ticks_msec()
	var once := Time.get_ticks_usec()
	Beast.prepare()
	print("кадр заказ шестнадцати тел: %.1f мс" % ((Time.get_ticks_usec() - once) / 1000.0))
	var worst: float = await _wait()
	print("кадр загрузка %.1f с, худший кадр из-за неё %.1f мс (без видеокарты)" % [(Time.get_ticks_msec() - t) / 1000.0, worst])
	for b: Beast.Breed in Beast._breeds.values():
		var s := "кадр тело:"
		for m: ArrayMesh in b.meshes + b.fur.slice(0, 1):
			for i in RenderingServer.mesh_get_surface_count(m.get_rid()):
				s += " %d" % (RenderingServer.mesh_get_surface(m.get_rid(), i).get("index_count", 0) / 3)
			s += " |"
		print(s, " меха кусков ", b.fur.size())
	var lap := Time.get_ticks_usec()
	_spawn(int(args.crowd))
	print("кадр посадить %d зверей: %.1f мс" % [herd.size(), (Time.get_ticks_usec() - lap) / 1000.0])
	_same()
	for turn in 2:
		var took := PackedFloat32Array()
		var until := time + float(args.get("secs", "6"))
		while time < until:
			if turn: main.camera.global_rotate(Vector3.UP, 0.05) # полный круг за две секунды: одни уходят из виду, другие просыпаются
			lap = Time.get_ticks_usec()
			_move(1.0 / 60.0)
			took.append((Time.get_ticks_usec() - lap) / 1000.0)
			await get_tree().process_frame
		var cut := took.slice(5)
		cut.sort()
		var by := [0, 0, 0, 0]
		for b in herd: by[b.level] += 1
		print("%s %s: рядом %d, средних %d, далёких %d; кадр быстрейший %.2f мс, в среднем случае %.2f, девять из десяти до %.2f, худший %.2f, первый %.2f" % ["верно   " if cut[cut.size() / 10] < 3.0 else "НЕВЕРНО ", ["камера стоит", "камера крутится"][turn], by[0], by[1], by[2], cut[0], cut[cut.size() / 2], cut[cut.size() * 9 / 10], cut[-1], took[0]])
		for b in herd:
			b.stepped.connect(func(_a: Vector3, _b: float, _c: float, _d: int, _e: float, _f: Vector3) -> void: _steps += 1)
	if "parts" in args: _parts()
	print("верно   " if _steps > 20 else "НЕВЕРНО ", " шагов рядом слышно: ", _steps)
	# стадо уходит и приходит ещё раз: ни потоков, ни узлов от этого больше не становится
	var threads := _threads()
	var nodes := get_child_count() - herd.size()
	for turn in 3:
		for b in herd: b.free()
		herd.clear()
		spots.clear()
		_spawn(int(args.crowd))
		for i in 5:
			_move(1.0 / 60.0)
			await get_tree().process_frame
	for b in herd: b.free()
	herd.clear()
	var stray := Performance.get_monitor(Performance.OBJECT_ORPHAN_NODE_COUNT) - orphans
	print("верно   " if stray <= 0 and get_child_count() == nodes and _threads() == threads else "НЕВЕРНО ", " после ухода стада лишних узлов ", stray, ", потоков ", _threads() - threads)

var _steps := 0


## Близнец отвечает на все вопросы о теле так же, как тело, с которого он взят.
func _same() -> void:
	for id in [0, 5, 14]:
		var b := Beast.make(id / 2, id % 2 == 1)
		var a: Sculptor = Beast._breeds[id].proto
		b.body.rouse(Vector3.ZERO, 0.0, Vector3.ZERO)
		a.rouse(Vector3.ZERO, 0.0, Vector3.ZERO)
		var bad := []
		for ask: String in ["frame", "paces", "sections", "measures", "clear", "has_arms", "mouth", "wings", "parts", "hide", "print"]:
			if str(a.call(ask)) != str(b.body.call(ask)): bad.append([ask, a.call(ask), b.body.call(ask)])
		# дышат не в такт, поэтому позвонки и твёрдое тело сходятся только почти
		var x := a.nodes()
		var y := b.body.nodes()
		for k in x.size():
			if k >= y.size() or x[k].distance_to(y[k]) > 0.08: bad.append(["nodes", k])
		if a.hull().size() != b.body.hull().size(): bad.append("hull")
		b.body.stride_wild(0.016, Vector3.ZERO, 0.0, Vector3.ZERO, false, b._skeletons)
		if b.body.eyes(Vector3(0, 1, 5)).is_empty(): bad.append("eyes")
		if b.body.soles().is_empty() and id != 14: bad.append("soles")
		if b.body.touch(Vector3(0, 0.5, 9)).w < 5.0: bad.append("touch")
		if b.body.hit_out(0, Vector2.ZERO) <= 0.0: bad.append("hit_out")
		var cuts := 0
		for k in 30:
			b.body.stride_wild(0.02, Vector3.ZERO, 0.0, Vector3.ZERO, false, b._skeletons)
			cuts += b.body.cuts().size()
		if cuts == 0: bad.append("cuts")
		if b.body.bite_out(0, Vector2.ZERO) <= 0.0: bad.append("bite_out")
		if not b.body.settled(): bad.append("settled")
		b.body.tick(0.1)
		if b.body.next_piece(): bad.append("next_piece")
		print("НЕВЕРНО " if bad else "верно   ", "близнец тела %d отвечает как сам зверь " % id, bad)
		b.free()


## Сколько главный поток занимал ядро, мс: на загруженной машине часы врут, а это нет.
func _cpu() -> float:
	return FileAccess.open("/proc/self/task/%d/schedstat" % OS.get_process_id(), FileAccess.READ).get_line().get_slice(" ", 0).to_float() / 1e6


## Из чего складывается кадр. На загруженной машине верно только наименьшее время: остальное это чужие программы.
func _parts() -> void:
	var laps := {}
	var lap := func(name_: String, who: Array, f: Callable) -> void:
		var least := 1e9
		for k in 60:
			var t := Time.get_ticks_usec()
			for b: Beast in who: f.call(b)
			least = minf(least, Time.get_ticks_usec() - t)
		laps[name_] = least / maxf(who.size(), 1.0)
	var on := herd.filter(func(b: Beast) -> bool: return b._seen(b.position))
	for l in 3:
		var some := on.filter(func(b: Beast) -> bool: return b.level == l)
		lap.call("уровень %d, их %d" % [l, some.size()], some, func(b: Beast) -> void: b.drive(0.05, b.position + Vector3(0.02, 0, 0), b.rotation.y, Vector3(1, 0, 0)))
	var close := on.filter(func(b: Beast) -> bool: return b.level == 0)
	lap.call("шаг подробного", close, func(b: Beast) -> void: b._step(0.016, b.position, b.rotation.y, Vector3(1, 0, 0), false))
	lap.call("земля и камни", close, func(b: Beast) -> void: b.body.lie(b.position, b.rotation.y, Vector3(1, 0, 0)))
	lap.call("пусто", on, func(_b: Beast) -> void: pass)
	lap.call("шаг дикий", on, func(b: Beast) -> void: b.body.stride_wild(0.016, b.position, b.rotation.y, Vector3(1, 0, 0), false, b._skeletons))
	lap.call("шаг без костей", on, func(b: Beast) -> void: b.body.stride_wild(0.016, b.position, b.rotation.y, Vector3(1, 0, 0), false, [] as Array[RID]))
	lap.call("точки", on, func(b: Beast) -> void: b.body.probes(b.position, b.rotation.y, Vector3(1, 0, 0)))
	lap.call("глаза", on, func(b: Beast) -> void: b._see())
	lap.call("взгляд", on, func(b: Beast) -> void: b._glance(0.016))
	lap.call("тени лап", on, func(b: Beast) -> void: b._shade(false))
	lap.call("вид", on, func(b: Beast) -> void: b._show(0.016))
	lap.call("видно ли", on, func(b: Beast) -> void: b._seen(b.position))
	lap.call("место", on, func(b: Beast) -> void: b.position += Vector3(0.001, 0, 0); b.rotation.y += 0.001)
	lap.call("высота", on, func(b: Beast) -> void: Land.height(b.position.x, b.position.z))
	lap.call("высота на глаз", on, func(b: Beast) -> void: Land.height(b.position.x, b.position.z))
	lap.call("rouse", on, func(b: Beast) -> void: b.body.rouse(b.position, 0.0, Vector3.ZERO))
	for k: String in laps: print("кадр %s: %.1f мкс на зверя" % [k, laps[k]])


func _film() -> void:
	DirAccess.make_dir_recursive_absolute(args.film)
	_look()
	var worst: float = 0.0
	Beast.prepare()
	worst = await _wait()
	print("кадр худший такт загрузки с видеокартой: %.1f мс" % worst)
	var vp := get_viewport().get_viewport_rid()
	var was := [0, 0, 0, 0]
	for turn in 2:
		if turn == 1:
			_spawn(int(args.crowd))
			for i in 8:
				_move(0.1)
				await get_tree().process_frame
		for i in 3:
			if turn: _move(0.02)
			await get_tree().process_frame
		var n := []
		for pass_: int in [RenderingServer.VIEWPORT_RENDER_INFO_TYPE_VISIBLE, RenderingServer.VIEWPORT_RENDER_INFO_TYPE_SHADOW]:
			n.append(RenderingServer.viewport_get_render_info(vp, pass_, RenderingServer.VIEWPORT_RENDER_INFO_PRIMITIVES_IN_FRAME) / 1000)
			n.append(RenderingServer.viewport_get_render_info(vp, pass_, RenderingServer.VIEWPORT_RENDER_INFO_DRAW_CALLS_IN_FRAME))
		print("кадр %s: экран %d тыс. треуг., %d вызовов; тени %d тыс., %d вызовов" % ["со стадом " if turn else "без стада ", n[0], n[1], n[2], n[3]])
		was = n
	for i in 6:
		_move(0.02)
		await get_tree().process_frame
	await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_jpg("%s/stado%d.jpg" % [args.film, Beast.grade], 0.93)


## Один и тот же зверь во всех подробностях с одного расстояния.
func _levels() -> void:
	DirAccess.make_dir_recursive_absolute(args.levels)
	main.mine.visible = false
	if "shore" not in args: main._studio(true) # на берегу дольше, зато свет настоящий
	for id: String in args.get("who", "0,1,2").split(","):
		var b := Beast.make(int(id) % 8, int(id) >= 8)
		add_child(b)
		b._dye = Color.WHITE
		await _wait()
		var sheet: Image
		var dist := float(args.get("far", "4.2"))
		if "mine" in args: # для сравнения первым стоит такой же зверь игрока
			main.mine.body.preset(Beast._preset(b.kind * 2 + int(b.cub)))
			while not main.mine.body.settled(): await get_tree().process_frame
		for k in 4:
			var at := Vector3(-1.5, 0, 2.5)
			at.y = Land.height(at.x, at.z)
			var yaw := float(args.get("yaw", "2.0"))
			b._change(Beast.GONE)
			for i in 12:
				# расстояние для выбора подменяется, а камера стоит на месте
				Beast._frame = Engine.get_process_frames()
				Beast.tend()
				var s: Vector3 = at + Vector3(0, b.box().size.y * 0.5, 0)
				main.camera.fov = 40.0
				main.camera.look_at_from_position(s + Vector3(0.0, 0.35, -dist), s)
				Beast._planes = main.camera.get_frustum()
				Beast._close = 99.0
				Beast._eye = s + Vector3(0, 0, [0.0, 7.0 * b._size, 20.0 * b._size, 60.0 * b._size][k])
				b.drive(0.06, at, yaw, Vector3.ZERO)
				if "mine" in args:
					main.mine.visible = k == 0
					b.visible = k > 0
					if k == 0: main.mine.stride(0.06, at, yaw, Vector3.ZERO, false)
				main.stage.follow(PI, [b] as Array[CreatureView])
				await get_tree().process_frame
			print("кадр тело ", id, " подробность ", b.level)
			await RenderingServer.frame_post_draw
			var img := get_viewport().get_texture().get_image()
			var w := img.get_width() / 2
			img = img.get_region(Rect2i(w / 2 - w / 8, 0, w + w / 4, img.get_height()))
			if sheet == null: sheet = Image.create_empty(img.get_width() * 2, img.get_height() * 2, false, img.get_format())
			sheet.blit_rect(img, Rect2i(Vector2i.ZERO, img.get_size()), Vector2i(k % 2 * img.get_width(), k / 2 * img.get_height()))
		sheet.save_jpg("%s/telo%s.jpg" % [args.levels, id], 0.93)
		b.free()
