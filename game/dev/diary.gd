extends "res://dev/fauna.gd"
# Дневник: что видел, с кем подружился, кого победил и чью кость изучил, то и открыто.
#   tools/robot.sh diary=check                   один, без картинки
#   tools/robot.sh diary=host                    в одном окне, а в другом diary=127.0.0.1
#   tools/robot.sh diary=папка [what=page,shore,shelf,card,gifts]    кадры; gifts снимает картинки деталей для game/thumbs
var d: Diary


func _ready() -> void:
	bot = get_parent()
	w = main.walk
	life = main.life
	d = main.diary
	main.mine.body.preset(0)
	life.set_process(false)
	await bot.settle(main.mine)
	life.set_process(true)
	Engine.max_fps = 60
	if args.diary == "check": await _check()
	elif args.diary == "host" or "127." in args.diary: await _pair()
	else: await _shoot()
	print("ИТОГ: ", "всё верно" if bad == 0 else "ошибок %d" % bad)
	for tail: String in ["", ".bad", ".new"]:
		if FileAccess.file_exists(d.file + tail): DirAccess.remove_absolute(d.file + tail)
	if args.diary == "host": await get_tree().create_timer(3.0).timeout
	get_tree().quit(bad)


## Щёлкает по детали на полке и говорит, взялась ли она.
func pick(look: int) -> bool:
	var tray: Tray = main.hud.tray
	tray.open(0 if Sculptor.design_group(look) else 1)
	tray.open(Sculptor.design_group(look))
	await wait(0.1)
	var e := InputEventMouseButton.new()
	e.button_index = MOUSE_BUTTON_LEFT
	e.pressed = true
	(tray._row.get_node("part%d" % look) as Tile)._gui_input(e)
	var got: bool = main.hud.editor._look == look
	main.hud.editor.let_go()
	return got


## Берёт порцию еды, какая этому виду по вкусу.
func grab(dish: int) -> bool:
	var best := {}
	for f: Dictionary in life.foods.values():
		if f.left > 0 and f.dish == dish and (best.is_empty() or f.at.distance_to(w.position) < best.at.distance_to(w.position)): best = f
	if best.is_empty():
		return false
	stand(best.at, 1.0)
	await wait(0.6)
	await key(KEY_F)
	return await until(func() -> bool: return life.holds() >= 0, 2.0)


## Подходит шагом, как советует игра: к бегущему звери не выходят.
func sneak(b: Beast) -> bool:
	stand(b.position, 6.0)
	await wait(1.0)
	var t := 0.0
	while t < 12.0 and is_instance_valid(b):
		face(b.position)
		var far := Vector2(b.position.x - w.position.x, b.position.z - w.position.z).length()
		if life.can_give() and life.before == b and far < 2.6:
			w.puppet = Vector4.ZERO
			await wait(0.3)
			return is_instance_valid(b) and life.can_give() and life.before == b
		w.puppet = Vector4(0, 0.30, 0, 0)
		await get_tree().process_frame
		t += get_process_delta_time()
	w.puppet = Vector4.ZERO
	return false


## Кормит одного и того же, пока не подружится.
func befriend(kind: int) -> bool:
	var same := -1 # номер того, кого уже угощал
	for i in 16:
		if d.has(kind, "friend"): return true
		if life.holds() < 0 and not await grab(Life.BERRY): continue
		var fit := func(o: Beast) -> bool: return kind_of(o) == kind and not cub(o) and life.act_of(o) not in [Life.DOWN, Life.FLEE, Life.FIGHT, Life.THREAT]
		var b := nearest(func(o: Beast) -> bool: return fit.call(o) and life.id_of(o) == same)
		if b == null: b = nearest(fit)
		if b: same = life.id_of(b)
		if b == null:
			await visit(kind)
			continue
		if await sneak(b):
			life.use()
			await wait(0.8)
	return d.has(kind, "friend")


## Бьёт, пока зверь не ляжет.
func beat(kind: int) -> bool:
	await visit(kind)
	var b := nearest(func(o: Beast) -> bool: return kind_of(o) == kind and not cub(o))
	for i in 60:
		if d.has(kind, "beaten"): return true
		if not is_instance_valid(b) or life.act_of(b) == Life.DOWN: b = nearest(func(o: Beast) -> bool: return kind_of(o) == kind and not cub(o))
		if b == null: break
		stand(b.position, 1.2)
		await wait(0.25)
		life.strike(life.id_of(b), b.position + Vector3.UP * 0.2, Vector3.ZERO, 1.0, false)
		await wait(0.15)
	return d.has(kind, "beaten")


func friends(slot := -1) -> int:
	return life.beasts.values().filter(func(b: Beast) -> bool: return life.trust(b, slot) >= Life.FRIEND and not cub(b)).size()


func _check() -> void:
	expect(Diary.GIFT + Diary.KINDS == Sculptor.designs() and Diary.KINDS == life.kinds.size(), "подарков столько же, сколько видов")
	expect(range(Diary.GIFT).all(func(l: int) -> bool: return not d.locked(l)), "прежние детали открыты все")
	expect(range(Diary.GIFT, Sculptor.designs()).all(func(l: int) -> bool: return d.locked(l) and Look.part_name(l) != ""), "новые закрыты и названы")
	var taken := 0
	for l in range(Diary.GIFT, Sculptor.designs()): taken += int(await pick(l))
	expect(taken == 0, "закрытая деталь в руку не берётся")
	expect(main.hud.tray._tag.text == d.hint(Sculptor.designs() - 1), "вместо имени подсказка: %s" % main.hud.tray._tag.text)
	expect(await pick(15), "обычная берётся")
	var ready_: int = main.hud.herd._list.get_child_count()
	main.go(true)
	w.puppet = Vector4.ZERO
	await visit(0)
	var b := nearest(func(o: Beast) -> bool: return kind_of(o) == 0)
	await chase(b, 4.0, 4.0, func() -> bool: return d.has(0, "seen"))
	expect(d.has(0, "seen") and d.locked(61), "увидел Лопуха, найдено %d, деталь ещё закрыта" % d.found())
	expect(await befriend(0), "подружился с Лопухом")
	expect(not d.locked(61) and await pick(61), "его деталь открылась и берётся")
	expect(d.pals.any(func(p: Vector3i) -> bool: return p.x == 0), "Лопух в списке друзей: %s" % str(d.pals))
	expect(await beat(3), "победил Скока")
	expect(not d.locked(64) and await pick(64) and d.locked(65), "нога прыгуна открыта, пасть Шныря ещё нет")
	# кость
	var bone := {}
	await until(func() -> bool: return life.foods.values().any(func(f: Dictionary) -> bool: return f.dish == Life.BONE and f.kind < 8), 3.0)
	for f: Dictionary in life.foods.values():
		if f.dish == Life.BONE and f.kind < 8: bone = f
	if life.holds() >= 0: await key(KEY_F)
	if expect_bone(bone):
		stand(bone.at, 1.0)
		await wait(0.8)
		print(">> у кости: %s" % str(life.hints()))
		await key(KEY_E)
		await until(func() -> bool: return d.has(bone.kind, "bone"), 3.0)
		expect(d.studied(bone.kind), "изучил кость: %s" % d.name_of(bone.kind))
		expect(main.hud.herd._list.get_child_count() == ready_ + 1 and main.hud.herd._list.has_node("beast%d" % (20 + bone.kind)), "его тело среди готовых")
	# страница на берегу
	await key(KEY_J)
	expect(main.hud.paging() and main.hud._page == "diary", "J открывает дневник")
	await key(KEY_ESCAPE)
	expect(not main.hud.paging() and w.on, "Esc закрывает его и оставляет на берегу")
	# перезапуск
	var twin := Diary.new()
	twin.file = d.file
	twin.read()
	expect(twin.book == d.book and twin.pals == d.pals, "после перезапуска дневник тот же, найдено %d" % twin.found())
	# испорченный файл не роняет игру
	var broken := Diary.new()
	broken.file = d.file.replace("proverka", "proverka-plohoi")
	for junk: String in ["[zver0\nseen=tru", "\u0001\u0002 =[[", "[zver0]\nseen=5\nday=[1]\n[druzya]\nvidy=[9,-1,\"x\",2,2,3,4,5]\n"]:
		var f := FileAccess.open(broken.file, FileAccess.WRITE)
		f.store_string(junk)
		f.close()
		broken.read()
		expect(broken.found() == 0 and broken.book.size() == 8 and broken.pals.size() <= 3, "испорченный файл: чистый дневник, друзья %s" % str(broken.pals))
	for tail: String in ["", ".bad", ".new"]:
		if FileAccess.file_exists(broken.file + tail): DirAccess.remove_absolute(broken.file + tail)
	for o: Diary in [twin, broken]: o.free()
	# новая игра: друзья встречают у гнезда
	life._wild.left(0)
	await wait(1.0)
	expect(friends() == 0, "в новом мире друзей пока нет")
	d.pals.assign([Vector3i(0, 40, 9), Vector3i(5, 1, 200)])
	main.go(false)
	await wait(0.3)
	d._greeted = false
	main.go(true)
	w.puppet = Vector4.ZERO
	expect(await until(func() -> bool: return friends() == 2, 8.0), "старые друзья пришли к гнезду: %d" % friends())
	expect(main.life.beasts.values().any(func(b: Beast) -> bool: return b.get_meta("own") == Vector2i(40, 9) and b.kind == 0 and main.life.is_friend(b)), "и это те самые: %s" % ", ".join(d.pal_names()))
	await wait(3.0)
	d._greeted = false
	await wait(3.0)
	expect(friends() <= 3, "и не больше трёх: %d" % friends())


func expect_bone(f: Dictionary) -> bool:
	expect(not f.is_empty(), "кость нашлась")
	return not f.is_empty()


func _pair() -> void:
	var net: Net = main.net
	var hosts: bool = args.diary == "host"
	var me := "хозяин" if hosts else "гость"
	if not hosts: d.pals.assign([Vector3i(5, 1, 200), Vector3i(0, 40, 9)])
	if hosts: net.host()
	else: net.join(args.diary)
	while net.players() < 2 or main.views.size() < 2: await get_tree().process_frame
	print(">> ", me, ": оба здесь")
	await until(func() -> bool: return main.views.values().all(func(v: CreatureView) -> bool: return v.body.settled()), 60.0)
	main.go(true)
	w.puppet = Vector4.ZERO
	await until(func() -> bool: return main.far.size() > 0 and not main.far.values()[0].home, 10.0)
	if hosts:
		expect(await until(func() -> bool: return friends(1) == 2, 25.0), "хозяин: у гостя два старых друга: %d" % friends(1))
		await until(func() -> bool: return net.players() < 2, 90.0)
		expect(not d.has(3, "beaten") and d.locked(64) and d.pals.is_empty(), "хозяин: чужие победы в его дневник не попали")
		return
	expect(await until(func() -> bool: return friends() == 2, 15.0), "гость: старые друзья пришли и в чужой мир: %d" % friends())
	expect(await beat(3), "гость: победил Скока")
	expect(not d.locked(64), "гость: деталь открылась в его дневнике")
	expect(d.has(3, "seen"), "гость: и страница Скока открыта")
	net.leave("")
	await wait(1.0)


# --- кадры

func _shoot() -> void:
	DirAccess.make_dir_recursive_absolute(args.diary)
	var what: PackedStringArray = args.get("what", "page,shelf,card,shore").split(",")
	if "gifts" in what:
		await _gifts()
		return
	for k in [0, 1, 3, 4, 7]:
		d.book[k].seen = true
	for k in [0, 3]: d.book[k].friend = true
	d.book[3].beaten = true
	d.book[4].beaten = true
	d.book[0].bone = true
	main.hud.herd.fill()
	main.camera.snap()
	if "page" in what:
		main.hud.turn_page("diary")
		await wait(0.5)
		await _over(3)
		await bot.save(args.diary + "/page.png")
		main.hud.shut()
	if "shelf" in what:
		for i in [1, 2, 7]:
			main.hud.tray.open(i)
			await until(func() -> bool: return main.hud.tray.shelf._shown.all(func(it: Shelf.Item) -> bool: return it.ready and it.come >= 1.0), 60.0)
			main.hud.tray.tag(d.hint({1: 62, 2: 61, 7: 63}[i]))
			await wait(0.2)
			await bot.save(args.diary + "/shelf%d.png" % i)
	if "card" in what or "shore" in what:
		main.go(true)
		w.puppet = Vector4.ZERO
		await visit(0)
		main.camera.snap()
		await wait(1.0)
		if "card" in what:
			d.note(7, "beaten")
			await wait(1.0)
			await bot.save(args.diary + "/card.png")
			await wait(5.0)
		main.hud.turn_page("diary")
		await wait(0.4)
		await _over(5)
		await bot.save(args.diary + "/shore.png")


func _over(k: int) -> void:
	main.hud._pages.diary[1]._grid.get_node("kin%d" % k)._turn(true)
	await get_tree().process_frame


## Картинки деталей для карточки «новая деталь»: снимает их прямо с полки.
func _gifts() -> void:
	d.open = true
	var tray: Tray = main.hud.tray
	for look in range(Diary.GIFT, Diary.GIFT + Diary.KINDS):
		var g := Sculptor.design_group(look)
		tray.open(g)
		await until(func() -> bool: return tray.shelf._shown.all(func(it: Shelf.Item) -> bool: return it.ready and it.come >= 1.0), 120.0)
		for i in 4: await get_tree().process_frame
		await RenderingServer.frame_post_draw
		var t: Tile = tray._row.get_node("part%d" % look)
		var img := tray.shelf._port.get_texture().get_image()
		var k := Vector2(img.get_size()) / tray.shelf.size
		var r := Rect2(t.position + tray._row.position - tray.shelf.position, t.size).grow(14)
		img = img.get_region(Rect2i(Rect2(r.position * k, r.size * k)))
		img.convert(Image.FORMAT_RGBA8)
		# снимок уже умножен на прозрачность: возвращаем обычные цвета
		for y in img.get_height():
			for x in img.get_width():
				var c := img.get_pixel(x, y)
				if c.a > 0.0: img.set_pixel(x, y, Color(minf(c.r / c.a, 1.0), minf(c.g / c.a, 1.0), minf(c.b / c.a, 1.0), c.a))
		_lonely(img)
		img = img.get_region(img.get_used_rect())
		img.save_png("%s/gift%d.png" % [args.diary, look - Diary.GIFT])
		print("кадр gift%d %s" % [look - Diary.GIFT, img.get_size()])


## Стирает краешки соседних деталей: остаётся самый большой кусок и всё, что не меньше двадцатой его доли.
func _lonely(img: Image) -> void:
	var seen := {}
	var lumps: Array[Array] = []
	for y in img.get_height():
		for x in img.get_width():
			var at := Vector2i(x, y)
			if at in seen or img.get_pixelv(at).a < 0.02: continue
			var lump: Array[Vector2i] = [at]
			seen[at] = true
			var i := 0
			while i < lump.size():
				for by: Vector2i in [Vector2i.LEFT, Vector2i.RIGHT, Vector2i.UP, Vector2i.DOWN]:
					var next := lump[i] + by
					if next not in seen and Rect2i(Vector2i.ZERO, img.get_size()).has_point(next) and img.get_pixelv(next).a >= 0.02:
						seen[next] = true
						lump.append(next)
				i += 1
			lumps.append(lump)
	var most: int = lumps.reduce(func(a: int, l: Array) -> int: return maxi(a, l.size()), 0)
	for l in lumps:
		if l.size() * 20 < most:
			for at: Vector2i in l: img.set_pixelv(at, Color(0, 0, 0, 0))
