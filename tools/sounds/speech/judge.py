"""How natural a take sounds, from 1 to 5: UTMOS22, which was taught by listening panels.

It knows English best and gives good Japanese a point or more less, so its marks only compare takes of the same line.
"""

import shelf  # noqa: I001  (sets the environment before the model loads)
import torch
from speechmos.utmos22.strong.model import UTMOS22Strong

WEIGHTS = "https://github.com/tarepan/SpeechMOS/releases/download/v1.0.0/utmos22_strong_step7459_v1.pt"
RATE = 16000


class Judge:
    def __init__(self):
        self.model = UTMOS22Strong()
        self.model.load_state_dict(torch.hub.load_state_dict_from_url(WEIGHTS, model_dir=str(shelf.HOME / "SpeechMOS"), map_location="cpu", progress=False))
        self.model.to("cuda").eval()

    def __call__(self, wave):
        with torch.no_grad():
            return float(self.model(torch.from_numpy(wave)[None].to("cuda"), RATE))
