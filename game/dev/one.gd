extends Node
# Одна деталь с полки крупно: tools/robot.sh one=папка looks=31,33 [only=1]
var main: Node3D
var args := {}

func _ready() -> void:
	main.hud.visible = false
	main.set_process(false)
	main.camera.set_process(false)
	main._studio(true)
	RenderingServer.render_loop_enabled = false
	main.mine.visible = false
	for l: String in args.looks.split(","):
		var v := CreatureView.new()
		v.position = main.mine.position
		main.add_child(v)
		v.body.sample(int(l))
		v.body.dye("cover", 0, Color.BLACK)
		while not v.body.settled(): await get_tree().process_frame
		for i in 4: await get_tree().process_frame
		var b := v.box()
		if "only" in args:
			for part: String in ["skin", "hard", "fur"]:
				v._mats[part].set_shader_parameter("only", 1.0)
				v._mats[part].set_shader_parameter("crop", Vector4(0, 0, 0, 0))
		var way := Vector3(1.0, 0.25, 0.8).normalized()
		var h := v.body.handles(0, false)
		print("кадр ", l, " ", h, " ", b)
		var j: PackedVector3Array = h.joints
		var at: Vector3 = (j[0] + j[3]) * 0.5 if j else h.at
		var r: float = j[0].distance_to(j[3]) if j else h.reach
		main.camera.look_at_from_position(v.position + at + way * r * 4.0, v.position + at)
		main.camera.h_offset = 0
		main.camera.v_offset = 0
		RenderingServer.render_loop_enabled = true
		for i in 6: await get_tree().process_frame
		await RenderingServer.frame_post_draw
		get_viewport().get_texture().get_image().save_png("%s/%s%s.png" % [args.one, l, "o" if "only" in args else ""])
		RenderingServer.render_loop_enabled = false
		v.queue_free()
	get_tree().quit()
