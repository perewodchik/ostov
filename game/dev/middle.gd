extends "res://dev/bake.gd"
# Кадры посреди жеста и сразу после точной сборки: видно, похоже ли то, что показано под рукой, на настоящее.
# godot --path game -s res://dev/middle.gd -- out=папка

func _run(args: Dictionary) -> void:
	vp.size = Vector2i(800, 560)
	vp.msaa_3d = Viewport.MSAA_DISABLED
	vp.screen_space_aa = Viewport.SCREEN_SPACE_AA_FXAA
	# рисуем только сами кадры, ждать точного тела можно и вслепую
	vp.render_target_update_mode = SubViewport.UPDATE_DISABLED
	await process_frame
	var b := view.body
	b.preset(int(args.get("who", "0")))
	await _ready_()
	await _look("0")
	var leg := 0
	for i in b.parts():
		if b.handles(i, false).joints: leg = i
	var at: Vector3 = b.handles(leg, false).at
	var head: Vector3 = b.nodes()[0]
	var jobs := {
		"глаз": func(k: float) -> void: b.carry_to(Vector3(4, head.y + 0.02, head.z - 0.25 * k), Vector3(-1, 0, 0), false),
		"нога": func(k: float) -> void: b.carry_to(Vector3(4, at.y, at.z + 0.45 * k), Vector3(-1, 0, 0), false),
		"рот": func(k: float) -> void: b.carry_to(Vector3(4, at.y + 0.15, 0.3 * k), Vector3(-1, 0, 0), false),
		"сустав": func(k: float) -> void: b.bend(leg, false, 1, Vector3(0, 0, 0.18 * k)),
		"рост": func(k: float) -> void: b.scale_part(leg, 1.0 + 0.6 * k),
		"позвонок": func(k: float) -> void: b.drag(3, b.rest_nodes()[3] if k == 0.0 else _node + Vector3(0, 0.25 * k, 0)),
		"хвост": func(k: float) -> void: b.drag(b.rest_nodes().size() - 1 if k == 0.0 else _last, _tail + Vector3(0, 0.3 * k, -0.4 * k)),
	}
	var n := 1
	for job: String in jobs:
		if "job" in args and job not in args.job.split(","):
			continue
		_node = b.rest_nodes()[3]
		_last = b.rest_nodes().size() - 1
		_tail = b.rest_nodes()[_last]
		match job:
			"глаз": b.carry_new(1)
			"нога": b.carry_part(leg, false)
			"рот": b.carry_part(0, false)
			_: b.grab()
		for i in 13:
			jobs[job].call(i / 12.0)
			for j in 3:
				OS.delay_msec(14)
				await process_frame
		await _look("%d_%s_тянет" % [n, job])
		if b.carrying(): b.carry_end()
		b.release()
		await _look("%d_%s_отпустил" % [n, job])
		await _ready_()
		await _look("%d_%s_точно" % [n, job])
		b.undo()
		await _ready_()
		n += 1
	quit()

var _node := Vector3.ZERO
var _tail := Vector3.ZERO
var _last := 0


func _look(name_: String) -> void:
	view._blink = 0.0
	view._blink_in = 100.0
	cam.look_at_from_position(Vector3(4.2, 1.7, 2.2), Vector3(0, 0.75, -0.15))
	cam.fov = 30
	vp.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	await process_frame
	await RenderingServer.frame_post_draw
	vp.render_target_update_mode = SubViewport.UPDATE_DISABLED
	vp.get_texture().get_image().save_png("%s/%s.png" % [out, name_])
