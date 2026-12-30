extends Node
# Удар глазами робота.
#   fists=папка who=p0,b12 [n=0] [side=2.6] [each=3] [from=0] [till=1.2] [go=0..1] [foe=p1] [far=1.6] [turn=0] [plain=1] [every=0.6]
# plain: без берега, быстро, чтобы смотреть только на позу. foe: рядом стоит чужой зверь.
#   fists=check   без картинки: попал ли, отлетел ли, что с камнями, стволами, водой и песком
var main: Node3D
var args := {}
var bot: Node
var bad := 0
var hits: Array[Array] = []


func _ready() -> void:
	bot = get_parent()
	main.strikes.landed.connect(func(v: CreatureView, at: Vector3, way: Vector3, power: float, what: int) -> void:
		hits.append([what, at, power, v])
		print(">> попал: ", ["зверь", "камень", "ствол", "куст", "песок", "вода"][what], " ", at.snapped(Vector3.ONE * 0.01), " сила ", snappedf(power, 0.01)))
	if args.fists == "check":
		_check()
	else:
		_film()


func wear(v: CreatureView, who: String) -> void:
	if who.begins_with("b"):
		v.body.show(FileAccess.get_file_as_bytes("/tmp/zver%s" % who.substr(1)))
	elif who.begins_with("s"):
		v.body.surprise(int(who.substr(1)))
	else:
		v.body.preset(int(who.substr(1)))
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
		push = push.move_toward(Vector3.ZERO, 14.0 * dt)
	f.set_meta("at", at)
	f.set_meta("push", push)
	f.home = false
	f._col.disabled = false
	Walk.fit(f._shape, f._col, f.view.body.frame())
	f.view.stride(dt, at, f.get_meta("yaw"), push, at.y > land + 0.03)
	f.global_position = at


func watch_pushes() -> void:
	main.strikes.landed.connect(func(_v: CreatureView, _at: Vector3, way: Vector3, power: float, what: int) -> void:
		if what == Strikes.BODY and 1 in main.far:
			var out: Vector3 = main.far[1].view.position - main.walk.position
			main.far[1].set_meta("push", (Vector3(out.x, 0, out.z).normalized() + Vector3.UP * 0.3) * (1.4 + 4.6 * power)))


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
	var t := -1.0 if "go" in args else -0.4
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
		w.puppet = Vector4(0, minf(go, 1.0), float(go > 1.0), 0)
		main.strikes._rest = 0.0
		if t >= next:
			next += every
			main.strikes.press(true)
			main.strikes._process(0.0)
			main.strikes.press(false)
			main.strikes._want = 0.0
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
func blow(at: Vector2, yaw: float, n: int, pitch := 0.13) -> Array:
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
	main.strikes.press(true)
	await get_tree().process_frame
	main.strikes.press(false)
	var far := 0.0
	var low := 9.0
	for i in 66:
		await get_tree().process_frame
		var c: PackedFloat32Array = main.mine.body.cuts()
		if c and "loud" in args:
			var p := Vector3(c[7], c[8], c[9])
			far = maxf(far, (p - main.walk.position).length())
			low = minf(low, p.y - main.walk.position.y)
	if "loud" in args:
		print(">> удар ", n, " дальше всего ", far, " ниже всего ", low, " рука ", main.mine.body.punch(), " место ", main.walk.position)
	return hits.duplicate()


func has(got: Array, what: int) -> bool:
	return got.any(func(h: Array) -> bool: return h[0] == what)


func _check() -> void:
	main.go(true)
	main.walk.puppet = Vector4.ZERO
	watch_pushes()
	var home: Vector3 = Shore.place(0)
	var here := Vector2(home.x, home.z)
	await bot.settle(main.mine)
	# щелчок настоящей мышью
	bot.mouse("down", Vector2(300, 200))
	await get_tree().process_frame
	await get_tree().process_frame
	expect(main.mine.body.blow() == 0, "щелчок левой кнопкой начинает удар рукой")
	bot.mouse("up", Vector2(300, 200))
	var y0: float = main.camera.yaw
	bot.mouse("move", Vector2(340, 200), MOUSE_BUTTON_LEFT, Vector2(40, 0))
	await get_tree().process_frame
	expect(absf(main.camera.yaw - y0) > 0.05, "мышь посреди удара крутит камеру")
	await wait(1.2)
	expect(main.mine.body.blow() < 0, "удар кончился")
	var blows := [0]
	main.strikes.swung.connect(func(_v: CreatureView, _a: Vector3, _p: float, _h: int) -> void: blows[0] += 1)
	bot.mouse("down", Vector2(300, 200))
	await wait(2.0)
	bot.mouse("up", Vector2(300, 200))
	expect(blows[0] >= 4, "держишь кнопку: бьёт подряд, за 2 с ударов %d" % blows[0])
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
	await wear(main.mine, "p0")
	var body: Sculptor = main.mine.body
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
