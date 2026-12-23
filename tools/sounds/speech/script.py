"""What has to be said and by whom: the lines of every scenario, the announcements and the calls."""

import json
import re
from dataclasses import dataclass
from pathlib import Path

HERE = Path(__file__).resolve().parent
SCENARIOS = HERE.parents[2] / "sites"
LANGUAGES = ("ja", "en")
_TAG = re.compile(r"\[[^\]]*\]|</?\w+>")
_KEY = re.compile(r" ?[（(]\{\w+\}[）)]")
_NOISE = re.compile(r"\*\w+\* ?|ゴホッ……")


@dataclass(frozen=True)
class Speaker:
    name: str
    language: str
    describe: str
    # The sentence the voice is cast with; it sets the manner of everything said afterwards.
    say: str
    # Delivery tag for lines without a direction of their own.
    manner: str
    # Where the median pitch has to lie, Hz.
    pitch: tuple[float, float]

    @property
    def key(self):
        return f"{self.language}/{self.name}"


@dataclass(frozen=True)
class Line:
    name: str
    speaker: Speaker
    # As written in the game, and as the engine gets it.
    words: str
    spoken: str

    @property
    def key(self):
        return f"{self.speaker.language}/{self.name}"


def plain(spoken):
    """The words without delivery tags."""
    return _TAG.sub("", spoken)


def _read(name):
    return json.loads((HERE / name).read_text())


class Script:
    """Reads the scenarios, the cast and the directions, and pairs every line with a speaker."""

    def __init__(self):
        self.cast, self.directions = _read("cast.json"), _read("directions.json")
        self.announcements = json.loads((HERE.parent / "lines.json").read_text())

    def lines(self):
        return [line for language in LANGUAGES for line in (*self._stories(language), *self._staff(language), *self._calls(language))]

    def _stories(self, language):
        for file in sorted(SCENARIOS.glob("*/*.json")):
            scenario = json.loads(file.read_text())
            for person in scenario.get("people", ()):
                for k, text in enumerate(person.get("story", ())):
                    yield self._line(f"{file.stem}_{person['id']}_{k}", self._person(file.stem, person, language), text[language])
            notes = [event["text"][language] for event in scenario.get("events", ()) if event.get("kind") == "note"]
            for k, words in enumerate(notes):
                yield self._line(f"{file.stem}_note_{k}", self._role("staff", "dispatcher", language), words)
            for key, text in ((scenario.get("exam") or {}).get("says") or scenario.get("says") or {}).items():
                # Which key to press stands on the screen.
                yield self._line(f"{file.stem}_{key}", self._role("staff", "instructor", language), _KEY.sub("", text[language]))

    def _staff(self, language):
        for key, text in self.announcements.items():
            yield self._line(key, self._role("staff", "system", language), text[language])

    def _calls(self, language):
        for caller in self.cast["callers"]:
            speaker = self._role("callers", caller, language, "call_")
            for k, (words, spoken) in enumerate(self.directions["calls"][language].items(), 1):
                yield Line(f"call_{caller}_{k}", speaker, words, spoken)

    def _line(self, name, speaker, words):
        spoken = self.directions["lines"].get(words)
        if not spoken:
            spoken = re.sub(r"（(\d+)）", r"、\1歳、", words).replace("通報：", "通報。").replace("：", "、")
            if speaker.language == "ja":
                spoken = speaker.manner + re.sub(r"[「」]", "", spoken)
        for written, sound in self.directions["readings"][speaker.language].items():
            spoken = spoken.replace(written, sound)
        return Line(name, speaker, _NOISE.sub("", words), spoken)

    def _role(self, group, name, language, prefix=""):
        role = self.cast[group][name]
        own = role[language]
        return Speaker(prefix + name, language, own["describe"], own["say"], own.get("manner", ""), tuple(role["pitch"][language]))

    def _person(self, scenario, person, language):
        """A cast person, or for a new one the voice type of the look with their age."""
        for name in (f"{scenario}_{person['id']}", person["id"]):
            if name in self.cast["people"]:
                role = self.cast["people"][name]
                own, pitch = role[language], self.cast["types"][role["type"]]["pitch"][language]
                return Speaker(name, language, own["describe"], own["say"], own.get("manner", ""), tuple(pitch))
        kind = self.cast["types"][person["look"]]
        own = kind[language]
        age = {"ja": f"年齢は{person['age']}歳。", "en": f" Age: {person['age']}."}[language]
        return Speaker(f"{scenario}_{person['id']}", language, own["describe"] + age, own["say"], own.get("manner", ""), tuple(kind["pitch"][language]))
