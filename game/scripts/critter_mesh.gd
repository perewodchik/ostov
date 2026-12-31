extends RefCounted
# Строит сетки мелкой живности: трубка вдоль точек и плоский лист. Всё в одну поверхность.
# UV: вдоль и вокруг. UV2: вес и ещё одно число. CUSTOM0: xyz второе положение или опора, w какая это часть.

var st := SurfaceTool.new()
var count := 0


func _init() -> void:
	st.begin(Mesh.PRIMITIVE_TRIANGLES)
	st.set_custom_format(0, SurfaceTool.CUSTOM_RGBA_FLOAT)


func done(shader: String) -> ArrayMesh:
	var m := ShaderMaterial.new()
	m.shader = load("res://shaders/%s.gdshader" % shader)
	st.set_material(m)
	return st.commit()


func dot(p: Vector3, n: Vector3, uv: Vector2, uv2: Vector2, own: Color) -> void:
	st.set_normal(n)
	st.set_uv(uv)
	st.set_uv2(uv2)
	st.set_custom(0, own)
	st.add_vertex(p)
	count += 1


## Точки пути: [место, радиус вбок, радиус вверх, вес]. Между ними плавная кривая, `fine` шагов на отрезок.
static func smooth(path: Array, fine: int) -> Array:
	var out := []
	for i in path.size() - 1:
		var a: Array = path[maxi(i - 1, 0)]
		var b: Array = path[i]
		var c: Array = path[i + 1]
		var d: Array = path[mini(i + 2, path.size() - 1)]
		for k in fine:
			var t := k / float(fine)
			out.append([(b[0] as Vector3).cubic_interpolate(c[0], a[0], d[0], t), maxf(cubic_interpolate(b[1], c[1], a[1], d[1], t), 0.0004), maxf(cubic_interpolate(b[2], c[2], a[2], d[2], t), 0.0004), lerpf(b[3], c[3], t)])
	out.append(path[-1])
	return out


## Трубка. `own(место, вес)` даёт CUSTOM0, `second` число в UV2.y (без него там доля пути).
func tube(path: Array, sides: int, own: Callable, second := NAN, across := Vector3.RIGHT) -> void:
	var from := count
	for i in path.size():
		var p: Vector3 = path[i][0]
		var way: Vector3 = ((path[mini(i + 1, path.size() - 1)][0] as Vector3) - (path[maxi(i - 1, 0)][0] as Vector3)).normalized()
		var side := (across - way * across.dot(way)).normalized()
		var up := way.cross(side)
		var t := i / float(path.size() - 1)
		for k in sides + 1:
			var a := TAU * k / sides
			var at: Vector3 = p + side * cos(a) * path[i][1] + up * sin(a) * path[i][2]
			var n: Vector3 = (side * cos(a) * path[i][2] + up * sin(a) * path[i][1]).normalized()
			if i == path.size() - 1 or i == 0: n = (n + way * (1.0 if i else -1.0)).normalized()
			dot(at, n, Vector2(t, k / float(sides)), Vector2(path[i][3], t if is_nan(second) else second), own.call(at, path[i][3]))
	for i in path.size() - 1:
		for k in sides:
			var a := from + i * (sides + 1) + k
			for v: int in [a, a + sides + 1, a + 1, a + 1, a + sides + 1, a + sides + 2]: st.add_index(v)


## Лист из `rows` на `cols` точек: `at(u, v)` отдаёт [место, наклон, UV2, CUSTOM0].
func sheet(rows: int, cols: int, at: Callable) -> void:
	var from := count
	for i in rows + 1:
		for k in cols + 1:
			var uv := Vector2(i / float(rows), k / float(cols))
			var p: Array = at.call(uv.x, uv.y)
			dot(p[0], p[1], uv, p[2], p[3])
	for i in rows:
		for k in cols:
			var a := from + i * (cols + 1) + k
			for v: int in [a, a + cols + 1, a + 1, a + 1, a + cols + 1, a + cols + 2]: st.add_index(v)


## Треугольники по точкам, видны с обеих сторон.
func scrap(points: Array, n: Vector3, uv: Vector2, uv2: Vector2, own: Callable) -> void:
	for p: Vector3 in points: dot(p, n, uv, uv2, own.call(p, uv2.x))
	for i in range(1, points.size() - 1):
		for v: int in [0, i, i + 1]: st.add_index(count - points.size() + v)
