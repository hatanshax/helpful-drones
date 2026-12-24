"""Checks that the game has words in both languages for everything the simulation may say, and none that nobody uses.

    python3 tools/words.py
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
WORDS = ROOT / "game/ui/style/words.gd"
LOG, ORDER, EXAM, UNIT, PEOPLE = (ROOT / "crates/sim/src" / f"{n}.rs" for n in ["log", "order", "exam", "unit", "people"])
PILOT, HELM = (ROOT / "crates/sim/src/vehicle" / f"{n}.rs" for n in ["pilot", "helm"])
GUIDE = ROOT / "crates/coach/src/guide/mod.rs"


def names(file: Path, enum: str) -> list[str]:
    """The variants of an enumeration as they are spelled in JSON."""
    out, depth = [], 0
    for line in file.read_text().split(f"pub enum {enum} {{", 1)[1].splitlines():
        variant = re.match(r"\s*([A-Z]\w*)", line)
        if depth == 0 and variant:
            out.append(re.sub(r"(?<!^)(?=[A-Z])", "_", variant[1]).lower())
        code = line.split("//")[0]
        depth += code.count("{") + code.count("(") - code.count("}") - code.count(")")
        if depth < 0:
            break
    return out


def needed() -> set[str]:
    # What a fact is called when it is told by one of its details, and what is not told at all: `Roster.tell`.
    detail = {
        "harmed": [f"fact_harmed_{n}" for n in names(UNIT, "Harm")],
        "returning": [f"fact_returning_{n}" for n in names(UNIT, "Why")],
        "marked": [f"fact_marked_{n}" for n in names(LOG, "Mark")],
        "triaged": [f"fact_triaged_{n}" for n in names(PEOPLE, "Tag")],
        "docked": [f"exam_{n}" for n in names(EXAM, "Fault")],
        "judged": names(EXAM, "Verdict"),
        "part_done": ["part_done"],
        "progress": ["fact_silent", "fact_contacted", "fact_extracting"],
        "started": [], "over": [], "note": [], "spoke": [],
    }
    out = {key for fact in names(LOG, "Fact") for key in detail.get(fact, [f"fact_{fact}"])}
    log = LOG.read_text()
    out |= {f"loss_{n}" for n in re.findall(r'=> \("(\w+)", ', log) + re.findall(r'lose\(\w+, "(\w+)"', log)}
    out |= {f"why_{n}" for n in names(ORDER, "Refusal")}
    out |= {f"step_{n}" for n in names(GUIDE, "Step")}
    out |= {f"item_{n}" for n in names(UNIT, "Item")}
    out |= {f"tag_{n}" for n in names(PEOPLE, "Tag")}
    out |= {f"mode_{n}" for n in names(PILOT, "Mode") + names(HELM, "Course")}
    return out


def main() -> None:
    table = dict(re.findall(r"^\t(\w+) = (\[.*\]),?$", WORDS.read_text(), re.M))
    code = "\n".join(f.read_text() for f in (ROOT / "game").rglob("*.gd") if f != WORDS) + WORDS.read_text().split("static func", 1)[1]
    literal = set(re.findall(r'"(\w+)"', code))
    # Put together from a beginning in quotes and something else.
    begun = tuple(set(re.findall(r'"(\w+_)" (?:\+|%)', code)) - {"fact_", "why_", "step_", "loss_", "exam_"})
    want = needed()
    faults = [f"missing: {key}" for key in sorted(want - table.keys())]
    faults += [f"not in two languages: {key}" for key, value in table.items() if len(re.findall(r'"(?:[^"\\]|\\.)+"', value)) != 2]
    faults += [f"never used: {key}" for key in table if key not in want | literal and not key.startswith(begun)]
    print("\n".join(faults) or f"{len(table)} entries, {len(want)} of them for what the simulation says")
    sys.exit(bool(faults))


main()
