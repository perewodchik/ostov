extends Node
# Мелкая живность.
#   tools/robot.sh critters=check                       ходит зверем к стайке, к крабам, по лугу и ночью у лагуны, без картинки
#   tools/robot.sh critters=папка at=x,z see=gull [far=3 high=0.5 fov=35 wait=12 sky=час/погода strip=1 every=2 scare=0 bald=1 turn=0 walk=2.5 who=0]
#     кадр с ближайшей птицей (gull, wader, finch), крабом (crab, burrow), лягушкой (frog), рыбёшкой (fry), бабочкой (butterfly), стрекозой (dragonfly),
#     кузнечиком (hopper) или светлячком (firefly). flush=сек: вспугнуть всех заранее, fly=1: искать летящую, down=1: сидящую. scare=N: на N-м кадре полосы рядом рычат
const NAMES := ["gull", "wader", "finch", "crab", "burrow", "frog", "fry", "butterfly", "dragonfly", "hopper", "firefly"]
var main: Node3D
var args := {}
var bad := 0
var spent := 0
var steps := 0
var most: Array[int] = [] # самые долгие кадры, первая секунда на новом месте не в счёт
var warm := 0


func _say(good: bool, what: String) -> void:
	print("верно   " if good else "НЕВЕРНО ", what)
	bad += int(not good)


## Где кто этого вида: [место, на земле ли].
func _who(kind: int) -> Array:
	var out := []
	for c: Vector4 in main.critters.life.census():
		var on := c.w < 0.0
		if int(-c.w - 1.0 if on else c.w) == kind: out.append([Vector3(c.x, c.y, c.z), on])
	return out


func _step(n: int, watch := true) -> void:
	for i in n:
		var t := Time.get_ticks_usec()
		main.critters.tick(1.0 / 60.0)
		t = Time.get_ticks_usec() - t
		if watch:
			spent += t
			steps += 1
			warm += 1
			if warm > 60: most.append(t)
		if i % 30 == 0: await get_tree().physics_frame


func _eye(at: Vector3, to: Vector3) -> void:
	main.camera.look_at_from_position(at, to)


## Зверь идёт к месту и встаёт: `gone` спрашивают на каждом шаге, ответ это сколько метров оставалось.
func _walk_to(goal: Vector3, pace: float, gone: Callable) -> float:
	var v: CreatureView = main.mine
	for i in 900:
		var to := goal - v.position
		to.y = 0
		if gone.call(): return to.length()
		if to.length() < 0.2: return 0.0
		var p := v.position + to.normalized() * pace / 60.0
		p.y = Land.height(p.x, p.z)
		v.position = p
		await _step(1)
		if i % 20 == 0: await get_tree().physics_frame
	return -1.0


## Все, кто стоит: на земле или на камне, не под ними и не внутри.
func _sound(where: String) -> void:
	var space := main.get_world_3d().direct_space_state
	var deep := 0
	var stuck := 0
	var many := 0
	for kind in NAMES.size():
		for w: Array in _who(kind):
			var p: Vector3 = w[0]
			many += 1
			if kind != Critters.FRY and kind != Critters.CRAB and p.y < Land.height(p.x, p.z) - 0.03:
				deep += 1
				print(">> под землёй ", NAMES[kind], " ", p, " земля ", Land.height(p.x, p.z), " стоит ", w[1])
			if kind in [Critters.GULL, Critters.WADER, Critters.FINCH] and w[1]:
				# сверху до стоп ничего нет: значит, стоит не внутри камня и не в стволе
				var ray := PhysicsRayQueryParameters3D.create(p + Vector3.UP * 4.0, p + Vector3.UP * 0.05, 1 | 4 | Hull.TREE)
				if space.intersect_ray(ray):
					stuck += 1
					print(">> в твёрдом ", NAMES[kind], " ", p, " земля ", Land.height(p.x, p.z))
	_say(deep == 0 and stuck == 0, "%s: живых %d, под землёй %d, в твёрдом %d" % [where, many, deep, stuck])


func _check() -> void:
	main.set_process(false)
	main.critters.set_process(false)
	main.walk.set_process(false)
	main.weather.set_process(false)
	main.camera.set_process(false)
	var v: CreatureView = main.mine
	while not v.body.settled(): await get_tree().process_frame
	v.set_process(false)
	main.critters.life.sow(11)
	var sites := Land.sites()
	for name_: String in ["лагуна", "мангры", "луг", "лес", "мыс", "водопад"]:
		var mid: Vector3 = sites[name_][0]
		mid.y = maxf(mid.y, Land.water())
		main.shore.arrive(mid)
		await get_tree().physics_frame
		v.position = mid + Vector3(0, 60, 0) # пока никто не мешает
		_eye(mid + Vector3(0, 2.5, 0), mid + Vector3(-8, 0.5, 3))
		warm = 0
		await _step(900)
		await _sound(name_)
		var line := []
		for k in NAMES.size(): line.append("%s %d" % [NAMES[k], _who(k).size()])
		print(">> ", name_, ": ", ", ".join(line))
	# к стайке: подходит шагом, и она взлетает раньше, чем он дойдёт
	var lagoon: Vector3 = sites["лагуна"][0]
	main.shore.arrive(lagoon)
	main.critters.life.sow(12)
	warm = 0
	_eye(lagoon + Vector3(0, 2.5, 0), lagoon + Vector3(-8, 0.5, 3))
	v.position = lagoon + Vector3(0, 60, 0)
	await _step(400)
	var sat := _who(Critters.GULL).filter(func(w: Array) -> bool: return w[1])
	_say(sat.size() >= 5, "на песке сидит чаек: %d" % sat.size())
	if sat.size():
		var goal: Vector3 = sat[0][0]
		v.position = goal + (lagoon - goal).normalized() * 16.0
		v.position.y = Land.height(v.position.x, v.position.z)
		await _step(2)
		var near := func() -> int: return _who(Critters.GULL).filter(func(w: Array) -> bool: return w[1] and w[0].distance_to(goal) < 5.0).size()
		var had: int = near.call()
		var left := await _walk_to(goal, 1.6, func() -> bool: return near.call() < had)
		_say(left > 3.0 and left < 13.0, "первая взлетела, когда до неё оставалось %.1f м" % left)
		await _step(110)
		_say(near.call() == 0, "через две секунды из стайки на месте %d из %d" % [near.call(), had])
		v.position.y += 60.0
		await _step(1500)
		_say(_who(Critters.GULL).filter(func(w: Array) -> bool: return w[1]).size() > 0, "потом снова сели: %d" % _who(Critters.GULL).filter(func(w: Array) -> bool: return w[1]).size())
		# рык издали
		var calm := _who(Critters.GULL).filter(func(w: Array) -> bool: return w[1])
		if calm.size():
			main.critters.alarm(calm[0][0] + Vector3(12, 0, 0), 26.0)
			await _step(60)
			var still := _who(Critters.GULL).filter(func(w: Array) -> bool: return w[1] and w[0].distance_to(calm[0][0]) < 4.0).size()
			_say(still == 0, "после рыка в 12 м на месте %d" % still)
	# крабы на иле
	var mud: Vector3 = sites["мангры"][0]
	main.shore.arrive(mud)
	_eye(mud + Vector3(0, 2.5, 0), mud + Vector3(-8, 0.5, 3))
	v.position = mud + Vector3(0, 60, 0)
	warm = 0
	await _step(500)
	var out := _who(Critters.CRAB).filter(func(w: Array) -> bool: return w[1])
	_say(out.size() >= 5, "крабов снаружи: %d" % out.size())
	if out.size():
		var goal: Vector3 = out[0][0]
		v.position = goal + Vector3(9, 0, 0)
		var near := func() -> int: return _who(Critters.CRAB).filter(func(w: Array) -> bool: return w[1] and w[0].distance_to(goal) < 2.6).size()
		await _walk_to(goal, 1.6, func() -> bool: return false)
		await _step(40)
		_say(near.call() == 0, "зверь у норок, снаружи рядом с ним крабов: %d" % near.call())
		v.position.y += 60.0
		await _step(1300)
		_say(near.call() > 0, "ушёл, и они вылезли: %d" % near.call())
	# ночь у лагуны
	main.weather.set_now(23.5, 0)
	main.shore.arrive(lagoon)
	_eye(lagoon + Vector3(0, 2.0, 0), lagoon + Vector3(-8, 0.5, 3))
	await _step(400)
	_say(_who(Critters.FIREFLY).size() > 10 and _who(Critters.BUTTERFLY).is_empty(), "ночью светлячков %d, бабочек %d" % [_who(Critters.FIREFLY).size(), _who(Critters.BUTTERFLY).size()])
	main.weather.set_now(12.0, 2)
	await _step(500)
	_say(_who(Critters.FIREFLY).is_empty() and _who(Critters.BUTTERFLY).is_empty() and _who(Critters.DRAGONFLY).is_empty(), "в дождь насекомых нет")
	var all := 0
	for n: MultiMeshInstance3D in main.critters.nodes:
		var a := n.multimesh.mesh.surface_get_arrays(0)
		var one: int = (a[Mesh.ARRAY_INDEX].size() if a[Mesh.ARRAY_INDEX] else a[Mesh.ARRAY_VERTEX].size()) / 3
		all += one * n.multimesh.instance_count
		print(">> ", NAMES[main.critters.nodes.find(n)], ": треугольников ", one, " на ", n.multimesh.instance_count)
	print(">> всего, если все сразу: ", all)
	var ms := spent / 1000.0 / steps
	most.sort()
	_say(ms < 0.7, "вся живность стоит %.3f мс на кадр в среднем, 99 кадров из ста до %.2f мс, хуже всего %.2f мс, кадров %d" % [ms, most[most.size() * 99 / 100] / 1000.0, most[-1] / 1000.0, steps])
	print("ИТОГ: неверного ", bad)
	get_tree().quit(mini(bad, 1))


func _ready() -> void:
	if args.critters == "check":
		_check()
		return
	DirAccess.make_dir_recursive_absolute(args.critters)
	RenderingServer.render_loop_enabled = false
	main.hud.visible = false
	main.set_process(false)
	main.critters.set_process(false)
	main.walk.set_process(false)
	var c: Orbit = main.camera
	c.set_process(false)
	c.attributes.dof_blur_far_enabled = false
	c.h_offset = 0.0
	c.v_offset = 0.0
	main.shore.grade(int(args.get("grade", "2")))
	main._studio(false)
	main.critters.visible = true
	main.mine.visible = false
	main.critters.life.sow(int(args.get("seed", "5")))
	if "sky" in args: main.weather.set_now(float(args.sky.get_slice("/", 0)), int(args.sky.get_slice("/", 1)))
	c.fov = float(args.get("fov", "35"))
	var shot := 0
	for spot: String in args.get("at", "0,0").split(";"):
		var n := spot.split_floats(",")
		var mid := Vector3(n[0], maxf(Land.height(n[0], n[1]), Land.water()) + 1.6, n[1])
		c.look_at_from_position(mid, mid + Vector3(-5, -1, 3))
		main.shore.arrive(mid)
		await get_tree().physics_frame
		await _step(int(float(args.get("wait", "8")) * 60.0))
		if "flush" in args:
			# вспугнуть всех и снимать через столько секунд
			main.critters.alarm(mid, 90.0)
			await _step(int(float(args.flush) * 60.0))
		var sees: PackedStringArray = args.get("see", "gull").split(",")
		var looked := -1
		for see in sees:
			looked += 1
			var kind := NAMES.find(see)
			var all := _who(kind)
			if "fly" in args: all = all.filter(func(w: Array) -> bool: return not w[1])
			if "down" in args: all = all.filter(func(w: Array) -> bool: return w[1])
			if all.is_empty():
				print(">> нет никого: ", see, " у ", spot)
				continue
			# лучше всего там, где их много
			all.sort_custom(func(a: Array, b: Array) -> bool: return a[0].distance_to(mid) < b[0].distance_to(mid))
			var goal: Vector3 = all[0][0]
			var far := float(args.get("far", str([1.3, 2.4, 0.55, 0.6, 0.8, 0.5, 1.0, 0.45, 0.45, 0.4, 5.0][kind])))
			var a := float((args.get("turn", "0.6") as String).get_slice("/", mini(looked, (args.get("turn", "0.6") as String).count("/")))) + atan2(mid.x - goal.x, mid.z - goal.z)
			var from := goal + Vector3(sin(a), 0, cos(a)) * far
			from.y = maxf(maxf(Land.height(from.x, from.z), Land.water()) + 0.12, goal.y + float(args.get("high", str(far * 0.3))))
			c.look_at_from_position(from, goal + Vector3.UP * float(args.get("up", str([0.12, 0.5, 0.05, 0.03, 0.0, 0.03, 0.0, 0.0, 0.0, 0.0, 0.3][kind]))))
			main.shore.arrive(from)
			if "bald" in args: main.shore.valley.bald()
			var strip := int(args.get("strip", "1"))
			var v: CreatureView = main.mine
			var way := goal - from
			way.y = 0
			if "walk" in args:
				# зверь выходит из-за камеры и идёт прямо на них: walk=скорость
				v.body.preset(int(args.get("who", "0")))
				v.visible = true
				while not v.body.settled(): await get_tree().process_frame
				v.position = goal - way.normalized().rotated(Vector3.UP, float(args.get("side", "0.5"))) * float(args.get("start", "11"))
				way = goal - v.position
				way.y = 0
			for i in strip:
				if i == int(args.get("scare", "-1")): main.critters.alarm(from, 30.0)
				for k in int(args.get("every", "2")):
					if "walk" in args:
						var vel := way.normalized() * float(args.walk)
						var p := v.position + vel / 60.0
						p.y = Land.height(p.x, p.z)
						v.stride(1.0 / 60.0, p, atan2(way.x, way.z), vel, false)
						main.shore.trample([v.footing()] as Array[PackedVector4Array])
					main.critters.tick(1.0 / 60.0)
				if "follow" in args:
					all = _who(kind)
					var best: Vector3 = goal
					var d := INF
					for w: Array in all:
						if w[0].distance_to(goal) < d:
							d = w[0].distance_to(goal)
							best = w[0]
					goal = best
					c.look_at(goal + Vector3.UP * float(args.get("up", str([0.12, 0.5, 0.05, 0.03, 0.0, 0.03, 0.0, 0.0, 0.0, 0.0, 0.3][kind]))))
				RenderingServer.render_loop_enabled = true
				for k in int(args.get("frames", "4")) if i == 0 or strip == 1 else int(args.get("soft", "1")): await get_tree().process_frame
				await RenderingServer.frame_post_draw
				get_viewport().get_texture().get_image().save_jpg("%s/%s%02d%s.jpg" % [args.critters, see, shot * 10 + looked if sees.count(see) > 1 else shot, "" if strip == 1 else "_%03d" % i], 0.92)
				RenderingServer.render_loop_enabled = strip == 1
				RenderingServer.render_loop_enabled = false
			print("кадр ", see, " ", shot, " где ", goal.snapped(Vector3.ONE * 0.1))
		shot += 1
	get_tree().quit()
