class_name Quality extends RefCounted
## How much work a picture may be, in three levels.

const LEVELS := {
	low = {
		size = 0.75, edges = Viewport.MSAA_DISABLED, smooth = Viewport.SCREEN_SPACE_AA_FXAA, shadow = 2048, filter = RenderingServer.SHADOW_QUALITY_SOFT_VERY_LOW,
		bounce = false, near_light = false, detail = 2.0, turf = 0.0, smoke = 1.9,
	},
	medium = {
		size = 1.0, edges = Viewport.MSAA_2X, smooth = Viewport.SCREEN_SPACE_AA_FXAA, shadow = 3072, filter = RenderingServer.SHADOW_QUALITY_SOFT_MEDIUM,
		bounce = true, near_light = false, detail = 1.5, turf = 0.7, smoke = 1.3,
	},
	high = {
		size = 1.0, edges = Viewport.MSAA_4X, smooth = Viewport.SCREEN_SPACE_AA_SMAA, shadow = 4096, filter = RenderingServer.SHADOW_QUALITY_SOFT_ULTRA,
		bounce = true, near_light = true, detail = 1.0, turf = 1.0, smoke = 1.0,
	},
}


## For the whole picture and the small ones in it.
static func set_views(level: String, whole: Viewport, few: Array[SubViewport]) -> void:
	var q: Dictionary = LEVELS[level]
	RenderingServer.directional_shadow_atlas_set_size(q.shadow, false)
	RenderingServer.directional_soft_shadow_filter_set_quality(q.filter)
	RenderingServer.gi_set_use_half_resolution(level != "high")
	whole.scaling_3d_mode = Viewport.SCALING_3D_MODE_FSR if q.size < 1.0 else Viewport.SCALING_3D_MODE_BILINEAR
	whole.scaling_3d_scale = q.size
	whole.msaa_3d = q.edges
	whole.screen_space_aa = q.smooth
	whole.mesh_lod_threshold = q.detail
	for small in few:
		small.msaa_3d = Viewport.MSAA_DISABLED if level == "low" else Viewport.MSAA_2X
		small.screen_space_aa = Viewport.SCREEN_SPACE_AA_FXAA
		small.mesh_lod_threshold = 2.0 * q.detail


## For the air and light of a place.
static func set_light(level: String, e: Environment) -> void:
	var q: Dictionary = LEVELS[level]
	e.sdfgi_enabled = q.bounce
	e.ssil_enabled = q.near_light


## For what grows and what burns there.
static func set_place(level: String, world: World) -> void:
	world.turf.spread(LEVELS[level].turf)
	world.blaze.coarsen(LEVELS[level].smoke)
