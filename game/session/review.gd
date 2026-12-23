class_name Review extends RefCounted
## A finished mission told from its facts: what became of everybody, and when.

const STAGES := ["located", "contacted", "supported", "extracting", "safe"]

var scenario := ""
var title := {}
## `lives`, `information`, `safety`, `procedure`, `total`, `losses`.
var score := {}
## Marks and verdict instead, if it was an examination.
var trial := {}
## When it ended, seconds.
var end := 0.0
## Per person: `name`, `age` and `steps`, each a time and the stage reached then.
var people: Array[Dictionary] = []
## The best result so far, and nobody helped.
var best := false
## Of a test: points along every leg of every part, where the vehicle really went, and whether it flew.
var course := []
var track: Array[Dictionary] = []
var flown := false


func _init(session: Session, driven: Track) -> void:
	scenario = session.scenario
	title = session.scenery.scenario.title
	score = session.board.score if session.board.score != null else {}
	trial = session.board.trial if session.board.trial != null else {}
	course = session.scenery.course
	track = driven.parts
	flown = Lesson.is_flown(session.scenery.scenario)
	var steps := {}
	for fact in session.facts:
		if fact.what == "over":
			end = fact.time
		elif fact.what == "progress" and fact.stage in STAGES:
			steps.get_or_add(fact.person, []).append([fact.time, fact.stage])
	if end <= 0.0:
		end = session.board.time
	for p: Dictionary in session.scenery.scenario.people:
		people.append({ name = p.name, age = p.age, steps = steps.get(p.id, []) })


## The result to remember: the points of a mission, or the marks of a whole test that was passed.
func result() -> float:
	if trial:
		return trial.marks if trial.verdict == "passed" and not "#" in scenario else -1.0
	return score.total


func rescued() -> int:
	return people.filter(func(p: Dictionary) -> bool: return p.steps and p.steps[-1][1] == "safe").size()
