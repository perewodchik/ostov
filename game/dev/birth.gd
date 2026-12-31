extends Node
# Рождение: робот выходит на берег, возвращается, перелепливает и смотрит, что вышло. Проверка идёт совсем без картинки.
#   tools/robot.sh birth=check [only=all,back,skip]
#   tools/robot.sh birth=host   и рядом   birth=127.0.0.1
#   FPS=24 SIZE=960x540 tools/robot.sh birth=папка who=1 [step=3] [upto=7.5] [quick=1] [hour=9.5] [grade=1]: каждый `step`-й кадр
var main: Node3D
var args := {}
var bad := 0
var b: Birth
var body: Sculptor


func expect(ok: bool, what: String) -> void:
	print("верно   " if ok else "НЕВЕРНО ", what)
	if not ok: bad += 1


func frames(n: int) -> void:
	for i in n: await get_tree().process_frame


func ready_body() -> void:
	await frames(2)
	while not body.settled(): await get_tree().process_frame
	await frames(4)


## Ждёт, пока зверь не станет слушаться. Отдаёт, сколько прошло секунд.
func freed(most := 12.0) -> float:
	var t := 0.0
	while b.busy and t < most:
		await get_tree().process_frame
		t += get_process_delta_time()
	return t


func _ready() -> void:
	b = main.birth
	body = main.mine.body
	match args.birth:
		"check": _check()
		"host": _pair(true)
		_:
			if args.birth.count(".") == 3: _pair(false)
			else: _film()


func fresh(i: int) -> void:
	b._other = true
	if i < 0: body.surprise(-i)
	else: body.preset(i)
	await ready_body()


func _check() -> void:
	await frames(30)
	main.first.dismiss()
	var walk: Walk = main.walk
	expect(b.desk()[2] == 0, "пока не вышел, сосед видит яйцо")
	var only: String = args.get("only", "all,back,skip")
	if "all" in only:
		var worst := 0.0
		for i: int in [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 20, 21, 22, 23, 24, 25, 26, 27, -3, -8, -15, -21, -40, -77]:
			await fresh(i)
			main.go(true)
			var hid: bool = not main.mine.visible
			var small: float = b._plays[0].small
			var egg: float = b._eggs[0]._size
			var t := await freed()
			while b._swing > 0.0: await get_tree().process_frame
			var behind := absf(angle_difference(main.camera.yaw, walk.yaw + PI))
			var low := INF
			for s in 4: await frames(8)
			var stood: bool = body.drowse() < 0.1
			while 0 in b._plays: await get_tree().process_frame
			await frames(6)
			for f in main.mine.footing().slice(9): low = minf(low, f.y + f.w - Land.height(f.x, f.z))
			var off := Vector2(walk.position.x, walk.position.z).length()
			worst = maxf(worst, off)
			expect(behind < 0.1 and hid and stood and off < 0.6 and is_equal_approx(main.mine.scale.x, 1.0) and main.mine.visible and walk.puppet == null and t < 9.0, "тело %d: яйцо %.2f м, внутри %.2f роста, слушается через %.1f с, сдвинулось на %.2f м" % [i, egg, small, t, off])
			main.go(false)
			await frames(3)
			expect(main.mine.position.distance_to(main.mine.home) < 0.01 and body.drowse() < 0.05 and main.mine.scale.x == 1.0, "снова на столе")
	if "back" in only:
		await fresh(1)
		main.go(true)
		await freed()
		main.shore.arrive(Vector3(40, 0, 4))
		walk.start(Vector3(40, Land.height(40, 4), 4), 1.0)
		await frames(20)
		var was := walk.position
		main.go(false)
		await frames(5)
		expect(b.desk()[2] == 4 and b.desk()[0].distance_to(was) < 0.4, "пока лепят, зверь спит там, где оставлен")
		main.go(true)
		var t := await freed()
		expect(walk.position.distance_to(was) < 0.4 and t < 1.2, "не менял: встаёт на том же месте через %.1f с" % t)
		await frames(20)
		main.go(false)
		await frames(3)
		body.swell(2.0, 3.0)
		await ready_body()
		main.go(true)
		expect(b._plays[0].kind == Birth.SHED, "перелепил: просыпается и отряхивается")
		await freed()
		expect(walk.position.distance_to(was) < 1.5, "и тоже там, где был")
		await frames(20)
		# у самого камня, а зверь стал втрое больше
		var stone: Dictionary = {}
		for r in walk.boulders:
			if stone.is_empty() or (r.body as Node3D).global_position.distance_to(was) < (stone.body as Node3D).global_position.distance_to(was): stone = r
		var by: Vector3 = (stone.body as Node3D).global_position + Vector3(1.4, 0, 0)
		by.y = Land.height(by.x, by.z)
		main.shore.arrive(by)
		walk.start(by, 0.0)
		await frames(30)
		main.go(false)
		await frames(3)
		body.preset(22)
		b._other = false
		await ready_body()
		main.go(true)
		await freed()
		await frames(10)
		walk.hull.at = walk.position
		expect(walk.hull._depth(main.get_world_3d().direct_space_state, Vector3.UP * 0.05, 0.0) < 0.05, "вырос у камня: проснулся в %.1f м от прежнего места и не в камне" % walk.position.distance_to(by))
		main.go(false)
		await frames(3)
		b._bed.at = Vector3(-60, -6, 0)
		expect(not b._dry(b._bed.at), "под водой не спят")
		b.wake()
		await freed()
		expect(walk.position.distance_to(main.mine.home) < 0.5, "после обморока встаёт в гнезде")
		main.go(false)
		await frames(3)
	if "skip" in only:
		await fresh(3)
		b._shown = false
		main.go(true)
		for n: int in [3, 60, 200]:
			await frames(n)
			b.skip()
			expect(not b.busy and main.mine.visible, "оборвал: зверь сразу слушается")
			await frames(150)
			expect(main.mine.scale.x == 1.0 and body.drowse() < 0.05, "и встал в полный рост")
			main.go(false)
			await fresh(4 + n / 60)
			b._shown = false
			main.go(true)
		await frames(30)
		main.go(false)
		expect(b.desk()[2] == 0, "ушёл, пока яйцо цело: всё ещё не родился")
	print("ИТОГ: ", "всё верно" if bad == 0 else "ошибок %d" % bad)
	get_tree().quit(bad)


## Двое: хозяин рождается, уходит лепить и возвращается, а гость смотрит, и наоборот.
func _pair(runs: bool) -> void:
	Engine.max_fps = 60
	main.first.dismiss()
	var net: Net = main.net
	await fresh(1 if runs else 5)
	if runs: net.host()
	else: net.join(args.birth)
	while net.players() < 2 or main.views.size() < 2: await frames(1)
	var other: int = 1 if runs else 0
	var v: CreatureView = main.views[other]
	while not v.body.settled(): await frames(1)
	var who := "хозяин" if runs else "гость"
	var t0 := Time.get_ticks_msec()
	var at := func(s: float) -> void:
		while Time.get_ticks_msec() - t0 < s * 1000.0: await get_tree().process_frame
	# гость выходит первым и видит яйцо хозяина
	if not runs: main.go(true)
	await at.call(8.0)
	if not runs:
		expect(other in b._eggs and b._eggs[other]._age < 0.0 and not v.visible, "%s: сосед ещё лепит, в его гнезде яйцо" % who)
		await at.call(9.0)
	else:
		expect(v.visible == main.far[other].home, "%s: в студии сосед виден, только пока лепит сам" % who)
		await at.call(9.0)
		main.go(true)
	var seen := {}
	while Time.get_ticks_msec() - t0 < 19000:
		await get_tree().process_frame
		if not runs and other in b._plays: seen[b._plays[other].kind] = true
		if not runs and other in b._eggs and is_instance_valid(b._eggs[other]) and b._eggs[other]._age >= 0.0: seen["open"] = true
	if not runs: expect(Birth.HATCH in seen and "open" in seen and v.visible and v.scale.x == 1.0, "%s: видел, как сосед вылупился и встал" % who)
	else:
		main.walk.start(Vector3(8, Land.height(8, 6), 6), 1.0)
	await at.call(21.0)
	if runs: main.go(false)
	await at.call(24.0)
	if not runs: expect(main.far[other].abed and v.visible and v.position.distance_to(Vector3(8, v.position.y, 6)) < 0.8 and v.body.drowse() > 0.8, "%s: сосед лепит, а зверь спит там, где оставлен (%s, %.1f м, %.1f)" % [who, main.far[other].abed, v.position.distance_to(Vector3(8, v.position.y, 6)), v.body.drowse()])
	else: body.swell(2.0, 3.0)
	await at.call(27.0)
	if runs: main.go(true)
	seen.clear()
	while Time.get_ticks_msec() - t0 < 31000:
		await get_tree().process_frame
		if not runs and other in b._plays: seen[b._plays[other].kind] = true
	if not runs: expect(Birth.SHED in seen and v.body.drowse() < 0.1 and v.position.distance_to(Vector3(8, v.position.y, 6)) < 2.0, "%s: сосед проснулся и отряхнулся" % who)
	print("%s ИТОГ: " % who, "всё верно" if bad == 0 else "ошибок %d" % bad)
	await at.call(32.0 if runs else 31.0)
	get_tree().quit(bad)


## Кадры представления: рисуются только те, что сохраняются.
func _film() -> void:
	DirAccess.make_dir_recursive_absolute(args.birth)
	main.first.dismiss()
	RenderingServer.render_loop_enabled = false
	main.weather.set_now(float(args.get("hour", "9.5")), 0)
	main.shore.grade(int(args.get("grade", "2")))
	if "who" in args: await fresh(int(args.who))
	b._shown = "quick" in args
	while not Things.ready():
		Things.tend(20000)
		await get_tree().process_frame
	main.go(true)
	if "act" in args: # проснуться в гнезде, проснуться на лугу или отряхнуться после лепки
		await freed()
		var there: Vector3 = Vector3(40, Land.height(40, 4), 4) if args.act != "wake" else main.mine.home
		main.shore.arrive(there)
		main.walk.start(there, 1.0)
		await frames(20)
		if args.act == "wake": b.wake()
		else:
			main.go(false)
			await frames(3)
			if args.act == "shed": body.swell(2.0, 4.0)
			await ready_body()
			main.go(true)
	var step := int(args.get("step", "3"))
	var from := float(args.get("from", "0"))
	var upto := float(args.get("upto", "8"))
	var t := 0.0
	var n := 0
	while t < upto:
		var draw := t >= from and n % step == 0
		RenderingServer.render_loop_enabled = draw
		await get_tree().process_frame
		if draw:
			await RenderingServer.frame_post_draw
			get_viewport().get_texture().get_image().save_jpg("%s/%04d.jpg" % [args.birth, n], 0.93)
		t += get_process_delta_time()
		n += 1
	print("кадр всего ", n)
	get_tree().quit()
