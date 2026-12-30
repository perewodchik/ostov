extends Node
# Берег со всех сторон: откуда красивее смотреть. tools/robot.sh round=папка
var main: Node3D
var args := {}

func _ready() -> void:
	main.hud.visible = false
	main.set_process(false)
	main.shore.simple(true)
	var c: Orbit = main.camera
	c.set_process(false)
	while not main.mine.body.settled(): await get_tree().process_frame
	for k: String in args.get("yaws", "-1.3,-0.9,-0.5,-0.2,0.1,0.4").split(","):
		main.mine.rotation.y = float(k) - float(args.get("face", "1.35"))
		c.yaw = float(k); c.pitch = 0.06; c.dist = 5.0; c.target = main.mine.position + Vector3(0, 0.8, 0); c.snap()
		for i in 3: await get_tree().process_frame
		await RenderingServer.frame_post_draw
		get_viewport().get_texture().get_image().save_png("%s/yaw%s.png" % [args.round, k])
	get_tree().quit()
