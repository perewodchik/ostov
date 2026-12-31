extends Node
# Буря: робот наугад лепит, тянет, гнёт, растит, удаляет, отменяет, меняет зверей и бегает,
# а после каждого кадра проверяется вся показанная сетка.
#   tools/robot.sh storm=сколько жестов [seed=1] [joints=0: без суставов и позвонков]

var main: Node3D
var args := {}
var bot: Node
var ed: Editor
var tray: Tray
var b: Sculptor
var rng := RandomNumberGenerator.new()
var said := {}
var bad := 0
var seen := 0
var doing := ""
var refused := {}
var since := 0 # с какого мига плохо
var waves: Array[int] = []


func _ready() -> void:
	bot = get_parent()
	ed = main.hud.editor
	tray = main.hud.tray
	b = main.mine.body
	rng.seed = int(args.get("seed", "1"))
	get_tree().root.size = Vector2i(1600, 900)
	main.shore.visible = false
	b.preset([0, 1, 2, 4, 5, 6, 7, 8][rng.randi() % 8])
	b.dye("cover", 0, Color.BLACK)
	await bot.settle(main.mine)
	var n := int(args.storm)
	for i in n:
		var t0 := Time.get_ticks_msec()
		await _gesture(i)
		if Time.get_ticks_msec() - t0 > 3000: print("кадр долго ", doing, " ", Time.get_ticks_msec() - t0, " мс")
	print("ИТОГ: жестов %d, кадров проверено %d, плохих %d" % [n, seen, bad])
	print("ИТОГ: вспышки, мс: ", waves)
	for k: String in said: print(">> ", said[k], " раз: ", k)
	for k: String in refused: print(">> садится: ", k, " ", refused[k])
	get_tree().quit(mini(bad, 1))


## Кадр: движок сделал своё, смотрим, цела ли сетка.
func _frame(many := 1) -> void:
	for i in many:
		await get_tree().process_frame
		seen += 1
		var h := String(b.health())
		if h == "" and since > 0:
			waves.append(Time.get_ticks_msec() - since)
			since = 0
		if h:
			if since == 0: since = Time.get_ticks_msec()
			bad += 1
			var key := h.get_slice(" вместо", 0).get_slice(":", 0) + ": " + h.get_slice(" | ", 0).get_slice(" ", 8) + h.get_slice(" | ", 0).get_slice(" ", 9)
			if key not in said: print("НЕВЕРНО кадр ", seen, " ", doing, " | ", h)
			said[key] = said.get(key, 0) + 1


func _drag(from: Vector2, to: Vector2, steps: int, mod := "") -> void:
	bot.mouse("move", from)
	await _frame()
	bot.mouse("down", from, MOUSE_BUTTON_LEFT, Vector2.ZERO, mod)
	await _frame()
	var way := to + Vector2(rng.randf_range(-200, 200), rng.randf_range(-150, 150))
	for i in steps:
		var t := (i + 1.0) / steps
		var p := from.lerp(way, t).lerp(way.lerp(to, t), t)
		bot.mouse("move", p, MOUSE_BUTTON_LEFT, Vector2.ZERO, mod)
		await _frame()
	bot.mouse("up", to, MOUSE_BUTTON_LEFT, Vector2.ZERO, mod)
	await _frame()


func _spot() -> Vector2:
	var n := b.nodes()
	return ed.screen(n[rng.randi() % n.size()] + Vector3(rng.randf_range(-0.1, 0.1), rng.randf_range(-0.25, 0.2), rng.randf_range(-0.2, 0.2)))


func _gesture(i: int) -> void:
	var kind := rng.randi() % (20 if args.get("joints", "1") == "0" else 24)
	var steps := rng.randi_range(2, 14)
	match kind:
		0, 1, 2, 3, 4:
			var d := rng.randi() % 9
			tray.drawer = -1
			tray.open(d)
			await _frame(rng.randi_range(1, 6))
			var tiles := tray._row.get_children()
			var t: Control = tiles[rng.randi() % tiles.size()]
			doing = "лепит %s #%d" % [t.name, i]
			var was := b.parts()
			await _drag(t.get_global_rect().get_center(), _spot(), steps, ["", "", "", "shift"][rng.randi() % 4])
			var key := "%s %s" % [Tray.NAMES[d], "села" if b.parts() > was or d == 6 else "нет"]
			refused[key] = refused.get(key, 0) + 1
		5, 6, 7:
			doing = "двигает #%d" % i
			await _drag(_spot(), _spot(), steps, ["", "", "ctrl", "alt"][rng.randi() % 4])
		8, 9, 10:
			if b.parts() > 0 and not b.waking():
				var p := rng.randi() % b.parts()
				ed.select(p)
				await _frame()
				var h := b.handles(p, false)
				if h.is_empty():
					print("НЕВЕРНО: у части ", p, " из ", b.parts(), " нет ручек, облик ", b.part_look(p))
					return
				var j: PackedVector3Array = h.joints
				doing = "гнёт %s #%d" % [Look.part_name(b.part_look(p)), i]
				var from := ed.screen(j[1 + rng.randi() % (j.size() - 1)]) if j.size() > 1 else ed._tip_bead()
				await _drag(from, from + Vector2(rng.randf_range(-500, 500), rng.randf_range(-400, 400)), steps)
		20, 21:
			doing = "суставы #%d" % i
			for k in rng.randi_range(1, 4):
				var p := rng.randi() % maxi(b.parts(), 1)
				if b.joints(p) > 0: b.set_joints(p, rng.randi_range(1, 3))
				await _frame(rng.randi_range(1, 12))
		22, 23:
			doing = "позвонки #%d" % i
			for k in rng.randi_range(1, 4):
				b.change_vertebra(rng.randi() % b.nodes().size(), rng.randf() < 0.5)
				await _frame(rng.randi_range(1, 12))
		11, 12:
			doing = "колесо #%d" % i
			bot.mouse("move", _spot())
			await _frame()
			for k in rng.randi_range(1, 12):
				bot.mouse("down", bot._cursor, MOUSE_BUTTON_WHEEL_UP if rng.randf() < 0.6 else MOUSE_BUTTON_WHEEL_DOWN)
				await _frame()
		13:
			doing = "удаляет #%d" % i
			if b.parts() > 0:
				ed.select(rng.randi() % b.parts())
				ed.throw_away()
		14, 15:
			doing = "отменяет #%d" % i
			for k in rng.randi_range(1, 6):
				if rng.randf() < 0.7: main.hud.back()
				else: main.hud.forth()
				await _frame(rng.randi_range(0, 3))
		16:
			doing = "меняет #%d" % i
			if rng.randf() < 0.5: b.preset([0, 1, 2, 4, 5, 6, 7, 8][rng.randi() % 8])
			else: b.surprise(rng.randi())
			await _frame(rng.randi_range(1, 20))
		17, 18:
			doing = "бежит #%d" % i
			main.go(true)
			var w: Walk = main.walk
			for k in rng.randi_range(30, 120):
				if k % 20 == 0: w.puppet = Vector4(rng.randf_range(-1, 1), rng.randf_range(-1, 1), float(rng.randf() < 0.4), float(rng.randf() < 0.3))
				await _frame()
			main.go(false)
		19:
			doing = "ждёт #%d" % i
			await _frame(rng.randi_range(10, 60))
	await _frame(rng.randi_range(0, 12))
	for k in 4000:
		if ed.busy() and ed._late: await _frame()
