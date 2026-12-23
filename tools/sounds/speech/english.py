# /// script
# requires-python = "==3.12.*"
# dependencies = ["qwen-tts==0.1.1", "torch==2.11.0", "torchaudio==2.11.0"]
# [tool.uv]
# # Only needed for a web page.
# override-dependencies = ["gradio; sys_platform == 'never'"]
# [tool.uv.sources]
# torch = { index = "pytorch" }
# torchaudio = { index = "pytorch" }
# [[tool.uv.index]]
# name = "pytorch"
# url = "https://download.pytorch.org/whl/cu128"
# explicit = true
# ///
"""Speaks English with Qwen3-TTS 1.7B: one model invents voices from a description, the other speaks like a recording.

    uv run --script tools/sounds/speech/english.py jobs.json

Each job is {"files": [takes to write], "text", "seed"} and either {"voice": recording, "voice_says": its words} or
{"describe": who speaks and how}.
"""

import json
import sys
import time
from pathlib import Path

import shelf  # noqa: I001  (sets the environment before the engine loads)
import soundfile
import torch
from qwen_tts import Qwen3TTSModel

INVENTOR = ("Qwen/Qwen3-TTS-12Hz-1.7B-VoiceDesign", "5ecdb67327fd37bb2e042aab12ff7391903235d3", "model.safetensors")
SPEAKER = ("Qwen/Qwen3-TTS-12Hz-1.7B-Base", "fd4b254389122332181a7c3db7f27e918eec64e3", "model.safetensors")
# Frames of 80 ms: nothing in the game takes longer than half a minute to say.
LONGEST = 375


def load(model):
    return Qwen3TTSModel.from_pretrained(str(shelf.model(*model)), device_map="cuda:0", dtype=torch.bfloat16, attn_implementation="sdpa")


def speak(engine, job):
    takes = len(job["files"])
    words = dict(text=[job["text"]] * takes, language=["English"] * takes, max_new_tokens=LONGEST)
    torch.manual_seed(job["seed"])
    if "voice" not in job:
        return engine.generate_voice_design(instruct=[job["describe"]] * takes, **words)
    like = engine.create_voice_clone_prompt(ref_audio=job["voice"], ref_text=job["voice_says"], x_vector_only_mode=False)
    return engine.generate_voice_clone(voice_clone_prompt=like * takes, **words)


def main():
    jobs = [j for j in json.loads(Path(sys.argv[1]).read_text()) if not all(Path(f).exists() for f in j["files"])]
    for model, mine in ((INVENTOR, [j for j in jobs if "voice" not in j]), (SPEAKER, [j for j in jobs if "voice" in j])):
        if not mine:
            continue
        engine = load(model)
        for job in mine:
            start = time.time()
            said, rate = speak(engine, job)
            for file, audio in zip(job["files"], said):
                Path(file).parent.mkdir(parents=True, exist_ok=True)
                soundfile.write(file, audio, rate, subtype="PCM_24")
            torch.cuda.empty_cache()
            print(f"{Path(job['files'][0]).stem:28s} {len(said[0]) / rate:5.1f} s  ({time.time() - start:.1f} s)", flush=True)
        del engine
        torch.cuda.empty_cache()


if __name__ == "__main__":
    main()
