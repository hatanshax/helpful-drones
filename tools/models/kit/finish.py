"""What each matter looks like when new, and how it ages. Colours are sRGB; lengths are metres."""

from dataclasses import dataclass


@dataclass(frozen=True)
class Finish:
    colour: str
    rough: float
    metal: float = 0.0
    mottle: float = 0.02  # how unevenly bright
    smear: float = 0.05  # how unevenly glossy
    grit: float = 0.0  # height of the moulded or blasted grain
    worn: str = "#8a8a88"  # what shows on rubbed edges
    wear: float = 0.25  # how far rubbing goes
    dust: float = 0.5  # how well dust sticks
    pattern: str = ""  # a structure drawn by the painter
    pitch: float = 0.0011  # of a coil


FINISH = {
    "white": Finish("#e2e0d9", 0.40, mottle=0.015, smear=0.09, grit=4e-6, worn="#b4b1a8", wear=0.22, dust=0.40),
    "orange": Finish("#df4806", 0.42, mottle=0.02, smear=0.09, grit=4e-6, worn="#f0a070", wear=0.25, dust=0.35),
    "yellow": Finish("#f0b310", 0.42, mottle=0.02, smear=0.08, grit=4e-6, worn="#f6d98a", wear=0.2, dust=0.35),
    "red": Finish("#c4150f", 0.38, mottle=0.02, smear=0.08, grit=3e-6, worn="#e08a80", wear=0.2, dust=0.35),
    "charcoal": Finish("#2d2f32", 0.56, mottle=0.04, smear=0.07, grit=9e-6, worn="#606264", wear=0.22, dust=0.55),
    "black": Finish("#17181a", 0.48, mottle=0.04, smear=0.08, grit=6e-6, worn="#505254", wear=0.25, dust=0.55),
    "blade": Finish("#1d1e20", 0.42, mottle=0.03, smear=0.08, grit=5e-6, worn="#5c5d5f", wear=0.18, dust=0.35),
    "carbon": Finish("#1b1c1e", 0.30, smear=0.07, worn="#4a4b4d", wear=0.2, dust=0.35, pattern="twill"),
    "rubber": Finish("#1c1c1c", 0.86, mottle=0.07, smear=0.05, grit=14e-6, worn="#3a3a39", wear=0.35, dust=0.7),
    "foam": Finish("#202124", 0.93, mottle=0.05, smear=0.03, worn="#37383a", wear=0.3, dust=0.9, pattern="foam"),
    "alu": Finish("#c4c6c8", 0.36, 1.0, mottle=0.03, smear=0.09, grit=5e-6, worn="#e6e7e8", wear=0.3, dust=0.4),
    "anodised": Finish("#3b3d41", 0.44, 0.85, mottle=0.03, smear=0.08, grit=2e-6, worn="#8b8d90", wear=0.14, dust=0.45),
    "amber": Finish("#d9560c", 0.34, 0.75, mottle=0.02, smear=0.07, grit=3e-6, worn="#e8c8a8", wear=0.15, dust=0.35),
    "steel": Finish("#9a9da0", 0.30, 1.0, mottle=0.04, smear=0.12, worn="#c5c6c7", wear=0.12, dust=0.4),
    "brass": Finish("#b8924a", 0.32, 1.0, mottle=0.05, smear=0.1, worn="#dcc07e", wear=0.25, dust=0.4),
    "copper": Finish("#9a4a22", 0.38, 0.9, mottle=0.05, smear=0.08, wear=0.0, dust=0.5, pattern="coil"),
    "visor": Finish("#08090b", 0.07, mottle=0.0, smear=0.03, worn="#1c1d20", wear=0.1, dust=0.25),
    "lens": Finish("#07060d", 0.04, mottle=0.0, smear=0.02, wear=0.0, dust=0.1),
    "germanium": Finish("#6d5a4c", 0.10, 0.85, mottle=0.02, smear=0.03, wear=0.0, dust=0.1),
    "mirror": Finish("#e9eaec", 0.12, 1.0, mottle=0.0, smear=0.04, wear=0.0, dust=0.1),
    "reflector": Finish("#dfe2e4", 0.30, 0.45, mottle=0.02, smear=0.08, worn="#b9bcbd", wear=0.2, dust=0.4, pattern="lattice"),
    "red light": Finish("#ff1e0e", 0.14, mottle=0.0, wear=0.0, dust=0.05),
    "green light": Finish("#10e45c", 0.14, mottle=0.0, wear=0.0, dust=0.05),
    "white light": Finish("#fff4e2", 0.14, mottle=0.0, wear=0.0, dust=0.05),
    "cable": Finish("#191a1b", 0.55, mottle=0.03, smear=0.06, grit=3e-6, worn="#3c3c3c", wear=0.15, dust=0.6),
    "tether": Finish("#d8560d", 0.50, mottle=0.04, smear=0.06, worn="#e89a68", wear=0.2, dust=0.5, pattern="coil", pitch=0.0042),
    "rope": Finish("#e2640f", 0.80, mottle=0.06, smear=0.04, worn="#f0a060", wear=0.2, dust=0.6, pattern="braid"),
    "cord": Finish("#d8d6cc", 0.82, mottle=0.06, smear=0.04, worn="#eeeae0", wear=0.2, dust=0.7, pattern="braid"),
    "web": Finish("#25272a", 0.85, mottle=0.05, smear=0.04, worn="#4a4b4c", wear=0.3, dust=0.8, pattern="web"),
    "deck": Finish("#3f4348", 0.90, mottle=0.05, smear=0.03, worn="#65686b", wear=0.25, dust=0.8, pattern="foam"),
    # Buildings, streets, cars
    "concrete": Finish("#a3a19a", 0.90, mottle=0.10, smear=0.04, grit=60e-6, worn="#b9b6ae", wear=0.12, dust=0.5),
    "galvanised": Finish("#a9adaf", 0.52, 0.75, mottle=0.10, smear=0.12, worn="#c0c3c4", wear=0.10, dust=0.6),
    "porcelain": Finish("#e6e5df", 0.16, mottle=0.01, smear=0.05, wear=0.0, dust=0.5),
    "brown porcelain": Finish("#4a2a1b", 0.16, mottle=0.03, smear=0.05, wear=0.0, dust=0.5),
    "body": Finish("#e9e9e7", 0.24, mottle=0.006, smear=0.05, worn="#b9b9b6", wear=0.05, dust=0.30),
    "enamel": Finish("#d9d9d4", 0.34, mottle=0.012, smear=0.07, worn="#8d8f90", wear=0.14, dust=0.45),
    "chrome": Finish("#d3d6d8", 0.10, 1.0, mottle=0.01, smear=0.05, worn="#e6e7e8", wear=0.1, dust=0.3),
    "rim": Finish("#b9bcbf", 0.30, 0.55, mottle=0.02, smear=0.07, worn="#8d8f90", wear=0.12, dust=0.7),
    "pane": Finish("#0b0d0e", 0.045, mottle=0.0, smear=0.03, wear=0.0, dust=0.25),
    "clear lamp": Finish("#b9bec2", 0.06, mottle=0.0, smear=0.02, wear=0.0, dust=0.25),
    "red lamp": Finish("#8e0b0c", 0.07, mottle=0.0, smear=0.02, wear=0.0, dust=0.25),
    "amber lamp": Finish("#d8730c", 0.07, mottle=0.0, smear=0.02, wear=0.0, dust=0.25),
    "tyre": Finish("#232323", 0.88, mottle=0.08, smear=0.05, grit=18e-6, worn="#43423f", wear=0.30, dust=0.75),
    "plastic": Finish("#26282a", 0.62, mottle=0.04, smear=0.06, grit=14e-6, worn="#55575a", wear=0.16, dust=0.6),
    "under": Finish("#1a1917", 0.92, mottle=0.12, smear=0.04, grit=40e-6, worn="#3b342c", wear=0.2, dust=0.9),
    "blue": Finish("#1f55a5", 0.45, mottle=0.03, smear=0.08, grit=6e-6, worn="#7f9cc8", wear=0.2, dust=0.45),
    "green": Finish("#16794a", 0.42, mottle=0.02, smear=0.08, grit=4e-6, worn="#8bbf9f", wear=0.2, dust=0.4),
    "grey": Finish("#8f9496", 0.55, mottle=0.03, smear=0.07, grit=6e-6, worn="#b3b6b7", wear=0.18, dust=0.5),
    "cream": Finish("#cfc8b2", 0.48, mottle=0.03, smear=0.07, grit=5e-6, worn="#8a7d68", wear=0.14, dust=0.5),
    "wood": Finish("#8a6a48", 0.72, mottle=0.08, smear=0.06, grit=20e-6, worn="#a98a66", wear=0.2, dust=0.6),
    "cloth": Finish("#cfcdc6", 0.94, mottle=0.03, smear=0.02, grit=60e-6, worn="#d8d6cf", wear=0.05, dust=0.6),
    "tarpaulin": Finish("#e4e6e6", 0.50, mottle=0.02, smear=0.06, worn="#cfd1d1", wear=0.05, dust=0.6),
    "rust": Finish("#6b3a1e", 0.90, mottle=0.18, smear=0.05, grit=90e-6, worn="#8a5a35", wear=0.1, dust=0.4),
}
