class_name Lens
## How much larger things look through the longest lens in use than at a glance, for choosing levels of detail.


## In steps, so that it seldom changes; `most` caps it.
static func zoom(cameras: Array[Camera3D], most: float) -> float:
	var out := 1.0
	for camera in cameras:
		var lines := camera.get_viewport().get_visible_rect().size.y
		out = maxf(out, tan(deg_to_rad(16.0)) / tan(deg_to_rad(camera.fov) * 0.5) * lines / 1080.0)
	return minf(pow(2.0, ceilf(log(out) / log(2.0) * 2.0 - 0.01) * 0.5), most)
