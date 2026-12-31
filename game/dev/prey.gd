extends Node
# Добыча, скалы, тёплый воздух и небо по сети.
#   tools/robot.sh prey=check               сесть на скалу, парить в потоке, поймать рыбу и съесть
#   prey=host и рядом prey=127.0.0.1        хозяин меняет погоду, хватает гостя и несёт, гость вырывается
#   prey=папка                              кадры: лапы над водой, рыба в лапах, столб тёплого воздуха, скала

var main: Node3D
var args := {}
var bot: Node
var w: Walk
var p: Prey
var bad := 0


func expect(ok: bool, what: String) -> void:
	print("верно   " if ok else "НЕВЕРНО ", what)
	bad += int(not ok)


func _ready() -> void:
	bot = get_parent()
	w = main.walk
	p = main.prey
	main.mine.body.preset(int(args.get("who", "p9").substr(1)))
	await bot.settle(main.mine)
	if args.prey == "check":
		main.go(true)
		await get_tree().process_frame
		await _rocks()
		await _warm()
		await _fish()
	elif args.prey == "host" or "." in args.prey and not "/" in args.prey:
		await _pair()
	else:
		await _film()
	print("ИТОГ: ", "всё верно" if bad == 0 else "ошибок %d" % bad)
	if args.prey == "host": await get_tree().create_timer(2.0).timeout
	get_tree().quit(bad)


func hold(sec: float, way: float, keys: Vector4) -> void:
	var left := sec
	while left > 0.0:
		main.camera.yaw = way + PI
		main.camera._idle = -99.0
		w.puppet = keys
		await get_tree().process_frame
		left -= get_process_delta_time()


## Сразу в воздухе в этом месте.
func aloft(at: Vector3, way: float) -> void:
	w.start(at, way)
	w.hull.at = at
	w.fly = true
	w.air = true
	w.speed = 6.0
	main.mine.body.set_flying(true)
	await get_tree().process_frame


## Летит к месту `to`, пока не окажется над ним.
func fly_to(to: Vector3, keys: Vector4, near: float, long := 12.0) -> bool:
	while long > 0.0:
		var d := Vector2(to.x - w.position.x, to.z - w.position.z)
		if d.length() < near: return true
		if not w.fly: return false
		await hold(0.05, atan2(d.x, d.y), keys)
		long -= 0.05
	return false


## Высокие камни, вокруг которых вода.
func lake_rocks() -> Array[Dictionary]:
	var out: Array[Dictionary] = []
	for b: Dictionary in main.shore.boulders:
		var at: Vector3 = b.body.position
		var top: float = b.high + Land.height(at.x, at.z)
		if Land.height(at.x, at.z) < Land.water() - 0.4 and top > Land.water() + 0.3 and Vector2(at.x + 1, at.z + 4).length() < 55.0:
			out.append({at = at, top = _top(at)})
	return out


func _top(at: Vector3) -> float:
	var q := PhysicsRayQueryParameters3D.create(at + Vector3.UP * 30.0, at + Vector3.DOWN * 5.0, 1)
	var hit := w.get_world_3d().direct_space_state.intersect_ray(q)
	return hit.position.y if hit else -9.0


func _rocks() -> void:
	var all: Array[Dictionary] = []
	for b: Dictionary in main.shore.boulders:
		var at: Vector3 = b.body.position
		if b.high > 1.2 and Vector2(at.x + 1, at.z + 4).length() < 55.0: all.append({at = at, top = _top(at), high = b.high})
	print(">> высоких скал ", all.size(), ", из воды торчит ", lake_rocks().size())
	all.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.high > b.high)
	var good := 0
	var picks := all.slice(0, 3) + lake_rocks().slice(0, 3)
	for r: Dictionary in picks:
		await aloft(Vector3(r.at.x, r.top + 3.0, r.at.z - 4.0), 0.0)
		await fly_to(r.at, Vector4(0, 0.5, 0, 0), 0.7, 4.0)
		var t := 0.0
		while w.fly and t < 6.0:
			var d := Vector2(r.at.x - w.position.x, r.at.z - w.position.z)
			await hold(0.05, atan2(d.x, d.y), Vector4(0, 0.25 if d.length() > 0.5 else 0.0, 0, 0))
			t += 0.05
		var up := w.position.y - maxf(Land.height(w.position.x, w.position.z), Land.water())
		await hold(0.8, w.yaw, Vector4.ZERO)
		var stays := not w.fly and not w.air and w.position.y - maxf(Land.height(w.position.x, w.position.z), Land.water()) > 0.2
		print(">> скала %.1f м над всем вокруг: сел на высоте %.2f, стоит: %s" % [r.top - maxf(Land.water(), Land.height(r.at.x, r.at.z)), up, stays])
		good += int(stays)
	expect(good >= picks.size() - 1, "сел на скалу и стоит: %d из %d" % [good, picks.size()])


func _warm() -> void:
	var s: Vector3 = main.updraft.spots[0]
	print(">> потоки: ", main.updraft.spots)
	main.weather.set_now(13.0, 0)
	await aloft(s + Vector3(0, 5, 0), 0.0)
	var was := w.position.y
	for i in 60: await hold(0.1, w.yaw + (0.9 if Vector2(w.position.x - s.x, w.position.z - s.z).length() < 1.5 else 1.5 * signf(angle_difference(w.yaw, atan2(s.x - w.position.x, s.z - w.position.z)))), Vector4(0, 0.4, 0, 0))
	expect(w.fly and w.position.y - was > 5.0, "в потоке без махов поднялся на %.1f м" % (w.position.y - was))
	main.weather.set_now(0.0, 0)
	expect(main.updraft.lift(s + Vector3(0, 5, 0)) < 0.05, "ночью потока нет")
	main.weather.set_now(13.0, 2)
	expect(main.updraft.lift(s + Vector3(0, 5, 0)) < 0.6, "в дождь потока почти нет: %.2f" % main.updraft.lift(s + Vector3(0, 5, 0)))
	main.weather.set_now(13.0, 0)


func _fish() -> void:
	print(">> рыб ", p._fish.size())
	expect(p._fish.size() >= 10, "в лагуне есть рыба")
	var got := 0
	for n in 3:
		p.release()
		var f: Dictionary = p._fish[n]
		f.leap = 99.0
		await aloft(Vector3(f.at.x, Land.water() + 3.0, f.at.y - 9.0), 0.0)
		p.press(true)
		var t := 0.0
		while p.what == 0 and t < 14.0 and w.fly:
			await fly_to(f.node.position, Vector4(0, 0.7, 0, 0), 0.05, 0.05)
			t += 0.05
		p.press(false)
		got += int(p.what == 1)
		if p.what == 0: print(">> мимо: %.1f с, летит %s, до рыбы %.2f, лапы над водой %.2f, глубина %.2f" % [t, w.fly, p.claws(main.mine).distance_to(f.node.position), p.claws(main.mine).y - Land.water(), Land.water() - Land.height(w.position.x, w.position.z)])
		if p.what == 1:
			print(">> поймал за %.1f с" % t)
			if n == 0: p.press(true)
			if n == 0: expect(p.what == 0 and p._mine == null, "повторное нажатие отпускает")
	expect(got >= 2, "поймал рыбу лапами: %d из 3" % got)
	if p.what == 1:
		var before := p.eaten
		await aloft(Vector3(0, Land.height(0, 0) + 1.5, 0), 0.0)
		await hold(4.0, 0.0, Vector4(0, 0.3, 0, 0))
		expect(not w.fly and p.eaten == before + 1 and p.what == 0, "сел и съел")


func _pair() -> void:
	Engine.max_fps = 60
	var hosts: bool = args.prey == "host"
	var net: Net = main.net
	if hosts: net.host()
	else: net.join(args.prey)
	if not hosts: main.mine.body.preset(int(args.get("foe", "p0").substr(1)))
	while main.views.size() < 2: await get_tree().process_frame
	for v: CreatureView in main.views.values(): await bot.settle(v)
	if hosts:
		await get_tree().create_timer(1.0).timeout
		# теми же клавишами, что и игрок
		main.weather.turn(true)
		main.weather.turn(true)
		for i in 3: main.weather.turn(false)
	await get_tree().create_timer(5.0).timeout
	var h: float = main.weather._goal
	expect(absf(h - Weather.HOURS[2]) < 0.1 and main.weather.kind == 2, "%s: время %.2f и погода %d одни на всех" % ["хозяин" if hosts else "гость", h, main.weather.kind])
	main.go(true)
	w.puppet = Vector4.ZERO
	var home := Vector3(0, Land.height(0, 0), 0)
	while main.far.is_empty() or main.far.values()[0].home: await get_tree().process_frame
	if not hosts:
		w.start(home, 0.0)
		var t := 0.0
		while not w.carrier.is_valid() and t < 25.0:
			await get_tree().process_frame
			t += get_process_delta_time()
		expect(w.carrier.is_valid(), "гость: меня схватили")
		var low := w.position.y
		await hold(2.0, 0.0, Vector4.ZERO)
		expect(w.position.y > low + 1.0, "гость: унесли вверх на %.1f м" % (w.position.y - low))
		for i in 6:
			await hold(0.12, 0.0, Vector4(0, 0, 0, 1))
			await hold(0.12, 0.0, Vector4.ZERO)
		expect(not w.carrier.is_valid(), "гость: вырвался")
		await hold(4.0, 0.0, Vector4.ZERO)
		expect(not w.air and w.position.y > Land.height(w.position.x, w.position.z) - 0.1, "гость: упал и стоит")
	else:
		await get_tree().create_timer(1.0).timeout
		var foe: FarWalk = main.far[1]
		foe.hull.shape(foe.view.body)
		w.hull.shape(main.mine.body)
		print(">> вес гостя ", foe.hull.kilos, ", мой ", w.hull.kilos)
		for tries in 3:
			if p.what: break
			await aloft(foe.view.position + Vector3(0, 2.4, -7), 0.0)
			p.press(true)
			var t := 0.0
			while p.what == 0 and t < 6.0 and w.fly:
				var to: Vector3 = foe.view.position
				var d := Vector2(to.x - w.position.x, to.z - w.position.z)
				var high: float = w.position.y - to.y - foe.view.body.frame().z
				await hold(0.05, atan2(d.x, d.y), Vector4(0, 0.6, 0, 1 if high < 0.6 else 0))
				t += 0.05
		expect(p.what == Prey.PLAYER + 1, "хозяин: схватил гостя")
		var most := 0.0
		var t := 0.0
		while p.what and t < 9.0:
			await hold(0.05, w.yaw + 0.3, Vector4(0, 0.5, 0, 1))
			t += 0.05
			if t > 0.6 and p.what: most = maxf(most, (foe.view.position + Vector3.UP * foe.view.body.frame().z * 0.95).distance_to(p.claws(main.mine)))
		expect(most < 0.8, "хозяин: гость висит в лапах, зазор до %.2f м" % most)
		expect(p.what == 0 and not foe.pin.is_finite(), "хозяин: гость вырвался через %.1f с" % t)


func _film() -> void:
	DirAccess.make_dir_recursive_absolute(args.prey)
	main.hud.visible = false
	main.go(true)
	var c: Orbit = main.camera
	var shot := func(name: String, yaw: float, pitch: float, far: float, at: Vector3) -> void:
		c.set_process(false)
		var arm := Vector3(sin(yaw) * cos(pitch), sin(pitch), cos(yaw) * cos(pitch)) * far
		c.look_at_from_position(at + arm, at)
		await bot.frames(3)
		await bot.save("%s/%s.png" % [args.prey, name])
		c.set_process(true)
	var s: Vector3 = main.updraft.spots[0]
	await aloft(s + Vector3(0, 5, 0), 0.0)
	await shot.call("столб", 0.9, 0.02, 24.0, s + Vector3(0, 8, 0))
	var f: Dictionary = p._fish[0]
	await shot.call("рыба", 0.4, 0.6, 2.2, f.node.position)
	f.leap = 0.05
	await bot.frames(12)
	await shot.call("прыжок", 0.9, 0.15, 2.4, f.node.position)
	await aloft(Vector3(f.at.x, Land.water() + 3.0, f.at.y - 9.0), 0.0)
	p.press(true)
	var t := 0.0
	var once := false
	while p.what == 0 and t < 14.0 and w.fly:
		await fly_to(f.node.position, Vector4(0, 0.7, 0, 0), 0.05, 0.05)
		t += 0.05
		if not once and w.position.y < Land.water() + 1.0:
			once = true
			await shot.call("тянет", w.yaw + 1.3, 0.12, 4.0, main.mine.position + Vector3(0, 0.5, 0))
	await hold(0.7, w.yaw, Vector4(0, 0.7, 0, 1))
	await shot.call("несёт", w.yaw + 1.2, 0.05, 4.0, main.mine.position + Vector3(0, 0.4, 0))
	for r: Dictionary in lake_rocks().slice(0, 1):
		p.release()
		await aloft(Vector3(r.at.x, r.top + 1.5, r.at.z - 2.0), 0.0)
		await fly_to(r.at, Vector4(0, 0.4, 0, 0), 0.6, 4.0)
		await hold(2.5, w.yaw, Vector4.ZERO)
		await shot.call("скала", w.yaw + 0.8, 0.15, 6.0, main.mine.position + Vector3(0, 0.5, 0))
