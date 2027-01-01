extends "res://dev/fauna.gd"
# Игры на поляне: мяч, салки, царь горы, парные круги, общий рёв.
#   tools/robot.sh games=check                      без картинки, соседа изображает кукла
#   tools/robot.sh games=host и games=127.0.0.1     двое по сети, каждый проверяет своё
#   tools/robot.sh games=папка                      кадры: мяч, гол, салки, гора, круги
var g: Games


func _ready() -> void:
	bot = get_parent()
	w = main.walk
	life = main.life
	g = main.games
	main.mine.body.preset(0)
	await bot.settle(main.mine)
	Engine.max_fps = 60
	if args.games == "check": await _check()
	elif args.games == "host" or "127." in args.games: await _pair()
	else: await _shoot()
	print("ИТОГ: ", "всё верно" if bad == 0 else "ошибок %d" % bad)
	for file: String in [main.tale.file, main.diary.file]:
		for tail: String in ["", ".bad", ".new"]:
			if FileAccess.file_exists(file + tail): DirAccess.remove_absolute(file + tail)
	get_tree().quit(bad)


func put(at: Vector3, yaw := 0.0) -> void:
	w.start(Vector3(at.x, Land.height(at.x, at.z) + 0.05, at.z), yaw)
	main.camera.yaw = yaw + PI
	main.shore.arrive(at)


func look(yaw: float) -> void:
	main.camera.yaw = yaw + PI
	main.camera._idle = -9.0


func ball(at: Vector3) -> void:
	g.at = Vector3(at.x, Land.height(at.x, at.z) + Games.R, at.z)
	g.vel = Vector3.ZERO
	g._idle = 99.0
	g.passes = 0
	g.hits = 0
	g.last = -1


## Кукла вместо соседа: стоит, где скажут.
func doll(at: Vector3) -> void:
	if 1 not in main.far:
		var v: CreatureView = main._view(1)
		v.body.preset(1)
		await bot.settle(v)
		var f := FarWalk.new()
		f.view = v
		main.far[1] = f
		main.add_child(f)
		f.set_process(false)
	main.far[1].home = false
	main.views[1].position = Vector3(at.x, Land.height(at.x, at.z), at.z)


func hit_ball(way: float, bite := false) -> Vector3:
	put(g.at - Vector3(sin(way), 0, cos(way)) * 1.9, way)
	await wait(0.4)
	look(way)
	main.strikes._rest = 9.0
	main.strikes.press(true, bite)
	await get_tree().process_frame
	main.strikes.press(false, bite)
	var top := Vector3.ZERO
	for i in 50:
		await get_tree().process_frame
		if g.vel.length() > top.length(): top = g.vel
	return top


func _check() -> void:
	expect(not g.quiet, "игры включены")
	main.go(true)
	w.puppet = Vector4.ZERO
	await wait(1.0)
	var wrong := PackedStringArray()
	var names := ["мяч", "салки", "гора"]
	for i in Games.GATES: names.append("круг%d" % i)
	for i in Games.PAIRS.size(): names.append_array(["пара%dа" % i, "пара%dб" % i])
	var from := Time.get_ticks_usec()
	for n: String in names:
		var p := g.spot(n)
		print(">> %s %s, над водой %.1f" % [n, p.snapped(Vector3.ONE * 0.1), p.y - Land.water()])
		if p.y < Land.water() + 0.15: wrong.append(n + " в воде")
	print(">> места искал %.0f мс" % ((Time.get_ticks_usec() - from) / 1000.0))
	for i in Games.GATES:
		if g.spot("круг%d" % i).distance_to(g.spot("мяч")) > 30.0: wrong.append("круг%d далеко" % i)
	expect(wrong.is_empty(), "места на суше: %s" % ", ".join(wrong))
	# мяч
	ball(g.spot("мяч"))
	var v: Vector3 = await hit_ball(0.6)
	expect(v.length() > 5.0 and absf(angle_difference(atan2(v.x, v.z), 0.6)) < 0.35, "удар посылает мяч вперёд: %.1f м/с" % v.length())
	await wait(5.0)
	expect(g.vel.length() < 1.0 and g.at.y > Land.height(g.at.x, g.at.z) + 0.3, "мяч успокоился и не в земле: %.2f" % g.vel.length())
	ball(g.spot("мяч"))
	v = await hit_ball(0.0, true)
	expect(v.length() > 3.0, "клюнуть тоже можно: %.1f м/с" % v.length())
	ball(g.spot("мяч"))
	put(g.at + Vector3(0, 0, -4.0))
	await wait(0.3)
	look(0.0)
	w.puppet = Vector4(0, 1, 0, 0)
	var moved := g.at
	await wait(2.0)
	w.puppet = Vector4.ZERO
	expect(g.at.distance_to(moved) > 1.0, "на бегу толкает телом: %.1f м" % g.at.distance_to(moved))
	# пас и гол
	var gate := g.gate
	var goal := g.spot("круг%d" % gate)
	ball(goal + Vector3(3.5, 0, 0))
	g._touched(0, g.at, Vector3.ZERO)
	g._touched(1, g.at, Vector3(-5.0, 1.0, 0))
	expect(g.passes == 1, "пас засчитан")
	expect(await until(func() -> bool: return g.goals == 2, 4.0), "гол с пасом даёт два очка: %d" % g.goals)
	expect(g.gate != gate, "светится другой круг")
	ball(g.spot("мяч"))
	for i in 4: g._touched(i % 2, g.at + Vector3.UP * 2.0, Vector3.UP * 3.0)
	expect(g.hits == 4 and main.tale.juggle == 4, "жонглировали: %d" % g.hits)
	await wait(3.0)
	expect(g.hits == 0, "упал, счёт с начала")
	# море
	g.at = Vector3(0, 0, 0)
	var out := Vector3.ZERO
	for k in 60:
		var p := Vector3(sin(k * 2.4), 0, cos(k * 2.4)) * k * 1.5
		if Land.height(p.x, p.z) < Land.water() - 1.0:
			out = p
			break
	g.at = Vector3(out.x, Land.water(), out.z)
	g.vel = Vector3(0.1, 0, 0)
	await wait(2.0)
	expect(absf(g.at.y - Land.water()) < 0.6, "мяч плавает: %.2f от воды" % (g.at.y - Land.water()))
	expect(await until(func() -> bool: return g.at.distance_to(g.spot("мяч")) < 4.0, 9.0), "уплывший мяч возвращается")
	# салки
	expect(g.what == Games.NONE, "одному салки не начинаются")
	await doll(g.spot("салки") + Vector3(6, 0, 0))
	put(g.spot("салки"))
	expect(await until(func() -> bool: return g.what == Games.TAG, 2.0) and g.who == 0, "коснулся огонька: салки, вожу я")
	expect("водишь" in main.tale.goal().text, "на экране: %s" % main.tale.goal().text)
	g.struck(0, 1)
	expect(g.who == 0, "сразу после начала ещё не салит")
	await wait(1.7)
	g.struck(0, 1)
	expect(g.who == 1 and "Убегай" in main.tale.goal().text, "осалил: водит сосед")
	g.struck(1, 0)
	expect(g.who == 1, "сдачи сразу нельзя")
	await wait(2.0)
	g.left = 0.3
	expect(await until(func() -> bool: return g.what == Games.NONE, 2.0) and g.score[0] < g.score[1] + 3.0, "время вышло, счёт %s" % [g.score])
	# гора
	g._rest = 0.0
	put(g.spot("гора") + Vector3(1, 0, 0))
	await doll(g.spot("гора") + Vector3(-1, 0, 0))
	expect(await until(func() -> bool: return g.what == Games.HILL, 2.0), "двое в круге: царь горы")
	await wait(0.5)
	expect(g.who == -1, "вдвоём гора ничья")
	await doll(g.spot("гора") + Vector3(-9, 0, 0))
	await wait(1.5)
	expect(g.who == 0 and g.score[0] > 1.0, "один на горе: счёт идёт, %.1f" % g.score[0])
	g.score[0] = Games.ENOUGH - 0.2
	expect(await until(func() -> bool: return g.what == Games.NONE, 2.0), "двадцать секунд, и ты царь")
	# круги
	var before: int = main.tale.amber.size()
	put(g.spot("пара0а"))
	await doll(g.spot("пара0а") + Vector3(0, 0, 1))
	await wait(2.0)
	expect(main.tale.amber.size() == before, "оба на одном круге: не открылось")
	await doll(g.spot("пара0б"))
	await wait(2.2)
	expect(main.tale.amber.size() == before + 1 and main.tale.pairs.has(0), "на обоих кругах: клад")
	# рёв
	g.roared(0)
	expect(g.pace() == 1.0, "ревёшь один: ничего")
	await doll(w.position + Vector3(4, 0, 0))
	g.roared(1)
	expect(g.pace() > 1.1, "ревёте вместе: бежите быстрее")
	g._ran_came(1, 0, 12.5)
	main.tale.write()
	var t2 := Tale.new()
	t2.file = main.tale.file
	t2.read()
	expect(t2.pairs.has(0) and t2.juggle == main.tale.juggle, "круги и рекорд мяча запомнились")
	t2.free()


## Двое по сети: гость бьёт мяч и салит хозяина, хозяин видит то же самое.
func _pair() -> void:
	var hosts: bool = args.games == "host"
	if hosts: main.net.host()
	else: main.net.join(args.games)
	expect(await until(func() -> bool: return main.net.players() > 1 and main.views.size() > 1, 30.0), "двое в игре")
	for v: CreatureView in main.views.values(): await bot.settle(v)
	main.go(true)
	w.puppet = Vector4.ZERO
	var me: int = main.net.slot
	var mate := 1 - me
	put(g.spot("мяч") + Vector3(3.0 if hosts else -3.0, 0, -3.0))
	expect(await until(func() -> bool: return g.folk().size() == 2, 30.0), "оба на берегу")
	await wait(3.0)
	print(">> мяч %s, салки %s, гора %s" % [g.spot("мяч"), g.spot("салки"), g.spot("гора")])
	# гость бьёт мяч
	if not hosts:
		var v: Vector3 = await hit_ball(0.6)
		expect(v.length() > 5.0, "гость ударил мяч: %.1f м/с" % v.length())
	else: expect(await until(func() -> bool: return g.last == 1 and g.vel.length() > 3.0, 15.0), "хозяин видит удар гостя: %.1f м/с" % g.vel.length())
	# где мяч у каждого, по общим часам: строки двух окон сравниваются глазами
	var mark := ceilf(Time.get_unix_time_from_system())
	for i in 7:
		await until(func() -> bool: return Time.get_unix_time_from_system() >= mark + i, 3.0)
		print(">> мяч в %d: %s, скорость %.1f" % [int(mark + i) % 100, g.at.snapped(Vector3.ONE * 0.1), g.vel.length()])
	# хозяин отдаёт пас в круг
	if hosts:
		g.at = g.spot("круг%d" % g.gate) + Vector3(3.0, Games.R, 0)
		g._touched(0, g.at, Vector3(-4.5, 1.0, 0))
	expect(await until(func() -> bool: return g.goals > 0, 8.0), "гол видят оба: %d" % g.goals)
	await wait(1.0)
	# салки: начинает гость
	if hosts: put(g.spot("салки") + Vector3(5.0, 0, 0))
	else: put(g.spot("салки"))
	expect(await until(func() -> bool: return g.what == Games.TAG and g.who == 1, 6.0), "салки, водит гость")
	await wait(2.0)
	if not hosts:
		for k in 5:
			var to: Vector3 = main.views[mate].position - w.position
			put(main.views[mate].position - to.normalized() * (main.mine.body.reach_out(0.8) + 0.5), atan2(to.x, to.z))
			await wait(0.5)
			look(atan2(to.x, to.z))
			main.strikes.press(true)
			await get_tree().process_frame
			main.strikes.press(false)
			if await until(func() -> bool: return g.who == 0, 1.2): break
	expect(await until(func() -> bool: return g.who == 0, 12.0), "гость осалил хозяина ударом")
	print(">> на экране: %s, %s" % [main.tale.goal().text, main.tale.goal().how])
	if hosts: g.left = 1.0
	expect(await until(func() -> bool: return g.what == Games.NONE, 15.0), "салки кончились у обоих")
	# общий рёв: настоящим голосом
	put(main.views[mate].position + Vector3(4.0, 0, 0)) if not hosts else put(w.position)
	await wait(2.0)
	for k in 4:
		main.sounds.call_out(Sounds.ROAR)
		if await until(func() -> bool: return g.pace() > 1.0, 1.3): break
	expect(g.pace() > 1.0, "рёв стаи услышан")
	await wait(3.0)


func _shoot() -> void:
	DirAccess.make_dir_recursive_absolute(args.games)
	main.go(true)
	w.puppet = Vector4.ZERO
	await wait(2.5)
	var snap := func(name_: String) -> void:
		await RenderingServer.frame_post_draw
		get_viewport().get_texture().get_image().save_jpg("%s/%s.jpg" % [args.games, name_], 0.92)
	var p := g.spot("мяч")
	ball(p)
	put(p - Vector3(0, 0, 2.4))
	await wait(1.5)
	await snap.call("ball")
	w.start(Vector3(p.x, Land.height(p.x, p.z - 2.0), p.z - 2.0), 0.0)
	look(0.0)
	main.strikes.press(true)
	await get_tree().process_frame
	main.strikes.press(false)
	await wait(0.55)
	await snap.call("kick")
	var q := g.spot("круг%d" % g.gate)
	ball(q + Vector3(3, 0, 0))
	g._idle = 0.0
	put(q - Vector3(0, 0, 5))
	look(0.0)
	await wait(0.8)
	g._touched(0, g.at, Vector3(-4.5, 1, 0))
	await until(func() -> bool: return g.goals > 0, 4.0)
	await wait(0.2)
	await snap.call("goal")
	await wait(3.0)
	await doll(g.spot("салки") + Vector3(0, 0, 4))
	put(g.spot("салки"))
	look(0.0)
	await wait(2.5)
	await snap.call("tag")
	g._stop()
	g._rest = 0.0
	put(g.spot("гора") + Vector3(0, 0, -5))
	await doll(g.spot("гора") + Vector3(0, 0, 1.5))
	look(0.0)
	g._begin(Games.HILL, -1)
	await wait(3.0)
	await snap.call("hill")
	g._stop()
	g._rest = 99.0
	put(g.spot("пара1а"))
	main.far[1].home = true
	var way := g.spot("пара1б") - g.spot("пара1а")
	put(g.spot("пара1а") - way * 0.6)
	look(atan2(way.x, way.z))
	await doll(g.spot("пара1б") + way.normalized() * 6.0)
	await wait(5.0)
	await snap.call("pair")
