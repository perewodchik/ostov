extends Node
# Проверка звука без колонок: записывает то, что услышал бы игрок, и меряет.
#   tools/robot.sh ears=/tmp/уши.wav [who=p0] [part=shore|desk]
#   tools/robot.sh ears=/tmp/а.wav part=host   и рядом   ears=/tmp/б.wav part=127.0.0.1   слышен ли сосед

var main: Node3D
var robot: Node
var args := {}
var _rec := AudioEffectRecord.new()
var _marks := []
var _t0 := 0


func _ready() -> void:
	seed(7)
	if args.get("part", "") != "film":
		get_tree().root.size = Vector2i(1600, 900)
	else:
		RenderingServer.render_loop_enabled = false # рисовать начнём, когда зверь готов
	AudioServer.add_bus_effect(0, _rec)
	var b: Sculptor = main.mine.body
	b.preset(int(String(args.get("who", "p0")).substr(1)))
	await robot.settle(main.mine)
	await _voice()
	var part: String = args.get("part", "all")
	if part == "fists":
		await _fists()
		return
	if part == "sky":
		await _sky()
		return
	if part == "nest":
		await _nest()
		return
	if part == "crawl":
		await _crawl()
		return
	if part == "film":
		await _film()
		return
	if part not in ["all", "desk", "shore"]:
		await _pair(part)
		return
	_rec.set_recording_active(true)
	_t0 = Time.get_ticks_msec()
	if part in ["all", "desk"]:
		await _desk()
	if part in ["all", "shore"]:
		await _shore()
	mark("конец")
	_rec.set_recording_active(false)
	var w := _rec.get_recording()
	w.save_to_wav(args.ears)
	_measure(w)
	_check()
	get_tree().quit()


func mark(what: String) -> void:
	_marks.append([(Time.get_ticks_msec() - _t0) / 1000.0, what])


func secs(s: float) -> void:
	await get_tree().create_timer(s).timeout


## Ждёт, пока у зверя появятся все голоса.
func _voice() -> void:
	var from := Time.get_ticks_msec()
	# в медленной съёмке кадров за это время мало, поэтому ждём и по ним
	var seen := 0
	while Time.get_ticks_msec() - from < 6000 or seen < 300:
		seen += 1
		await get_tree().process_frame
		var b: Dictionary = main.sounds._beast(main.mine)
		if b.get("fresh", 0) and b.cries.all(func(l: Array) -> bool: return l.size() >= 3):
			robot.expect(b.kilos > 5.0, "голос готов за %d мс, вес %.0f кг, нота %.0f Гц" % [Time.get_ticks_msec() - from, b.kilos, Voice.note(b.bytes, b.kilos)])
			return
	robot.expect(false, "голос не появился")


func _desk() -> void:
	mark("стол, тишина")
	await secs(3.0)
	mark("взял глаз и прилепил")
	main.hud.tray.drawer = -1
	main.hud.tray.open(0)
	await robot.stick(0, func() -> Vector2: return robot.on_body(1.5, 0.7, 0.8))
	var tile: Control = main.hud.tray._row.get_child(0)
	await secs(1.2)
	mark("выбросил")
	await robot.stroke(tile.get_global_rect().get_center(), tile.get_global_rect().get_center() + Vector2(0, -20), 6)
	await secs(0.8)
	mark("тянет спину")
	var ed: Editor = main.hud.editor
	ed.select(-1)
	ed.look_whole()
	main.camera.snap()
	await robot.frames(8)
	var n: Vector2 = ed.screen(ed.body().nodes()[5])
	await robot.stroke(n, n + Vector2(0, -90), 40)
	await secs(0.6)
	mark("назад и вперёд")
	for name_: String in ["undo", "redo", "dice"]:
		for r in main.hud.find_children(name_, "Control", true, false):
			r.pressed.emit()
		await secs(0.7)
	await robot.settle(main.mine)
	main.mine.body.undo()
	await robot.settle(main.mine)
	await secs(0.8)


func _shore() -> void:
	mark("вышел на берег")
	main.go(true)
	var w: Walk = main.walk
	w.puppet = Vector4.ZERO
	await secs(3.0)
	for leg: Array in [["шагом", 3.0, Vector4(0, 0.45, 0, 0)], ["бежит", 3.0, Vector4(0, 1, 0, 0)], ["рывок", 2.5, Vector4(0, 1, 1, 0)], ["прыжок", 0.25, Vector4(0, 1, 1, 1)], ["приземлился", 2.0, Vector4(0, 1, 1, 0)], ["стоит", 1.5, Vector4.ZERO]]:
		mark(leg[0])
		w.puppet = leg[2]
		await secs(leg[1])
	mark("рык")
	main.sounds._cry(main.mine, Sounds.ROAR)
	await secs(2.5)
	# к воде: туда, где земля ниже
	mark("к воде и по воде")
	main.sounds._quiet.clear()
	var until := Time.get_ticks_msec() + 9000
	while Time.get_ticks_msec() < until:
		var p := w.position
		var down := -Vector2(Land.height(p.x + 1.0, p.z) - Land.height(p.x - 1.0, p.z), Land.height(p.x, p.z + 1.0) - Land.height(p.x, p.z - 1.0)).normalized()
		if Land.height(p.x, p.z) > Land.water():
			down = (Vector2(-14, p.z) - Vector2(p.x, p.z)).normalized()
		var a: float = atan2(down.x, down.y) - (main.camera.yaw + PI)
		w.puppet = Vector4(-sin(a), cos(a), 0, float(Time.get_ticks_msec() % 3000 < 100))
		await get_tree().process_frame
	w.puppet = Vector4.ZERO
	mark("удары")
	for what: String in ["body", "stone", "wood", "ground", "water", "grass"]:
		main.sounds.swing(main.mine, w.position, 0.7)
		await secs(0.18)
		Sounds.hit(w.position + Vector3(0, 0.6, 0.8), what, 0.8)
		await secs(0.75)


## Настоящий удар: через сколько после взмаха рука доходит и что при этом слышно.
func _fists() -> void:
	var f: Node = load("res://dev/fists.gd").new()
	f.main = main
	f.args = {fists = "none"}
	robot.add_child(f)
	main.go(true)
	f.watch_pushes()
	var home: Vector3 = Shore.place(0)
	var went := [0.0]
	var log_ := []
	main.strikes.swung.connect(func(_v: CreatureView, _a: Vector3, p: float, how: int) -> void:
		went[0] = main.sounds._clock
		log_.append("взмах %d сила %.2f" % [how, p]))
	main.strikes.landed.connect(func(_v: CreatureView, _a: Vector3, _w: Vector3, p: float, what: int) -> void:
		log_.append("через %3.0f мс попал в %s, сила %.2f" % [(main.sounds._clock - went[0]) * 1000.0, ["зверя", "камень", "ствол", "куст", "песок", "воду"][what], p]))
	for who: String in args.get("who", "p0").split(","):
		await f.wear(main.mine, who)
		await secs(0.8)
		var at: Vector3 = home + Vector3(0, 0, main.mine.body.reach_out(0.8) + 0.5)
		at.y = Land.height(at.x, at.z)
		main.sounds.played.clear()
		main.sounds._quiet.clear()
		main.sounds._met.clear()
		main.sounds._beast(main.mine).murmur = 99.0
		await f.foe("p1", at, PI * 0.5)
		await secs(2.2)
		robot.expect(main.sounds.played.get("cry%d" % Sounds.CALL, 0) == 1, who + ": увидел соседа и поздоровался один раз")
		main.net.cry_came.emit(1, Sounds.ROAR)
		await secs(3.0)
		robot.expect(main.sounds.played.get("cry%d" % Sounds.CALL, 0) == 2, who + ": ответил на рык соседа")
		for n in 3:
			main.far[1].set_meta("at", at)
			main.far[1].set_meta("push", Vector3.ZERO)
			log_.clear()
			main.sounds.played.clear()
			await f.blow(Vector2(home.x, home.z), 0.0, n)
			print("кадр ", who, " удар ", n, ": ", ", ".join(log_), "  ", main.sounds.played)
			robot.expect(main.sounds.played.get("hit_body", 0) == 1, "шлепок ровно один")
		var tooth: String = {3: "bite_beak", 4: "bite_jaws", 5: "bite_trunk"}[main.mine.body.mouth()]
		main.far[1].set_meta("at", at)
		main.far[1].set_meta("push", Vector3.ZERO)
		log_.clear()
		main.sounds.played.clear()
		await f.blow(Vector2(home.x, home.z), 0.0, 0, 0.13, true)
		print("кадр ", who, " укус: ", ", ".join(log_), "  ", main.sounds.played)
		robot.expect(main.sounds.played.get(tooth, 0) == 1 and main.sounds.played.get("hit_body", 0) == 1, "укус: рот щёлкнул один раз и попал")
		main.sounds.played.clear()
		for n in 8:
			await f.blow(Vector2(home.x, home.z), 0.0, n)
		var effort: int = main.sounds.played.get("cry%d" % Sounds.EFFORT, 0) + main.sounds.played.get("cry%d" % Sounds.SNARL, 0)
		robot.expect(effort > 0 and effort < 8, "кряхтит на ударе, но не каждый раз: %d из 8" % effort)
		main._forget(1)
		main.strikes._live.clear()
	await f.wear(main.mine, "p0")
	var marks: Dictionary = f._marks()
	for what: String in marks:
		var p: Vector3 = marks[what][0]
		var from: Vector2 = Vector2(p.x, p.z) - Vector2(sin(0.3), cos(0.3)) * (marks[what][1] + 0.55)
		log_.clear()
		main.sounds.played.clear()
		await f.blow(from, 0.3, 0)
		print("кадр ", what, ": ", ", ".join(log_), "  ", main.sounds.played)
	print("ИТОГ ошибок: %d" % robot.bad)
	get_tree().quit()


## Небо, полёт, рыба, испуг и злость: `part=sky`, зверь с крыльями, `who=p9` кожа, `who=p10` перья.
func _sky() -> void:
	var s: Sounds = main.sounds
	var w: Walk = main.walk
	var sky: Weather = main.weather
	var me: CreatureView = main.mine
	var db := func(what: String) -> float: return s._rings[what].volume_db
	var n := func(what: String) -> int: return s.played.get(what, 0)
	_rec.set_recording_active(true)
	_t0 = Time.get_ticks_msec()
	main.go(true)
	w.puppet = Vector4.ZERO
	mark("ясный день")
	sky.set_now(12.0, Weather.CLEAR)
	await secs(4.0)
	robot.expect(db.call("insects") > -36.0 and db.call("night") < -45.0 and db.call("rain") < -45.0 and db.call("air") < -50.0, "днём жужжат, сверчков, дождя и ветра в ушах нет")
	mark("ночь")
	sky.set_now(0.5, Weather.CLEAR)
	s._far_in = 1.0
	await secs(5.0)
	robot.expect(db.call("night") > -20.0 and db.call("insects") < -45.0 and n.call("dark") > 0, "ночью сверчки %.0f дБ, дневные молчат, кто-то ухает" % db.call("night"))
	mark("ливень и гром")
	sky.set_now(12.0, Weather.RAIN)
	s._thunder_in = 1.0
	await secs(6.0)
	robot.expect(db.call("rain") > -12.0 and n.call("thunder") == 1, "дождь %.0f дБ, гром один" % db.call("rain"))
	robot.expect(Sounds.under(Vector3(0, Land.height(0, 0), 0)) != "sand", "сухого песка в дождь нет")
	mark("дождь кончился, капает")
	sky.set_now(12.0, Weather.CLEAR)
	sky.soaked = 1.0
	await secs(3.0)
	robot.expect(n.call("drip") >= 3, "с листьев капает: %d" % n.call("drip"))
	sky.soaked = 0.0
	mark("злится")
	me.anger = 1.0
	await secs(3.0)
	robot.expect(n.call("cry%d" % Sounds.GROWL) >= 1, "злой рычит")
	mark("боится")
	me.anger = 0.0
	me.fear = 1.0
	await secs(3.0)
	robot.expect(n.call("cry%d" % Sounds.FEAR) >= 1, "испуганный пищит")
	me.fear = 0.0
	mark("рыба и еда")
	for k in 3:
		Sounds.flop(w.position + Vector3.UP * 0.5)
		await secs(0.8)
	Sounds.eat(me)
	await secs(1.6)
	mark("машет крыльями")
	var wing := "wing_feather" if s._beast(me).plume else "wing_skin"
	for k in 90:
		w.puppet = Vector4(0, 1, 0, float(k % 30 > 4))
		await secs(0.05)
	robot.expect(w.fly and n.call(wing) > 1 and n.call("swing_big") == 0, "летит, звучат крылья %s: %d" % [wing, n.call(wing)])
	mark("летит быстро")
	w.puppet = Vector4(0, 1, 1, 0)
	var top := -99.0
	for k in 50:
		await secs(0.05)
		top = maxf(top, db.call("air"))
	robot.expect(top > -16.0, "свистит в ушах: %.0f дБ" % top)
	mark("конец")
	_rec.set_recording_active(false)
	var got := _rec.get_recording()
	got.save_to_wav(args.ears)
	_measure(got)
	print("кадр сыграно ", s.played)
	print("ИТОГ ошибок: %d" % robot.bad)
	get_tree().quit()


## Рождение: `part=nest`. Всё в двух метрах от зверя, для сравнения там же удар по камню.
func _nest() -> void:
	main.sounds.set_process(false) # прибой и голоса мешают мерить
	main.go(true)
	await secs(1.0)
	AudioServer.set_bus_mute(AudioServer.get_bus_index(Sounds.TRACKS[2]), true)
	var at: Vector3 = main.walk.position + Vector3(1.5, 0.5, 1.5)
	main.sounds.played.clear()
	var whole: AudioStreamWAV
	for what: Array in [
		["удар по камню", func() -> void: Sounds.hit(at, "stone", 1.0)],
		["толчок", func() -> void: Sounds.shell(at, Sounds.KNOCK, 0.6)],
		["толчок малыша", func() -> void: Sounds.shell(at, Sounds.KNOCK, 0.6, 10.0)],
		["трещина", func() -> void: Sounds.shell(at, Sounds.CRACK, 0.6)],
		["развалилась", func() -> void: Sounds.shell(at, Sounds.BURST, 1.0)],
		["солома", func() -> void: Sounds.straw(at, 0.6)],
		["отряхнулся", func() -> void: Sounds.shake(main.mine)],
	]:
		# у каждого своя запись: часы у записи свои, и в общей соседние звуки залезли бы друг к другу
		main.sounds._quiet.clear() # за время `_process` эти сроки не идут
		_marks.clear()
		_t0 = Time.get_ticks_msec()
		_rec.set_recording_active(true)
		mark(what[0])
		await secs(0.1)
		what[1].call()
		await secs(1.6)
		mark("конец")
		_rec.set_recording_active(false)
		var got := _rec.get_recording()
		_measure(got)
		if whole:
			whole.data = whole.data + got.data
		else:
			whole = got
	whole.save_to_wav(args.ears)
	var p: Dictionary = main.sounds.played
	print("кадр сыграно ", p)
	robot.expect(p.get("shell_knock", 0) == 2 and p.get("shell_crack", 0) == 1 and p.get("shell_burst", 0) == 1 and p.get("straw", 0) == 1 and p.get("shake", 0) == 1, "каждый звук рождения сыгран")
	print("ИТОГ ошибок: %d" % robot.bad)
	get_tree().quit()


## Нелепые звери: у кого брюхо на земле, тот шуршит, а в воде любой плещет. Тела даёт `cargo run -p creature --example freaks`.
func _crawl() -> void:
	var f: Node = load("res://dev/fists.gd").new()
	f.main = main
	f.args = {fists = "none"}
	robot.add_child(f)
	main.go(true)
	var w: Walk = main.walk
	for who: String in args.get("who", "p0,b0,b1,b2").split(","):
		await f.wear(main.mine, who)
		await secs(0.8)
		var lies: float = main.mine.body.stance().w
		for place: Array in [["по песку", Vector2(-4.4, 3.6), PI], ["по траве", Vector2(3.0, 6.0), 0.5], ["по воде", Vector2(-10.6, 13.0), PI]]:
			var at: Vector2 = place[1]
			w.start(Vector3(at.x, maxf(Land.height(at.x, at.y), Land.water() - 0.5), at.y), place[2])
			await secs(0.3)
			main.sounds.played.clear()
			var t := 0.0
			var loud := -99.0
			while t < 1.6:
				main.camera.yaw = place[2] + PI
				w.puppet = Vector4(0, 1, 0, 0)
				await get_tree().process_frame
				t += get_process_delta_time()
				var drag: Variant = main.sounds._beast(main.mine).drag
				if drag and drag.playing:
					loud = maxf(loud, drag.volume_db)
			w.puppet = Vector4.ZERO
			print("кадр %s лежит на %.2f, %s: %.1f м/с, волочится %.0f дБ, %s" % [who, lies, place[0], w.speed, loud, main.sounds.played])
			if lies > 0.8 or place[0] == "по воде":
				robot.expect(loud > -25.0, "слышно тело " + place[0])
			elif lies < 0.2:
				robot.expect(loud < -50.0, "на ногах не шуршит")
	print("ИТОГ ошибок: %d" % robot.bad)
	get_tree().quit()


## Ролик со звуком: подбежал к соседу, ударил трижды, зарычал, потом вода, прыжок и удар по воде.
##   godot --write-movie /tmp/к.avi --fixed-fps 30 --resolution 1280x720 -- ears=/dev/null part=film [scene=0,1] [who=p0] [foe=p1]
func _film() -> void:
	RenderingServer.render_loop_enabled = "dry" not in args and "peek" not in args
	var f: Node = load("res://dev/fists.gd").new()
	f.main = main
	f.args = {fists = "none"}
	robot.add_child(f)
	main.hud.visible = false
	main.go(true)
	main.hud.visible = false
	main.shore.grade(int(args.get("grade", "2")))
	f.watch_pushes()
	var peeked := 0
	if "peek" in args:
		get_viewport().use_taa = false
	var w: Walk = main.walk
	var c: Orbit = main.camera
	for scene: String in args.get("scene", "0,1").split(","):
		var turn := PI
		var from: Vector2 = [Vector2(-4.4, 9.2), Vector2(-11.5, 16.0)][int(scene)]
		w.start(Vector3(from.x, maxf(Land.height(from.x, from.y), Land.water() - 0.4), from.y), turn)
		c.start_chase(main.mine.body.frame(), turn)
		if scene == "0":
			var p := Vector3(-4.4, 0, 3.0)
			p.y = Land.height(p.x, p.z)
			await f.foe(args.get("foe", "p1"), p, PI * 0.5)
		# миг, что делать: [с, до, вперёд, рывок, прыжок], камера [откуда, наклон, даль]
		var plan: Array = [[[0.0, 1.0, 0.45, 0.0], [1.0, 9.0, 1.0, 1.0]], [[0.0, 1.2, 1.0, 0.0], [1.2, 3.3, 1.0, 1.0], [3.3, 3.9, 0.5, 0.0]]][int(scene)]
		var blows: Array = [[], [4.9]][int(scene)]
		var stop := 99.0
		var roar: float = [99.0, 6.1][int(scene)]
		var till: float = [99.0, 7.8][int(scene)]
		var t := -0.25 # постоял, камера встала: это вырежет монтаж
		var first := true
		while t < till:
			var side: float = wrapf(turn + PI + ([1.15, 0.85][int(scene)] as float), -PI, PI)
			var way := Vector2.ZERO
			var dash := 0.0
			if t < stop:
				for leg: Array in plan:
					if t >= leg[0] and t < leg[1]:
						way = Vector2(0, leg[2])
						dash = leg[3]
			if scene == "0" and stop > 90.0:
				var gap := absf(w.position.z - main.far[1].view.position.z)
				if gap < main.mine.body.reach_out(0.8) + 1.1:
					stop = t
					blows = [t + 0.35, t + 1.0, t + 1.65]
					roar = t + 2.9
					till = t + 4.6
			w.puppet = Vector4(sin(side + PI - turn) * way.y, cos(side + PI - turn) * way.y, dash, float(scene == "1" and absf(t - 2.0) < 0.05))
			if blows and t >= blows[0]:
				blows.pop_front()
				c.yaw = turn + PI
				if scene == "1":
					main.strikes._count = 1
				main.strikes._rest = 0.0
				main.strikes.press(true)
				main.strikes._process(0.0)
				main.strikes.press(false)
				main.strikes._want = [0.0, 0.0]
			if t >= roar:
				roar = 99.0
				Sounds.cry(main.mine, Sounds.ROAR)
			c.yaw = side
			c.pitch = [0.07, 0.13][int(scene)]
			c.dist = [4.5, 3.9][int(scene)]
			c._idle = -99.0
			if t < 0.0:
				w.puppet = Vector4.ZERO
				c.snap()
			elif first:
				first = false
				print("кадр сцена ", scene, " с кадра ", Engine.get_process_frames())
			await get_tree().process_frame
			t += get_process_delta_time()
			if "peek" in args:
				# только каждый двенадцатый кадр: посмотреть, как стоит камера
				peeked += 1
				if peeked % 12 == 0:
					RenderingServer.render_loop_enabled = true
					await RenderingServer.frame_post_draw
					get_viewport().get_texture().get_image().save_jpg("%s/%03d.jpg" % [args.peek, peeked / 12], 0.9)
					RenderingServer.render_loop_enabled = false
		print("кадр сцена ", scene, " до кадра ", Engine.get_process_frames(), " место ", w.position.snapped(Vector3.ONE * 0.1), " ", main.sounds.played)
		main.sounds.played.clear()
	get_tree().quit()


## Две копии: хозяин бегает, прыгает и рычит, гость стоит и слушает.
func _pair(part: String) -> void:
	var name_ := "хозяин" if part == "host" else "гость"
	print(name_, ": ", main.net.host() if part == "host" else main.net.join(part))
	while main.net.players() < 2 or main.views.size() < 2:
		await get_tree().process_frame
	await secs(2.5)
	main.sounds.played.clear()
	if part == "host":
		main.go(true)
		var w: Walk = main.walk
		for leg: Array in [[2.0, Vector4(0, 1, 0, 0)], [0.2, Vector4(0, 1, 0, 1)], [2.0, Vector4(0, 1, 0, 0)], [0.5, Vector4.ZERO]]:
			w.puppet = leg[1]
			await secs(leg[0])
		main.strikes.press(true)
		await secs(0.1)
		main.strikes.press(false)
		await secs(1.0)
		robot.expect(main.sounds.played.get("swing", 0) + main.sounds.played.get("swing_big", 0) > 1, "слышен свой взмах")
		var e := InputEventKey.new()
		e.physical_keycode = KEY_R
		e.pressed = true
		Input.parse_input_event(e)
		await secs(3.0)
		robot.expect(main.sounds.played.get("cry2", 0) == 1, "R: зверь рычит")
	else:
		await secs(7.6)
		var p: Dictionary = main.sounds.played
		print("кадр гость слышал ", p)
		robot.expect(p.get("weight", 0) > 8, "слышны шаги соседа")
		robot.expect(p.get("swing", 0) + p.get("swing_big", 0) > 1, "слышны его прыжок и взмах")
		robot.expect(p.get("cry2", 0) == 1, "слышен его рык, один раз")
	print("ИТОГ ошибок: %d" % robot.bad)
	get_tree().quit()


func _measure(w: AudioStreamWAV) -> void:
	var d := w.data
	var step := 4 if w.stereo else 2
	var rate := w.mix_rate
	var top := 0
	for k in _marks.size() - 1:
		var from := int(_marks[k][0] * rate)
		var to := mini(int(_marks[k + 1][0] * rate), d.size() / step)
		var most := 0
		var best := 0.0
		var sum := 0.0
		var part := 0.0
		var n := 0
		for i in range(from, to, 2):
			var x := d.decode_s16(i * step)
			most = maxi(most, absi(x))
			part += float(x) * x
			n += 1
			if n == rate / 20:
				best = maxf(best, part / n)
				sum += part
				part = 0.0
				n = 0
		top = maxi(top, most)
		print("кадр %5.1f с  %-22s обычно %5.1f дБ, громче всего %5.1f дБ, пик %5.1f дБ" % [_marks[k][0], _marks[k][1], 10.0 * log(maxf(sum / maxf((to - from) / 2.0, 1.0), 1.0) / 1073741824.0) / log(10.0), 10.0 * log(maxf(best, 1.0) / 1073741824.0) / log(10.0), 20.0 * log(maxf(most, 1.0) / 32768.0) / log(10.0)])
	robot.expect(top < 32000, "нигде не хрипит: пик %d из 32767" % top)
	robot.expect(top > 3000, "не тишина")


func _check() -> void:
	var p: Dictionary = main.sounds.played
	print("кадр сыграно ", p)
	var must := []
	var part: String = args.get("part", "all")
	if part in ["all", "desk"]:
		must += ["clay_take", "clay_stick", "clay_toss", "clay_pull", "undo", "redo", "rattle", "ui_hover"]
	if part in ["all", "shore"]:
		must += ["go_out", "weight", "step_water", "splash", "swing", "hit_body", "hit_stone", "hit_wood", "hit_ground", "cry%d" % Sounds.ROAR]
	for what: String in must:
		robot.expect(p.get(what, 0) > 0, "звучит " + what)
	print("ИТОГ ошибок: %d" % robot.bad)
