extends Node
# Дикие звери: живут ли, видны ли одинаково у двоих, слушается ли хозяин просьб.
#   tools/robot.sh fauna=check                   один, без картинки: ходят по земле, не прыгают, еда, угощение, удар, обморок
#   tools/robot.sh fauna=host                    в одном окне, а в другом fauna=127.0.0.1; ещё tools/bad_network.py 47900 47810 100 5 и fauna=127.0.0.1:47900
#   tools/robot.sh fauna=папка acts=4,5,14 [who_=0,1,2,3] [t=1.5,3]    виды в ряд, каждый в этой позе: 20+ это жест, 30 удар, 31 укус
#   tools/robot.sh fauna=папка marks=1    что игрок видит над зверями и на краях экрана: знак, доверие, угроза, раны, ноша, обморок
#   tools/robot.sh fauna=папка [secs=6] [kind=0] [skip=4] [hour=10] [away=5] [ui=0] [food=1]    кадры рядом со стаей этого вида
var main: Node3D
var args := {}
var bot: Node
var w: Walk
var life: Life
var bad := 0
var log_ := {} # миг хозяина, мс -> {номер: [x, z, дело]}


func expect(ok: bool, what: String) -> void:
	print("верно   " if ok else "НЕВЕРНО ", what)
	bad += int(not ok)


func wait(sec: float) -> void:
	var t := 0.0
	while t < sec:
		await get_tree().process_frame
		t += get_process_delta_time()


## Ждёт, пока `ok` не станет правдой.
func until(ok: Callable, sec: float) -> bool:
	var t := 0.0
	while t < sec:
		if ok.call(): return true
		await get_tree().process_frame
		t += get_process_delta_time()
	return ok.call()


func _ready() -> void:
	bot = get_parent()
	w = main.walk
	life = main.life
	main.mine.body.preset(int(args.get("who", "p0").substr(1)))
	life.set_process(false) # сперва достроится мой зверь, потом всё стадо
	await bot.settle(main.mine)
	life.set_process(true)
	if "feet" in args:
		await _feet()
	elif "meet" in args: # tools/robot.sh fauna=check meet
		Engine.max_fps = 60
		main.go(true)
		w.puppet = Vector4.ZERO
		await until(func() -> bool: return life.beasts.size() > 12, 4.0)
		await visit(0)
		if "ride" not in args:
			await corpse()
			await lost_cub()
		await ride()
	elif args.fauna == "check":
		Engine.max_fps = 60
		await _check()
	elif args.fauna == "host" or "127." in args.fauna or "192." in args.fauna:
		Engine.max_fps = 60
		await _pair()
	elif "reel" in args:
		await _reel()
	elif "look" in args:
		await _look()
	elif "marks" in args:
		await _marks()
	elif "acts" in args:
		await _acts()
	elif "scenes" in args:
		await _scenes()
	else:
		await _film()
	print("ИТОГ: ", "всё верно" if bad == 0 else "ошибок %d" % bad)
	if args.fauna == "host": await get_tree().create_timer(3.0).timeout
	get_tree().quit(bad)


func key(k: Key) -> void:
	for on: bool in [true, false]:
		var e := InputEventKey.new()
		e.physical_keycode = k
		e.pressed = on
		Input.parse_input_event(e)
		await get_tree().process_frame


## Встать в `far` метрах от места, лицом к нему.
func stand(at: Vector3, far: float) -> void:
	var out := Vector3(w.position.x - at.x, 0, w.position.z - at.z).normalized()
	if out == Vector3.ZERO: out = Vector3.BACK
	var p := at + out * far
	p.y = Land.height(p.x, p.z)
	w.start(p, atan2(-out.x, -out.z))
	face(at)


func face(at: Vector3) -> void:
	main.camera.yaw = atan2(at.x - w.position.x, at.z - w.position.z) + PI
	main.camera._idle = -99.0


func kind_of(b: Beast) -> int:
	return b.get_meta("kin").x


func cub(b: Beast) -> bool:
	return b.get_meta("kin").y > 0


func nearest(ok := func(_b: Beast) -> bool: return true) -> Beast:
	for b in life.near(99, 999.0):
		if ok.call(b): return b
	return null


## Переносится туда, где гнездо этого вида, и ждёт, пока зверей станет видно.
func visit(kind: int) -> void:
	for n: Dictionary in Fauna.nests():
		if n.kind != kind: continue
		stand(n.at, 6.0)
		await until(func() -> bool: return nearest(func(b: Beast) -> bool: return kind_of(b) == kind and not cub(b) and b.is_ready()) != null, 45.0)
		return


## Подходит к зверю и держится рядом, пока не скажут хватит.
func chase(b: Beast, far: float, sec: float, enough: Callable) -> bool:
	var t := 0.0
	while t < sec and is_instance_valid(b):
		if enough.call(): return true
		face(b.position)
		var d := Vector2(b.position.x - w.position.x, b.position.z - w.position.z).length()
		if d > 12.0: stand(b.position, 3.0)
		w.puppet = Vector4(0, 1.0 if d > far else 0.0, float(d > far + 1.5), 0)
		await get_tree().process_frame
		t += get_process_delta_time()
	w.puppet = Vector4.ZERO
	return enough.call()


func eat() -> void:
	var food := {}
	await until(func() -> bool: return life.foods.values().any(func(f: Dictionary) -> bool: return f.left > 0 and f.dish == Life.BERRY), 3.0)
	for f: Dictionary in life.foods.values():
		if f.left > 0 and f.dish == Life.BERRY and (food.is_empty() or f.at.distance_to(w.position) < food.at.distance_to(w.position)): food = f
	expect(not food.is_empty(), "есть куст с ягодами, всего еды %d" % life.foods.size())
	if food.is_empty(): return
	stand(food.at, 1.0)
	await until(func() -> bool: return not life.tasty.is_empty(), 2.0)
	await wait(0.3) # хозяин узнаёт, где я, не мгновенно
	expect(not life.tasty.is_empty(), "у куста подсказка: %s" % str(life.hints()))
	if life.tasty.is_empty(): return
	var id: int = life.tasty.id
	var left: int = life.foods[id].left
	var ate := [false]
	life.happened.connect(func(d: Dictionary) -> void: if d.deed == "ate" and d.who == main.net.slot: ate[0] = true)
	await key(KEY_E)
	await until(func() -> bool: return id not in life.foods or life.foods[id].left < left, 2.0)
	expect(id not in life.foods or life.foods[id].left == left - 1, "съел порцию")
	expect(await until(func() -> bool: return ate[0], 1.5), "и это видно")
	await wait(0.8)
	await key(KEY_F)
	expect(await until(func() -> bool: return life.holds() >= 0, 2.0), "взял порцию с собой")


func give() -> void:
	# не всякий возьмёт с руки: кто убежал, того не уговариваем
	var tried := []
	for i in 5:
		var b := nearest(func(o: Beast) -> bool: return life.id_of(o) not in tried and life.kinds[kind_of(o)].grass and life.act_of(o) not in [Life.DOWN, Life.FLEE, Life.SLEEP])
		if b == null or life.holds() < 0:
			break
		var id := life.id_of(b)
		tried.append(id)
		var was := life.trust(b)
		stand(b.position, 2.8)
		if not await chase(b, 1.6, 8.0, func() -> bool: return life.can_give() and life.before == b):
			continue
		await wait(0.2)
		await key(KEY_E)
		if await until(func() -> bool: return is_instance_valid(b) and life.trust(b) > was, 2.0):
			expect(true, "угостил, %s верит больше: было %d, стало %d" % [life.kinds[kind_of(b)].name, was, life.trust(b)])
			expect(life.holds() < 0, "ноша отдана")
			return
	expect(false, "никто не взял угощение, пробовал %d" % tried.size())


func fight(ok := func(o: Beast) -> bool: return kind_of(o) == 2) -> void:
	var fit_ := func(o: Beast) -> bool: return ok.call(o) and not cub(o) and life.act_of(o) != Life.DOWN
	var b := nearest(fit_)
	if b == null: # долина большая, таких рядом может не быть: годится любой взрослый
		b = nearest(func(o: Beast) -> bool: return kind_of(o) in [0, 6, 1] and not cub(o) and life.act_of(o) != Life.DOWN)
	expect(b != null, "есть с кем подраться")
	if b == null: return
	var got := [0]
	main.strikes.landed.connect(func(v: CreatureView, _a: Vector3, _w: Vector3, _p: float, what: int) -> void: if v == main.mine and what == 0: got[0] += 1)
	var id := life.id_of(b)
	var was: float = life._tracks[id].now[12]
	stand(b.position, 2.2)
	for n in 5:
		if not is_instance_valid(b): break
		await chase(b, main.mine.body.reach_out(0.6) + 0.5, 4.0, func() -> bool: return b.position.distance_to(w.position) < main.mine.body.reach_out(0.6) + 0.6)
		main.strikes.press(true)
		await wait(0.1)
		main.strikes.press(false)
		await wait(0.9)
		if got[0] >= 2: break
	expect(got[0] > 0, "мой удар находит зверя: %s, раз %d" % [life.kinds[kind_of(b)].name if is_instance_valid(b) else "?", got[0]])
	var less := await until(func() -> bool: return id not in life._tracks or life._tracks[id].now[12] < was, 2.0)
	expect(less, "и ему больно: было %d, стало %d" % [was, life._tracks[id].now[12] if id in life._tracks else 0.0])


func _check() -> void:
	expect(await until(func() -> bool: return life.beasts.size() > 12, 4.0), "зверей рядом: %d" % life.beasts.size())
	main.go(true)
	w.puppet = Vector4.ZERO
	var from := {}
	var last := {}
	var jump := 0.0
	var off := 0.0
	var cost := 0
	var n := 0
	var t := 0.0
	while t < 8.0:
		var us := Time.get_ticks_usec()
		life._process(0.0)
		cost += Time.get_ticks_usec() - us
		n += 1
		await get_tree().process_frame
		var dt := get_process_delta_time()
		t += dt
		for id: int in life.beasts:
			var b: Beast = life.beasts[id]
			if id not in from: from[id] = b.position
			if id in last: jump = maxf(jump, Vector2(b.position.x - last[id].x, b.position.z - last[id].z).length() - 9.0 * dt)
			last[id] = b.position
			var land := Land.height(b.position.x, b.position.z)
			if land > Land.water() and kind_of(b) != Life.SKOK: off = maxf(off, absf(b.position.y - land))
	print(">> показ всех зверей: %.2f мс на кадр, зверей %d" % [cost / 1000.0 / n, life.beasts.size()])
	var went := life.beasts.keys().filter(func(id: int) -> bool: return life.beasts[id].position.distance_to(from[id]) > 0.5).size()
	expect(went >= 3, "ходят: %d из %d" % [went, life.beasts.size()])
	expect(jump < 0.12, "не прыгают: лишнего за кадр %.2f м" % jump)
	expect(off < 0.02, "стоят на земле: мимо на %.3f м" % off)
	await eat()
	await give()
	# Валуны живут на лугу, до них далеко: переносимся
	await visit(2)
	await fight()
	# упереться в зверя: сквозь него не пройти
	var b := nearest(func(o: Beast) -> bool: return kind_of(o) == 2 and not cub(o))
	if b:
		stand(b.position, 3.5)
		var close := 9.0
		t = 0.0
		while t < 2.5:
			face(b.position)
			w.puppet = Vector4(0, 0.8, 0, 0)
			await get_tree().process_frame
			t += get_process_delta_time()
			var c := w.hull._clash(life._tracks[life.id_of(b)].hull, Vector3.ZERO, 0.0)
			if c: close = minf(close, -c.deep)
		w.puppet = Vector4.ZERO
		expect(close > -0.30, "в зверя упираюсь: вошёл на %.2f м" % maxf(-close, 0.0))
	await _faint()
	# за стол и обратно: звери не мешают лепить
	main.go(false)
	await wait(0.5)
	expect(not life.visible, "за лепкой зверей не видно")
	main.go(true)
	await wait(0.5)
	expect(life.visible and life.beasts.size() > 5, "на берегу они снова есть")
	print(">> случаев: ", life.tally)


## Упасть без сил и очнуться дома. Злим самого большого.
func _faint() -> void:
	w.puppet = null
	var b := nearest(func(o: Beast) -> bool: return kind_of(o) == 5)
	if b == null:
		return
	stand(b.position, 2.2)
	var fell := false
	for i in 80:
		if not is_instance_valid(b): break
		life.strike(life.id_of(b), b.position + Vector3.UP * 0.5, Vector3.ZERO, 0.2, false)
		if b.position.distance_to(w.position) > 3.0 and not life._down: stand(b.position, 2.0)
		if await until(func() -> bool: return life._down, 0.8):
			fell = true
			break
	expect(fell, "Клыкач свалил меня: здоровье %d" % life.hp())
	if fell:
		var home := await until(func() -> bool: return not life._down, 20.0)
		await wait(0.3)
		expect(home and w.position.distance_to(main.mine.home) < 3.0, "очнулся дома, здоровье %d" % life.hp())
		expect(w.puppet == null, "и снова слушаюсь")
	w.puppet = Vector4.ZERO


func note() -> void:
	var all := {}
	for id: int in life.beasts:
		var b: Beast = life.beasts[id]
		all[id] = [b.position.x, b.position.z, life.act_of(b)]
	log_[int(life.moment() * 1000.0)] = all


func _pair() -> void:
	var net: Net = main.net
	var hosts: bool = args.fauna == "host"
	var me := "хозяин" if hosts else "гость"
	if hosts: net.host()
	else: net.join(args.fauna)
	print(">> ", me, " ждёт второго, порт ", net.port)
	while net.players() < 2 or main.views.size() < 2: await get_tree().process_frame
	print(">> ", me, ": оба здесь")
	# пока гость входит, места ещё меняются, и тела вместе с ними
	await until(func() -> bool: return main.views.size() > 1 and main.views.values().all(func(v: CreatureView) -> bool: return v.body.settled()), 60.0)
	main.go(true)
	w.puppet = Vector4.ZERO
	await until(func() -> bool: return main.far.size() > 0 and not main.far.values()[0].home, 10.0)
	expect(await until(func() -> bool: return life.beasts.size() > 12, 6.0), me + ": видит зверей: %d" % life.beasts.size())
	if "ride" in args:
		await _pair_ride(hosts, me)
		return
	var his := [0, 0] # что гость сделал на глазах у хозяина: съел, ударил
	life.happened.connect(func(d: Dictionary) -> void:
		his[0] += int(d.deed == "ate" and d.who == 1)
		his[1] += int(d.deed == "struck" and d.by == 1))
	await wait(1.0)
	var file := "/tmp/fauna_host.bin"
	var t := 0.0
	if hosts:
		# гость тем временем смотрит, ест, угощает и дерётся
		while t < 90.0 and his.min() == 0:
			note()
			await get_tree().process_frame
			t += get_process_delta_time()
		expect(t < 90.0, "хозяин: видит, как гость ел (%d) и бил (%d): %s" % (his + [str(life.tally)]))
		var f := FileAccess.open(file + "_", FileAccess.WRITE)
		f.store_var(log_)
		f.close()
		DirAccess.rename_absolute(file + "_", file)
		await until(func() -> bool: return net.players() < 2, 20.0)
		return
	while t < 6.0:
		note()
		await get_tree().process_frame
		t += get_process_delta_time()
	expect(await until(func() -> bool: return life.tally.get("cry", 0) + life.tally.get("swing", 0) + life.tally.get("sign", 0) > 0, 8.0), "гость: случаи доходят: %s" % str(life.tally))
	await eat()
	await give()
	await visit(2)
	await fight()
	await _compare(file)
	print(">> случаев у гостя: ", life.tally)
	net.leave("")
	expect(await until(func() -> bool: return life.beasts.size() > 5, 4.0), "гость: ушёл из игры, и ожил свой берег: %d" % life.beasts.size())


## Гость едет верхом, а хозяин видит его на той же спине: tools/robot.sh fauna=host ride и fauna=127.0.0.1 ride
func _pair_ride(hosts: bool, me: String) -> void:
	if not hosts:
		await wait(1.5)
		var b := await _saddle_up(5)
		expect(b != null, "гость: сел на Клыкача")
		w.puppet = Vector4(0, 1, 0, 0)
		await wait(2.0)
		expect(w.steed == b and main.mine.position.y > b.position.y + 0.5, "гость: едет")
		w.puppet = Vector4.ZERO
		await wait(1.0)
		life.get_off()
		await wait(2.0)
		expect(w.steed == null and life.act_of(b) != Life.RIDDEN, "гость: слез")
		main.net.leave("")
		return
	var f: FarWalk = main.far.values()[0]
	expect(await until(func() -> bool: return f.steed != null, 60.0), me + ": видит, что гость сел")
	await wait(1.0)
	var b := f.steed
	var from := f.spot
	var worst := 0.0
	var low := INF
	var t := 0.0
	while t < 1.5 and f.steed:
		await get_tree().process_frame
		t += get_process_delta_time()
		worst = maxf(worst, Vector2(b.position.x - f.view.position.x, b.position.z - f.view.position.z).length())
		low = minf(low, f.view.position.y - b.position.y)
	expect(worst < 0.9 and low > 0.5, me + ": гость на спине: вбок до %.2f м, высота от %.2f м, проехал %.1f м" % [worst, low, from.distance_to(f.spot)])
	expect(await until(func() -> bool: return f.steed == null, 20.0), me + ": видит, что гость слез")
	await wait(0.5)
	expect(absf(f.view.position.y - f.spot.y) < 0.15, me + ": гость снова на земле")
	await until(func() -> bool: return main.net.players() < 2, 20.0)


## Одно и то же ли видели оба в один и тот же миг хозяйских часов.
func _compare(file: String) -> void:
	if not await until(func() -> bool: return FileAccess.file_exists(file), 10.0):
		expect(false, "гость: записи хозяина нет")
		return
	expect(true, "гость: хозяин записал своё")
	var his: Dictionary = FileAccess.open(file, FileAccess.READ).get_var()
	DirAccess.remove_absolute(file)
	var times := his.keys()
	times.sort()
	var worst := 0.0
	var sum := 0.0
	var n := 0
	var other := 0
	var alone := 0
	for ms: int in log_:
		var i := times.bsearch(ms)
		if i <= 0 or i >= times.size(): continue
		var a: Dictionary = his[times[i - 1]]
		var b: Dictionary = his[times[i]]
		var k := float(ms - times[i - 1]) / maxf(times[i] - times[i - 1], 1.0)
		if times[i] - times[i - 1] > 80: continue
		for id: int in log_[ms]:
			if id not in a or id not in b:
				alone += 1
				continue
			var mine: Array = log_[ms][id]
			var off := Vector2(lerpf(a[id][0], b[id][0], k) - mine[0], lerpf(a[id][1], b[id][1], k) - mine[1]).length()
			worst = maxf(worst, off)
			sum += off
			n += 1
			other += int(mine[2] != a[id][2] and mine[2] != b[id][2])
	expect(n > 500 and worst < 0.7, "гость: звери там же, где у хозяина: в среднем %.3f м, хуже всего %.2f м, сверено %d" % [sum / maxi(n, 1), worst, n])
	expect(other < n * 0.03, "гость: и заняты тем же: разошлось %d из %d" % [other, n])
	expect(alone < n * 0.02, "гость: лишних зверей нет: %d" % alone)


func _film() -> void:
	DirAccess.make_dir_recursive_absolute(args.fauna)
	if "hour" in args: main.weather.set_now(float(args.hour), 0)
	await until(func() -> bool: return life.beasts.size() > 5, 4.0)
	main.go(true)
	w.puppet = Vector4.ZERO
	var kind := int(args.get("kind", "0"))
	await until(func() -> bool: return life._tracks.size() <= life.beasts.size(), 5.0)
	var b := nearest(func(o: Beast) -> bool: return kind_of(o) == kind and not cub(o))
	if b == null: b = nearest()
	await until(func() -> bool: return life.near(8, 40.0).all(func(v: Beast) -> bool: return v.body.settled()), 60.0)
	print(">> звери построены")
	stand(b.position, float(args.get("away", "5")))
	if args.get("ui", "1") == "0": main.hud.visible = false
	main.hud._keys_left = 0.0
	# еда у ног: видно и подсказку, и полоски
	if "food" in args:
		var near_ := life.foods.values().filter(func(f: Dictionary) -> bool: return f.left > 0)
		near_.sort_custom(func(p: Dictionary, q: Dictionary) -> bool: return p.at.distance_to(w.position) < q.at.distance_to(w.position))
		stand(near_[0].at, 1.0)
	await wait(1.0)
	face(b.position)
	var skip := int(args.get("skip", "4"))
	var n := 0
	var shot := 0
	var t := 0.0
	while t < float(args.get("secs", "4")):
		if is_instance_valid(b): face(b.position)
		await get_tree().process_frame
		t += get_process_delta_time()
		n += 1
		if n % skip == 0:
			await RenderingServer.frame_post_draw
			get_viewport().get_texture().get_image().save_jpg("%s/%04d.jpg" % [args.fauna, shot], 0.9)
			print("кадр ", shot)
			shot += 1


## Сцены со стороны: свой зверь в кадре не участвует. Мир между кадрами живёт без картинки, поэтому снимается быстро.
##   tools/robot.sh fauna=папка scenes=0,6,5 [hour=9] [far=5] [high=1.1] [warm=20] [clip=48] [act=9]
## `scenes`: виды зверей, `warm`: сколько секунд пожить до съёмки, `clip`: сколько кадров подряд, `act`: ждать такого занятия.
func _scenes() -> void:
	DirAccess.make_dir_recursive_absolute(args.fauna)
	RenderingServer.render_loop_enabled = false
	main.weather.set_now(float(args.get("hour", "9.5")), 0)
	main.go(true)
	w.puppet = Vector4.ZERO
	main.hud.visible = false
	main.mine.visible = "me" in args
	var cam: Camera3D = main.camera
	cam.set_process(false)
	var n := 0
	for k: String in args.scenes.split(","):
		var kind := int(k)
		var nests := Fauna.nests().filter(func(d: Dictionary) -> bool: return d.kind == kind)
		if nests.is_empty(): continue
		var nest: Dictionary = nests[int(args.get("nest", "0")) % nests.size()]
		stand(nest.at, float(args.get("off", "24")))
		await wait(float(args.get("warm", "15")))
		var want := int(args.get("act", "-1"))
		var b: Beast = null
		var pick := func(o: Beast) -> bool: return kind_of(o) == kind and (not cub(o) or "cub" in args) and (want < 0 or life.act_of(o) == want)
		await until(func() -> bool: return nearest(pick) != null, float(args.get("patience", "90")))
		b = nearest(pick)
		if b == null:
			print(">> не дождался вида ", kind)
			continue
		# туда, откуда видно и соседей
		var mid := b.position
		var many := 1.0
		for o in life.near(40, 80.0):
			if o != b and o.position.distance_to(b.position) < 9.0:
				mid += o.position
				many += 1.0
		mid /= many
		var size: float = b.body.frame().z
		var side := float(args.get("side", "0.9"))
		var frames := int(args.get("clip", "1"))
		var face_ := b.rotation.y
		for i in frames:
			var goal: Vector3 = b.position.lerp(mid, 0.35) if is_instance_valid(b) else mid
			mid = mid.lerp(goal, 0.05)
			var a := face_ + side + i * float(args.get("orbit", "0.004"))
			var at := goal + Vector3(sin(a), 0, cos(a)) * float(args.get("far", "4.5")) * maxf(size, 0.6)
			at.y = maxf(Land.height(at.x, at.z), Land.water()) + float(args.get("high", "0.8")) * maxf(size, 0.6)
			cam.fov = 42
			cam.look_at_from_position(at, goal + Vector3.UP * size * 0.6)
			main.shore.arrive(at)
			if i == 0:
				for z in 12: await get_tree().process_frame
			RenderingServer.render_loop_enabled = true
			for z in (3 if i == 0 else 1): await RenderingServer.frame_post_draw
			get_viewport().get_texture().get_image().save_jpg("%s/%s%04d.jpg" % [args.fauna, "v%d_" % kind if frames == 1 else "", n], 0.93)
			RenderingServer.render_loop_enabled = false
			print("кадр ", n, " вид ", kind, " занят ", life.act_of(b) if is_instance_valid(b) else -1, " рядом ", many)
			n += 1


## Ряд из разных видов на ровном лугу, и все заняты одним и тем же: на поломки поз удобнее смотреть так, чем ждать случая.
func _acts() -> void:
	DirAccess.make_dir_recursive_absolute(args.fauna)
	RenderingServer.render_loop_enabled = false
	main.weather.set_now(float(args.get("hour", "10")), 0)
	main.go(true)
	w.puppet = Vector4.ZERO
	main.hud.visible = false
	main.mine.visible = false
	life.set_process(false)
	for b: Beast in life.beasts.values(): b.visible = false
	var cam: Camera3D = main.camera
	cam.set_process(false)
	var row: Array[Beast] = []
	for k: String in args.get("who_", "0,1,2,3,4,5,6,7").split(","):
		var b := Beast.make(int(k) % 10, int(k) >= 10)
		b.set_meta("id", 200 + row.size())
		b.set_meta("kin", Vector2i(int(k) % 10, int(int(k) >= 10)))
		life.add_child(b)
		row.append(b)
	while row.any(func(b: Beast) -> bool: return not b.breed.ready):
		Beast.tend()
		await get_tree().process_frame
	print(">> тела готовы")
	# самое ровное сухое место без травы
	var spot := Vector3.ZERO
	var best := 1e9
	for i in 3000:
		var p := Vector3(randf_range(-90, 90), 0, randf_range(-90, 90))
		var lo := 1e9
		var hi := -1e9
		for z in range(-9, 10, 3):
			for x in range(-3, 4, 3):
				var h := Land.height(p.x + x, p.z + z)
				lo = minf(lo, h)
				hi = maxf(hi, h)
		if lo > Land.water() + 0.3 and hi - lo + 2.0 * maxf(Land.grass(p.x, p.z), Land.grass(p.x + 4.0, p.z)) < best:
			best = hi - lo + 2.0 * maxf(Land.grass(p.x, p.z), Land.grass(p.x + 4.0, p.z))
			spot = p
	w.start(spot + Vector3(-12, 0, 0), 0.0)
	main.shore.arrive(spot)
	print(">> место ", spot, " неровность ", best)
	var n := 0
	var times := Array(args.get("t", "1.5").split(",")).map(func(t: String) -> float: return float(t))
	for a: String in args.acts.split(","):
		var act := int(a)
		var speed: float = {Life.WALK: 0.0, Life.FLEE: 2.0, Life.FOLLOW: 1.0, Life.STALK: 0.0, Life.CURIOUS: 0.0, Life.PLAY: 1.0}.get(act, -1.0)
		var at := []
		var along := -8.5
		for b in row:
			var long := maxf(b.box().size.z, 1.0)
			along += long * 0.5 + 0.25
			at.append(Vector3(spot.x, Land.height(spot.x, spot.z + along), spot.z + along))
			along += long * 0.5 + 0.25
			b.body.rouse(at[-1], 0.0, Vector3.ZERO)
		for i in row.size(): row[i].position = at[i]
		if act >= 20 and act < 30:
			for b in row: life._gesture(b, act - 20)
		elif act >= 30:
			for b in row: main.strikes.begin(b, 1, Vector2(0.0, 0.6), act == 31)
		var t := 0.0
		# кого камера не видит, того и не считают: сперва она смотрит на весь ряд
		cam.fov = 60
		cam.look_at_from_position(spot + Vector3(26, 9, 4), spot + Vector3(0, 0, 4))
		for end: float in times:
			while t < end:
				for i in row.size():
					var b := row[i]
					var v: float = 0.0 if speed < 0.0 else [1.0, 3.2, 5.0][int(speed)] * (0.75 + 0.25 * clampf(b.box().size.y, 0.2, 1.6))
					at[i].z += v / 60.0
					var p: Vector3 = at[i]
					p.y = Land.height(p.x, p.z)
					b.drive(1.0 / 60.0, p, 0.0, Vector3(0, 0, v))
					life._pose(b, act if act < 20 else Life.STAND)
				t += 1.0 / 60.0
				if fmod(t, 0.1) < 0.017: await get_tree().process_frame
			for b in row:
				var spine := b.body.nodes()
				var probes := b.body.lie(b.position, 0.0, Vector3.ZERO)
				print(">> дело %d вид %d%s: спина %.2f м над землёй, перепад под лапами %.2f, подробность %d" % [act, b.kind, " мал." if b.cub else "", (b.global_transform * spine[spine.size() / 2]).y - b.position.y, Array(probes).max() - Array(probes).min(), b.level])
			if DisplayServer.get_name() == "headless": continue
			var many := int(args.get("split", "2"))
			var part := row.size() / many
			for h in many:
				var here := Vector3.ZERO
				var tall := 0.0
				var from := 1e9
				var to := -1e9
				for i in range(h * part, (h + 1) * part):
					here += row[i].position / part
					tall = maxf(tall, row[i].box().size.y)
					from = minf(from, row[i].position.z)
					to = maxf(to, row[i].position.z)
				var wide := to - from + 3.0
				cam.fov = 30
				var asp := float(get_viewport().get_visible_rect().size.x) / get_viewport().get_visible_rect().size.y
				var far := wide * 0.5 / (tan(deg_to_rad(15)) * asp)
				var ang := float(args.get("side", "0.25"))
				var eye := here + Vector3(cos(ang), 0, sin(ang)) * far + Vector3.UP * (0.10 * far + 0.3)
				eye.y = maxf(eye.y, Land.height(eye.x, eye.z) + 0.6)
				cam.look_at_from_position(eye, here + Vector3.UP * tall * 0.38)
				main.shore.arrive(eye)
				# трава по пояс: под ней поз не видно
				for plant in main.shore.valley.get_children():
					if plant is MultiMeshInstance3D: plant.visible = "grass" in args
				for b in row: b.drive(0.0001, b.position, 0.0, Vector3.ZERO if speed < 0.0 else Vector3(0, 0, 1))
				for b in row:
					b._t = 0.999 # без полупрозрачной смены подробностей
					b.drive(0.005, b.position, 0.0, Vector3.ZERO if speed < 0.0 else Vector3(0, 0, 1))
				for z in 3: await get_tree().process_frame
				RenderingServer.render_loop_enabled = true
				for z in (3 if n == 0 else 2): await RenderingServer.frame_post_draw
				get_viewport().get_texture().get_image().save_jpg("%s/a%02d_%d_%d.jpg" % [args.fauna, act, times.find(end), h], 0.92)
				RenderingServer.render_loop_enabled = false
				print("кадр ", n)
				n += 1


## Всё, что говорит игроку экран, по одному кадру на случай. Случаи подставные, чтобы не ждать их.
func _marks() -> void:
	DirAccess.make_dir_recursive_absolute(args.fauna)
	RenderingServer.render_loop_enabled = false
	main.weather.set_now(float(args.get("hour", "10")), 0)
	main.go(true)
	w.puppet = Vector4.ZERO
	var shoot := func(what: String) -> void:
		print(">> снимаю ", what)
		if DisplayServer.get_name() == "headless" or "only" in args and what not in args.only.split(","): return
		for z in 3: await get_tree().process_frame
		RenderingServer.render_loop_enabled = true
		for z in 2: await RenderingServer.frame_post_draw
		get_viewport().get_texture().get_image().save_jpg("%s/%s.jpg" % [args.fauna, what], 0.93)
		RenderingServer.render_loop_enabled = false
		print("кадр ", what)
	await visit(int(args.get("kind", "0")))
	print(">> на месте")
	await wait(4.0)
	print(">> подождал")
	main.hud._keys_left = 0.0
	var ok := func(o: Beast) -> bool: return not cub(o) and o.is_ready() and life.act_of(o) not in [Life.FLEE, Life.DOWN]
	var b := nearest(ok)
	stand(b.position, 3.6)
	# дальше хозяин молчит: зверь стоит там, где стоял, и играет то, что ему подставили
	var set_ := func(act: int, eye: int, hp: float, trust: int) -> void:
		var t: Life.Track = life._tracks[life.id_of(b)]
		for s: PackedFloat32Array in t.at:
			s[8] = act
			s[9] = eye
			s[12] = hp
			s[13] = trust
	var hold := func(sec: float, act: int, hp: float, trust: int) -> void:
		var t := 0.0
		life._shot_in = 1e9 # снимков больше не будет
		while t < sec:
			set_.call(act, 0, hp, trust)
			for k: Life.Track in life._tracks.values(): k.seen = life._time
			face(b.position)
			await get_tree().process_frame
			t += get_process_delta_time()
	await hold.call(1.2, Life.CURIOUS, 100.0, 5)
	life._deed({deed = "sign", who = 10 + life.id_of(b), sign = 1})
	await hold.call(0.7, Life.CURIOUS, 100.0, 5)
	await shoot.call("znak")
	life.sign(1)
	life._trusted({beast = life.id_of(b), slot = 0, now = 8, up = true})
	await hold.call(0.75, Life.CURIOUS, 100.0, 8)
	await shoot.call("rad")
	life._trusted({beast = life.id_of(b), slot = 0, now = 15, up = true})
	await hold.call(1.0, Life.CURIOUS, 100.0, 15)
	await shoot.call("drug")
	life.vitals = PackedFloat32Array([74, 46, 0, 2, 100, 100, 0, 0, 100, 100, 0, 0, 100, 100, 0, 0])
	await hold.call(0.8, Life.THREAT, 100.0, 0)
	await shoot.call("ugroza")
	life.vitals[0] = 31.0
	await hold.call(1.0, Life.FIGHT, 45.0, 0)
	life._deed({deed = "struck", who = 0, by = 10 + life.id_of(b), at = w.position + Vector3.UP * 0.6, push = Vector3(2, 1, 0), power = 0.6})
	await hold.call(0.15, Life.FIGHT, 45.0, 0)
	await shoot.call("drama")
	life.vitals[0] = 0.0
	life.vitals[2] = 1.0
	await hold.call(2.2, Life.STAND, 45.0, 0)
	await shoot.call("obmorok")


## Стоят ли на земле: наклон спины против наклона земли под ней и просвет под стоящими лапами, у всех, кто занят обычными делами.
##   tools/robot.sh fauna=check feet=0,1,2,3,4,5,6,7
func _feet() -> void:
	main.go(true)
	w.puppet = Vector4.ZERO
	main.hud.visible = false
	var angles := {} # вид -> [[наклон спины, наклон земли, занятие, место, скорость]]
	var gaps := {}
	for k: String in args.feet.split(","):
		var kind := int(k)
		await visit(kind)
		var b0 := nearest(func(b: Beast) -> bool: return kind_of(b) == kind and not cub(b))
		if b0 == null: continue
		main.camera.look_at(b0.position)
		var t := 0.0
		while t < 9.0:
			await get_tree().process_frame
			t += get_process_delta_time()
			for b in life.near(12, 25.0):
				if b._asleep or cub(b) or life.act_of(b) in [Life.SLEEP, Life.REST, Life.DOWN]: continue
				var spine := b.body.nodes()
				var a: Vector3 = b.global_transform * spine[int(spine.size() * 0.3)]
				var c: Vector3 = b.global_transform * spine[int(spine.size() * 0.5)]
				var long := Vector2(a.x - c.x, a.z - c.z).length()
				var row := [rad_to_deg(atan2(a.y - c.y, long)), rad_to_deg(atan2(Land.height(a.x, a.z) - Land.height(c.x, c.z), long)), life.act_of(b), b.position, b._vel if "_vel" in b else Vector3.ZERO]
				angles.get_or_add(kind_of(b), []).append(row)
				var s := b.body.soles()
				for i in range(0, s.size(), 7):
					if s[i + 5] > 0.005: continue
					var p: Vector3 = b.global_transform * Vector3(s[i], s[i + 1], s[i + 2])
					gaps.get_or_add(kind_of(b), []).append([p.y - Land.height(p.x, p.z), life.act_of(b), b.position])
	for k: int in angles:
		var own := []
		for r: Array in angles[k]: own.append(r[0] - r[1])
		own.sort()
		var mid: float = own[own.size() / 2]
		var worst: Array = angles[k][0]
		for r: Array in angles[k]:
			if absf(r[0] - r[1] - mid) > absf(worst[0] - worst[1] - mid): worst = r
		print(">> вид %d: спина против земли обычно %.0f°, девять из десяти %.0f..%.0f, хуже всего %.0f° при земле %.0f°, занятие %d, %s" % [k, mid, own[own.size() / 20], own[own.size() * 19 / 20], worst[0], worst[1], worst[2], worst[3]])
		if k in gaps:
			gaps[k].sort_custom(func(p: Array, q: Array) -> bool: return p[0] < q[0])
			var g: Array = gaps[k]
			print(">>   просвет под лапой: ", g[0], " ", g[g.size() / 20][0], " ", g[g.size() / 2][0], " ", g[g.size() * 19 / 20][0], " ", g[-1])


## Ролик: стадо, охота и друзья рядом. Пока ничего не происходит, мир живёт без картинки, поэтому ждать недолго.
##   FPS=24 SIZE=960x540 tools/robot.sh fauna=папка reel=herd,feed,hunt,friend [secs=5] [hour=9]
func _reel() -> void:
	DirAccess.make_dir_recursive_absolute(args.fauna)
	# кадры идут, но без мира: совсем без кадров видеопамять не успевает принимать новое, и всё стоит
	get_viewport().disable_3d = true
	main.go(true)
	w.puppet = Vector4.ZERO
	main.hud.visible = "ui" in args
	main.hud._keys_left = 0.0
	var many := int(float(args.get("secs", "5")) * 24.0)
	for scene: String in args.reel.split(","):
		print(">> сцена ", scene, " часы ", Time.get_ticks_msec())
		get_viewport().disable_3d = true
		main.weather.set_now(float(args.get("hour", {hunt = "17.6", friend = "17.8"}.get(scene, "9"))), 0)
		match scene:
			"herd": await _reel_herd(many)
			"feed": await _reel_feed(many)
			"hunt": await _reel_hunt(many)
			"friend": await _reel_friend(many)
			"ride": await _reel_ride(many)


## `every=12` снимает каждый двенадцатый кадр: взглянуть на сцену перед настоящей съёмкой.
func _snap(scene: String, n: int) -> void:
	if n % int(args.get("every", "1")): return
	if get_viewport().disable_3d:
		get_viewport().disable_3d = false
		await RenderingServer.frame_post_draw
	await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_jpg("%s/%s_%04d.jpg" % [args.fauna, scene, n], 0.94)
	get_viewport().disable_3d = "every" in args
	if n % 24 == 0: print("кадр ", scene, " ", n)


## Свой зверь идёт к месту `to`, камера за ним.
func _steer(to: Vector3, run: float, near_ := 1.5, side := 0.0) -> void:
	var go := Vector2(to.x - w.position.x, to.z - w.position.z)
	var aim := atan2(go.x, go.y)
	main.camera.yaw = lerp_angle(main.camera.yaw, aim + PI + side, 0.05)
	main.camera._idle = 0.0
	var off := angle_difference(main.camera.yaw + PI, aim)
	w.puppet = Vector4(-sin(off), cos(off), run, 0.0) if go.length() > near_ else Vector4.ZERO
	await get_tree().process_frame


func _behind(at: Vector3, to: Vector3, side := 0.0) -> void:
	at.y = Land.height(at.x, at.z)
	var turn := atan2(to.x - at.x, to.z - at.z)
	w.start(at, turn)
	main.shore.arrive(at)
	main.camera.start_chase(main.mine.body.frame(), turn, -main.mine.box().position.z)
	main.camera.yaw = turn + PI + side
	main.camera.snap()


## Стадо пасётся, камера медленно идёт вдоль него.
func _reel_herd(many: int) -> void:
	var kind := int(args.get("kind", "0"))
	await visit(kind)
	stand(w.position, 0.1)
	await wait(float(args.get("warm", "12")))
	var ok := func(o: Beast) -> bool: return kind_of(o) == kind and not cub(o)
	var b := nearest(ok)
	if b == null: return
	main.mine.visible = false
	var cam: Camera3D = main.camera
	cam.set_process(false)
	cam.fov = 34
	cam.attributes.dof_blur_far_enabled = false
	var mid := Vector3.ZERO
	var some := life.near(20, 60.0).filter(func(o: Beast) -> bool: return kind_of(o) == kind and o.position.distance_to(b.position) < 14.0)
	for o: Beast in some: mid += o.position / some.size()
	print(">> в стаде ", some.size())
	main.shore.arrive(b.position)
	var look := b.position.lerp(mid, 0.4)
	# откуда видно больше всех: без стволов на пути и не снизу
	var best := -INF
	var at := Vector3.ZERO
	var along := Vector3.ZERO
	var tall := float(args.get("high", "1.35"))
	var space := main.get_world_3d().direct_space_state as PhysicsDirectSpaceState3D
	for k in 48:
		var out := Vector3(sin(k * TAU / 48), 0, cos(k * TAU / 48))
		var side := out.cross(Vector3.UP)
		var score := 0.0
		for far: float in [-1.3, 0.0, 1.3]:
			var eye := look + out * (5.5 if some.size() < 5 else 7.0) + side * far
			eye.y = Land.height(eye.x, eye.z) + tall
			if eye.y < Land.water() + 0.4: score -= 50.0
			score += 0.5 * clampf(eye.y - look.y, -2.0, 2.5)
			for o: Beast in some:
				var to := o.position + Vector3.UP * 0.6
				var turn := absf(Vector2(to.x - eye.x, to.z - eye.z).angle_to(Vector2(look.x - eye.x, look.z - eye.z)))
				if turn < 0.55 and eye.distance_to(to) > 2.5 and space.intersect_ray(PhysicsRayQueryParameters3D.create(eye, to)).is_empty(): score += 1.0
			for a in 9:
				var ray := (look - eye).rotated(Vector3.UP, (a - 4) * 0.12).normalized() * 5.0
				if not space.intersect_ray(PhysicsRayQueryParameters3D.create(eye, eye + ray + Vector3.UP * 0.2)).is_empty(): score -= 1.5
		if score > best:
			best = score
			at = look + out * (5.5 if some.size() < 5 else 7.0)
			along = side
	at -= along * 0.011 * many
	for i in many:
		at += along * 0.022
		at.y = Land.height(at.x, at.z) + tall
		cam.look_at_from_position(at, look + Vector3.UP * 0.55)
		await get_tree().process_frame
		await _snap("herd", i)
	cam.set_process(true)
	main.mine.visible = true


## Срывает ягоды и угощает того, кто не убежал.
func _reel_feed(many: int) -> void:
	await visit(0)
	await eat()
	var b := nearest(func(o: Beast) -> bool: return kind_of(o) == 0 and not cub(o) and life.act_of(o) in [Life.STAND, Life.WALK, Life.GRAZE, Life.ALERT, Life.CURIOUS])
	if b == null: return
	_behind(b.position + Vector3(3.6, 0, 1.2), b.position, 0.5)
	var gave := -1
	var i := 0
	while i < many * 4 and (gave < 0 or i < gave + many / 2):
		await _steer(b.position, 0.0, 1.7, 0.75)
		if gave < 0 and life.can_give() and life.before == b:
			gave = i
			key(KEY_E)
		await _snap("feed", i)
		i += 1
	print(">> угостил на кадре ", gave)


## Ждёт, пока хищники сорвутся на добычу там, где трава их не прячет, и ведёт камеру за погоней.
##   off=x,z: где стоять и ждать; scan: только записать все погони за patience секунд, это можно и без картинки
func _reel_hunt(many: int) -> void:
	main.mine.visible = false
	var spot := Fauna.nests().filter(func(d: Dictionary) -> bool: return d.kind == int(args.get("kind", "4")))[0].at as Vector3
	if "off" in args:
		var xz: PackedFloat64Array = args.off.split_floats(",")
		spot = Vector3(xz[0], 0, xz[1])
	stand(spot, 0.1)
	var cam: Camera3D = main.camera
	cam.set_process(false)
	var pair := []
	var seen := {}
	var t := 0.0
	while t < float(args.get("patience", "900")) and pair.is_empty():
		await get_tree().process_frame
		t += get_process_delta_time()
		for h: Beast in life.beasts.values():
			if kind_of(h) not in [4, 5] or life._tracks[life.id_of(h)].vel.length() < 3.0: continue
			for p: Beast in life.beasts.values():
				if kind_of(p) in [4, 5] or life.is_friend(p) or life.act_of(p) != Life.FLEE or p.position.distance_to(h.position) > 12.0: continue
				var key_ := Vector2i(life.id_of(p), int(t / 20.0))
				if key_ in seen: continue
				seen[key_] = true
				var on := h.position.lerp(p.position, 0.5)
				var run: Vector3 = life._tracks[life.id_of(p)].vel
				var high := 0.0
				for k in 4: high = maxf(high, Land.grass(on.x + run.x * k * 0.7, on.z + run.z * k * 0.7))
				print(">> %.0f с: %s за %s, до них %.0f м, место %s, трава %.2f, свет %.1f ч" % [t, life.kinds[kind_of(h)].name, life.kinds[kind_of(p)].name, on.distance_to(w.position), on, high, main.weather.hour])
				if "scan" not in args and high < float(args.get("grass", "0.45")) and on.y > Land.water(): pair = [h, p]
	if pair.is_empty(): return
	var mid: Vector3 = pair[0].position.lerp(pair[1].position, 0.55)
	var ran: Vector3 = (pair[1].position - pair[0].position).normalized()
	var eye := mid + ran.cross(Vector3.UP) * 5.5 + ran * 4.0
	main.shore.arrive(mid)
	cam.fov = 45
	cam.attributes.dof_blur_far_enabled = false
	var tall := float(args.get("high", "2.0"))
	for i in many * 2:
		var goal := mid
		if is_instance_valid(pair[0]):
			goal = pair[0].position
			if is_instance_valid(pair[1]) and pair[1].position.distance_to(goal) < 9.0: goal = goal.lerp(pair[1].position, 0.55)
		mid = mid.lerp(goal, 0.22)
		var off := eye - mid
		off.y = 0.0
		eye = eye.lerp(mid + off.normalized() * clampf(off.length(), 4.5, 7.0), 0.16)
		eye.y = lerpf(eye.y, maxf(Land.height(eye.x, eye.z), Land.water()) + tall, 1.0 if i == 0 else 0.15)
		cam.look_at_from_position(eye, mid + Vector3.UP * 0.4)
		await get_tree().process_frame
		await _snap("hunt", i)
	cam.set_process(true)
	main.mine.visible = true


## Друзья бегут следом по берегу.
func _reel_friend(many: int) -> void:
	var home: Vector3 = main.mine.home
	_behind(home, Vector3(4, 0, 6))
	await wait(1.0)
	for k: String in args.get("pals", "0,6,3").split(","):
		life._ask({plea = "old", kind = int(k), own = 90 + int(k) * 20, own2 = 200})
		await wait(1.0)
	await until(func() -> bool: return life.near(20, 20.0).filter(func(b: Beast) -> bool: return life.is_friend(b)).all(func(b: Beast) -> bool: return b.is_ready()), 20.0)
	life.summon()
	var s: PackedFloat64Array = args.get("way", "1,18,-7,-14").split_floats(",")
	var from := Vector3(s[0], 0, s[1])
	var to := Vector3(s[2], 0, s[3])
	for i in 200:
		if w.position.distance_to(from) < 2.0: break
		await _steer(from, 0.0)
	for i in 60: await _steer(to, 0.0)
	var cam: Camera3D = main.camera
	cam.set_process(false)
	cam.fov = 45
	cam.attributes.dof_blur_far_enabled = false
	var eye := Vector3.ZERO
	var look := Vector3.ZERO
	for i in many * 2:
		await _steer(to, 0.0)
		var pals := life.near(20, 25.0).filter(func(b: Beast) -> bool: return life.is_friend(b))
		var mid := Vector3.ZERO
		for b: Beast in pals: mid += b.position / pals.size()
		var fore := Vector3(to.x - w.position.x, 0, to.z - w.position.z).normalized()
		# сбоку и чуть впереди, чтобы было видно всех
		var see := w.position.lerp(mid, 0.45) + fore * 1.5 if pals else w.position # камера чуть отстаёт, поэтому вперёд
		var goal := see + fore * lerpf(3.4, 1.6, float(i) / (many * 2)) + fore.cross(Vector3.UP) * 6.3
		eye = goal if i == 0 else eye.lerp(goal, 0.12)
		look = see if i == 0 else look.lerp(see, 0.12)
		eye.y = maxf(Land.height(eye.x, eye.z), Land.water()) + 1.15
		cam.look_at_from_position(eye, look + Vector3.UP * 0.55)
		await _snap("friend", i)
	cam.set_process(true)


## Верхом вдоль берега: камера бежит рядом. pal=5, way=откуда,куда
func _reel_ride(many: int) -> void:
	var b := await _saddle_up(int(args.get("pal", "5")))
	if b == null: return
	var s: PackedFloat64Array = args.get("way", "1,18,-7,-14").split_floats(",")
	var from := Vector3(s[0], 0, s[1])
	var to := Vector3(s[2], 0, s[3])
	for i in 400:
		if w.position.distance_to(from) < 2.0: break
		await _steer(from, 0.0)
	w.puppet = Vector4.ZERO
	main.camera.yaw = atan2(to.x - w.position.x, to.z - w.position.z) + PI
	for i in 40: await get_tree().process_frame
	var cam: Camera3D = main.camera
	cam.set_process(false)
	cam.fov = 42
	cam.attributes.dof_blur_far_enabled = false
	var eye := Vector3.ZERO
	var look := Vector3.ZERO
	var side := float(args.get("side", "1"))
	for i in many:
		await _steer(to, float(args.get("dash", "1")))
		var fore := Vector3(to.x - from.x, 0, to.z - from.z).normalized()
		var see := w.position + fore * 0.9
		var goal := see + fore * lerpf(3.6, 0.4, float(i) / many) + fore.cross(Vector3.UP) * 4.6 * side
		eye = goal if i == 0 else eye.lerp(goal, 0.16)
		look = see if i == 0 else look.lerp(see, 0.2)
		eye.y = maxf(Land.height(eye.x, eye.z), Land.water()) + 1.1
		cam.look_at_from_position(eye, look + Vector3.UP * 0.95)
		await _snap("ride", i)
	cam.set_process(true)


## Туша остаётся собой, пока её не объедят.
func corpse() -> void:
	var b := nearest(func(o: Beast) -> bool: return kind_of(o) in [0, 6, 1] and not cub(o) and o.is_ready() and life.act_of(o) != Life.DOWN and not life.is_friend(o))
	expect(b != null, "есть кому упасть")
	if b == null: return
	var at := b.position
	life._wild.urge(false, false, life.id_of(b))
	expect(await until(func() -> bool: return life._dead.size() > 0, 6.0), "упавший стал тушей")
	expect(life._dead.values().has(b), "и это то же самое тело")
	await wait(0.6)
	var f: Dictionary = life.foods.get(life._dead.find_key(b), {})
	expect(not f.is_empty() and not f.node.visible and b.visible, "ребра под ним пока не видны")
	var spine := b.body.nodes()
	var back: Vector3 = b.global_transform * spine[spine.size() / 2]
	expect(back.y - Land.height(back.x, back.z) < b.body.frame().z * 0.75, "лежит, а не стоит: спина в %.2f м над землёй, рост %.2f" % [back.y - Land.height(back.x, back.z), b.body.frame().z])
	stand(at, 1.2)
	var bites := 0
	for i in 14:
		if life._dead.is_empty(): break
		await until(func() -> bool: return not life.tasty.is_empty(), 1.0)
		life._ask({plea = "eat", food = f.id})
		bites += 1
		await wait(0.5)
	expect(life._dead.is_empty() and is_instance_valid(f.node) and f.node.visible, "объели, и остались рёбра, укусов %d" % bites)


## Потерявшийся детёныш: зовёт, идёт следом, и его ждут дома.
func lost_cub() -> void:
	main.weather.set_now(10.0, 0)
	stand(Vector3(0, 0, 8), 1.0)
	await wait(1.0)
	life._wild.urge(true, false, -1)
	var got := [-1]
	var hear := func(d: Dictionary) -> void: if d.deed == "stray": got[0] = d.how
	life.happened.connect(hear)
	var pity := func(o: Beast) -> bool: return life.act_of(o) == Life.LOST
	expect(await until(func() -> bool: return nearest(pity) != null, 40.0), "кто-то потерялся")
	var b := nearest(pity)
	if b == null: return
	expect(cub(b), "это детёныш: %s" % life.kinds[kind_of(b)].name)
	stand(b.position, 2.6)
	expect(await until(func() -> bool: return got[0] == 0, 12.0), "подошёл спокойно, и он пошёл за мной")
	expect(life.led == life.id_of(b), "стрелка ведёт к его гнезду, %d м" % roundi(life.led_to.distance_to(w.position)))
	# перенести его нельзя, поэтому переносим только конец пути
	var from := b.position
	w.puppet = Vector4(0, 0.6, 0, 0)
	face(life.led_to)
	await wait(4.0)
	w.puppet = Vector4.ZERO
	await wait(1.0)
	expect(is_instance_valid(b) and b.position.distance_to(from) > 2.0 and b.position.distance_to(w.position) < 7.0, "идёт следом: прошёл %.1f м, до меня %.1f" % [b.position.distance_to(from), b.position.distance_to(w.position)])
	life.happened.disconnect(hear)


## Приводит большого друга к моему гнезду и садится на него.
func _saddle_up(kind: int) -> Beast:
	_behind(main.mine.home, Vector3(4, 0, 6))
	await wait(0.8)
	life._ask({plea = "old", kind = kind, own = 60, own2 = 200})
	var mine_ := func(o: Beast) -> bool: return o.kind == kind and life.is_friend(o) and o.is_ready()
	await until(func() -> bool: return nearest(mine_) != null, 25.0 if args.fauna == "check" else 200.0)
	var b := nearest(mine_)
	if b == null:
		print(">> друг не пришёл: ", kind)
		return null
	stand(b.position, 1.2 + b.body.frame().y * 0.5)
	main.camera.yaw = 2.6 + PI # вглубь берега
	await until(func() -> bool: return life.can_ride(b), 4.0)
	life._ask({plea = "ride", beast = life.id_of(b)})
	await until(func() -> bool: return w.steed == b, 3.0)
	await until(func() -> bool: return w._up >= 1.0, 5.0)
	print(">> верх спины над позвоночником %.2f, полуширина %.2f, наклон %.2f" % [b._crest, b._wide, b._lean])
	await wait(1.0)
	return b if w.steed == b else null


## Надписи над зверем на разном: labels. Снизу на небо, сверху на песок, над водой и ночью.
func _labels(b: Beast) -> void:
	life.set_process(false)
	var cam: Camera3D = main.camera
	cam.set_process(false)
	cam.fov = 40
	life.before = b
	for n in 4:
		main.weather.set_now([13.0, 13.0, 7.0, 0.5][n], 0)
		var at := b.position
		if n == 2: at = Vector3(-9, 0, 8)
		at.y = Land.height(at.x, at.z)
		var eye: Vector3 = at + [Vector3(1.6, 0.25, 2.4), Vector3(1.0, 5.0, 2.2), Vector3(5.0, 1.8, 2.0), Vector3(2.2, 1.1, 3.0)][n]
		eye.y = maxf(eye.y, Land.height(eye.x, eye.z) + 0.25)
		main.shore.arrive(eye)
		b.position = at
		main.hud.tell("Новый зверь: Хохлач", 9.0)
		life.asks[life.id_of(b)] = {sign = n % 3, left = 3.0}
		life.pulses[life.id_of(b)] = 0.6
		life._panel._sore[life.id_of(b)] = [60.0, 4.0]
		for k in 10:
			cam.look_at_from_position(eye, at + Vector3.UP * (0.9 if n == 0 else 0.4))
			await get_tree().process_frame
		await _snap("label%d" % n, 0)
	cam.set_process(true)
	life.set_process(true)


## Один зверь и разные седоки на нём: riders=0,3,5 это номера готовых тел.
func _riders(b: Beast, kind: String) -> void:
	w.puppet = Vector4.ZERO
	for who: String in args.riders.split(","):
		main.mine.body.preset(int(who))
		await bot.settle(main.mine)
		main.mine.remove_meta("sits")
		await wait(0.8)
		var cam: Camera3D = main.camera
		var a: float = w.yaw + float(args.get("turn", "1.25"))
		var eye := w.position + Vector3(sin(a), 0, cos(a)) * (2.4 + b.box().size.length() * 0.55)
		eye.y = maxf(Land.height(eye.x, eye.z), Land.water()) + 1.2
		cam.set_process(false)
		cam.fov = 40
		main.shore.arrive(eye)
		for k in 10: await get_tree().process_frame
		cam.look_at_from_position(eye, w.position + Vector3.UP * b.body.frame().z * 0.85)
		await _snap("r%s_%s" % [kind, who], 0)
		cam.set_process(true)
	life.get_off()
	main.mine.body.preset(0)
	await bot.settle(main.mine)
	await wait(1.0)


## Верхом: сел, проехал, зверь ударил по слову, слез.
func ride() -> void:
	for kind: int in [2, 5]:
		var b := await _saddle_up(kind)
		var name_: String = life.kinds[kind].name
		expect(b != null, "%s повёз" % name_)
		if b == null: continue
		var from := w.position
		var worst := 0.0
		var low := INF
		w.puppet = Vector4(0, 1, 0, 0)
		var t := 0.0
		while t < 2.5 and w.steed:
			await get_tree().process_frame
			t += get_process_delta_time()
			worst = maxf(worst, Vector2(b.position.x - w.position.x, b.position.z - w.position.z).length())
			low = minf(low, main.mine.position.y - b.position.y)
		w.puppet = Vector4.ZERO
		expect(w.steed == b and from.distance_to(w.position) > 2.0 and worst < 0.02 and low > 0.5 * b.body.frame().z, "%s везёт: %.1f м, отстал на %.3f м, седок на высоте %.2f м, спина %.2f м" % [name_, from.distance_to(w.position), worst, low, b.body.frame().z])
		var hit := [0]
		var hear := func(d: Dictionary) -> void: if d.deed == "swing" and d.who == 10 + life.id_of(b): hit[0] += 1
		life.happened.connect(hear)
		main.strikes.press(true)
		await wait(1.0)
		main.strikes.press(false)
		life.happened.disconnect(hear)
		expect(hit[0] > 0, "%s бьёт по слову" % name_)
		await key(KEY_E)
		await wait(1.2)
		expect(w.steed == null and absf(main.mine.position.y - w.position.y) < 0.2 and w.position.distance_to(b.position) < 4.0 and life.act_of(b) != Life.RIDDEN, "слез: на земле, рядом, снова сам")


## Кадр со стороны: камера в `far` метрах от места, туда, где её не заслоняют стволы.
func _pic(name_: String, look: Vector3, far: float, tall := 1.3, up := 0.35, fov := 40.0) -> void:
	var cam: Camera3D = main.camera
	cam.set_process(false)
	cam.fov = fov
	cam.attributes.dof_blur_far_enabled = false
	var space := main.get_world_3d().direct_space_state as PhysicsDirectSpaceState3D
	var best := -INF
	var eye := Vector3.ZERO
	for k in 32:
		var at := look + Vector3(sin(k * TAU / 32), 0, cos(k * TAU / 32)) * far
		at.y = maxf(Land.height(at.x, at.z), Land.water()) + tall
		var score := -4.0 * Land.grass(at.lerp(look, 0.5).x, at.lerp(look, 0.5).z) + clampf(at.y - look.y, -1.0, 2.0)
		for a in 7:
			var ray := (look - at).rotated(Vector3.UP, (a - 3) * 0.10)
			if not space.intersect_ray(PhysicsRayQueryParameters3D.create(at, at + ray * 1.1 + Vector3.UP * 0.5)).is_empty(): score -= 2.0
		if score > best:
			best = score
			eye = at
	cam.look_at_from_position(eye, look + Vector3.UP * up)
	main.shore.arrive(eye)
	for i in 20: await get_tree().process_frame
	cam.look_at_from_position(eye, look + Vector3.UP * up)
	await _snap(name_, 0)
	cam.set_process(true)


## Кадры новых встреч: tools/robot.sh fauna=папка look=corpse,cub,coats,dig [kind=4]
func _look() -> void:
	DirAccess.make_dir_recursive_absolute(args.fauna)
	get_viewport().disable_3d = true
	main.go(true)
	w.puppet = Vector4.ZERO
	main.hud._keys_left = 0.0
	args.every = "1"
	for what: String in args.look.split(","):
		get_viewport().disable_3d = true
		main.weather.set_now(float(args.get("hour", "9.5")), 0)
		main.mine.visible = true
		match what:
			"corpse":
				var kind := int(args.get("kind", "4"))
				main.mine.visible = false
				main.hud.visible = false
				await visit(kind)
				var b := nearest(func(o: Beast) -> bool: return kind_of(o) == kind and not cub(o))
				life._wild.urge(false, false, life.id_of(b))
				await until(func() -> bool: return life._dead.size() > 0, 6.0)
				await wait(1.5)
				await _pic("corpse", b.position, 3.4)
				var at := b.position
				var id: int = life._dead.keys()[0]
				for i in 20:
					if life._dead.is_empty(): break
					stand(at, 1.2)
					life._ask({plea = "eat", food = id})
					await wait(0.5)
				await wait(1.5)
				await _pic("ribs", at, 3.4)
				main.hud.visible = true
			"cub":
				await lost_cub()
				var b: Beast = life.beasts.get(life.led)
				if b: await _pic("cub", b.position.lerp(w.position, 0.5), 4.6)
				if b and "labels" in args: await _labels(b)
			"ride":
				for kind: String in args.get("pal", "2,5,1").split(","):
					var b := await _saddle_up(int(kind))
					if b == null: continue
					if "riders" in args:
						await _riders(b, kind)
						continue
					w.puppet = Vector4(0, 1, 0, 0)
					await wait(1.6)
					main.weather.set_now(float(args.get("hour", "9.5")), 0)
					w.puppet = Vector4.ZERO
					await wait(0.8)
					var cam: Camera3D = main.camera
					for n in 2:
						var a: float = w.yaw + [1.1, 2.4][n]
						var eye := w.position + Vector3(sin(a), 0, cos(a)) * (2.6 + b.box().size.length() * 0.6)
						eye.y = maxf(Land.height(eye.x, eye.z), Land.water()) + 1.3
						cam.set_process(false)
						cam.fov = 40
						main.shore.arrive(eye)
						for k in 14: await get_tree().process_frame
						cam.look_at_from_position(eye, w.position + Vector3.UP * b.body.frame().z * 0.75)
						await _snap("ride%s%s" % [kind, "ab"[n]], 0)
						cam.set_process(true)
					life.get_off()
					await wait(1.0)
			"coats":
				# четверо одного вида в ряд, у каждого свой окрас
				main.mine.visible = false
				main.hud.visible = false
				life.set_process(false)
				for b: Beast in life.beasts.values(): b.visible = false
				var row: Array[Beast] = []
				for n in 4:
					var b := Beast.make(int(args.get("kind", "0")), false)
					life.add_child(b)
					b.own(100, [100, 1, 4, 6][n])
					row.append(b)
				while row.any(func(b: Beast) -> bool: return not b.breed.ready):
					Beast.tend()
					await get_tree().process_frame
				var mid := Vector3(-2, 0, 15)
				for i in 40:
					for n in 4:
						var p := mid + Vector3((n - 1.5) * 1.35, 0, 0.3 * (n % 2))
						p.y = Land.height(p.x, p.z)
						row[n].drive(0.04, p, 0.35, Vector3.ZERO)
					await get_tree().process_frame
				mid.y = Land.height(mid.x, mid.z)
				var cam: Camera3D = main.camera
				cam.set_process(false)
				cam.fov = 36
				cam.look_at_from_position(mid + Vector3(1.4, 1.2, 6.2), mid + Vector3.UP * 0.5)
				main.shore.arrive(mid)
				for i in 20:
					for b in row: b.drive(0.04, b.position, 0.35, Vector3.ZERO)
					await get_tree().process_frame
				await _snap("coats", 0)
				for b in row: b.queue_free()
				main.hud.visible = true
				life.set_process(true)
				cam.set_process(true)
			"dig":
				_behind(main.mine.home, Vector3(4, 0, 6))
				await wait(1.0)
				life._ask({plea = "old", kind = int(args.get("pal", "0")), own = 90, own2 = 200})
				await wait(6.0)
				life._wild.urge(false, true, -1)
				var hit := [{}]
				life.happened.connect(func(d: Dictionary) -> void: if d.deed == "dug": hit[0] = d)
				await until(func() -> bool: return not hit[0].is_empty(), 25.0)
				await wait(0.5)
				if hit[0] and life.beasts.has(hit[0].beast): await _pic("dig", life.beasts[hit[0].beast].position.lerp(w.position, 0.45), 4.4)
