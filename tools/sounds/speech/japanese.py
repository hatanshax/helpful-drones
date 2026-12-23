# /// script
# requires-python = "==3.12.*"
# dependencies = [
#   "irodori-tts @ git+https://github.com/Aratako/Irodori-TTS@149d17f3a45d6c81c132c79c5f17d7bd4780af2b",
#   "torch==2.11.0",
#   "torchaudio==2.11.0",
#   "torchcodec==0.11.*",
# ]
# [tool.uv]
# # Only needed for training and for a web page; triton for a cache that takes another gigabyte of graphics memory.
# override-dependencies = [
#   "triton; sys_platform == 'never'",
#   "gradio; sys_platform == 'never'",
#   "wandb; sys_platform == 'never'",
#   "datasets; sys_platform == 'never'",
#   "torchdata; sys_platform == 'never'",
#   "peft; sys_platform == 'never'",
# ]
# [tool.uv.sources]
# torch = { index = "pytorch" }
# torchaudio = { index = "pytorch" }
# [[tool.uv.index]]
# name = "pytorch"
# url = "https://download.pytorch.org/whl/cu128"
# explicit = true
# ///
"""Speaks Japanese with Irodori-TTS v5-Small.

    uv run --script tools/sounds/speech/japanese.py jobs.json

Each job is {"files": [takes to write], "text", "seed"} and either {"voice": recording to speak like} or {"describe": who speaks}.
"""

import json
import sys
import time
from pathlib import Path

import shelf  # noqa: I001  (sets the environment before the engine loads)
import torch
from irodori_tts.audio_io import save_wav
from irodori_tts.inference_runtime import InferenceRuntime, RuntimeKey
from irodori_tts.request import SamplingRequest
from safetensors import safe_open
from safetensors.torch import save_file
from torch.overrides import TorchFunctionMode

VOICE = ("Aratako/Irodori-TTS-v5-Small", "041d283300abd513046421c706165700e0b2c1dd", "model.safetensors")
CODEC = ("Aratako/Semantic-DACVAE-Japanese-32dim", "2ad9673b0a5e8c81a387e50fe5a83b5d9af97444", "weights.pth")


class Unfilled(TorchFunctionMode):
    """New weights stay blank: all of them come from files, and random numbers would first take 4 GB of memory."""

    def __torch_function__(self, call, types, given=(), named=None):
        if getattr(call, "__module__", "") == "torch.nn.init":
            return given[0] if given else named["tensor"]
        return call(*given, **(named or {}))


def halved(weights):
    """The weights at the precision they are used with, kept beside the originals: they load in half the graphics memory."""
    small = weights.with_name("half.safetensors")
    if not small.exists():
        with safe_open(weights, "pt") as whole:
            parts = {name: whole.get_tensor(name) for name in whole.keys()}  # noqa: SIM118
            half = {name: x.bfloat16() if x.is_floating_point() else x for name, x in parts.items()}
            save_file(half, small.with_suffix(".part"), metadata=whole.metadata())
        small.with_suffix(".part").rename(small)
    return small


def load():
    key = RuntimeKey(
        checkpoint=str(halved(shelf.model(*VOICE) / VOICE[2])),
        codec_repo=str(shelf.model(*CODEC) / CODEC[2]),
        model_device="cuda",
        codec_device="cuda",
        model_precision="bf16",
        pin_memory=False,
        # One part at a time on the card: 2.7 GB instead of 4.
        low_vram=True,
    )
    with Unfilled():
        return InferenceRuntime.from_key(key)


def main():
    jobs = [j for j in json.loads(Path(sys.argv[1]).read_text()) if not all(Path(f).exists() for f in j["files"])]
    engine = load()
    for job in jobs:
        start = time.time()
        said = engine.synthesize(
            SamplingRequest(
                text=job["text"],
                voice_caption=job.get("describe"),
                ref_wavs=[job["voice"]] if job.get("voice") else None,
                seed=job["seed"],
                num_candidates=len(job["files"]),
            )
        )
        for file, audio in zip(job["files"], said.audios):
            save_wav(file, audio, said.sample_rate)
        torch.cuda.empty_cache()
        print(f"{Path(job['files'][0]).stem:28s} {said.audio.shape[-1] / said.sample_rate:5.1f} s  ({time.time() - start:.1f} s)", flush=True)


if __name__ == "__main__":
    main()
