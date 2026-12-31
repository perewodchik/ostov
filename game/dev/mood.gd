extends Node
# Лицо: tools/robot.sh mood=check числа, mood=папка [who=p11,p9] кадры спокойного, злого и испуганного.

var main: Node3D
var args := {}
var bot: Node
var bad := 0


func expect(ok: bool, what: String) -> void:
	print("верно   " if ok else "НЕВЕРНО ", what)
	bad += int(not ok)


func _ready() -> void:
	bot = get_parent()
	if args.mood == "check": await _check()
	else: await _film()
	print("ИТОГ: ", "всё верно" if bad == 0 else "ошибок %d" % bad)
	get_tree().quit(bad)


func _wait(secs: float) -> void:
	for i in int(secs * 60): await get_tree().process_frame


func _check() -> void:
	var mine: CreatureView = main.mine
	mine.body.preset(1)
	await bot.settle(mine)
	var foe: CreatureView = main._view(1)
	foe.body.preset(5)
	await bot.settle(foe)
	var f := FarWalk.new()
	f.view = foe
	main.add_child(f)
	f.set_process(false)
	f.home = false
	main.far[1] = f
	main.go(true)
	await _wait(0.5)
	foe.position = main.walk.position + Vector3(0, 0, 2)
	expect(mine.body.mood().length() < 0.01, "без повода лицо спокойное")
	main.strikes.landed.emit(foe, mine.position + Vector3.UP * 0.8, Vector3.FORWARD, 0.9, Strikes.BODY)
	await _wait(0.6)
	print(">> побит большим: ", mine.body.mood(), ", тот, кто бил: ", foe.anger, ", тяжелее в ", Mood.heft(foe, mine))
	expect(mine.fear > 0.5 and mine.body.mood().y > 0.5, "маленький боится того, кто намного больше")
	expect(foe.anger > 0.5 and foe.fear == 0.0, "большой злится и не боится")
	await _wait(7.0)
	expect(mine.fear == 0.0 and foe.anger == 0.0 and mine.body.mood().length() < 0.05, "через семь секунд оба успокоились")
	await _wait(3.0)
	main.strikes.landed.emit(mine, foe.position + Vector3.UP * 0.8, Vector3.FORWARD, 0.4, Strikes.BODY)
	await _wait(0.4)
	expect(foe.anger > 0.5 and foe.fear == 0.0, "большой от слабого удара злится")
	expect(mine.fear > 0.5, "рядом с разозлённым большим страшно")
	main.go(false)
	await _wait(1.0)
	expect(mine.anger == 0.0 and mine.fear == 0.0, "в редакторе лицо спокойное")


func _film() -> void:
	main.hud.visible = false
	for who: String in args.get("who", "p11").split(","):
		main.mine.body.preset(int(who.substr(1)))
		await bot.settle(main.mine)
		main.camera.set_process(false)
		main.mood.set_process(false)
		main.mine.calm = true
		for how: Array in [["0спокоен", 0.0, 0.0], ["1злится", 1.0, 0.0], ["2боится", 0.0, 1.0]]:
			main.mine.anger = how[1]
			main.mine.fear = how[2]
			main.mine.gaze = Vector3(1.2, 1.2, 6)
			main.mine._blink_in = 99.0
			await _wait(1.5)
			var n: PackedVector3Array = main.mine.body.nodes()
			var at: Vector3 = main.mine.position + n[0]
			main.camera.look_at_from_position(at + Vector3(0.75, 0.12, 0.85) * float(args.get("far", "1.1")), at + Vector3(0, 0.03, 0.05))
			main.camera.h_offset = 0
			main.camera.v_offset = 0
			await _wait(0.1)
			await bot.save("%s/%s_%s.png" % [args.mood, who, how[0]])
