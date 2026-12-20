Drop multi-layer 2.5D PNGs for any zone (<zone> = ferry_cove | pine_trail | sea_caves | relay_viaduct | bunker_interior) into:
  assets/layers/<zone>/00_far.png
  assets/layers/<zone>/01_mid.png
  assets/layers/<zone>/02_walk.png
  assets/layers/<zone>/03_front_occluders.png
Optional: 04_fg.png and manifest.json ({ "zFar": -18, "zMid": -7.5, "zWalk": -0.25, "zOccluders": 1.15 }).
LayerStage auto-detects any <zone>/ folder here on reload with zero code changes.
