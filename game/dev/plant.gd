extends Node
# Садится ли деталь туда, куда её поставили: сотни случайных мест на теле под разными углами.
#   tools/robot.sh plant=мест на каждую деталь [seed=1] [only=25,31]

var main: Node3D
var args := {}


func _ready() -> void:
	var bot := get_parent()
	var ed: Editor = main.hud.editor
	var tray: Tray = main.hud.tray
	var b: Sculptor = main.mine.body
	var rng := RandomNumberGenerator.new()
	rng.seed = int(args.get("seed", "1"))
	get_tree().root.size = Vector2i(1600, 900)
	main.shore.visible = false
	var looks: PackedInt32Array = [25, 28, 30, 31, 33, 0, 7, 22, 15, 43]
	if "only" in args:
		looks.clear()
		for s: String in args.only.split(","): looks.append(int(s))
	var bad := 0
	for who in 3:
		b.preset(who)
		b.dye("cover", 0, Color.BLACK)
		await bot.settle(main.mine)
		for look in looks:
			var d := Sculptor.design_group(look)
			tray.drawer = -1
			tray.open(d)
			await bot.frames(20)
			var tile: Control = tray._row.get_node("part%d" % look)
			var gone := 0
			var far := 0
			var worst := 0.0
			var tell := ""
			for k in int(args.plant):
				ed.camera.yaw = rng.randf_range(-PI, PI)
				ed.camera.pitch = rng.randf_range(-0.1, 0.5)
				ed.camera.snap()
				await bot.frames(2)
				var at := Vector2.ZERO
				var on := {}
				for tries in 400:
					at = Vector2(rng.randf_range(620, 1880), rng.randf_range(80, 940))
					var r := ed._ray(at)
					on = b.pick(r[0], r[1])
					if on: break
				if not on: continue
				var was := b.parts()
				bot.mouse("move", tile.get_global_rect().get_center())
				bot.mouse("down", bot._cursor)
				await bot.frames(1)
				var from: Vector2 = bot._cursor
				for s in 5:
					bot.mouse("move", from.lerp(at, (s + 1) / 5.0), MOUSE_BUTTON_LEFT)
					await bot.frames(1)
				await bot.frames(2)
				var took := ed.mode == Editor.CARRY
				bot.mouse("up", at)
				await bot.frames(2)
				if b.parts() == was:
					gone += 1
					if not tell: tell = "не села: точка %s, часть %d, взяли %s, место %s" % [at, on.get("part", -1), took, on.pos]
				else:
					var h := ed._handles
					var miss := ed.screen(h.at).distance_to(at) if h else 999.0
					worst = maxf(worst, miss)
					if miss > 40.0:
						far += 1
						if not tell: tell = "села мимо на %.0f точек: на части %d, место %s, встала %s" % [miss, on.get("part", -1), on.pos, h.get("at")]
				for n in 3:
					if b.parts() > was: main.hud.back()
				ed.select(-1)
				await bot.frames(1)
			bad += gone + far
			print(">> зверь %d, %s: не село %d, мимо %d, худший промах %.0f точек. %s" % [who, Look.part_name(look), gone, far, worst, tell])
	print("ИТОГ: плохих мест ", bad)
	get_tree().quit(mini(bad, 1))
