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


## Удар, каким его объявляет игра.
class Fake:
	signal swung(view: CreatureView, at: Vector3, power: float, how: int)
	signal landed(view: CreatureView, at: Vector3, way: Vector3, power: float, what: int)


func _ready() -> void:
	get_tree().root.size = Vector2i(1600, 900)
	seed(7)
	AudioServer.add_bus_effect(0, _rec)
	var b: Sculptor = main.mine.body
	b.preset(int(String(args.get("who", "p0")).substr(1)))
	await robot.settle(main.mine)
	await _voice()
	var part: String = args.get("part", "all")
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
	while Time.get_ticks_msec() - from < 6000:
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
	var fake := Fake.new()
	main.sounds.hear_strikes(fake)
	for what in 6:
		fake.swung.emit(main.mine, w.position + Vector3.UP, 0.5, 0)
		await secs(0.15)
		fake.landed.emit(main.mine, w.position + Vector3.UP, Vector3.FORWARD, 0.5, what)
		await secs(0.35)
	for what: String in ["body", "stone", "wood", "ground", "water", "grass"]:
		main.sounds.swing(main.mine, w.position, 0.7)
		await secs(0.18)
		Sounds.hit(w.position + Vector3(0, 0.6, 0.8), what, 0.8)
		await secs(0.75)


## Ролик со звуком: godot --write-movie /tmp/к.avi --fixed-fps 30 ... -- ears=/dev/null part=film
func _film() -> void:
	main.hud.visible = false
	main.go(true)
	var w: Walk = main.walk
	var points := [[Vector2(1.5, 7.0), 0.45, 0.0], [Vector2(6.0, 12.0), 1.0, 0.0], [Vector2(2.0, 17.0), 1.0, 1.0], [Vector2(-13.0, 15.0), 1.0, 1.0]]
	var t := 0.0
	var leap := 0.0
	var roared := false
	while t < float(args.get("long", "17")):
		var dt := get_process_delta_time()
		t += dt
		leap -= dt
		var p := Vector2(w.position.x, w.position.z)
		var goal: Array = points[0]
		if points.size() > 1 and p.distance_to(goal[0]) < 1.6:
			points.pop_front()
			leap = 0.12 if points.size() <= 2 else leap
			print("кадр ", snappedf(t, 0.1), " место ", p)
		var deep: bool = Land.height(p.x, p.y) < Land.water() - 0.30
		if deep and points.size() == 1 and not roared:
			roared = true
			print("кадр ", snappedf(t, 0.1), " в воде, рычит")
			Sounds.cry.call_deferred(main.mine, Sounds.ROAR)
		var way: Vector2 = (goal[0] - p).normalized()
		var a := atan2(way.x, way.y)
		main.camera.yaw = lerp_angle(main.camera.yaw, w.yaw + PI + 0.55, 1.0 - exp(-dt * 1.4))
		var turn: float = main.camera.yaw + PI - a
		w.puppet = Vector4.ZERO if roared else Vector4(sin(turn) * goal[1], cos(turn) * goal[1], goal[2], float(leap > 0.0))
		await get_tree().process_frame
	print("кадр сыграно ", main.sounds.played)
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
		var e := InputEventKey.new()
		e.physical_keycode = KEY_R
		e.pressed = true
		Input.parse_input_event(e)
		await secs(3.0)
		robot.expect(main.sounds.played.get("cry2", 0) == 1, "R: зверь рычит")
	else:
		await secs(6.5)
		var p: Dictionary = main.sounds.played
		print("кадр гость слышал ", p)
		robot.expect(p.get("weight", 0) > 8, "слышны шаги соседа")
		robot.expect(p.get("swing", 0) > 0, "слышен его прыжок")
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
