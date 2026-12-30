extends Node
# Робот для проверок. В сборку для игроков не попадает.
#   -- shots=папка [seeds=1,2] [tones=0,1] [views=side,front] [ui]   кадры
#   -- hands                                   мышь по телу: меняет ли жест то, что должен
#   -- host | seek | join=адрес [secs=20]      два экземпляра: одно и то же ли у них тело
var main: Node3D
var args := {}


func _ready() -> void:
	for a in OS.get_cmdline_user_args():
		args[a.get_slice("=", 0)] = a.get_slice("=", 1) if "=" in a else "1"
	if "shots" in args:
		_shots()
	elif "host" in args or "join" in args or "seek" in args:
		_pair()
	elif "group" in args:
		_group()
	elif "hands" in args:
		_hands()


func frames(n: int) -> void:
	for i in n:
		await get_tree().process_frame


func settle(v: CreatureView) -> void:
	while not v.body.settled():
		await get_tree().process_frame
	await frames(2)


func save(path: String) -> void:
	await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_png(path)
	print("кадр ", path)


## Звери, собранные только ручками редактора: показать, что ими можно сделать.
func _made(i: int) -> void:
	var b: Sculptor = main.mine.body
	b.preset([2, 1, 0][i % 3])
	var knobs: Dictionary = [
		{ "head.horn": 0.95, "head.horn_curl": 0.92, "head.ear": 0.25, "head.size": 0.62, "head.snout": 0.55, "hide.crest": 0.9, "hide.grain": 0.75, "limb0.thick": 0.75, "limb1.thick": 0.8, "limb0.foot": 0.55, "limb1.foot": 0.55, "body.tone": 0.7 },
		{ "head.ear": 0.7, "head.ear_wide": 0.7, "head.gape": 0.15, "head.teeth": 0.55, "head.eye": 0.75, "hide.grain": 0.12, "hide.scale": 0.35, "hide.crest": 0.25 },
		{ "head.ear": 0.0, "head.snout": 0.9, "head.gape": 0.8, "head.teeth": 0.9, "head.eye": 0.35, "head.horn": 0.35, "head.horn_curl": 0.2, "hide.crest": 0.8, "hide.gloss": 0.8, "limb0.claw": 0.95, "limb0.foot": 0.5 },
	][i % 3]
	b.choose("hide.cover", [2, 0, 1][i % 3])
	b.choose("hide.pattern", [0, 2, 3][i % 3])
	b.palette([6, 5, 4][i % 3])
	if i % 3 == 0:
		for k in 8:
			b.pull(k, 1.0, 0.05, 0.05)
	if i % 3 == 1:
		b.add_limb(2)
	for k: String in knobs:
		b.turn(k, knobs[k])


func _shots() -> void:
	var c: Orbit = main.camera
	c.set_process(false)
	main.hud.visible = "ui" in args
	var angles := {
		hand = [0.8, 0.25, 1.3], foot = [1.0, 0.3, 1.5],
		head = [1.15, 0.05, 1.7], face = [0.62, 0.02, 1.7], hero = [0.92, 0.02, 4.3],
		side = [PI * 0.5, 0.05, 6.0], front = [0.18, 0.08, 6.0], threeq = [0.95, 0.10, 6.0], back = [2.5, 0.22, 6.0],
		top = [1.2, 1.1, 6.0], close = [0.75, 0.12, 2.7], wide = [0.9, 0.09, 10.5], low = [1.25, -0.04, 5.0], belly = [1.9, 0.02, 3.2],
	}
	for seed_text: String in args.get("seeds", "0").split(","):
		if seed_text.begins_with("m"):
			_made(int(seed_text.substr(1)))
		elif seed_text.begins_with("p"):
			main.mine.body.preset(int(seed_text.substr(1)))
		elif int(seed_text) > 0:
			main.mine.body.surprise(int(seed_text))
		else:
			main.mine.body.start_over()
		for tone: String in args.get("tones", "-").split(","):
			if tone != "-":
				main.mine.body.set_tone(float(tone))
			if "tab" in args:
				main.hud.bench.open(int(args.tab))
			await settle(main.mine)
			var box: AABB = main.mine._skin.get_aabb()
			var eye: Vector3 = main.mine._eyes[0].position
			var ends: PackedVector3Array = main.mine.body.ends()
			for view: String in args.get("views", "threeq").split(","):
				var a: Array = angles[view]
				c.yaw = a[0]
				c.pitch = a[1]
				var near := view in ["head", "face", "hand", "foot"]
				c.target = main.mine.position + (ends[0] if view == "hand" else ends[1] if view == "foot" else eye if near else box.get_center())
				c.dist = a[2] * (1.0 if near else maxf(box.size.y * 1.5, box.size.length()) / 3.2)
				c.snap()
				await frames(int(args.get("frames", "14")))
				await save("%s/b%s_t%s_%s.png" % [args.shots, seed_text, tone, view])
	get_tree().quit()


func mouse(kind: String, at: Vector2, button := MOUSE_BUTTON_LEFT, rel := Vector2.ZERO, shift := false) -> void:
	var e: InputEventMouse
	if kind == "move":
		e = InputEventMouseMotion.new()
		e.relative = rel
	else:
		e = InputEventMouseButton.new()
		e.button_index = button
		e.pressed = kind == "down"
		e.factor = 1.0
	e.position = at
	e.global_position = at
	e.shift_pressed = shift
	get_viewport().push_input(e, true)


## Точка тела на экране. `up`: 1 спина, 0 бок, -1 живот.
func on_body(node: int, up := 0.0) -> Vector2:
	var b: Sculptor = main.mine.body
	var s := b.sections()[node]
	return main.hud.editor._screen(b.nodes()[node] + Vector3(0, s.z + s.y * up, 0))


func stroke(from: Vector2, by: Vector2, steps := 12) -> void:
	mouse("move", from)
	await frames(1)
	mouse("down", from)
	for i in steps:
		mouse("move", from + by * float(i + 1) / steps, MOUSE_BUTTON_LEFT, by / steps)
		await frames(1)
	mouse("up", from + by)
	await frames(1)


func wheel(at: Vector2, steps: int, shift := false) -> void:
	mouse("move", at)
	await frames(1)
	for i in absi(steps):
		mouse("down", at, MOUSE_BUTTON_WHEEL_UP if steps > 0 else MOUSE_BUTTON_WHEEL_DOWN, Vector2.ZERO, shift)
		mouse("up", at, MOUSE_BUTTON_WHEEL_UP if steps > 0 else MOUSE_BUTTON_WHEEL_DOWN, Vector2.ZERO, shift)
		await frames(1)
	await get_tree().create_timer(0.6).timeout


var bad := 0


func expect(ok: bool, what: String) -> void:
	print("верно   " if ok else "НЕВЕРНО ", what)
	bad += 0 if ok else 1


func _hands() -> void:
	var b: Sculptor = main.mine.body
	b.start_over()
	main.camera.snap()
	await settle(main.mine)
	var n0 := b.nodes()
	var s0 := b.sections()
	await stroke(on_body(1), Vector2(0, -70))
	expect(b.nodes()[1].y > n0[1].y + 0.12, "позвонок шеи едет вверх за мышью")
	expect(b.nodes()[6].distance_to(n0[6]) < 0.01, "таз при этом стоит на месте")
	main._unhandled_key_input(_key(KEY_Z, true))
	expect(b.nodes() == n0, "Ctrl+Z возвращает тело")
	main._unhandled_key_input(_key(KEY_Y, true))
	expect(b.nodes() != n0, "Ctrl+Y повторяет")
	b.undo()
	await stroke(on_body(5, 0.8), Vector2(0, -60))
	var top := func(n: PackedVector3Array, s: PackedVector3Array, i: int) -> float: return n[i].y + s[i].z + s[i].y
	expect(top.call(b.nodes(), b.sections(), 5) > top.call(n0, s0, 5) + 0.08, "спину можно вытянуть вверх")
	b.undo()
	# сбоку живот виден между ногами
	main.camera.yaw = PI * 0.5
	main.camera.snap()
	await frames(2)
	await stroke(on_body(4, -0.7), Vector2(0, 60))
	expect(b.nodes()[4].y + b.sections()[4].z - b.sections()[4].y < n0[4].y + s0[4].z - s0[4].y - 0.05, "живот можно оттянуть вниз")
	main.camera.yaw = 1.02
	main.camera.snap()
	await frames(2)
	b.undo()
	await wheel(on_body(5, 0.45), 4)
	expect(b.sections()[5].x > s0[5].x * 1.25, "колесо утолщает")
	b.undo()
	expect(b.sections() == s0, "весь поворот колеса отменяется одним шагом")
	await wheel(on_body(5, 0.45), 4, true)
	expect(b.sections()[5].x < s0[5].x * 0.85 and b.sections()[5].y > s0[5].y * 1.1, "Shift + колесо сплющивает")
	b.undo()
	var d0: float = main.camera.dist
	await wheel(get_viewport().get_visible_rect().size * Vector2(0.5, 0.10), 3)
	expect(main.camera.dist < d0 and b.sections() == s0, "колесо в пустоте только приближает")
	var y0: float = main.camera.yaw
	await stroke(get_viewport().get_visible_rect().size * Vector2(0.45, 0.12), Vector2(80, 0))
	expect(absf(main.camera.yaw - y0) > 0.2 and b.nodes() == n0, "тянуть пустоту: поворот вида")
	main.camera.dist = 9.0 # окно робота квадратное, хвосту нужно место
	main.camera.yaw = y0
	main.camera.snap()
	await frames(2)
	var count := b.nodes().size()
	await stroke(on_body(count - 1), Vector2(130, 10))
	expect(b.nodes().size() > count, "хвост вытягивается, появляются позвонки: %d -> %d" % [count, b.nodes().size()])
	await _parts(b)
	print("ИТОГ: ", "всё верно" if bad == 0 else "ошибок %d" % bad)
	get_tree().quit(bad)


## Голова, ноги, краски: мышью по зверю и ползунками.
func _parts(b: Sculptor) -> void:
	b.start_over()
	main.camera.dist = 6.2
	main.camera.snap()
	await settle(main.mine)
	var bench: Bench = main.hud.bench
	var ed: Editor = main.hud.editor
	var head: Vector2 = ed._screen(main.mine._eyes[1].position)
	var y0 := b.nodes()[0].y
	await stroke(head, Vector2(0, -50))
	expect(b.nodes()[0].y > y0 + 0.08, "голову можно тянуть мышью")
	expect(bench.tab == 1, "щелчок по голове открывает её вкладку")
	b.undo()
	var size := b.knob("head.size")
	await wheel(head, 3)
	expect(b.knob("head.size") > size + 0.1, "колесо над головой увеличивает голову")
	b.undo()
	expect(is_equal_approx(b.knob("head.size"), size), "и отменяется одним шагом")
	var shin: PackedVector3Array = b.outline(2)[1]
	var leg := ed._screen(shin[1].lerp(shin[2], 0.5))
	var at := b.knob("limb1.at")
	await stroke(leg, Vector2(45, 0))
	expect(bench.tab == 2 and bench.limb == 1, "щелчок по ноге открывает её пару")
	expect(absf(b.knob("limb1.at") - at) > 0.02, "ногу можно передвинуть вдоль тела")
	b.undo()
	# ползунок настоящей мышью
	bench.open(1)
	await frames(3)
	var s: HSlider = bench._rows.find_child("head_ear", true, false)
	bench._scroll.ensure_control_visible(s)
	await frames(2)
	var r := s.get_global_rect()
	mouse("move", r.get_center())
	await frames(1)
	await stroke(r.position + r.size * Vector2(0.02, 0.5), Vector2(r.size.x * 0.7, 0))
	expect(b.knob("head.ear") > 0.6, "ползунок ушей отращивает уши: %.2f" % b.knob("head.ear"))
	b.undo()
	expect(b.knob("head.ear") < 0.01, "ползунок отменяется одним шагом")
	expect(b.add_limb(2) and b.limbs().size() == 3, "можно добавить руки")
	await frames(2)
	expect(b.choose("hide.cover", 2), "чешую можно сменить на шерсть")
	await settle(main.mine)
	expect(main.mine._fur.mesh != null, "и шерсть вырастает")
	var skin: Mesh = main.mine._skin.mesh
	b.palette(4)
	await frames(4)
	expect(main.mine._skin.mesh == skin and main.mine._mats.fur.get_shader_parameter("back").is_equal_approx(b.color("hide.back")), "краски меняются сразу, без новой сетки")
	for i in 6:
		b.drop_limb(i % 2)
	expect(b.limbs().size() == 1, "последнюю пару ног убрать нельзя")
	await settle(main.mine)
	expect(Genome_same(b), "описание переживает пересылку")


func Genome_same(b: Sculptor) -> bool:
	var other := Sculptor.new()
	return other.show(b.bytes()) and other.bytes() == b.bytes()


func _key(k: Key, ctrl := false) -> InputEventKey:
	var e := InputEventKey.new()
	e.physical_keycode = k
	e.pressed = true
	e.ctrl_pressed = ctrl
	return e


func _pair() -> void:
	var net: Net = main.net
	var hosting := "host" in args
	var name_ := "хозяин" if hosting else "гость"
	main.mine.body.surprise(11 if hosting else 12)
	# и то, что меняют ползунками, тоже должно дойти
	main.mine.body.add_limb(2 if hosting else 0)
	main.mine.body.turn("head.horn", 0.7)
	main.mine.body.choose("hide.cover", 1 if hosting else 2)
	main.mine.body.palette(5 if hosting else 6)
	var came := [0]
	net.body_came.connect(func(_s: int, _b: PackedByteArray) -> void: came[0] += 1)
	net.left.connect(func(why: String) -> void: print(name_, ": отключился. ", why))
	if hosting:
		print(name_, ": ", net.host())
	elif "join" in args:
		print(name_, ": ", net.join(args.join))
	else:
		while net.games.is_empty():
			await frames(1)
		var at: String = net.games.keys()[0]
		print(name_, ": сам нашёл игру «%s»" % net.games[at].name)
		net.join(at)
	while net.players() < 2 or main.views.size() < 2:
		await frames(1)
	var other: int = 1 if hosting else 0
	print(name_, ": вижу соседа, моё место ", net.slot)
	if "pose" in args:
		main.mine.body.start_over()
		main.mine.body.set_tone(0.25)
		await settle(main.mine)
		await settle(main.views[other])
		main.camera.snap()
		mouse("move", on_body(5, 0.4))
		await frames(9)
		await save(args.pose)
		get_tree().quit()
		return
	# лепим мышью, пока сосед лепит своё
	var late: Array[int] = []
	var before: int = came[0]
	for round_ in 6:
		var last: int = main.mine.body.nodes().size() - 1
		await stroke(on_body([0, last, 3, 5, last, 1][round_]), Vector2(randf_range(-60, 60), randf_range(-70, 40)), int(args.get("steps", "25")))
		if "ui" in args and round_ == 3:
			await save(args.ui)
	print(name_, ": пока лепил, пришло изменений соседа: ", came[0] - before)
	await get_tree().create_timer(float(args.get("wait", "3"))).timeout
	await settle(main.mine)
	if other not in main.views:
		print(name_, ": сосед ушёл раньше времени")
		get_tree().quit(1)
		return
	await settle(main.views[other])
	var bytes: PackedByteArray = main.mine.body.bytes()
	print(name_, ": моё ", hash(bytes), "/", main.mine.body.print(), " чужое ", hash(main.views[other].body.bytes()), "/", main.views[other].body.print())
	if "shot" in args:
		main.camera.snap()
		await frames(8)
		await save(args.shot)
	await get_tree().create_timer(2.0).timeout
	get_tree().quit()


## Общий план: по зверю на каждом месте.
func _group() -> void:
	main.hud.visible = false
	var c: Orbit = main.camera
	c.set_process(false)
	var who: PackedStringArray = args.get("who", "p0,p2,p1").split(",")
	for i in who.size():
		var v: CreatureView = main.mine if i == 0 else main._view(i)
		if who[i].begins_with("p"):
			v.body.preset(int(who[i].substr(1)))
		else:
			v.body.surprise(int(who[i]))
		v.rotation.y = float(args.get("turn", "0.55,0.30,0.05,0.2").split(",")[i])
	for i in who.size():
		await settle(main.views[i])
	var at: PackedStringArray = args.get("cam", "9.0,1.2,3.5,0.9,1.22,-2.4").split(",")
	c.fov = float(args.get("fov", "23"))
	c.look_at_from_position(Vector3(float(at[0]), float(at[1]), float(at[2])), Vector3(float(at[3]), float(at[4]), float(at[5])))
	await frames(int(args.get("frames", "8")))
	await save(args.group)
	get_tree().quit()
