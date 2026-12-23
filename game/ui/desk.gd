class_name Desk extends RefCounted
## What displays may see and use, handed to them by the composition root.

var session: Session
var deck: Deck
var roster: Roster
var adviser: Adviser
var radio: Radio
var settings: Settings
var pilot: Pilot
var rig: Rig
var world: World
var choices: Choices
## The person whose card is under the mouse; displays point them out.
var focus := ""
