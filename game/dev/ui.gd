extends Node
# Кадры интерфейса: tools/robot.sh ui=папка [poses=eyes,hover,carry,part,paint,beasts,net,gear,run] [who=0] [joints=2] [SIZE=1920x1080]
var main: Node3D
var args := {}
var ed: Editor
var tray: Tray
var b: Sculptor


func _ready() -> void:
	ed = main.hud.editor
	tray = main.hud.tray
	b = main.mine.body
	var who: String = args.get("who", "0")
	if who.begins_with("s"): b.surprise(int(who.substr(1)))
	else: b.preset(int(who))
	for i in b.parts(): b.set_joints(i, int(args.get("joints", "1")))
	RenderingServer.render_loop_enabled = false
	main.mine._blink_in = 1000.0
	for i in 5: await get_tree().process_frame
	while not b.settled(): await get_tree().process_frame
	ed.look_whole()
	for pose: String in args.get("which", "eyes,part,tips,carry,cover,pattern,dyes,sets,beasts,net,gear").split(","):
		await _pose(pose)
		await _snap(pose)
		await _clear()
	get_tree().quit()


var _at := Vector2.ZERO


func _mouse(at: Vector2, press := -1) -> void:
	_at = at
	var k := get_viewport().get_screen_transform()
	var m := InputEventMouseMotion.new()
	m.position = k * at
	m.global_position = m.position
	Input.parse_input_event(m)
	if press >= 0:
		var e := InputEventMouseButton.new()
		e.button_index = MOUSE_BUTTON_LEFT
		e.pressed = press == 1
		e.position = m.position
		e.global_position = m.position
		Input.parse_input_event(e)
	for i in 3: await get_tree().process_frame


func _open(d: int) -> void:
	tray.drawer = -1
	tray.open(d)
	for it: Shelf.Item in tray.shelf._shown:
		while not it.ready or it.come < 1.0: await get_tree().process_frame


func _pose(pose: String) -> void:
	if pose.is_valid_int():
		await _open(int(pose))
		return
	if ":" in pose:
		# 8:0.5:0.1:0.9 деталь 8 на полпути вдоль тела, выше середины на 0.1, сбоку 0.9
		var v := pose.split(":")
		b.preset(int(args.get("who", "0")))
		while not b.settled(): await get_tree().process_frame
		await _open(Sculptor.design_group(int(v[0])))
		for i in 12: await get_tree().process_frame
		main.camera.snap()
		var t := float(v[1]) * (b.nodes().size() - 1)
		var i := mini(int(t), b.nodes().size() - 2)
		var s := b.sections()[i].lerp(b.sections()[i + 1], t - i)
		var at := b.nodes()[i].lerp(b.nodes()[i + 1], t - i) + Vector3(float(v[3]) * s.x * sqrt(1.0 - float(v[2]) ** 2), s.z + s.y * float(v[2]), 0)
		var tile: Control = tray._row.find_child("part" + v[0], false, false)
		await _mouse(tile.get_global_rect().get_center(), 1)
		await _mouse(ed.screen(at) + Vector2(30, 30))
		for k in 3: await _mouse(ed.screen(at))
		await _mouse(ed.screen(at), 0)
		while not b.settled(): await get_tree().process_frame
		for k in 12: await get_tree().process_frame
		return
	match pose:
		"eyes":
			await _open(0)
			await _mouse(tray._row.get_child(2).get_global_rect().get_center())
		"carry", "land":
			await _open(3)
			main.camera.snap()
			var t: Control = tray._row.get_child(1)
			await _mouse(t.get_global_rect().get_center(), 1)
			var n := b.nodes()
			await _mouse(ed.screen(n[2]) + Vector2(-60, -190))
			if pose == "land": await _mouse(ed.screen(n[2]) + Vector2(0, -25))
		"part", "tint", "tune":
			await _open(3)
			for i in b.parts():
				if Sculptor.design_group(b.part_look(i)) == {part = 5, tint = 0, tune = 0}[pose]:
					ed.select(i)
					break
			for i in 3: await get_tree().process_frame
			if pose != "part": main.hud.card.open = pose
		"limb", "grab", "skin":
			await _open(4)
			for i in b.parts():
				if pose != "skin" and Sculptor.design_group(b.part_look(i)) == {limb = 4, grab = 0}[pose]:
					ed.select(i)
					break
			main.camera.snap()
			await _mouse(ed.screen(b.nodes()[5]) if pose == "skin" else ed.screen(ed._handles.joints[1]) if pose == "limb" else ed._tip_bead())
		"mouth", "yell":
			# морда во весь экран: рот как обычно и рот на рыке
			var cam: Orbit = main.camera
			cam.yaw = float(args.get("yaw", "0.95"))
			cam.frame(main.mine.global_transform * b.nodes()[0] + Vector3(0, 0, 0.12), 0.34)
			if pose == "yell": b.say(1.0, 4.0)
			await _mouse(Vector2(1000, 60))
		"vertebra":
			ed.select_node(4)
			await _mouse(Vector2(900, 200))
		"cover": await _open(Tray.PAINT)
		"pattern": await _open(Tray.PATTERN)
		"dyes": await _open(Tray.DYES)
		"sets": await _open(Tray.SETS)
		"beasts", "net", "gear":
			await _open(0)
			if pose == "beasts" and Herd.names().is_empty():
				RenderingServer.render_loop_enabled = true
				main.hud.herd._name.text = "Рыжик"
				main.hud.herd.keep()
				for i in 6: await get_tree().process_frame
				RenderingServer.render_loop_enabled = false
			main.hud.turn_page({beasts = "beasts", net = "house", gear = "gear"}[pose])
		"bake":
			# портреты готовых зверей для списка
			RenderingServer.render_loop_enabled = true
			for i in Array(args.get("many", "0,1,2,4,5,6,7,8").split(",")).map(func(t: String) -> int: return int(t)):
				if i < 100: b.preset(i)
				else: b.surprise(i)
				while not b.settled(): await get_tree().process_frame
				for k in 12: await get_tree().process_frame
				var pic := await Herd.portrait(main.mine, Vector2i(760, 520) if "big" in args else Vector2i(380, 260))
				# дневнику нужен зверь во всю картинку, без пустых полей
				if i >= 20 and i < 100: pic = pic.get_region(pic.get_used_rect())
				pic.save_png("%s/beast%d.png" % [args.ui, i])
			RenderingServer.render_loop_enabled = false
		"two":
			# сосед лепит рядом
			var v: CreatureView = main._view(1)
			v.body.preset(1)
			while not v.body.settled(): await get_tree().process_frame
			await _open(4)
		"tips":
			await _open(3)
			for i in b.parts():
				if Sculptor.design_group(b.part_look(i)) == 0: ed.select(i)
			for i in 3: await get_tree().process_frame
			await _mouse(main.hud.card.get_node("copy").get_global_rect().get_center())
		"run":
			main.go(true)
			for i in 20: await get_tree().process_frame


func _clear() -> void:
	ed.let_go()
	ed.select(-1)
	main.hud.shut()
	main.hud.card.open = ""
	await _mouse(Vector2(1000, 60), 0)


func _snap(pose: String) -> void:
	for i in 14: await get_tree().process_frame
	main.camera.snap()
	RenderingServer.render_loop_enabled = true
	for i in int(args.get("frames", "9")): await get_tree().process_frame
	# настоящая мышь могла увести наведение: перед снимком ставим его заново
	await _mouse(_at)
	await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_png("%s/%s.png" % [args.ui, pose.replace(":", "_")])
	RenderingServer.render_loop_enabled = false
	print("кадр ", pose, " память видео %d МБ, сетки %d МБ, всё %s" % [RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_VIDEO_MEM_USED) >> 20, RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_BUFFER_MEM_USED) >> 20, OS.get_memory_info()])
