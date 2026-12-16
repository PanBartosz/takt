"""Geometry from the same gather_hints entry point as the Hints daemon."""

import json

from hints.hints import gather_hints, get_window_system
from hints.utils import load_config

config = load_config()
regions, window = gather_hints(config, get_window_system("hyprland")())
print(
    json.dumps(
        [[*child.absolute_position, child.width, child.height] for child in regions.values()]
    )
)
