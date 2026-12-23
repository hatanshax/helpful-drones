class_name Enu
## Between the simulation's east-north-up and Godot's axes.


static func point(p: Variant) -> Vector3:
	return Vector3(p[0], p[2] if p.size() > 2 else 0.0, -p[1])


static func back(p: Vector3) -> Array:
	return [p.x, -p.z, p.y]


static func flat(p: Variant) -> Vector2:
	return Vector2(p[0], p[1])


## Compass bearing in degrees from one place to another, both as the simulation has them.
static func bearing(from: Variant, to: Variant) -> float:
	return fposmod(rad_to_deg(atan2(to[0] - from[0], to[1] - from[1])), 360.0)


static func distance(from: Variant, to: Variant) -> float:
	return flat(from).distance_to(flat(to))
