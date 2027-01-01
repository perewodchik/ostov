extends Node
# Удар глазами робота.
#   fists=папка who=p0,b12 [n=0] [side=2.6] [each=3] [from=0] [till=1.2] [go=0..1] [foe=p1] [far=1.6] [turn=0] [plain=1] [every=0.6] [near=stone|tree|bush gap=0.6]
# plain: без берега, быстро, чтобы смотреть только на позу. foe: рядом стоит чужой зверь.
#   fists=host, fists=адрес, fists=адрес look=1   драка по сети: двое дерутся по очереди, третий смотрит
#   fists=odds    каждый подходит к каждому с трёх сторон и бьёт: как часто попадает
#   fists=bite [who=p0,p1]   укус: правая кнопка, соседи, камень, пальма, куст, песок, вода; левая кнопка головой не бьёт
#   fists=check   без картинки: попал ли, отлетел ли, что с камнями, стволами, водой и песком
var main: Node3D
var args := {}
var bot: Node
var bad := 0
var hits: Array[Array] = []
var how := -1 # чем был прошлый удар
var deep := 0 # сколько кадров подряд он был внутри камня


func _ready() -> void:
	bot = get_parent()
	main.strikes.landed.connect(func(v: CreatureView, at: Vector3, way: Vector3, power: float, what: int) -> void:
		hits.append([what, at, power, v])
		print(">> попал: ", ["зверь", "камень", "ствол", "куст", "песок", "вода"][what], " ", at.snapped(Vector3.ONE * 0.01), " сила ", snappedf(power, 0.01)))
	if args.fists == "none":
		return # берут только готовых соседей: см. ears.gd
	elif args.fists == "odds":
		_odds()
	elif args.fists == "check":
		_check()
	elif args.fists == "bite":
		_bite()
	elif args.fists == "host" or "127." in args.fists or "192." in args.fists:
		_duel()
	else:
		_film()


func wear(v: CreatureView, who: String) -> void:
	if who.begins_with("b"):
		v.body.show(FileAccess.get_file_as_bytes("/tmp/zver%s" % who.substr(1)))
	elif who.begins_with("w"):
		v.body.surprise(int(who.substr(1))) # дикий, как в испытаниях crates/motion
	elif who.begins_with("s"):
		v.body.surprise(int(who.substr(1)))
	else:
		v.body.preset(int(who.substr(1)))
	bot.more_joints(v.body)
	await bot.settle(v)


## Чужой зверь без сети: стоит, где поставили, и отлетает, когда попали.
func foe(who: String, at: Vector3, yaw: float) -> FarWalk:
	var v: CreatureView = main._view(1)
	await wear(v, who)
	var f := FarWalk.new()
	f.view = v
	main.far[1] = f
	main.add_child(f)
	f.set_meta("at", at)
	f.set_meta("yaw", yaw)
	f.set_meta("push", Vector3.ZERO)
	f.set_process(false)
	return f


func _process(dt: float) -> void:
	if 1 not in main.far or not main.far[1].has_meta("at"):
		return
	var f: FarWalk = main.far[1]
	var at: Vector3 = f.get_meta("at")
	var push: Vector3 = f.get_meta("push")
	at += push * dt
	var land := Land.height(at.x, at.z)
	push.y -= 11.5 * dt
	if at.y <= land:
		at.y = land
		push.y = 0.0
	push *= exp(-dt * (0.5 if at.y > land + 0.03 else 5.5))
	f.set_meta("at", at)
	f.set_meta("push", push)
	f.home = false
	f.view.stride(dt, at, f.get_meta("yaw"), push, at.y > land + 0.03)
	f.hull.at = at
	f.hull.yaw = f.get_meta("yaw")
	f.hull.vel = push
	f.hull.shape(f.view.body)
	f.global_position = at
	f.rotation.y = f.view.rotation.y
	f._wear()


func watch_pushes() -> void:
	main.strikes.landed.connect(func(_v: CreatureView, _at: Vector3, way: Vector3, power: float, what: int) -> void:
		if what == Strikes.BODY and 1 in main.far:
			var out: Vector3 = main.far[1].view.position - main.walk.position
			main.far[1].set_meta("push", (Vector3(out.x, 0, out.z).normalized() + Vector3.UP * 0.3) * (1.4 + 4.6 * power) * clampf(sqrt(150.0 / maxf(main.far[1].view.body.measures().z, 10.0)), 0.3, 1.9)))


func _film() -> void:
	var w: Walk = main.walk
	var c: Orbit = main.camera
	await wear(main.mine, args.get("who", "p0").get_slice(",", 0))
	main.hud.visible = "ui" in args
	main.go(true)
	var turn := float(args.get("turn", "0"))
	if "at" in args:
		var p: PackedStringArray = args.at.split(",")
		w.start(Vector3(float(p[0]), Land.height(float(p[0]), float(p[1])), float(p[1])), turn)
	if "near" in args:
		# near=stone|tree|bush gap=0.6: встать рядом, лицом к нему
		var m: Array = _marks()[args.near]
		var p: Vector3 = m[0] - Vector3(sin(turn), 0, cos(turn)) * (m[1] + float(args.get("gap", "0.6")))
		w.start(Vector3(p.x, Land.height(p.x, p.z), p.z), turn)
	w.yaw = turn
	watch_pushes()
	if "foe" in args:
		var far := float(args.get("far", "1.6"))
		var p := w.position + Vector3(sin(turn), 0, cos(turn)) * far
		p.y = Land.height(p.x, p.z)
		await foe(args.foe, p, turn + float(args.get("face", "3.14")))
	DirAccess.make_dir_recursive_absolute(args.fists)
	if "plain" in args:
		for n in main.shore.get_children():
			if n is VisualInstance3D and not n is DirectionalLight3D and n != main.shore._motes:
				n.visible = n is MeshInstance3D and n.mesh is ArrayMesh
			elif n is StaticBody3D and n.get_index() > 3:
				n.visible = false
		main.shore.grade(0)
		get_viewport().scaling_3d_scale = 1.0
	await bot.frames(2)
	get_viewport().use_taa = false
	get_viewport().screen_space_aa = Viewport.SCREEN_SPACE_AA_FXAA
	RenderingServer.render_loop_enabled = false
	var side := float(args.get("side", str(turn + PI)))
	c.dist *= float(args.get("zoom", "1"))
	c.pitch = float(args.get("pitch", str(c.pitch)))
	var saved := 0
	var home := w.position
	for who: String in args.get("who", "p0").split(","):
		if "," in args.get("who", "p0"):
			await wear(main.mine, who)
			RenderingServer.render_loop_enabled = false
			w.start(home, turn)
			main.strikes._live.clear()
			c.dist = clampf(1.15 + main.mine.body.frame().z * 1.45, 1.9, 6.5) * float(args.get("zoom", "1"))
		saved = await _one(w, c, turn, side, saved)
	print("кадр ", args.fists, " всего ", saved)
	get_tree().quit()


func _one(w: Walk, c: Orbit, turn: float, side: float, saved: int) -> int:
	var t := -1.0 if "go" in args else -1.2 if "foe" in args else -0.4
	var each := int(args.get("each", "3"))
	var from := float(args.get("from", "0"))
	var till := float(args.get("till", "1.2"))
	var every := float(args.get("every", "9"))
	var next := 0.0
	var n := 0
	main.strikes._count = int(args.get("n", "0")) - 1
	main.strikes._rest = 0.0
	while t < till:
		# камеру держим сами, а бить велим туда, куда зверь смотрел сначала
		c.yaw = turn + PI
		var go := float(args.get("go", "0"))
		var off := side + PI - turn
		w.puppet = Vector4(sin(off), cos(off), 0, 0) * minf(go, 1.0) + Vector4(0, 0, float(go > 1.0), 0)
		main.strikes._rest = 0.0
		if t >= next:
			next += every
			main.strikes.press(true, "bite" in args)
			main.strikes._process(0.0)
			main.strikes.press(false, "bite" in args)
			main.strikes._want = [0.0, 0.0]
		c.yaw = side
		c._idle = -99.0
		c._now.x = side
		await get_tree().process_frame
		t += get_process_delta_time()
		if t < from:
			continue
		if n % each == 0:
			RenderingServer.render_loop_enabled = true
			await RenderingServer.frame_post_draw
			get_viewport().get_texture().get_image().save_jpg("%s/%04d.jpg" % [args.fists, saved], 0.92)
			RenderingServer.render_loop_enabled = false
			saved += 1
		n += 1
	return saved


func expect(ok: bool, what: String) -> void:
	print("верно   " if ok else "НЕВЕРНО ", what)
	bad += 0 if ok else 1


func wait(sec: float) -> void:
	while sec > 0.0:
		await get_tree().process_frame
		sec -= get_process_delta_time()


## Ставит своего зверя и бьёт `n`-м ударом туда, куда он смотрит. Отдаёт, во что попал.
func blow(at: Vector2, yaw: float, n: int, pitch := 0.13, bite := false) -> Array:
	var w: Walk = main.walk
	w.start(Vector3(at.x, Land.height(at.x, at.y), at.y), yaw)
	w.puppet = Vector4.ZERO
	main.camera.yaw = yaw + PI
	main.camera.pitch = pitch
	await wait(0.4)
	hits.clear()
	main.camera.yaw = yaw + PI
	main.camera.pitch = pitch
	main.camera._idle = -9.0
	main.strikes._count = n - 1
	main.strikes._rest = 0.0
	main.strikes.press(true, bite)
	await get_tree().process_frame
	main.strikes.press(false, bite)
	how = main.mine.body.blow()
	deep = 0
	var inside := 0
	var far := 0.0
	var low := 9.0
	var top := 0.0
	for i in 66:
		await get_tree().process_frame
		var c: PackedFloat32Array = main.mine.body.cuts()
		if c:
			# сколько кадров подряд кулак или рот внутри камня или ствола
			var q := PhysicsPointQueryParameters3D.new()
			q.position = Vector3(c[7], c[8], c[9])
			q.collision_mask = 4 | 8
			inside = inside + 1 if main.get_world_3d().direct_space_state.intersect_point(q, 1) else 0
			deep = maxi(deep, inside)
		if c and "loud" in args:
			var p := Vector3(c[7], c[8], c[9])
			far = maxf(far, p.z)
			top = maxf(top, p.y - main.walk.position.y)
			low = minf(low, p.y - main.walk.position.y)
	if "loud" in args:
		print(">> удар ", n, " вперёд ", snappedf(far, 0.01), " от ", snappedf(low, 0.01), " до ", snappedf(top, 0.01), " место ", main.walk.position.snapped(Vector3.ONE * 0.01), " цель ", main.far[1].get_meta("at") if 1 in main.far else "")
	return hits.duplicate()


func has(got: Array, what: int) -> bool:
	return got.any(func(h: Array) -> bool: return h[0] == what)


## Камень, пальма и куст, у которых удобно пробовать удар: место и радиус.
func _marks() -> Dictionary:
	var best := {}
	for s: Array in Land.stones():
		var size: Vector3 = s[1]
		if size.x > 0.9 and size.y > 0.7 and Vector2(s[0].x, s[0].z).length() < 50.0 and s[0].y > Land.water() - 0.4:
			best.stone = [s[0], size.x * 0.5]
	var trees := Land.plant(4)
	for k in range(0, trees.size(), 16):
		var t := Vector3(trees[k + 3], trees[k + 7], trees[k + 11])
		if t.length() < 40.0 and t.y > Land.water() + 0.3:
			best.tree = [t, 0.2]
	var ferns := Land.plant(3)
	for k in range(0, ferns.size(), 16):
		var t := Vector3(ferns[k + 3], ferns[k + 7], ferns[k + 11])
		if t.length() < 40.0 and t.y > Land.water() + 0.3:
			best.bush = [t, 0.3]
	return best


func _check() -> void:
	main.go(true)
	main.walk.puppet = Vector4.ZERO
	watch_pushes()
	var home: Vector3 = Shore.place(0)
	var here := Vector2(home.x, home.z)
	await bot.settle(main.mine)
	# щелчок настоящей мышью
	main.walk.start(home, 0.0)
	main.camera.yaw = PI
	await wait(0.3)
	bot.mouse("down", Vector2(300, 200))
	await bot.frames(4)
	expect(main.mine.body.blow() == 0, "щелчок левой кнопкой начинает удар рукой")
	bot.mouse("up", Vector2(300, 200))
	var y0: float = main.camera.yaw
	bot.mouse("move", Vector2(340, 200), MOUSE_BUTTON_LEFT, Vector2(40, 0))
	await get_tree().process_frame
	expect(absf(main.camera.yaw - y0) > 0.05, "мышь посреди удара крутит камеру")
	await wait(1.2)
	expect(main.mine.body.blow() < 0, "удар кончился")
	var blows := [0]
	main.strikes._rest = 9.0 # связка с начала
	main.strikes.swung.connect(func(_v: CreatureView, _a: Vector3, _p: float, _h: int) -> void: blows[0] += 1)
	bot.mouse("down", Vector2(300, 200))
	await wait(2.0)
	bot.mouse("up", Vector2(300, 200))
	expect(blows[0] >= 3, "держишь кнопку: бьёт подряд, за 2 с ударов %d" % blows[0])
	await wait(1.0)
	expect(not has(hits, Strikes.BODY), "пока рядом никого, ни в кого и не попал")
	for who: String in ["p0", "p1", "p2", "b12", "b15"]:
		if who[0] == "b" and not FileAccess.file_exists("/tmp/zver%s" % who.substr(1)):
			continue
		await wear(main.mine, who)
		var got := await blow(here, 0.0, 2)
		if who in ["p0", "b15"]:
			expect(has(got, Strikes.SAND), who + ": третий удар бьёт в землю")
		var far: float = main.mine.body.reach_out(0.8) + 0.5
		var at := home + Vector3(0, 0, far)
		at.y = Land.height(at.x, at.z)
		await foe("p1", at, PI * 0.5)
		for n in 3:
			main.far[1].set_meta("at", at)
			main.far[1].set_meta("push", Vector3.ZERO)
			got = await blow(here, 0.0, n)
			var gone: float = (main.far[1].get_meta("at") as Vector3).distance_to(at)
			expect(has(got, Strikes.BODY) and gone > 0.15, "%s, удар %d: попал в соседа, тот отлетел на %.2f м" % [who, n, gone])
		main.far[1].free()
		main.far.erase(1)
		main.views[1].free()
		main.views.erase(1)
		main.strikes._live.clear()
	await _look(home)
	await wear(main.mine, "p0")
	# сосед ушёл посреди своего удара: мои удары после этого работают как прежде
	await foe("p0", home + Vector3(0, 0, 5), 0.0)
	main.strikes.begin(main.views[1], 0, Vector2(0, NAN))
	await get_tree().process_frame
	main._forget(1)
	expect(has(await blow(here, 0.0, 2), Strikes.SAND), "сосед ушёл посреди удара, а мои удары работают")
	main.strikes.press(true)
	main.strikes.notification(NOTIFICATION_APPLICATION_FOCUS_OUT)
	await wait(1.5)
	expect(main.mine.body.blow() < 0, "окно потеряло мышь: зверь не бьёт сам по себе")
	main.walk.shove(Vector3(3, 2.5, 0))
	var high := 0.0
	var was: Vector3 = main.walk.position
	for i in 60:
		await get_tree().process_frame
		high = maxf(high, main.walk.position.y - was.y)
	expect(high > 0.08, "удар подбрасывает стоящего на %.2f м и относит на %.1f м" % [high, main.walk.position.distance_to(was)])
	var body: Sculptor = main.mine.body
	var best := _marks()
	for what: String in best:
		var p: Vector3 = best[what][0]
		var kind: int = {stone = Strikes.STONE, tree = Strikes.TREE, bush = Strikes.BUSH}[what]
		var ok := false
		for side in 4:
			# подходит, пока не упрётся: так и делает игрок
			var yaw := side * PI * 0.5 + 0.3
			var from: Vector2 = Vector2(p.x, p.z) - Vector2(sin(yaw), cos(yaw)) * (best[what][1] + 1.6)
			main.walk.start(Vector3(from.x, Land.height(from.x, from.y), from.y), yaw)
			for i in 60:
				main.camera.yaw = yaw + PI
				main.walk.puppet = Vector4(0, 0.6, 0, 0)
				await get_tree().process_frame
				if Vector2(main.walk.position.x - p.x, main.walk.position.z - p.z).length() < best[what][1] + body.reach_out(NAN) * 0.75:
					break
			for n in 3:
				ok = ok or has(await blow(Vector2(main.walk.position.x, main.walk.position.z), yaw, n), kind)
			if ok:
				break
		expect(ok, "попадает: " + what)
	# в воду: заходит по колено и бьёт вниз
	var shore := here
	while Land.height(shore.x, shore.y) > Land.water() - 0.35 and shore.length() < 60.0:
		shore += Vector2(-0.25, 0)
	expect(has(await blow(shore, -PI * 0.5, 2, 0.8), Strikes.WATER), "бьёт по воде")
	main.go(false)
	await wait(0.3)
	expect(body.blow() < 0, "на столе редактора не дерётся")
	print("ИТОГ: ", "всё верно" if bad == 0 else "ошибок %d" % bad)
	get_tree().quit(bad)


## Бьёт туда, куда смотрит камера, а не туда, куда стоит зверь; в того, кто сбоку от взгляда, сам не целится.
func _look(home: Vector3) -> void:
	for who: String in ["p0", "p1"]:
		await wear(main.mine, who)
		for turn: float in [0.0, 0.8, -1.6, PI]:
			main.walk.start(home, 0.0)
			main.strikes._live.clear()
			main.strikes._rest = 9.0
			main.camera.yaw = turn + PI
			main.strikes.press(true)
			await get_tree().process_frame
			main.strikes.press(false)
			var best := 9.0
			var t := 0.0
			var late := -1.0
			while t < 1.3:
				await get_tree().process_frame
				t += get_process_delta_time()
				main.camera.yaw = turn + PI
				if late < 0.0 and main.strikes._live.has(main.mine): late = t
				var c: PackedFloat32Array = main.mine.body.cuts()
				if c:
					var d := Vector3(c[7], 0, c[9]) - Vector3(main.walk.position.x, 0, main.walk.position.z)
					best = minf(best, absf(angle_difference(turn, atan2(d.x, d.z))))
			expect(best < 0.45 and late >= 0.0 and late < 0.45, "%s смотрит на %.1f рад вбок: удар прошёл в %.2f рад от взгляда, начался через %.2f с" % [who, turn, best, late])
	# сосед сбоку, взгляд мимо него
	await wear(main.mine, "p0")
	var at := home + Vector3(1.6, 0, 0)
	at.y = Land.height(at.x, at.z)
	await foe("p1", at, 0.0)
	await blow(Vector2(home.x, home.z), 0.0, 0)
	expect(absf(main.strikes.last[0].x) < 0.1 and absf(angle_difference(main.walk.yaw, 0.0)) < 0.3, "стоит сосед сбоку, а смотрю прямо: бью прямо")
	_drop_foe()


## Укус и то, что левая кнопка бьёт только рукой.
func _bite() -> void:
	main.go(true)
	main.walk.puppet = Vector4.ZERO
	watch_pushes()
	var home: Vector3 = Shore.place(0)
	var here := Vector2(home.x, home.z)
	var body: Sculptor = main.mine.body
	var shut := [0]
	main.strikes.snapped.connect(func(_v: CreatureView, _a: Vector3, _p: float, _h: int) -> void: shut[0] += 1)
	var pick: PackedStringArray = args.who.split(",") if "who" in args else PackedStringArray(["p0", "p1", "p2", "s2", "s9"]) # s2 с клювом, s9 с хоботом
	await wear(main.mine, "p0")
	main.walk.start(home, 0.0)
	main.camera.yaw = PI
	await wait(0.3)
	bot.mouse("down", Vector2(300, 200), MOUSE_BUTTON_RIGHT)
	await bot.frames(4)
	expect(body.blow() == body.mouth() and body.blow() == 4, "правая кнопка кусает пастью")
	await wait(2.5)
	bot.mouse("up", Vector2(300, 200), MOUSE_BUTTON_RIGHT)
	expect(shut[0] >= 3, "держишь правую: кусает подряд, за 2,5 с укусов %d" % shut[0])
	await wait(1.2)
	expect(body.blow() < 0, "отпустил, и укус кончился")
	bot.mouse("down", Vector2(300, 200))
	await bot.frames(4)
	expect(body.blow() in [0, 1], "левая после этого бьёт рукой: %d, разворот %.2f" % [body.blow(), angle_difference(main.walk.yaw, main.camera.yaw + PI)])
	bot.mouse("up", Vector2(300, 200))
	await wait(1.0)
	for who: String in pick:
		await wear(main.mine, who)
		var at := home + Vector3(0, 0, body.bite_reach(0.7) + 0.5)
		at.y = Land.height(at.x, at.z)
		await foe("p1", at, PI * 0.5)
		for n in 2:
			main.far[1].set_meta("at", at)
			main.far[1].set_meta("push", Vector3.ZERO)
			shut[0] = 0
			var got := await blow(here, 0.0, n, 0.13, true)
			var gone: float = (main.far[1].get_meta("at") as Vector3).distance_to(at)
			expect(how == body.mouth() and how < 6 and has(got, Strikes.BODY) and gone > 0.08 and shut[0] == 1, "%s, укус %d (%d): попал в соседа, тот отлетел на %.2f м, рот закрылся %d раз" % [who, n, how, gone, shut[0]])
		# руки есть, значит, левая кнопка бьёт рукой, куда бы ни целила
		var seen := {}
		for n in 3:
			for pitch: float in [0.13, 0.8, -0.3]:
				main.far[1].set_meta("at", at)
				main.far[1].set_meta("push", Vector3.ZERO)
				await blow(here, 0.0, n, pitch)
				seen[how] = true
		if body.has_arms():
			expect(seen.keys().all(func(h: int) -> bool: return h in [0, 1]), who + ": руки есть, левая бьёт только ими: %s" % [seen.keys()])
		else:
			expect(seen.keys().all(func(h: int) -> bool: return h in [0, 1, 2, 7]), who + ": рук нет, левая бьёт лапами, крыльями или хвостом и не кусает: %s" % [seen.keys()])
		_drop_foe()
	await wear(main.mine, "p0")
	var best := _marks()
	for what: String in best:
		var p: Vector3 = best[what][0]
		var kind: int = {stone = Strikes.STONE, tree = Strikes.TREE, bush = Strikes.BUSH}[what]
		var ok := false
		var worst := 0
		for side in 4:
			var yaw := side * PI * 0.5 + 0.3
			var from: Vector2 = Vector2(p.x, p.z) - Vector2(sin(yaw), cos(yaw)) * (best[what][1] + 1.6)
			main.walk.start(Vector3(from.x, Land.height(from.x, from.y), from.y), yaw)
			for i in 60:
				main.camera.yaw = yaw + PI
				main.walk.puppet = Vector4(0, 0.6, 0, 0)
				await get_tree().process_frame
				if Vector2(main.walk.position.x - p.x, main.walk.position.z - p.z).length() < best[what][1] + body.bite_reach(NAN) * 0.75:
					break
			for pitch: float in [0.13, 0.8]:
				ok = has(await blow(Vector2(main.walk.position.x, main.walk.position.z), yaw, 0, pitch, true), kind) or ok
				worst = maxi(worst, deep)
		expect(ok, "кусает: " + what)
		expect(worst <= 1, "голова не проходит сквозь: %s, внутри кадров подряд %d" % [what, worst])
	expect(has(await blow(here, 0.0, 0, 0.8, true), Strikes.SAND), "смотрит вниз: клюёт землю")
	var shore := here
	while Land.height(shore.x, shore.y) > Land.water() - 0.35 and shore.length() < 60.0:
		shore += Vector2(-0.25, 0)
	expect(has(await blow(shore, -PI * 0.5, 0, 0.8, true), Strikes.WATER), "кусает воду")
	# без рта
	body.preset(0)
	for i in range(body.parts() - 1, -1, -1):
		if Sculptor.design_group(body.part_look(i)) == Sculptor.design_group(7):
			body.remove_part(i)
	await bot.settle(main.mine)
	if body.mouth() == 6:
		await blow(here, 0.0, 0, 0.8, true)
		expect(how == 6 and hits.is_empty(), "рта нет: фыркнул и никого не задел")
	else:
		expect(false, "рот убрали, а он нашёлся %d" % body.mouth())
	print("ИТОГ: ", "всё верно" if bad == 0 else "ошибок %d" % bad)
	get_tree().quit(bad)


func _drop_foe() -> void:
	main.far[1].free()
	main.far.erase(1)
	main.views[1].free()
	main.views.erase(1)
	main.strikes._live.clear()


## Двое дерутся по сети. Хозяин стоит, гость подходит и бьёт трижды, потом наоборот. Третий только смотрит.
func _duel() -> void:
	Engine.max_fps = 60
	get_tree().root.size = Vector2i(1600, 900)
	var net: Net = main.net
	var hosts: bool = args.fists == "host"
	var looks := "look" in args
	var me := "хозяин" if hosts else "третий" if looks else "гость"
	await wear(main.mine, "p1" if hosts else "p0")
	if hosts:
		net.host()
	else:
		net.join(args.fists)
	while net.players() < int(args.get("n", "2")) or main.views.size() < int(args.get("n", "2")):
		await get_tree().process_frame
	for v: CreatureView in main.views.values():
		await bot.settle(v)
	main.go(true)
	var w: Walk = main.walk
	w.puppet = Vector4.ZERO
	var home: Vector3 = Shore.place(0)
	var spot := home + (Vector3(6, 0, 0) if looks else Vector3(0, 0, 0 if hosts else 3.4))
	w.start(Vector3(spot.x, Land.height(spot.x, spot.z), spot.z), 0.0 if hosts else PI)
	var seen := {blows = 0, bites = 0, hits = 0, miss = 0.0, got = 0, pushed = 0.0}
	net.strike_came.connect(func(_s: int, m: Dictionary) -> void:
		seen.blows += int(m.kind != "hit")
		seen.bites += int(m.kind == "bite"))
	main.strikes.landed.connect(func(v: CreatureView, at: Vector3, _way: Vector3, _p: float, what: int) -> void:
		if what != Strikes.BODY:
			return
		if v == main.mine:
			seen.got += 1
			return
		seen.hits += 1
		var near := 99.0
		var c := v.body.cuts()
		for k in range(0, c.size(), 12):
			near = minf(near, Vector3(c[k + 7], c[k + 8], c[k + 9]).distance_to(at))
		if near < 90.0:
			seen.miss = maxf(seen.miss, near)
			seen.near = seen.get("near", 0) + 1)
	while main.far.size() < int(args.get("n", "2")) - 1 or main.far.values().any(func(f: FarWalk) -> bool: return f.home):
		await get_tree().process_frame
	await wait(1.0)
	for turn in 2:
		var mine: bool = (turn == 1) == hosts and not looks
		if mine:
			var foe_: FarWalk = main.far[1 if hosts else 0]
			for n in 3:
				# подходит вплотную, как подошёл бы игрок, и щёлкает
				var t := 0.0
				while t < 4.0:
					var to: Vector3 = foe_.view.position - w.position
					main.camera.yaw = atan2(to.x, to.z) + PI
					main.camera._idle = -9.0
					if Vector2(to.x, to.z).length() < main.mine.body.reach_out(0.8) + 0.45:
						break
					w.puppet = Vector4(0, 0.7, 0, 0)
					await get_tree().process_frame
					t += get_process_delta_time()
				w.puppet = Vector4.ZERO
				await wait(0.25)
				# третий раз кусает: сосед должен увидеть и это
				var button := MOUSE_BUTTON_RIGHT if n == 2 else MOUSE_BUTTON_LEFT
				bot.mouse("down", Vector2(300, 200), button)
				await get_tree().process_frame
				bot.mouse("up", Vector2(300, 200), button)
				await wait(1.3)
		else:
			var t := 0.0
			var top := 0.0
			var was := w.position
			while looks and t < 14.0 and seen.hits < 3 * (turn + 1) or not looks and t < 9.5 and (seen.hits < 3 or t < 1.0) or top > 0.05 and t < 9.5 and w._push.length() > 0.05:
				await get_tree().process_frame
				t += get_process_delta_time()
				top = maxf(top, w._push.length())
			seen.pushed = w.position.distance_to(was)
			await wait(1.5)
		await wait(1.0)
	print(">> ", me, ": ударов соседа видел ", seen.blows, ", из них попало ", seen.hits, ", сам попал ", seen.got, ", меня сдвинуло на ", snappedf(seen.pushed, 0.01), " м, рука соседа от места удара не дальше ", snappedf(seen.miss, 0.01), " м")
	expect(seen.blows >= (6 if looks else 3), me + ": видит удары соседа")
	expect(seen.bites == (2 if looks else 1), me + ": видит укус соседа, раз: %d" % seen.bites)
	expect(seen.hits >= (4 if looks else 2) and seen.get("near", 0) >= 2 and seen.miss < 0.75, me + ": и видит, как рука дошла")
	if not looks:
		expect(seen.got >= 2, me + ": сам попадает")
		expect(seen.pushed > 0.3, me + ": от удара отлетает")
	print("ИТОГ: ", "всё верно" if bad == 0 else "ошибок %d" % bad)
	await get_tree().create_timer(4.0 if hosts else 0.5).timeout
	get_tree().quit(bad)


## Подходит к соседу, как подошёл бы игрок, и бьёт. Сколько ударов дошло.
func _odds() -> void:
	await bot.settle(main.mine)
	main.go(true)
	var w: Walk = main.walk
	var home: Vector3 = Shore.place(0)
	var all := 0
	var good := 0
	for who: String in args.get("who", "p0,p1,p2").split(","):
		await wear(main.mine, who)
		for other: String in args.get("foe", "p0,p1,p2").split(","):
			var at := home + Vector3(0, 0, 4.5)
			at.y = Land.height(at.x, at.z)
			await foe(other, at, 0.0)
			var row := ""
			for face: float in [0.0, 1.57, 3.14, 4.7]:
				for gap: float in [0.05, 0.45, 0.85]:
					for n in 3:
						main.far[1].set_meta("at", at)
						main.far[1].set_meta("yaw", face)
						main.far[1].set_meta("push", Vector3.ZERO)
						w.start(home, 0.0)
						await wait(0.1)
						var t := 0.0
						while t < 3.0:
							main.camera.yaw = PI
							main.camera.pitch = 0.13
							main.camera._idle = -9.0
							w.puppet = Vector4(0, 0.6, 0, 0)
							await get_tree().process_frame
							t += get_process_delta_time()
							if at.z - w.position.z < main.strikes._reach(main.far[1].view.body.frame().z * 0.75, "bite" in args) + main.far[1].view.body.frame().x + gap:
								break
						w.puppet = Vector4.ZERO
						await wait(0.3)
						hits.clear()
						main.strikes._count = n - 1
						main.strikes._rest = 0.0
						main.strikes.press(true, "bite" in args)
						await get_tree().process_frame
						main.strikes.press(false, "bite" in args)
						var near := 9.0
						var where := Vector3.ZERO
						for i in 54:
							await get_tree().process_frame
							var c: PackedFloat32Array = main.mine.body.cuts()
							for k in range(0, c.size(), 12):
								var p := Vector3(c[k + 7], c[k + 8], c[k + 9])
								var o: CreatureView = main.far[1].view
								var d: float = o.body.touch(o.global_transform.affine_inverse() * p).w - c[k + 10]
								if d < near:
									near = d
									where = p - w.position
						if "loud" in args and not has(hits, Strikes.BODY):
							print("кадр   мимо: лицом ", face, " зазор ", gap, " удар ", n, " голова или рука ", main.mine.body.blow(), " ближе всего ", snappedf(near, 0.01), " в ", where.snapped(Vector3.ONE * 0.01), " целил ", main.strikes.last, " от меня до неё ", snappedf(at.z - w.position.z, 0.01))
						var ok := has(hits, Strikes.BODY)
						row += "+" if ok else "-"
						all += 1
						good += int(ok)
				row += " "
			print("кадр ", who, " бьёт ", other, ": ", row)
			main.far[1].free()
			main.far.erase(1)
			main.views[1].free()
			main.views.erase(1)
			main.strikes._live.clear()
	print("ИТОГ: дошло ", good, " из ", all)
	get_tree().quit()
