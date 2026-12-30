extends Node
# Подложки для набросков интерфейса: настоящий берег и зверь, без кнопок.
#   tools/robot.sh looks=папка [which=shelf,case,cord]

var main: Node3D
var args := {}


func _ready() -> void:
	var b: Sculptor = main.mine.body
	main.hud.visible = false
	main.set_process(false)
	b.preset(int(args.get("who", "0")))
	var c: Orbit = main.camera
	c.set_process(false)
	while not b.settled(): await get_tree().process_frame
	main.mine.gaze = Vector3(2.4, 1.2, 4.0)
	main.mine.calm = true
	for which: String in args.get("which", "shelf,case,cord").split(","):
		var box: AABB = main.mine.box()
		var at: Vector3 = main.mine.position + box.get_center()
		match which:
			"shelf":
				c.yaw = 1.0; c.pitch = 0.07; c.dist = 6.0; c.target = at; c.snap()
				c.v_offset = -0.62
			"case":
				c.yaw = 0.95; c.pitch = 0.05; c.dist = 5.4; c.target = at; c.snap()
				c.v_offset = 0.05; c.h_offset = -1.02
			"cord":
				c.yaw = 1.2; c.pitch = 0.05; c.dist = 4.7; c.target = at; c.snap()
				c.v_offset = 0.42; c.h_offset = -0.1
		for i in 8: await get_tree().process_frame
		await RenderingServer.frame_post_draw
		get_viewport().get_texture().get_image().save_png("%s/bg_%s.png" % [args.looks, which])
		# где у зверя что, в точках экрана: сюда тянутся нити и ложатся ручки
		var spots := {}
		for i in b.parts():
			var h := b.handles(i, false)
			spots["%d_%d" % [i, Sculptor.design_group(b.part_look(i))]] = c.unproject_position(main.mine.global_transform * (h.at + h.axis * h.reach * 0.5))
		var n := b.nodes()
		for i in n.size(): spots["n%d" % i] = c.unproject_position(main.mine.global_transform * n[i])
		print("кадр ", which, " ", get_viewport().get_visible_rect().size, " ", spots)
	get_tree().quit()

