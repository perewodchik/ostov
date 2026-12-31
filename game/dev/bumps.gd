extends Node
# Физика: зверь с разбега бьётся во все большие камни и стволы с разных сторон, ползёт по склонам, толкается с соседом.
#   tools/robot.sh bumps=rocks|trees|odd|pair [who=p1] [ways=8]

var main: Node3D
var args := {}
var bot: Node
var w: Walk
var b: Sculptor
var bad := 0


func expect(ok: bool, what: String) -> void:
	print("верно   " if ok else "НЕВЕРНО ", what)
	bad += int(not ok)


func _ready() -> void:
	bot = get_parent()
	w = main.walk
	if args.bumps == "look":
		_plain()
	b = main.mine.body
	await _wear(args.get("who", "p1").get_slice("+", 0))
	main.go(true)
	await get_tree().process_frame
	await get_tree().process_frame
	match args.bumps:
		"rocks": await _all(_rocks(), int(args.get("ways", "8")))
		"trees": await _all(_trees(), int(args.get("ways", "4")))
		"woods": await _all(_woods(), int(args.get("ways", "4")))
		"odd": await _odd()
		"pair": await _pair()
		"one": await _one()
		"cost": await _cost()
		"hills": await _hills()
		"top": await _top()
		"water": await _water()
		"over": await _over()
		"beat": await _beat()
		"film": await _film()
		"look":
			for who: String in args.get("who", "p1").split("+"):
				await _wear(who)
				await _look(who)
	print("ИТОГ: ", "всё верно" if bad == 0 else "ошибок %d" % bad)
	get_tree().quit(bad)


func _wear(who: String) -> void:
	if who.begins_with("p"):
		b.preset(int(who.substr(1)))
	elif who.begins_with("b"):
		b.show(FileAccess.get_file_as_bytes("/tmp/zver%s" % who.substr(1)))
	else:
		b.surprise(int(who.substr(1)))
	await bot.settle(main.mine)


func _rocks() -> Array:
	var out := []
	for s: Array in Land.stones():
		if s[1].x >= 0.7:
			out.append([s[0], s[1].x * 0.6, "камень"])
	# камней в долине сотни: берём каждый такой-то, чтобы проверка кончалась
	var step := maxi(1, out.size() / int(args.get("many", "60")))
	return range(0, out.size(), step).map(func(i: int) -> Array: return out[i])


## Большие стволы: лес, мангры, поваленные и великан. У каждого первая капсула это сам ствол.
func _woods() -> Array:
	var out := []
	# only=giant: только великан
	for t: PackedFloat32Array in ([Land.giant_solid().slice(0, 35)] if args.get("only") == "giant" else [Land.wood(), Land.giant_solid().slice(0, 35)]):
		for k in range(0, t.size(), 7):
			if t[k + 6] > 0.2: out.append([Vector3(t[k], Land.height(t[k], t[k + 2]), t[k + 2]), t[k + 6] + 0.4, "ствол"])
	var step := maxi(1, out.size() / int(args.get("many", "60")))
	return range(0, out.size(), step).map(func(i: int) -> Array: return out[i])


func _trees() -> Array:
	var t := Land.trunks()
	var out := []
	for k in range(0, t.size(), 21):
		var at := Vector3(t[k], t[k + 1], t[k + 2])
		if at.length() < 48.0:
			out.append([at, 0.3, "ствол"])
	return out.slice(0, int(args.get("many", "60")))


## Бежит `sec` секунд в сторону `way` и отдаёт самое глубокое проникновение и дрожь на месте.
func _go(way: float, sec: float, dash := 1.0, seen := {}) -> Dictionary:
	var left := sec
	var was := w.position
	var yaw := w.yaw
	while left > 0.0:
		main.camera.yaw = way + PI
		main.camera._idle = -99.0
		w.puppet = Vector4(0, 1, dash, 0) if dash >= 0.0 else Vector4.ZERO
		await get_tree().process_frame
		var dt := get_process_delta_time()
		left -= dt
		var d := deep()
		if d > seen.get("deep", 0.0):
			seen.deep = d
			seen.where = w.position
		if left < 0.3:
			seen.shake = maxf(seen.get("shake", 0.0), absf(angle_difference(yaw, w.yaw)) / dt)
		seen.fast = maxf(seen.get("fast", 0.0), w.position.distance_to(was) / dt)
		was = w.position
		yaw = w.yaw
	return seen


## Насколько тело сейчас внутри твёрдого.
func deep() -> float:
	var h := w.hull
	var most := 0.0
	var turn := Basis(Vector3.UP, w.yaw)
	var space := w.get_world_3d().direct_space_state
	for c: Array in h.bones:
		var t := h._touch(space, w.position + turn * c[0], w.position + turn * c[1], c[2] * h.slim)
		if t:
			most = maxf(most, t.deep)
	return most


func _all(what: Array, ways: int) -> void:
	var worst := {}
	var stuck := 0
	var runs := 0
	var sunk := 0
	var t0 := Time.get_ticks_msec()
	var reach := w.hull.reach
	for r: Array in what:
		if (r[0] as Vector3).length() > 48.0: main.shore.arrive(r[0])
		for k in ways:
			var a := TAU * k / ways + 0.2
			var from: Vector3 = r[0] + Vector3(sin(a), 0, cos(a)) * (r[1] + reach + 1.2)
			from.y = Land.height(from.x, from.z)
			if from.y < Land.water() - 0.6 * b.frame().y or (r[0] as Vector3).length() < 48.0 and Vector2(from.x + 1.0, from.z + 4.0).length() > 50.0:
				continue
			w.start(from, a + PI)
			w.hull.at = from
			# поза успевает лечь на склон, и только потом бежит
			await _go(a + PI, 0.4, -1.0)
			var over := w.get_world_3d().direct_space_state.intersect_ray(PhysicsRayQueryParameters3D.create(from + Vector3.UP * 6.0, from + Vector3.UP * 0.35, 1))
			if deep() > 0.0 or over:
				continue # здесь уже стоит другой камень
			runs += 1
			var seen := await _go(a + PI + 0.12 * (k % 3 - 1), 1.1)
			if seen.get("deep", 0.0) > 0.05:
				sunk += 1
				if sunk < 6: print(">> ", r[2], " ", (r[0] as Vector3).snapped(Vector3.ONE * 0.1), " сторона ", k, " глубоко ", snappedf(seen.deep, 0.01), " место ", seen.where)
			worst.deep = maxf(worst.get("deep", 0.0), seen.get("deep", 0.0))
			worst.shake = maxf(worst.get("shake", 0.0), seen.get("shake", 0.0))
			worst.fast = maxf(worst.get("fast", 0.0), seen.get("fast", 0.0))
			var here := w.position
			await _go(a, 1.5)
			# назад может не пускать соседний камень: застрял тот, кому не выйти ни в одну сторону
			for turn: float in [PI * 0.5, -PI * 0.5, PI]:
				if Vector2(w.position.x - here.x, w.position.z - here.z).length() < 0.5:
					await _go(a + turn, 0.9)
			if Vector2(w.position.x - here.x, w.position.z - here.z).length() < 0.5:
				stuck += 1
				if stuck < 6: print(">> застрял у ", r[2], " ", (r[0] as Vector3).snapped(Vector3.ONE * 0.1), " сторона ", k, " место ", w.position, " было ", here)
	print(">> забегов ", runs, ", мс на забег ", (Time.get_ticks_msec() - t0) / maxi(runs, 1), " дрожь ", snappedf(worst.get("shake", 0.0), 0.1), " рад/с, быстрее всего ", snappedf(worst.get("fast", 0.0), 0.1), " из ", snappedf(b.paces().z, 0.1))
	# на медленном компьютере за кадр проходит больше, там мелкие огрехи простительны
	var slow := get_process_delta_time() > 0.03
	expect(sunk * (12 if slow else 50) <= runs and worst.get("deep", 0.0) < (0.20 if slow else 0.15), "тело не входит в твёрдое: глубже всего %.0f мм, забегов глубже 5 см %d из %d" % [worst.get("deep", 0.0) * 1000.0, sunk, runs])
	expect(stuck == 0, "отовсюду выходит: застрял %d раз" % stuck)


## Странные тела: каждое должно слушаться.
func _odd() -> void:
	for i in int(args.get("many", "16")):
		await _wear("s%d" % i if i < 24 else "p0")
		w.start(Shore.place(0), 0.0)
		await _go(0.0, 1.2, 0.0)
		var seen := await _go(0.0, 0.8, 1.0)
		var here := w.position
		await _go(PI, 1.6, 0.0)
		var back := here.z - w.position.z
		var s := b.stance()
		var h := b.heft(0.0, 0.0)
		expect(absf(angle_difference(w.yaw, PI)) < 0.3 and back > 0.4 and is_finite(w.position.y), "s%d %.0f кг: рывок %.1f м/с, разворот, назад %.1f м; лежит %.2f, разгон %.2f, поворот %.2f" % [i, b.measures().z, seen.fast, back, s.w, h.x, h.y])


## Высокий зверь проходит над камнем, который ниже его брюха, а туловище камня не касается.
func _over() -> void:
	for who: String in args.get("who", "s3").split("+"):
		await _wear(who)
		await _go(0.0, 0.2, -1.0)
		var clear := b.clear()
		var runs := 0
		var stuck := 0
		var most := 0
		for r in main.shore.boulders:
			if r.high > clear or r.high < 0.35:
				continue
			most += 1
			for k in 3:
				var a := TAU * k / 3.0 + 0.4
				var at: Vector3 = r.body.position
				var far: float = w.hull.reach + 1.6
				var from := at + Vector3(sin(a), 0, cos(a)) * far
				var to := at - Vector3(sin(a), 0, cos(a)) * far
				from.y = Land.height(from.x, from.z)
				if minf(from.y, Land.height(to.x, to.z)) < Land.water() - 0.3 or Vector2(from.x + 1.0, from.z + 4.0).length() > 48.0 or Vector2(to.x + 1.0, to.z + 4.0).length() > 48.0:
					continue
				w.start(from, a + PI)
				w.hull.at = from
				await _go(a + PI, 0.3, -1.0)
				# соседний камень или ствол повыше на пути: он и должен не пускать
				var way := PhysicsShapeQueryParameters3D.new()
				var ball := SphereShape3D.new()
				ball.radius = w.hull.reach * 0.6 + 0.3
				way.shape = ball
				way.collision_mask = Hull.SOLID
				way.exclude = w.hull._ask.exclude
				var free := true
				for i in 9:
					way.transform.origin = from.lerp(to, i / 8.0) + Vector3.UP * 0.8
					free = free and w.get_world_3d().direct_space_state.intersect_shape(way, 1).is_empty()
				if not free:
					continue
				runs += 1
				var sec := 2.0 * far / maxf(b.paces().y * 0.45, 0.4)
				var t := 0.0
				var done := false
				while t < sec and not done:
					await _go(a + PI, 0.1, 0.0)
					t += 0.1
					done = (w.position - at).dot(from - at) < -0.4 * (from - at).length()
				if not done:
					stuck += 1
					if stuck < 5: print(">> не прошёл над камнем высотой ", snappedf(r.high, 0.01), " ", at.snapped(Vector3.ONE * 0.1), " сторона ", k, " место ", w.position)
		print(">> ", who, " бедро ", snappedf(b.frame().y, 0.01), " просвет ", snappedf(clear, 0.01), " камней ниже брюха ", most)
		if runs:
			expect(stuck == 0, "%s: прошёл над камнями %d раз из %d" % [who, runs - stuck, runs])


## Бьёт, получает и падает где попало: под землёй не оказывается ни середина, ни позвонок, ни морда.
func _beat() -> void:
	seed(7)
	for who: String in args.get("who", "p0+p1+p2+s3+s5").split("+"):
		await _wear(who)
		var deepest := 0.0
		var body_deep := 0.0
		for k in int(args.get("many", "40")):
			var at := Vector3(randf_range(-6, 34), 0, randf_range(-26, 20))
			at.y = Land.height(at.x, at.z)
			if at.y < Land.water() - 0.2: continue
			w.start(at, randf() * TAU)
			w.hull.at = at
			await _go(w.yaw, 0.15, -1.0)
			if deep() > 0.0: continue
			for hit in 3:
				b.hit_out(hit + k, Vector2(randf_range(-1, 1), randf_range(0.0, 2.0)))
				var a := randf() * TAU
				w.shove(Vector3(sin(a) * 9.0, randf_range(-6.0, 6.0), cos(a) * 9.0))
				b.jolt(Vector3(sin(a), 0, cos(a)), 1.0)
				w.puppet = Vector4(0, 1, float(k % 2), float(hit == 1))
				for i in 22:
					await get_tree().process_frame
					deepest = maxf(deepest, Land.height(w.position.x, w.position.z) - w.position.y)
					var n := b.nodes()
					var g := b.sections()
					for j in n.size():
						var p: Vector3 = main.mine.global_transform * n[j]
						body_deep = maxf(body_deep, Land.height(p.x, p.z) - p.y + g[j].y * 0.8)
		expect(deepest < 0.07 and body_deep < 0.12, "%s: под землю не ушёл: стопы на %.0f мм, тело на %.0f мм" % [who, deepest * 1000.0, body_deep * 1000.0])


## Двое: каждый двигает только себя, а другого видит с опозданием, как по сети. Кто кого сдвинет.
func _pair() -> void:
	var v := CreatureView.new()
	main.add_child(v)
	var w2 := Walk.new()
	w2.view = v
	w2.camera = main.camera
	main.add_child(w2)
	var ghosts: Array[Hull] = [Hull.new(), Hull.new()]
	var past: Array[Array] = [[], []]
	var late := float(args.get("late", "0.16"))
	w.others = func() -> Array[Hull]: return [ghosts[1]] as Array[Hull]
	w2.others = func() -> Array[Hull]: return [ghosts[0]] as Array[Hull]
	var gone := {}
	for who: Array in [["p2", "p0"], ["p0", "p2"], ["p1", "p1"], ["s1", "p0"]]:
		for part: Array in [[main.mine, who[0]], [v, who[1]]]:
			if part[1].begins_with("p"): part[0].body.preset(int(part[1].substr(1)))
			else: part[0].body.surprise(int(part[1].substr(1)))
			await bot.settle(part[0])
		for how in ["лоб в бок", "бок о бок"]:
			var yaw2 := PI * 0.5 if how == "лоб в бок" else 0.0
			var gap := 3.2 if how == "лоб в бок" else 0.0
			w.start(Vector3(0.5, Land.height(0.5, 0.5), 0.5), 0.0)
			var at2 := Vector3(0.5 + (0.0 if gap else 0.25), 0, 0.5 + gap)
			at2.y = Land.height(at2.x, at2.z)
			w2.start(at2, yaw2)
			w2.puppet = Vector4.ZERO
			var t := 0.0
			var most := 0.0
			var jerk := [0.0, 0.0]
			var seen_at := [Vector3.ZERO, Vector3.ZERO]
			for q in 2:
				past[q].clear()
				ghosts[q].nudge = Vector3.ZERO
			while t < 2.2:
				main.camera.yaw = PI
				main.camera._idle = -99.0
				w.puppet = Vector4(0, 1, 0, 0) if gap else Vector4.ZERO
				var pair := [w, w2]
				for q in 2:
					past[q].append([t, pair[q].position, pair[q].yaw, pair[q].velocity])
					while past[q].size() > 1 and past[q][1][0] <= t - late: past[q].pop_front()
					var h: Hull = ghosts[q]
					h.shape(pair[q].view.body)
					h.at = past[q][0][1] + h.calm(get_process_delta_time())
					h.yaw = past[q][0][2]
					h.vel = past[q][0][3]
				await get_tree().process_frame
				t += get_process_delta_time()
				# что видит каждый у себя на экране: себя и отодвинутого соседа
				if t > 0.8: most = maxf(most, maxf(_overlap(w.hull, w.position, w.yaw, ghosts[1], past[1][0][1] + ghosts[1].nudge, ghosts[1].yaw), _overlap(w2.hull, w2.position, w2.yaw, ghosts[0], past[0][0][1] + ghosts[0].nudge, ghosts[0].yaw)))
				for q in 2: jerk[q] = maxf(jerk[q], (ghosts[q].at - seen_at[q]).length() / get_process_delta_time() if seen_at[q] != Vector3.ZERO else 0.0)
				for q in 2: seen_at[q] = ghosts[q].at
			var moved := Vector2(w2.position.x - at2.x, w2.position.z - at2.z).length()
			gone["%s%s%s" % [who[0], who[1], how]] = moved
			var end := _overlap(w.hull, w.position, w.yaw, w2.hull, w2.position, w2.yaw)
			print(">> ", who, " ", how, ": ", snappedf(w.hull.kilos, 1), " и ", snappedf(w2.hull.kilos, 1), " кг, второй сдвинут на ", snappedf(moved, 0.01), " м, первый прошёл ", snappedf(w.position.z - 0.5, 0.01), ", заходят на ", snappedf(most, 0.01), ", под конец ", snappedf(end, 0.01), ", сосед на экране не быстрее ", snappedf(jerk[0], 0.1), " и ", snappedf(jerk[1], 0.1), " м/с")
			expect(most < 0.12 and (gap > 0.0 or end < 0.10), "друг в друга глубоко не заходят")
	expect(gone["p2p0лоб в бок"] > 1.4 * gone["p0p2лоб в бок"], "тяжёлый сдвигает дальше, чем лёгкий")
	for q: Array in [["p0", 117], ["p2", 305]]:
		await _wear(q[0])
		w.others = func() -> Array[Hull]: return [] as Array[Hull]
		w.start(Shore.place(0), 0.0)
		w.puppet = Vector4.ZERO
		await _go(0.0, 0.3, -1.0)
		w.shove(Vector3(4, 1.5, 0))
		await _go(0.0, 1.2, -1.0)
		gone[q[0]] = w.position.x
	expect(gone.p0 > 1.3 * gone.p2 and gone.p2 > 0.15, "толчок: лёгкий отлетает на %.2f м, тяжёлый на %.2f" % [gone.p0, gone.p2])


func _overlap(a: Hull, pa: Vector3, ya: float, c: Hull, pc: Vector3, yc: float) -> float:
	var most := 0.0
	for x: Array in a.bones:
		for y: Array in c.bones:
			var ta := Basis(Vector3.UP, ya)
			var tc := Basis(Vector3.UP, yc)
			var p := Geometry3D.get_closest_points_between_segments(pa + ta * x[0], pa + ta * x[1], pc + tc * y[0], pc + tc * y[1])
			most = maxf(most, x[2] + y[2] - p[0].distance_to(p[1]))
	return most


## Один забег подробно: at=x,z yaw=.
func _one() -> void:
	var p: PackedFloat64Array = args.at.split_floats(",")
	var way := float(args.yaw)
	w.start(Vector3(p[0], Land.height(p[0], p[1]), p[1]), way)
	for i in int(args.get("n", "80")):
		var back := i >= int(args.get("turn", "50"))
		var to := way + (PI if back else 0.0)
		main.camera.yaw = to + PI
		main.camera._idle = -99.0
		w.puppet = Vector4(0, 1, 1, 0)
		await get_tree().process_frame
		if i % 3 == 0:
			var h := []
			for x in w.hull.hits.slice(0, 4): h.append([x.at.snapped(Vector3.ONE * 0.01), x.normal.snapped(Vector3.ONE * 0.01), snappedf(x.get("deep", 0), 0.001), x.what])
			print(">> ", i, " ", w.position.snapped(Vector3.ONE * 0.01), " yaw ", snappedf(w.yaw, 0.01), " v ", snappedf(w.speed, 0.01), " глуб ", snappedf(deep(), 0.001), " пол ", w.is_on_floor(), " стена ", w.is_on_wall(), " ", h)


## Для быстрых черновых кадров: без травы, тумана и отражений.
func _plain() -> void:
	RenderingServer.render_loop_enabled = false
	main.hud.visible = false
	main.shore.simple(true)
	main.shore._env.glow_enabled = false
	main.shore._env.background_mode = Environment.BG_COLOR
	main.shore._env.background_color = Color(0.55, 0.66, 0.75)
	main.shore._env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	main.shore._env.ambient_light_color = Color(0.7, 0.75, 0.8)
	for n: Node in main.shore.get_children():
		if n is MeshInstance3D: n.visible = false # вода
		if n is MultiMeshInstance3D and "trees" not in args: n.visible = false


## Черновая лента: look=папка at=x,z yaw=. [side=1.57] [zoom=1] [go=x,y,рывок] [from= till= each=] [jump=сек]
##   сперва `still` секунд стоит, потом бежит.
func _look(who: String) -> void:
	DirAccess.make_dir_recursive_absolute(args.out)
	var p: PackedFloat64Array = args.get("at", "0,0").split_floats(",")
	var way := float(args.get("yaw", "0"))
	var go: PackedFloat64Array = args.get("go", "0,1,0").split_floats(",")
	w.start(Vector3(p[0], Land.height(p[0], p[1]), p[1]), way)
	var c: Orbit = main.camera
	c.start_chase(b.frame(), way)
	c.dist *= float(args.get("zoom", "1"))
	c.pitch = float(args.get("pitch", "0.1"))
	var still := float(args.get("still", "1"))
	var t := 0.0
	var n := 0
	while t < float(args.get("till", "4")):
		c._idle = -99.0
		c.yaw = way + PI + float(args.get("side", "1.57"))
		var v := Vector2(go[0], go[1]).rotated(way + PI - c.yaw) if t > still else Vector2.ZERO
		if n < 3: c.snap()
		w.puppet = Vector4(v.x, v.y, go[2], float("jump" in args and absf(t - float(args.jump)) < 0.05))
		var shoot: bool = t >= float(args.get("from", "0.05")) and n % int(args.get("each", "20")) == 0
		RenderingServer.render_loop_enabled = shoot
		await get_tree().process_frame
		if shoot:
			await RenderingServer.frame_post_draw
			get_viewport().get_texture().get_image().save_jpg("%s/%s_%04d.jpg" % [args.out, who, n], 0.9)
		RenderingServer.render_loop_enabled = false
		t += get_process_delta_time()
		n += 1


## Сколько стоит твёрдое тело за кадр: в чистом поле, у камня, вплотную к соседу.
func _cost() -> void:
	for spot: Array in [["в поле", Vector3(0, 0, 0), 0.0, false], ["у камня", Vector3(3.4, 0, 3.6), 0.0, false], ["у соседа", Vector3(0, 0, 0), 0.0, true]]:
		var at: Vector3 = spot[1]
		at.y = Land.height(at.x, at.z)
		w.start(at, spot[2])
		w.puppet = Vector4(0, 1, 1, 0)
		await get_tree().process_frame
		var o := Hull.new()
		o.shape(b)
		o.at = at + Vector3(0.7, 0, 0)
		var all: Array[Hull] = []
		if spot[3]: all.append(o)
		w.hull.at = at
		w.hull.yaw = spot[2]
		var space := w.get_world_3d().direct_space_state
		var t0 := Time.get_ticks_usec()
		for i in 500:
			w.hull.shape(b)
			w.hull.slide(space, Vector3(0, -0.01, 0.15), 0.02, 1.0 / 60.0, all)
		var us := (Time.get_ticks_usec() - t0) / 500.0
		expect(us < 700.0, "%s: %.0f мкс за кадр на рывке" % [spot[0], us])


## Склоны: в гору медленнее, под гору быстрее, нигде не отрывается от земли и не дрожит.
func _hills() -> void:
	var line := {}
	for who: String in ["p0", "p2", "b5", "b2"]:
		await _wear(who)
		for dash: float in [0.0, 1.0]:
			var sums := {}
			# самое крутое место на холмах: туда и обратно
			for way: float in [PI * 0.5, -PI * 0.5]:
				var from := Vector3(16.0 if way > 0.0 else 38.0, 0, -4.0)
				from.y = Land.height(from.x, from.z)
				w.start(from, way)
				var t := 0.0
				var air := 0
				var n := 0
				var bump := 0.0
				var vy := 0.0
				var from_y := 0.0
				while t < 4.0:
					main.camera.yaw = way + PI
					main.camera._idle = -99.0
					w.puppet = Vector4(0, 1, dash, 0)
					var y: float = main.mine.position.y
					await get_tree().process_frame
					var dt := get_process_delta_time()
					t += dt
					if t < 1.2:
						from = w.position
						from_y = y
						vy = (main.mine.position.y - y) / dt
						continue
					n += 1
					air += int(w.air)
					var v: float = (main.mine.position.y - y) / dt
					bump = maxf(bump, absf(v - vy))
					vy = v
				sums[way > 0.0] = [Vector2(w.position.x - from.x, w.position.z - from.z).length() / (t - 1.2), (w.position.y - from.y) / maxf(absf(w.position.x - from.x), 0.1), float(air) / n, bump]
			var p := b.paces().z if dash else b.paces().y
			print(">> ", who, " рывок " if dash else " бег ", snappedf(p, 0.1), " в гору ", (sums[true] as Array).map(func(x: float) -> float: return snappedf(x, 0.01)), " под гору ", (sums[false] as Array).map(func(x: float) -> float: return snappedf(x, 0.01)))
			expect(sums[true][0] < sums[false][0] and sums[true][0] > 0.3, "%s: в гору %.1f, под гору %.1f м/с" % [who, sums[true][0], sums[false][0]])
			expect(sums[false][2] < 0.03 and sums[true][2] < 0.03, "%s: лапы не теряют землю: в воздухе %.0f%%" % [who, sums[false][2] * 100.0])


## Вода: в ней медленнее, прыжок ниже, падать мягче, в глубину не уходит, назад выходит.
func _water() -> void:
	for who: String in ["p0", "p2", "b5", "b0"]:
		await _wear(who)
		w.start(Vector3(-5.0, Land.height(-5.0, 0.0), 0.0), -PI * 0.5)
		var seen := await _go(-PI * 0.5, 4.0, 1.0)
		var sunk := (Land.water() - w.position.y) / b.frame().z
		var out := w.position.x
		await _go(0.0, 1.5, 1.0)
		var wet := w.speed
		await _go(PI * 0.5, 5.0, 1.0)
		expect(sunk > 0.1 and sunk < 0.85 and wet < b.paces().z * 0.75, "%s: зашёл на %.0f%% роста, рывок в воде %.1f из %.1f м/с" % [who, sunk * 100.0, wet, b.paces().z])
		expect(w.position.x > out + 2.0, "%s: вышел обратно" % who)


## Запрыгивает на невысокий камень, стоит на нём спокойно и спрыгивает.
func _top() -> void:
	for who: String in ["p0", "p1", "b5"]:
		await _wear(who)
		var best := 0.0
		var calm := 9.0
		for k in 8:
			var a := TAU * k / 8.0
			var rock := Vector3(3.4, 0, 5.2)
			var from := rock + Vector3(sin(a), 0, cos(a)) * (w.hull.reach + 4.0)
			from.y = Land.height(from.x, from.z)
			w.start(from, a + PI)
			w.hull.at = from
			if deep() > 0.0: continue
			var t := 0.0
			var top := 0.0
			var jumped := false
			while t < 3.4:
				main.camera.yaw = a
				main.camera._idle = -99.0
				var far := Vector2(w.position.x - rock.x, w.position.z - rock.z).length()
				var hop: bool = not jumped and far < w.speed * 0.72 * 2.0 * b.paces().w / 11.5
				jumped = jumped or hop
				w.puppet = Vector4(0, 1, 0, float(hop)) if far > 0.35 and t < 2.4 and not (jumped and far < 0.7) else Vector4.ZERO
				await get_tree().process_frame
				t += get_process_delta_time()
				if t > 2.9:
					top = w.position.y - Land.height(w.position.x, w.position.z)
			best = maxf(best, top)
			if top > 0.3:
				var was := w.position
				await _go(a, 0.8, -1.0)
				calm = minf(calm, w.position.distance_to(was))
		print(">> ", who, " выше всего стоял на ", snappedf(best, 0.01), ", за 0,8 с сдвинулся на ", snappedf(calm, 0.001), ", прыжок ", snappedf(b.paces().w * b.paces().w / 19.6, 0.01))
		if b.paces().w * b.paces().w / 19.6 > 0.55:
			expect(best > 0.3 and calm < 0.05, "%s: стоит на камне высотой %.2f м" % [who, best])


## Ролик: film out=папка scene=0..4 [each=2]. Рисует только те кадры, что сохраняет.
##   0 с разбега в камень и в обход; 1 тяжёлый толкает лёгкого; 2 безногий; 3 на спичках; 4 безногий в гору
func _film() -> void:
	var scene := int(args.get("scene", "0"))
	var each := int(args.get("each", "2"))
	DirAccess.make_dir_recursive_absolute(args.out)
	main.hud.visible = false
	RenderingServer.render_loop_enabled = false
	await _wear(["p1", "p1", "b0", "b2", "b0"][scene])
	var c: Orbit = main.camera
	var ghost := Hull.new()
	var other: Walk = null
	if scene == 1:
		var v := CreatureView.new()
		main.add_child(v)
		v.stepped.connect(main.shore.traces.step)
		v.body.preset(0)
		await bot.settle(v)
		other = Walk.new()
		other.view = v
		other.camera = Orbit.new()
		main.add_child(other)
		var me := Hull.new()
		w.others = func() -> Array[Hull]: return [ghost] as Array[Hull]
		other.others = func() -> Array[Hull]:
			me.shape(main.mine.body)
			me.at = w.position
			me.yaw = w.yaw
			me.vel = w.velocity
			return [me] as Array[Hull]
		other.start(Vector3(0.1, Land.height(0.1, -0.6), -0.6), -1.9)
		other.puppet = Vector4.ZERO
	var from: Vector3 = [Vector3(5.1, 0, -4.6), Vector3(-0.2, 0, 4.6), Vector3(0.4, 0, 1.2), Vector3(0.4, 0, 1.4), Vector3(17.0, 0, -4.0)][scene]
	var way: float = [PI, PI, PI, PI, PI * 0.5][scene]
	from.y = Land.height(from.x, from.z)
	w.start(from, way)
	# высота глаз в сцене на склоне берётся от земли под ними
	var eye: Array = [[Vector3(-1.2, 1.35, -9.6), Vector3(4.6, 0.75, -10.4), 44.0], [Vector3(-4.6, 1.2, 1.0), Vector3(0.1, 0.75, -0.6), 42.0], [Vector3(-2.0, 0.45, -1.5), Vector3(0.1, 0.25, -0.5), 54.0], [Vector3(-2.2, 0.5, -1.5), Vector3(0.2, 0.40, -0.4), 54.0], [Vector3(18.3, 0, -1.3), Vector3(18.4, 2.0, -4.0), 50.0]][scene]
	if scene == 4:
		eye[0].y = Land.height(eye[0].x, eye[0].z) + 1.0
	c.set_process(false)
	c.fov = eye[2]
	# пусть уляжется, как лежит всегда: на столе он стоял
	for i in 80:
		w.puppet = Vector4.ZERO
		await get_tree().process_frame
	var t := 0.0
	var n := 0
	while t < [4.4, 3.6, 3.0, 3.0, 3.2][scene]:
		var want := Vector4.ZERO
		if t > 0.15:
			want = Vector4(0, 1, 0, 0)
			if scene == 0:
				want = Vector4(0, 1, 1, 0) if t < 1.55 else Vector4(0, 0, 0, 0) if t < 2.3 else Vector4(-1, 0.25, 0, 0) if t < 3.2 else Vector4(-0.15, 1, 0, 0)
			if scene == 1 and t > 2.5: want = Vector4.ZERO
		c.yaw = way + PI
		w.puppet = want
		if other:
			ghost.shape(other.view.body)
			ghost.at = other.position
			ghost.yaw = other.yaw
			ghost.vel = other.velocity
		# взгляд идёт за зверем, но лениво
		var aim: Vector3 = eye[1]
		aim = aim.lerp(w.position + Vector3(0, b.frame().z * 0.5, 0), 0.55)
		c.look_at_from_position(eye[0], aim)
		RenderingServer.render_loop_enabled = n % each == 0 or n % each == each - 1
		await get_tree().process_frame
		if n % each == 0:
			await RenderingServer.frame_post_draw
			get_viewport().get_texture().get_image().save_jpg("%s/%04d.jpg" % [args.out, n / each], 0.93)
		t += get_process_delta_time()
		n += 1
	RenderingServer.render_loop_enabled = false
