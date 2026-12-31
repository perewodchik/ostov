extends "res://dev/fauna.gd"
# Первые минуты на берегу: подсказки идут по делам игрока, запах ведёт туда, куда можно дойти.
#   tools/robot.sh first=check                                       без картинки, все четыре шага по настоящим правилам
#   tools/robot.sh first=host   и рядом   first=127.0.0.1            в гостях то же, у каждого своё
#   tools/robot.sh first=папка what=move,run,eat,eat2,friend,diary [hour=10] [who=p0] [kind=7]    кадры; eat2 тот же запах издали и сбоку
var f: FirstSteps


func _ready() -> void:
	bot = get_parent()
	w = main.walk
	life = main.life
	f = main.first
	main.mine.body.preset(int(args.get("who", "p0").substr(1)))
	life.set_process(false)
	await bot.settle(main.mine)
	life.set_process(true)
	Engine.max_fps = 60
	if args.first == "check": await _check()
	elif args.first == "host" or "127." in args.first: await _pair()
	else: await _shoot()
	print("ИТОГ: ", "всё верно" if bad == 0 else "ошибок %d" % bad)
	for file: String in [f.file, main.diary.file]:
		for tail: String in ["", ".bad", ".new"]:
			if FileAccess.file_exists(file + tail): DirAccess.remove_absolute(file + tail)
	get_tree().quit(bad)


func says(word: String) -> bool:
	return f._text.any(func(p: Array) -> bool: return word in p[1])


## Идёт по запаху, пока `ok` не скажет хватит. Только ногами.
func trail(ok: Callable, sec: float, pace := 1.0) -> bool:
	var t := 0.0
	while t < sec and not ok.call():
		if f.scent.way:
			var to := f.scent.along(maxf(f.scent._reach - 2.5, 0.0))
			face(to)
			var at := f.scent.way[0]
			w.puppet = Vector4(0, pace if Vector2(at.x - w.position.x, at.z - w.position.z).length() > 0.9 else 0.0, 0, 0)
		else: w.puppet = Vector4.ZERO
		await get_tree().process_frame
		t += get_process_delta_time()
	w.puppet = Vector4.ZERO
	return ok.call()


## Слова на экране не лезут друг на друга и не выходят за край.
func apart(where: String) -> void:
	for size: Vector2i in [Vector2i(1280, 720), Vector2i(1920, 1080)]:
		get_tree().root.size = size
		main.hud.tell("Новый зверь: Лопух")
		await wait(0.7)
		var rects := {}
		for c: Control in [main.hud._said, main.hud._keys, life._panel._keys]:
			var seen: float = c.modulate.a * (main.hud._keys_shade.modulate.a if c == main.hud._keys else 1.0)
			if seen > 0.05: rects[c] = c.get_global_rect()
		rects[self] = Rect2(30, life._panel.size.y - 110, 72 + LifeHud.WIDE - 30, 70) # полоски слева внизу
		var all: Array = rects.values()
		var ok := true
		for i in all.size():
			ok = ok and life._panel.get_global_rect().encloses(all[i])
			for j in i: ok = ok and not all[i].intersects(all[j])
		expect(ok, "%s, %s: слова врозь, их %d" % [where, size, all.size() - 1])
		if not ok: print(">> ", all)


func _check() -> void:
	expect(not f.done() and f.did == [false, false, false, false], "начало: ничего не пройдено")
	expect(main.get("birth") == null or not main.birth.get("busy"), "зверь уже слушается")
	main.go(true)
	w.puppet = Vector4.ZERO
	await wait(0.6)
	expect(says("идти") and f._text.size() == 2, "сперва только ходьба и мышь: %s" % str(f._text))
	expect(f.scent.power == 0.0, "запаха ещё нет")
	await apart("ходьба")
	# не слушает: строка гаснет, а простоял, и вернулась
	await wait(12.0)
	expect(f._text.is_empty(), "через двенадцать секунд строка погасла")
	expect(await until(func() -> bool: return says("идти"), 22.0), "постоял, и она вернулась")
	face(w.position + Vector3(-1, 0, 4))
	w.puppet = Vector4(0, 1, 0, 0)
	expect(await until(func() -> bool: return f.did[0], 8.0), "прошёл %.1f м, шаг пройден" % f._way)
	w.puppet = Vector4.ZERO
	expect(await until(func() -> bool: return says("прыжок"), 3.0), "потом рывок и прыжок: %s" % str(f._text))
	w.puppet = Vector4(0, 1, 1, 0)
	await wait(1.2)
	w.puppet = Vector4(0, 0, 0, 1)
	await wait(0.3)
	w.puppet = Vector4.ZERO
	expect(await until(func() -> bool: return says("Пахнет"), 6.0), "пахнет едой: %s" % str(f._text))
	expect(f.scent.way.size() == Scent.POINTS and f.scent.wish > 0.0, "запах виден, до еды %.0f м" % (f.scent._pitch * 63))
	_dry(f.scent.way)
	await apart("еда")
	# страница закрывает всё, а после неё подсказка возвращается
	main.hud.turn_page("gear")
	await wait(0.8)
	expect(f._text.is_empty() and f.scent.wish == 0.0, "при открытой странице молчит")
	main.hud.shut()
	expect(await until(func() -> bool: return says("Пахнет"), 4.0), "закрыл, и снова ведёт")
	# по запаху ногами до самой еды
	expect(await trail(func() -> bool: return not life.tasty.is_empty() and life.can_eat(life.tasty.dish), 60.0), "дошёл по запаху до еды: %s" % str(life.hints()))
	await wait(1.0)
	expect(f._text.is_empty(), "у еды говорит только «E съесть»")
	await apart("у еды")
	await key(KEY_E)
	expect(await until(func() -> bool: return f.did[1], 3.0), "поел, шаг пройден")
	# перезапуск посреди пути
	var twin := FirstSteps.new()
	twin.file = f.file
	twin.read()
	expect(twin.did == f.did and not twin.done(), "после перезапуска помнит: %s" % str(twin.did))
	await key(KEY_F)
	await until(func() -> bool: return life.holds() >= 0, 2.0)
	expect(await until(func() -> bool: return says("Рядом"), 8.0), "теперь знакомство: %s" % str(f._text))
	var b: Beast = life.beasts.get(f._beast)
	expect(b != null and kind_of(b) in FirstSteps.CALM and not cub(b), "ведёт к мирному: %s" % (life.kinds[kind_of(b)].name if b else "никого"))
	_dry(f.scent.way)
	await apart("знакомство")
	# дойти по запаху шагом, а там угостить или повторить знак
	var near_ := func() -> bool: return life.beasts.get(f._beast) != null and life.beasts[f._beast].position.distance_to(w.position) < 6.0
	expect(await trail(near_, 60.0, 0.45), "дошёл по запаху до зверя")
	var t := 0.0
	while t < 90.0 and not f.did[2]:
		var o: Beast = life.beasts.get(f._beast)
		if o: face(o.position)
		w.puppet = Vector4(0, 0.3 if o and o.position.distance_to(w.position) > 2.6 else 0.0, 0, 0)
		if life.can_give(): await key(KEY_E)
		if life.asks: await key([KEY_1, KEY_2, KEY_3][life.asks.values()[0].sign])
		await get_tree().process_frame
		t += get_process_delta_time()
	w.puppet = Vector4.ZERO
	expect(f.did[2], "поверил, шаг пройден за %.0f с" % t)
	expect(await until(func() -> bool: return says("дневник") and f._text.size() == 1, 12.0), "остался дневник: %s" % str(f._text))
	expect(f.scent.wish == 0.0, "запаха больше нет")
	await apart("дневник")
	await key(KEY_J)
	expect(await until(func() -> bool: return f.done(), 2.0), "открыл, и подсказки кончились")
	main.hud.shut()
	twin.read()
	expect(twin.done(), "и после перезапуска молчат")
	main.go(false)
	await wait(0.3)
	main.go(true)
	w.puppet = Vector4.ZERO
	await wait(0.4)
	expect(main.hud._keys.pairs.size() == 2 and f._text.is_empty(), "на следующем выходе только H и Tab")
	# сначала, а потом H дважды
	f.reset()
	twin.read()
	expect(not f.done() and not twin.done() and twin.did == [false, false, false, false], "reset: всё сначала")
	expect(await until(func() -> bool: return says("идти"), 8.0), "и снова ходьба")
	await key(KEY_H)
	await wait(0.5)
	expect(main.hud._keys.pairs.size() > 5 and f._text.is_empty() and not f.done(), "H: все клавиши")
	await key(KEY_H)
	await wait(0.5)
	expect(f.done() and main.hud._keys_left <= 0.0, "ещё раз H: больше не подсказывает")
	# испорченный файл
	twin.file = f.file.replace("proverka", "proverka-plohoi")
	for junk: String in ["[nachalo\nshag=tru", "\u0001 =[[", "[nachalo]\nshag=5\neda=[1]\nhvatit=\"da\"\n"]:
		var h := FileAccess.open(twin.file, FileAccess.WRITE)
		h.store_string(junk)
		h.close()
		twin.read()
		expect(not twin.done() and twin.did == [false, false, false, false], "испорченный файл: сначала")
	for tail: String in ["", ".bad", ".new"]:
		if FileAccess.file_exists(twin.file + tail): DirAccess.remove_absolute(twin.file + tail)
	twin.free()
	await _meat()
	await _ways()


## Дорога сухая и ни во что не упирается.
func _dry(way: PackedVector3Array) -> void:
	var wet := 0
	var stuck := 0
	for p in way:
		if _flat(p, way[0]) < 1.5 or _flat(p, way[-1]) < 1.5: continue
		wet += int(Land.water() - Land.height(p.x, p.z) > Scent.DEEP + 0.15)
		stuck += int(not f.scent.clear(p.x, p.z))
	expect(wet == 0 and stuck <= 3, "дорога сухая, впритирку к твёрдому точек %d из %d" % [stuck, way.size()])


func _flat(a: Vector3, b: Vector3) -> float:
	return Vector2(a.x - b.x, a.z - b.z).length()


## Зубастому ягоды не предлагаем, если они ему не по зубам.
func _meat() -> void:
	for p in 12:
		main.mine.body.preset(p)
		await bot.settle(main.mine)
		await wait(0.1)
		var can := range(4).filter(func(d: int) -> bool: return life.can_eat(d))
		f.reset()
		f.did[0] = true
		w.start(main.mine.home, 0.0)
		await wait(4.0)
		var got: Dictionary = life.foods.get(f._food, {})
		var wild: bool = main.mine.body.mouth() == 4 and life._sharp(main.mine) > 0.4
		if wild and got: expect(got.dish in [Life.SHELL, Life.MEAT] or not life.foods.values().any(func(o: Dictionary) -> bool: return o.dish in [Life.SHELL, Life.MEAT] and o.left > 0 and _flat(o.at, main.mine.home) < 40.0), "зубастому не ягоды")
		expect(got.is_empty() and f._step != FirstSteps.EAT or got.dish in can, "зверь %d, рот %d, острота %.1f, ест %s: ведёт к «%s»" % [p, main.mine.body.mouth(), life._sharp(main.mine), str(can), Life.DISHES[got.dish] if got else "никуда, шаг %d" % f._step])


## От гнезда ко всей еде вокруг: сколько дорог нашлось и сколько это стоит.
func _ways() -> void:
	var found := 0
	var worst := 0.0
	var all := 0
	for slot in 4:
		var home := Shore.place(slot)
		for o: Dictionary in life.foods.values():
			if o.at.distance_to(home) > 45.0: continue
			all += 1
			var us := Time.get_ticks_usec()
			var way := f.scent.find(o.at, home)
			worst = maxf(worst, (Time.get_ticks_usec() - us) / 1000.0)
			if way:
				found += 1
				for i in way.size():
					if i > 3 and i < way.size() - 4 and Land.water() - Land.height(way[i].x, way[i].z) > Scent.DEEP + 0.4: bad += 1
	expect(found > 0, "дорог от гнёзд к еде: %d из %d, самая дорогая %.1f мс" % [found, all, worst])


func _pair() -> void:
	var net: Net = main.net
	var hosts: bool = args.first == "host"
	if hosts: net.host()
	else: net.join(args.first)
	while net.players() < 2 or main.views.size() < 2: await get_tree().process_frame
	await until(func() -> bool: return main.views.values().all(func(v: CreatureView) -> bool: return v.body.settled()), 60.0)
	main.go(true)
	w.puppet = Vector4.ZERO
	if hosts:
		await until(func() -> bool: return net.players() < 2, 120.0)
		expect(f.did == [false, false, false, false], "хозяин: чужие дела ему не засчитаны")
		return
	expect(await until(func() -> bool: return says("идти"), 8.0), "гость: сперва ходьба")
	face(w.position + Vector3(-1, 0, 4))
	w.puppet = Vector4(0, 1, 0, 0)
	await until(func() -> bool: return f.did[0], 8.0)
	w.puppet = Vector4.ZERO
	expect(await until(func() -> bool: return says("Пахнет"), 14.0), "гость: пахнет едой: %s" % str(f._text))
	expect(await trail(func() -> bool: return not life.tasty.is_empty() and life.can_eat(life.tasty.dish), 60.0), "гость: дошёл по запаху")
	await wait(0.6)
	await key(KEY_E)
	expect(await until(func() -> bool: return f.did[1], 4.0), "гость: поел, шаг пройден")
	expect(await until(func() -> bool: return says("Рядом"), 8.0), "гость: зовёт знакомиться: %s" % str(f._text))
	net.leave("")
	await wait(1.0)


# --- кадры

func _shoot() -> void:
	DirAccess.make_dir_recursive_absolute(args.first)
	RenderingServer.render_loop_enabled = false
	main.go(true)
	w.puppet = Vector4.ZERO
	var tag: String = args.get("tag", "")
	# what=eat@18.8 снимет в этот час, иначе в `hour`
	for one: String in args.get("what", "move,run,eat,eat2,friend,diary").split(","):
		var what := one.get_slice("@", 0)
		main.weather.set_now(float(one.get_slice("@", 1) if "@" in one else args.get("hour", "10")), 0)
		f.reset()
		w.start(main.mine.home, 0.0)
		main.camera.start_chase(main.mine.body.frame(), 0.0, -main.mine.box().position.z)
		for i in {move = 0, run = 1, eat = 1, eat2 = 1, friend = 2, diary = 3}[what]: f.did[i] = true
		if what == "run": f._more = 8.0
		await until(func() -> bool: return f._text.size() > 0, 12.0)
		if what == "friend" and "kind" in args:
			var b := nearest(func(o: Beast) -> bool: return kind_of(o) == int(args.kind) and f._friendly(o))
			if b: f._beast = life.id_of(b)
			f.scent.drop()
			await wait(1.5)
		if what in ["eat", "eat2", "friend"]:
			var far := float(args.get("far", "10"))
			var way := f.scent.way.duplicate()
			if way:
				print(">> %d с, дорога %.1f м до %s" % [Time.get_ticks_msec() / 1000, f.scent._pitch * 63, way[0]])
				# по дороге, пока не останется `far` метров
				var at := f.scent.along(minf(far, f.scent._reach))
				var ahead := f.scent.along(minf(far, f.scent._reach) - 2.0)
				var turn := atan2(ahead.x - at.x, ahead.z - at.z)
				w.start(Vector3(at.x, Land.height(at.x, at.z), at.z), turn)
				main.shore.arrive(at)
				main.camera.start_chase(main.mine.body.frame(), turn, -main.mine.box().position.z)
				main.camera.yaw = turn + PI + (0.35 if what != "eat2" else 1.1)
				main.camera._idle = -99.0
				main.camera.snap()
		await wait(2.2)
		await until(func() -> bool: return f._text.size() > 0 or what in ["friend", "eat"], 4.0)
		RenderingServer.render_loop_enabled = true
		for z in 3: await RenderingServer.frame_post_draw
		get_viewport().get_texture().get_image().save_jpg("%s/%s%s.jpg" % [args.first, one.replace("@", "_"), tag], 0.93)
		RenderingServer.render_loop_enabled = false
		print("кадр ", one, " ", Time.get_ticks_msec() / 1000, " с ", f._text, " запах ", f.scent.power)
