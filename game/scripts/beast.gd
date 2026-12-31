class_name Beast
extends CreatureView
# ЗАГЛУШКА. Настоящий дикий зверь с общей на вид сеткой пишется отдельно, здесь только те же вызовы.

var kind := 0
var cub := false


static func make(k: int, small: bool) -> Beast:
	var b := Beast.new()
	b.kind = k
	b.cub = small
	# без картинки хватит комочков: каждый строит своё тело сам, и полсотни больших считались бы минуту
	b.body.preset((1 if k in [5, 6] else 3) if DisplayServer.get_name() == "headless" else [1, 2, 5, 7, 4, 1, 6, 8][k])
	return b


func drive(dt: float, at: Vector3, yaw: float, vel: Vector3) -> void:
	stride(dt, at, yaw, vel, false)


func look_to(p: Vector3) -> void:
	gaze = global_transform.affine_inverse() * p


func look_free() -> void:
	gaze = null
