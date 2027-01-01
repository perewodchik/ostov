extends "res://dev/fauna.gd"
# История: места есть и до них можно дойти, главы идут по делам, забег бежится ногами, малыш вылупляется и не отстаёт.
#   tools/robot.sh tale=check                       без картинки
#   tools/robot.sh tale=папка [who=p0] [what=0,1,run,amber,heir] [hour=10]    кадры: номер главы, забег, янтарь, малыш
var t: Tale


func _ready() -> void:
	bot = get_parent()
	w = main.walk
	life = main.life
	t = main.tale
	if args.get("who", "p0").begins_with("p"): main.mine.body.preset(int(args.get("who", "p0").substr(1)))
	await bot.settle(main.mine)
	Engine.max_fps = 60
	if args.tale == "check": await _check()
	else: await _shoot()
	print("ИТОГ: ", "всё верно" if bad == 0 else "ошибок %d" % bad)
	for file: String in [t.file, main.diary.file]:
		for tail: String in ["", ".bad", ".new"]:
			if FileAccess.file_exists(file + tail): DirAccess.remove_absolute(file + tail)
	get_tree().quit(bad)


func put(at: Vector3) -> void:
	w.position = Vector3(at.x, Land.height(at.x, at.z) + 0.1, at.z)
	w.velocity = Vector3.ZERO
	main.shore.arrive(at)


func _check() -> void:
	expect(t.chapter == 0 and t.stage == 0 and not t.quiet, "начало: первая глава, детёныш")
	main.go(true)
	w.puppet = Vector4.ZERO
	await wait(1.0)
	expect(t._panel.visible and "Поешь" in t.goal().text and t.goal().how, "цель на виду: %s" % t.goal().text)
	# все места сухие и не на обрыве
	var wrong := PackedStringArray()
	for c: Dictionary in Tale.CHAPTERS:
		if c.what == Tale.STONE:
			var p := t.spot(c.site)
			print(">> камень %s: %.0f м от гнезда, над водой %.1f" % [c.site, p.distance_to(main.mine.home), p.y - Land.water()])
			if p.y < Land.water() + 0.1 or not main.first.scent.clear(p.x, p.z): wrong.append(c.site)
	for i in Tale.RUNS.size():
		var from := Time.get_ticks_usec()
		t._spots.erase("круг%d" % i)
		var ring := t._ring(i)
		print(">> искал круг %.1f мс" % ((Time.get_ticks_usec() - from) / 1000.0))
		for k in ring.size():
			var q := ring[k]
			if q.y - 0.9 < Land.water() - 0.3: wrong.append("%s/%d в воде" % [Tale.RUNS[i][0], k])
			if k and q.distance_to(ring[k - 1]) > 30.0: wrong.append("%s/%d далеко" % [Tale.RUNS[i][0], k])
		var bent := 0
		for k in range(1, ring.size()): bent += int(not main.first.scent._straight(Vector2(ring[k - 1].x, ring[k - 1].z), Vector2(ring[k].x, ring[k].z)))
		print(">> забег %s: в обход %d из 8, начало %s" % [Tale.RUNS[i][0], bent, ring[0]])
	for i in Tale.AMBER:
		var q := t._amber_at(i)
		if q.y < Land.water() - 0.5: wrong.append("янтарь %d в воде" % i)
	expect(wrong.is_empty(), "камни, огоньки и янтарь на суше: %s" % ", ".join(wrong))
	# еда
	var before: float = w._wish().x
	for i in 3:
		t._happened({deed = "ate", who = main.net.slot, dish = Life.BERRY})
		await wait(0.8)
	expect(await until(func() -> bool: return t.chapter == 1, 3.0), "поел трижды, первая глава пройдена")
	# камень
	put(t.spot("кости") + Vector3(0, 0, 6))
	expect(await until(func() -> bool: return 1 in t._stones, 4.0), "камень стоит на месте")
	expect(t.chapter == 1, "за шесть метров ещё рано")
	await wait(9.5)
	face(t.spot("кости"))
	w.puppet = Vector4(0, 1, 0, 0)
	expect(await until(func() -> bool: return t.chapter == 2, 9.0), "дошёл до камня ногами")
	w.puppet = Vector4.ZERO
	expect(t.stage == 1 and t.pace() > 1.0, "стал подростком, бежит в %.2f раза быстрее" % t.pace())
	# друг
	main.diary.note(0, "friend")
	t._rest = 0.0
	expect(await until(func() -> bool: return t.chapter == 3, 3.0), "друг засчитан")
	t.chapter = 4
	t._rest = 0.0
	# забег ногами
	put(t.start_of(0))
	expect(await until(func() -> bool: return t.run == 0, 3.0), "забег начался")
	var sec := 0.0
	var last := 0
	while t.run >= 0 and sec < 70.0:
		if t.got != last:
			last = t.got
			print(">> огонёк %d %s, я %s, осталось %.1f с" % [t.got, t._path[t.got], w.position, t.left])
		face(t._path[t.got])
		w.puppet = Vector4(0, 1, 1, 0)
		await get_tree().process_frame
		sec += get_process_delta_time()
	w.puppet = Vector4.ZERO
	if t.best.is_empty(): print(">> застрял у %s, рядом огонёк %s" % [w.position, t._path[mini(t.got, 8)]])
	expect(0 in t.best, "забег пробежал за %.0f с, собрал %d" % [t.spent, t.got])
	t._rest = 0.0
	expect(await until(func() -> bool: return t.chapter == 5, 3.0), "глава про забег пройдена")
	# шагом забег не пройти: огоньки улетают
	t._rest = 0.0
	put(t.start_of(1))
	await until(func() -> bool: return t.run == 1, 4.0)
	print(">> забег %d, отдых %.1f, начала %s, до начала %.1f" % [t.run, t._rest, t._starts.keys(), t.start_of(1).distance_to(w.position)])
	put(t.start_of(1) + Vector3(0, 0, 12))
	expect(t.run == 1 and await until(func() -> bool: return t.run < 0, 14.0) and 1 not in t.best, "стоял, и огоньки улетели")
	# янтарь
	put(t._amber_at(3))
	expect(await until(func() -> bool: return 3 in t.amber, 4.0), "янтарь подобран")
	# домой, к яйцу
	t.chapter = 8
	t.stage = t._grown()
	put(main.mine.home + Vector3(0, 0, 14))
	t._rest = 0.0
	expect(await until(func() -> bool: return t._egg != null, 3.0), "в гнезде лежит яйцо")
	put(main.mine.home + Vector3(0, 0, 2))
	expect(await until(func() -> bool: return t.over() and t.heir != null, 4.0), "малыш вылупился")
	expect(t.stage == 4, "прародитель")
	if t.heir == null: return
	expect(await until(func() -> bool: return t.heir.visible, 8.0), "малыш виден")
	face(w.position + Vector3(3, 0, 3))
	var worst := 0.0
	w.puppet = Vector4(0, 1, 0, 0)
	for i in 50:
		await wait(0.1)
		worst = maxf(worst, t.heir.position.distance_to(w.position))
	w.puppet = Vector4.ZERO
	expect(worst < 14.0, "малыш не отстаёт: самое большее %.1f м, ростом %.2f" % [worst, t.heir.scale.x])
	expect("забег" in t.goal().text, "дальше вольные дела: %s" % t.goal().text)
	# память
	t.write()
	var had := [t.chapter, t.stage, t.amber.size(), t.best.size()]
	t.read()
	expect(had == [t.chapter, t.stage, t.amber.size(), t.best.size()] and t.age >= 0.0, "после перезапуска всё на месте: %s" % str(had))
	var f := FileAccess.open(t.file, FileAccess.WRITE)
	f.store_string("[rod]\nglava=\"ой\"\nmalysh=[1]\n")
	f.close()
	t.read()
	expect(t.chapter == 0 and t.age < 0.0, "испорченный файл не мешает")
	main.go(false)
	await wait(0.4)
	expect(not t._panel.visible, "за лепкой цели нет")


func _shoot() -> void:
	DirAccess.make_dir_recursive_absolute(args.tale)
	main.weather.hour = float(args.get("hour", "10"))
	main.go(true)
	w.puppet = Vector4.ZERO
	for what: String in (args.get("what", "0,1,3,run,amber,heir") as String).split(","):
		t._rest = 99.0
		if what.is_valid_int():
			t.chapter = int(what)
			t.stage = t._grown()
			var c: Dictionary = Tale.CHAPTERS[t.chapter]
			if c.what == Tale.STONE: await _see(t.spot(c.site), 9.0)
		elif what == "run":
			t.chapter = 4
			await _see(t.start_of(1), 7.0)
			t._rest = 0.0
			put(t.start_of(1))
			await wait(0.6)
			face(t._path[mini(t.got, 8)])
			main.camera.yaw = w.yaw + PI
			w.puppet = Vector4(0, 1, 0, 0)
			await wait(0.5)
			w.puppet = Vector4.ZERO
		elif what == "amber": await _see(t._amber_at(3), 4.0)
		elif what == "heir":
			t.chapter = 9
			t.stage = 4
			t.age = 60.0
			put(main.mine.home)
			await wait(4.0)
		await wait(1.5)
		get_viewport().get_texture().get_image().save_jpg("%s/%s.jpg" % [args.tale, what], 0.9)
		print("кадр ", what)


func _see(at: Vector3, far: float) -> void:
	put(at + Vector3(far, 0, 0.5))
	face(at)
	w.yaw = atan2(at.x - w.position.x, at.z - w.position.z)
	main.camera.yaw = w.yaw + PI
	await wait(2.5)
