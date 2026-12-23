# /// script
# requires-python = "==3.12.*"
# dependencies = [
#   "speechmos @ git+https://github.com/tarepan/SpeechMOS@ed25eacbfa42b99156c36ebec67a733b5dbb9b79",
#   "torch==2.11.0",
#   "torchaudio==2.11.0",
#   "transformers>=5.12.1,<6",
#   "soundfile",
#   "sudachipy",
#   "sudachidict_core",
# ]
# [tool.uv.sources]
# torch = { index = "pytorch" }
# torchaudio = { index = "pytorch" }
# [[tool.uv.index]]
# name = "pytorch"
# url = "https://download.pytorch.org/whl/cu128"
# explicit = true
# ///
"""Writes down what it hears with Whisper large-v3 turbo, how far that is from what should have been said, and how natural it sounds.

    uv run --script tools/sounds/speech/listener.py asked.json heard.json

Asked: [{"file", "language": "ja" | "en", "texts": [ways to write it]}]. Heard: {file: {"heard", "error", "nature"}}; the error counts
wrong sounds per sound, against the writing that comes closest, and nature goes from 1 to 5.
"""

import json
import re
import sys
import unicodedata
from pathlib import Path

import shelf  # noqa: I001  (sets the environment before the model loads)
import soundfile
import torch
import torchaudio
from judge import RATE, Judge
from sudachipy import dictionary
from transformers import WhisperForConditionalGeneration, WhisperProcessor

EAR = ("openai/whisper-large-v3-turbo", "41f01f3fe87f28c78e2fbf8b568835947dd65ed9", "model.safetensors")
DIGITS = "〇一二三四五六七八九"


def in_words(match):
    """A whole number as Japanese writes it out."""
    number, out = int(match[0]), ""
    if number > 9999:
        return "".join(DIGITS[int(d)] for d in match[0])
    for unit, name in ((1000, "千"), (100, "百"), (10, "十")):
        count, number = divmod(number, unit)
        out += (DIGITS[count] if count > 1 else "") + name if count else ""
    return out + (DIGITS[number] if number or not out else "")


class Reader:
    """Turns writing into sounds, so that spelling does not count."""

    def __init__(self, english):
        self.japanese, self.english = dictionary.Dictionary().create(), english

    def __call__(self, text, language):
        if language == "en":
            return re.sub(r"[^a-z0-9]", "", self.english(text).lower())
        text = re.sub(r"\d+", in_words, re.sub(r"\s+", "", unicodedata.normalize("NFKC", text)))
        kana = "".join(m.reading_form() for m in self.japanese.tokenize(text))
        kana = "".join(chr(ord(c) + 96) if "ぁ" <= c <= "ゖ" else c for c in kana)
        return re.sub(r"[^ァ-ヶ]", "", kana).replace("ヅ", "ズ").replace("ヂ", "ジ").replace("ヲ", "オ")


def distance(a, b):
    row = list(range(len(b) + 1))
    for i, x in enumerate(a, 1):
        last, row[0] = row[0], i
        for j, y in enumerate(b, 1):
            last, row[j] = row[j], min(row[j] + 1, row[j - 1] + 1, last + (x != y))
    return row[-1]


def wave_of(file):
    x, rate = soundfile.read(file, dtype="float32", always_2d=True)
    return torchaudio.functional.resample(torch.from_numpy(x.mean(axis=1)), rate, RATE).numpy()


def hear(asked, waves):
    """What was understood in every file, and the share of sounds that are wrong. Four at a time: the card is shared."""
    place = str(shelf.model(*EAR))
    tools = WhisperProcessor.from_pretrained(place)
    model = WhisperForConditionalGeneration.from_pretrained(place, dtype=torch.float16).to("cuda").eval()
    read = Reader(tools.tokenizer.normalize)
    out = {}
    for language in ("ja", "en"):
        mine = [a for a in asked if a["language"] == language]
        for part in (mine[k : k + 4] for k in range(0, len(mine), 4)):
            features = tools([waves[a["file"]] for a in part], sampling_rate=RATE, return_tensors="pt").input_features.to("cuda", torch.float16)
            with torch.no_grad():
                said = model.generate(features, language=language, task="transcribe", max_new_tokens=200)
            for ask, text in zip(part, tools.batch_decode(said, skip_special_tokens=True)):
                did = read(text, language)
                wrong = [distance(should, did) / max(len(should), 1) for should in (read(t, language) for t in ask["texts"])]
                out[ask["file"]] = {"heard": text.strip(), "error": round(min(wrong), 3)}
    return out


def main():
    asked = json.loads(Path(sys.argv[1]).read_text())
    waves = {ask["file"]: wave_of(ask["file"]) for ask in asked}
    out = hear(asked, waves)
    torch.cuda.empty_cache()
    judge = Judge()
    for file, wave in waves.items():
        out[file]["nature"] = round(judge(wave), 2)
    Path(sys.argv[2]).write_text(json.dumps(out, ensure_ascii=False, indent=1))


if __name__ == "__main__":
    main()
