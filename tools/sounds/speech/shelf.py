"""Where the speech models lie: below `HD_CACHE`, fetched once from Hugging Face, without an account."""

import os
from pathlib import Path

os.environ.setdefault("HF_HUB_DISABLE_TELEMETRY", "1")
os.environ.setdefault("HF_HUB_DISABLE_IMPLICIT_TOKEN", "1")
os.environ.setdefault("OMP_NUM_THREADS", "2")
# Others work on the same card: no more than what is needed, in pieces that can be given back.
os.environ.setdefault("PYTORCH_CUDA_ALLOC_CONF", "expandable_segments:True")
HOME = Path(os.environ.get("HD_CACHE", Path.home() / ".cache/helpful-drones")) / "raw" / "speech"
# What an engine fetches by itself, such as the watermark of the Japanese one, belongs there as well.
os.environ.setdefault("HF_HOME", str(HOME))


def model(repo, revision, needed):
    """The folder of a model, complete once the file `needed` is there."""
    place = HOME / repo.split("/")[1]
    if not (place / needed).exists():
        from huggingface_hub import snapshot_download

        snapshot_download(repo, revision=revision, local_dir=place, token=False)
    return place
