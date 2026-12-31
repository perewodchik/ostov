extends Node
# Полёт: взлёт, набор высоты, планирование, разворот, пике, посадка, камни и вода.
#   tools/robot.sh flight=check [who=p9]
#   flight=папка who=p9   кадры: сложенные крылья, взлёт, мах, планирование, вираж

var main: Node3D
var args := {}
var bot: Node
var w: Walk
var b: Sculptor
var bad := 0
var low := 9.0 # ниже всего над землёй за всё время
var wing_low := 9.0
var fall_from := 0.0


func expect(ok: bool, what: String) -> void:
	print("верно   " if ok else "НЕВЕРНО ", what)
	bad += int(not ok)


func _ready() -> void:
	bot = get_parent()
	w = main.walk
	b = main.mine.body
	b.preset(int(args.get("who", "p9").substr(1)))
	await bot.settle(main.mine)
	main.go(true)
	await get_tree().process_frame
	await get_tree().process_frame
	if args.flight == "check":
		await _check()
	else:
		await _film()
	print("ИТОГ: ", "всё верно" if bad == 0 else "ошибок %d" % bad)
	get_tree().quit(bad)


func high() -> float:
	return w.position.y - maxf(Land.height(w.position.x, w.position.z), Land.water())


## `keys`: вбок, вперёд, рывок, пробел.
func hold(sec: float, way: float, keys: Vector4, each := Callable()) -> void:
	var left := sec
	while left > 0.0:
		main.camera.yaw = way + PI
		main.camera._idle = -99.0
		w.puppet = keys
		await get_tree().process_frame
		left -= get_process_delta_time()
		low = minf(low, w.position.y - Land.height(w.position.x, w.position.z))
		if each: each.call()


func start(at: Vector2, way: float) -> void:
	w.start(Vector3(at.x, Land.height(at.x, at.y), at.y), way)
	w.hull.at = w.position
	await hold(0.5, way, Vector4.ZERO)


## Прыжок и пробел ещё раз в воздухе.
func up(way: float) -> void:
	await hold(0.10, way, Vector4(0, 1, 0, 1))
	await hold(0.15, way, Vector4(0, 1, 0, 0))
	await hold(0.10, way, Vector4(0, 1, 0, 1))


func _check() -> void:
	print(">> крылья тянут на ", snappedf(b.wings(), 0.01), ", вес ", snappedf(b.measures().z if b.has_method("measures") else 0.0, 0.1))
	expect(b.wings() > 0.3, "крылья есть и поднимают")
	await start(Vector2(0, 0), 0.0)
	await up(0.0)
	expect(w.fly, "взлетел вторым пробелом")
	var flaps := b.flaps()
	await hold(2.5, 0.0, Vector4(0, 1, 0, 1))
	var top := high()
	expect(top > 4.0, "за 2,5 с набрал %.1f м" % top)
	expect(b.flaps() - flaps >= 2, "махов за это время %d" % (b.flaps() - flaps))
	var yaw := w.yaw
	await hold(2.0, PI * 0.9, Vector4(0, 1, 0, 0))
	expect(absf(angle_difference(yaw, w.yaw)) > 1.0, "развернулся на %.0f°" % rad_to_deg(absf(angle_difference(yaw, w.yaw))))
	expect(high() > top - 5.0 and w.fly, "планирует: было %.1f м, стало %.1f" % [top, high()])
	expect(w.speed > 4.0, "скорость на крыле %.1f м/с" % w.speed)
	# вверх без конца не уходит
	await hold(7.0, PI, Vector4(0, 1, 0, 1))
	expect(high() < Walk.SKY + 2.0, "потолок: %.1f м" % high())
	# край мира
	await hold(8.0, 0.0, Vector4(0, 1, 1, 1))
	expect(Vector2(w.position.x + 1.0, w.position.z + 4.0).length() < 80.0, "за край не улетел: %.0f м" % Vector2(w.position.x + 1.0, w.position.z + 4.0).length())
	# пике и посадка над сушей
	var down := func(from: Vector2, keys: Vector4, what: String) -> void:
		await start(from, PI)
		await up(PI)
		await hold(1.6, PI, Vector4(0, 0.2, 0, 1))
		var t := 0.0
		while w.fly and t < 12.0:
			await hold(0.1, PI + t * 2.0, keys)
			t += 0.1
		expect(not w.fly and t < 12.0, "%s: сел за %.1f с" % [what, t])
		await hold(0.6, PI, Vector4.ZERO)
		expect(absf(w.position.y - Land.height(w.position.x, w.position.z)) < 1.6 and not w.air, "%s: стоит" % what)
	await down.call(Vector2(0, -8), Vector4(0, 0.6, 0, 0), "плавная посадка")
	await down.call(Vector2(2, -10), Vector4(0, 0, 1, 0), "пике")
	# сквозь камни и деревья не летает
	var most := 0.0
	for k in 6:
		await start(Vector2(0, -6), TAU * k / 6.0)
		await up(TAU * k / 6.0)
		for n in 25:
			await hold(0.1, TAU * k / 6.0, Vector4(0, 1, 1, 0))
			var h := w.hull
			var turn := Basis(Vector3.UP, w.yaw)
			for c: Array in h.bones:
				var hit := h._touch(w.get_world_3d().direct_space_state, w.position + turn * c[0], w.position + turn * c[1], c[2])
				if hit: most = maxf(most, hit.deep)
	expect(most < 0.12, "глубже всего вошёл в твёрдое на %.2f м" % most)
	expect(low > -0.03, "под землю не уходил: %.3f м" % low)


func _film() -> void:
	DirAccess.make_dir_recursive_absolute(args.flight)
	main.hud.visible = false
	var c: Orbit = main.camera
	c.set_process(false)
	var shot := func(name: String, yaw: float, pitch: float, far: float) -> void:
		c.set_process(false)
		var at: Vector3 = main.mine.position + Vector3(0, 0.6, 0)
		var arm := Vector3(sin(yaw) * cos(pitch), sin(pitch), cos(yaw) * cos(pitch)) * far
		c.look_at_from_position(at + arm, at)
		await bot.frames(2)
		await bot.save("%s/%s.png" % [args.flight, name])
	await start(Vector2(0, 0), 0.0)
	await hold(1.0, 0.0, Vector4.ZERO)
	await shot.call("1_стоит", 0.9, 0.15, 4.5)
	await hold(0.6, 0.0, Vector4(0, 1, 0, 0))
	await shot.call("2_идёт", 1.5, 0.12, 4.5)
	await up(0.0)
	await hold(0.35, 0.0, Vector4(0, 1, 0, 1))
	await shot.call("3_взлёт", 0.8, 0.0, 6.0)
	await hold(1.6, 0.0, Vector4(0, 1, 0, 1))
	for k in 4:
		await hold(0.12, 0.0, Vector4(0, 1, 0, 1))
		await shot.call("4_мах%d" % k, 0.7, 0.05, 6.0)
	await hold(1.0, 0.0, Vector4(0, 1, 0, 0))
	await shot.call("5_планирует", 0.5, -0.35, 6.0)
	await hold(0.7, 1.9, Vector4(0, 1, 0, 0))
	await shot.call("6_вираж", w.yaw + PI, 0.25, 7.0)
	await hold(0.9, 1.9, Vector4(0, 0, 1, 0))
	await shot.call("7_пике", w.yaw + 1.4, 0.1, 6.0)
