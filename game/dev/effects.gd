extends Node
# Эффекты по одному, каждый на своём месте: tools/robot.sh effects=папка [only=splash,prints] [who=p0] [tag=a] [grade=2]
# Полёт и бег считаются без рисования, рисуются только последние кадры.
#   off=shafts,motes,grade выключает эффект: так снимаются кадры «без него»
#   price=1 меряет, сколько времени кадра занимает каждый эффект. Без видеокарты верны только доли
#   strip=6 every=2 снимает подряд несколько кадров

# имя: [откуда бежит x z, куда, как (вперёд, рывок), сколько секунд, прыжок за сколько до конца, камера: откуда смотрит, наклон, даль]
const SCENES := {
	splash = [Vector2(-10.6, 13.0), PI, 1.0, 1.3, 0.0, 4.5, 0.05, 3.4],
	dive = [Vector2(-10.6, 13.0), PI, 1.0, 1.5, 0.62, 4.5, 0.05, 3.8],
	wade = [Vector2(-10.6, 10.0), PI, 0.0, 1.3, 0.0, 0.6, 0.16, 3.4],
	prints = [Vector2(-4.4, 3.6), PI, 0.0, 1.5, 0.0, -0.25, 0.42, 4.2],
	dust = [Vector2(-4.4, 9.0), PI, 1.0, 1.2, 0.0, 1.57, 0.05, 3.4],
	sun = [Vector2(6.0, -9.0), 5.53, 0.0, 1.0, 0.0, 2.39, -0.04, 4.6],
	rim = [Vector2(-3.0, 2.0), 0.9, 0.0, 0.7, 0.0, 2.75, 0.04, 2.6],
	hip = [Vector2(-4.4, 9.0), PI, 1.0, 1.2, 0.0, 1.57, 0.04, 2.8],
	rump = [Vector2(-4.4, 9.0), PI, 1.0, 1.2, 0.0, 0.85, 0.02, 2.4],
	palms = [Vector2(4.0, 8.0), 1.2, 0.0, 0.8, 0.0, -1.3, 0.0, 4.6],
	home = [Vector2(0.0, 0.0), 0.3, 0.0, 0.3, 0.0, 0.92, 0.06, 4.6],
}
var main: Node3D
var args := {}


func _ready() -> void:
	RenderingServer.render_loop_enabled = false
	var c: Orbit = main.camera
	var w: Walk = main.walk
	var b: Sculptor = main.mine.body
	var tag: String = args.get("tag", "a")
	DirAccess.make_dir_recursive_absolute(args.effects)
	main.hud.visible = false
	var who: String = args.get("who", "p0")
	if who.begins_with("p"): b.preset(int(who.substr(1)))
	else: b.surprise(int(who))
	while not b.settled(): await get_tree().process_frame
	await get_tree().process_frame
	print("кадр зверь готов, мс ", Time.get_ticks_msec())
	main.shore.grade(int(args.get("grade", "2")))
	for what: String in args.get("off", "").split(",", false): _off(what)
	main.go(true)
	main.hud.visible = false
	if "price" in args:
		await _price(w, c)
		return
	for name_: String in args.get("only", ",".join(SCENES.keys())).split(","):
		var s: Array = SCENES[name_]
		RenderingServer.render_loop_enabled = false
		var at: Vector2 = s[0]
		w.start(Vector3(at.x, maxf(Land.height(at.x, at.y), Land.water() - 0.4), at.y), s[1])
		main.mine.stride(0.03, w.position, w.yaw, Vector3.ZERO, false)
		c.start_chase(b.frame(), s[1])
		var strip := int(args.get("strip", "1"))
		var every := int(args.get("every", "2"))
		var jump := float(args.get("jump", str(s[4])))
		var shot := 0
		var warm := int(args.get("warm", "6")) if strip == 1 else 1
		var last := int(float(args.get("time", str(s[3]))) * 30.0)
		get_viewport().use_taa = strip == 1 or "taa" in args
		for i in last + (strip - 1) * every + 1:
			c._idle = -99.0
			c.yaw = s[5]
			c.pitch = s[6]
			c.dist = s[7]
			if i == 0: c.snap()
			var left := last - i
			w.puppet = Vector4(sin(c.yaw + PI - s[1]), cos(c.yaw + PI - s[1]), s[2], float(jump != 0.0 and absi(left - int(jump * 30.0)) < 2))
			var draw := left < warm and (strip == 1 or (i - last) % every == 0)
			RenderingServer.render_loop_enabled = draw
			await get_tree().process_frame
			if draw:
				if i < last + 1: print("кадр рисую ", i, " мс ", Time.get_ticks_msec())
				await RenderingServer.frame_post_draw
				if left <= 0:
					get_viewport().get_texture().get_image().save_png("%s/%s_%s%s.png" % [args.effects, name_, tag, "" if strip == 1 else "_%03d" % shot])
					shot += 1
		print("кадр ", name_, " зверь ", w.position.snapped(Vector3.ONE * 0.01), " скорость ", snappedf(w.speed, 0.1), " камера ", c.global_position.snapped(Vector3.ONE * 0.1), " мс ", Time.get_ticks_msec())
	get_tree().quit()


func _off(what: String, on := false) -> void:
	var s: Shore = main.shore
	match what:
		"shafts": s._shafts.visible = on
		"motes": s._motes.visible = on
		"grade": s._env.adjustment_enabled = on
		"traces": s.traces.visible = on
		"fog": s._env.volumetric_fog_enabled = on


func _price(w: Walk, c: Orbit) -> void:
	get_viewport().use_taa = false
	for name_: String in args.get("only", "sun,splash").split(","):
		var s: Array = SCENES[name_]
		var at: Vector2 = s[0]
		RenderingServer.render_loop_enabled = false
		w.start(Vector3(at.x, maxf(Land.height(at.x, at.y), Land.water() - 0.4), at.y), s[1])
		c.start_chase(main.mine.body.frame(), s[1])
		for i in int(s[3] * 30.0):
			c._idle = -99.0; c.yaw = s[5]; c.pitch = s[6]; c.dist = s[7]
			if i == 0: c.snap()
			w.puppet = Vector4(sin(c.yaw + PI - s[1]), cos(c.yaw + PI - s[1]), s[2], 0)
			await get_tree().process_frame
		# дальше всё замирает: меняется только то, что рисуем
		get_tree().paused = true
		process_mode = Node.PROCESS_MODE_ALWAYS
		RenderingServer.render_loop_enabled = true
		await _time(3)
		print("кадр %-7s весь %.0f мс" % [name_, await _time(5)])
		for what: String in args.get("what", "shafts,motes,traces,grade,fog").split(",", false):
			# туда и обратно несколько раз: так дрожание машины не принять за цену
			var with := PackedFloat32Array()
			var bare := PackedFloat32Array()
			for i in 3:
				with.append(await _time(1))
				_off(what)
				bare.append(await _time(1))
				_off(what, true)
			print("кадр   %s %.0f мс" % [what, Meter.middle(with) - Meter.middle(bare)])
		get_tree().paused = false
	get_tree().quit()


func _time(n: int) -> float:
	var all := PackedFloat32Array()
	await RenderingServer.frame_post_draw # здесь ещё прежнее
	for i in n:
		var t := Time.get_ticks_usec()
		await RenderingServer.frame_post_draw
		all.append((Time.get_ticks_usec() - t) / 1000.0)
	return Meter.middle(all)
