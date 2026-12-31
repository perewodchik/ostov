extends Node
# Выход из игры со вторым зверем: exit=1 только зверь, 2 и его тело, 3 тело без зверя на берегу, 4 один зверь, 6 частота кадров на бегу в разную погоду.
var main: Node3D
var args := {}
func _ready() -> void:
	var how := int(args.exit)
	await get_parent().settle(main.mine)
	var v: CreatureView
	if how in [1, 2, 3]:
		v = main._view(1)
		await get_parent().settle(v)
	if how in [2, 3]:
		var f := FarWalk.new()
		f.view = v
		main.add_child(f)
		f.set_process(false)
		main.far[1] = f
	if how == 3: main._forget(1)
	if how in [5]: main.go(true)
	if how == 6:
		main.go(true)
		main.mine.body.preset(10)
		await get_parent().settle(main.mine)
		for sky: Array in [[12.5, 0], [18.9, 0], [12.5, 2], [23.5, 1]]:
			main.weather.set_now(sky[0], sky[1])
			for i in 90: await get_tree().process_frame
			var t := Time.get_ticks_usec()
			for i in 400: await get_tree().process_frame
			print("кадр час %.1f погода %d: %.0f кадров/с" % [sky[0], sky[1], 4e8 / (Time.get_ticks_usec() - t)])
	for i in 30: await get_tree().process_frame
	print("ИТОГ: выхожу ", how)
	get_tree().quit()
