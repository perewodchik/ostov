extends Node
# Растения: плоды и отклик, и сколько всё это стоит.
#   tools/robot.sh flora=check              плоды срываются, падают, катятся, отрастают; сеть может поправить
#   tools/robot.sh flora=cost [grade=2]     треугольники на экране и в тенях в лесу, на лугу и в манграх
var main: Node3D
var args := {}
var bad := 0


func expect(ok: bool, what: String) -> void:
	print("верно   " if ok else "НЕВЕРНО ", what)
	bad += int(not ok)


func _ready() -> void:
	main.hud.visible = false
	main.set_process(false)
	main.walk.set_process(false)
	main.camera.set_process(false)
	main._studio(false)
	if args.flora == "cost": await _cost()
	else: await _check()
	print("ИТОГ: ", "всё верно" if bad == 0 else "ошибок %d" % bad)
	get_tree().quit(bad)


func _check() -> void:
	var v: Valley = main.shore.valley
	var o := v.orchard
	var all := v.fruit_state()
	expect(all.size() > 120 and all.size() < 200, "кустов %d, плодов %d" % [all.size(), Array(all).reduce(func(a: int, b: int) -> int: return a + b)])
	expect(v.fruit_near(Vector3(-60, 0, 0), 3.0).is_empty(), "в море плодов нет")
	var at: Vector3 = o._bush[7].origin
	var f := v.fruit_near(at, 3.0)
	expect(not f.is_empty() and f.at.distance_to(at) < 2.0 and f.at.y > at.y + 0.2, "у куста плод на высоте %.2f м" % (f.at.y - at.y))
	var id: int = f.id
	var was: int = f.left
	expect(v.pick(id) and v.fruit_state()[id] == was - 1 and v.fruit_near(f.at, 3.0).left <= was, "плод сорван, осталось %d" % (was - 1))
	while v.pick(id): pass
	expect(v.fruit_state()[id] == 0 and not v.pick(id), "пустой куст больше не даёт")
	v.set_fruit(id, 3)
	expect(v.fruit_state()[id] == 3, "сеть вернула три плода")
	# удар по кусту
	var hit := id
	main.shore.shake(at + Vector3.UP * 0.5, 1.0)
	var fell := o._loose.size()
	expect(fell >= 1 and v.fruit_state()[hit] == 3 - fell, "от удара упало %d" % fell)
	# удар по пальме
	var palm: Transform3D = o._palms[0]
	main.shore.shake(palm.origin + Vector3.UP, 1.0)
	expect(o._loose.size() > fell, "с пальмы упало кокосов %d" % (o._loose.size() - fell))
	for i in 5: main.shore.shake(palm.origin + Vector3.UP, 1.0)
	expect(o._loose.size() <= fell + 3, "больше трёх кокосов пальма разом не даёт")
	for i in 60 * 12: o._process(1.0 / 60.0)
	var still := true
	var sunk := 0.0
	for l in o._loose:
		still = still and l.still
		sunk = maxf(sunk, absf(l.at.y - maxf(Land.height(l.at.x, l.at.z), Land.water()) - l.r * 0.9))
	expect(still and sunk < 0.10, "за 12 секунд всё улеглось, от земли не дальше %.0f мм" % (sunk * 1000.0))
	var g := v.fallen_near(o._loose[0].at, 0.5)
	expect(not g.is_empty() and v.take_fallen(g.slot, g.sort), "упавший плод можно взять")
	var before := v.fruit_state()[hit]
	for i in 60 * 100: o._process(1.0 / 60.0)
	expect(v.fruit_state()[hit] > before and o._loose.is_empty(), "плоды отрастают: было %d, стало %d, лежалые пропали" % [before, v.fruit_state()[hit]])
	await get_tree().process_frame


func _cost() -> void:
	main.shore.grade(int(args.get("grade", "2")))
	var vp := get_viewport().get_viewport_rid()
	var c: Orbit = main.camera
	for p: Array in [["гуща леса", 88.0, -104.0, 1.6, 100.0, -120.0, 3.0], ["лес с тропы", 100.0, -94.0, 1.8, 70.0, -92.0, 3.0], ["опушка", 66.0, -44.0, 3.0, 92.0, -98.0, 6.0], ["луг и великан", 60.0, 14.0, 2.0, 78.0, -6.0, 6.0], ["луг к лесу", 80.0, 14.0, 2.0, 88.0, -60.0, 5.0], ["мангры", 30.0, 92.0, 2.0, 18.0, 112.0, 1.0], ["лагуна", 4.0, -2.0, 1.8, 78.0, -6.0, 6.0], ["плоскогорье", 200.0, -15.0, 2.0, 222.0, -42.0, 3.0]]:
		var from := Vector3(p[1], maxf(Land.height(p[1], p[2]), Land.water()) + p[3], p[2])
		c.fov = 60.0
		c.look_at_from_position(from, Vector3(p[4], Land.height(p[4], p[5]) + p[6], p[5]))
		# прибор качества в первые кадры ставит своё
		main.meter.set_process(false)
		main.shore.grade(int(args.get("grade", "2")))
		main.shore.arrive(from)
		for i in 3: await get_tree().process_frame
		var n := []
		for pass_ in [RenderingServer.VIEWPORT_RENDER_INFO_TYPE_VISIBLE, RenderingServer.VIEWPORT_RENDER_INFO_TYPE_SHADOW]:
			n.append(RenderingServer.viewport_get_render_info(vp, pass_, RenderingServer.VIEWPORT_RENDER_INFO_PRIMITIVES_IN_FRAME) / 1000)
			n.append(RenderingServer.viewport_get_render_info(vp, pass_, RenderingServer.VIEWPORT_RENDER_INFO_DRAW_CALLS_IN_FRAME))
		print("кадр %-14s экран %5d тыс. треуг., %4d вызовов; тени %5d тыс., %4d вызовов" % [p[0], n[0], n[1], n[2], n[3]])
		expect(n[0] < 3000, "%s: на экране не больше 3 млн" % p[0])
