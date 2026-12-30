extends Node
# Берег вокруг стола полным кругом: узкими полосками, из них tools/pan.py склеит и размоет задник редактора.
#   tools/robot.sh pan=папка SIZE=96x512
var main: Node3D
var args := {}

func _ready() -> void:
	main.hud.visible = false
	main.set_process(false)
	main.mine.visible = false
	var c: Camera3D = main.camera
	c.set_process(false)
	c.attributes = null
	main.shore._motes.visible = false
	c.fov = 80
	var root := get_tree().root
	root.content_scale_mode = Window.CONTENT_SCALE_MODE_DISABLED
	await get_tree().process_frame
	var size := root.size
	var wide := 2.0 * atan(tan(deg_to_rad(40)) * size.x / size.y)
	var n := ceili(TAU / wide)
	print("кадр полос ", n, " по ", rad_to_deg(wide), " размер ", size)
	for i in n:
		c.global_transform = Transform3D(Basis(Vector3.UP, -i * TAU / n), main.mine.position + Vector3(0, 0.9, 0))
		for k in 5: await get_tree().process_frame
		await RenderingServer.frame_post_draw
		get_viewport().get_texture().get_image().save_png("%s/%02d.png" % [args.pan, i])
	print("кадр всё")
	get_tree().quit()
