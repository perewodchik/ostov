extends Node
# Мерцание в студии: подряд идущие кадры одного зверя на каждом качестве. Разницу считает tools/flicker.py.
#   tools/robot.sh flicker=папка [yaw=1.02]     зверь берётся из user://last.zver
var main: Node
var args: Dictionary


func _ready() -> void:
	DirAccess.make_dir_recursive_absolute(args.flicker)
	main.hud.visible = false
	while not main.mine.body.settled(): await get_tree().process_frame
	await get_tree().create_timer(1.5).timeout
	if args.get("desk", "1") == "0": main.shore.desk = false # как это качество выглядит на берегу
	for level in [2, 1, 0]:
		main.shore.grade(level)
		await get_tree().create_timer(0.8).timeout
		for i in 8:
			await RenderingServer.frame_post_draw
			get_viewport().get_texture().get_image().save_png("%s/%d_%d.png" % [args.flicker, level, i])
			await get_tree().process_frame
	get_tree().quit()
