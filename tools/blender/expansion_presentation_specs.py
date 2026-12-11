"""Create the normalized GLB input specs for the expanded spectator roster."""
import argparse
import json
from pathlib import Path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output_dir", type=Path)
    args = parser.parse_args()
    assets = Path(__file__).resolve().parents[2] / "assets" / "vehicles"
    args.output_dir.mkdir(parents=True, exist_ok=True)
    for family in ("mesa", "ion"):
        spec = json.loads((assets / f"gt3_{family}.spec.json").read_text(encoding="utf-8"))
        dims = spec["dimensions"]
        scale = 2.75 / dims["wheelbase"]
        for key in ("front_overhang", "rear_overhang", "length"):
            dims[key] *= scale
        dims["wheelbase"] = 2.75
        target = args.output_dir / f"{family}-presentation.spec.json"
        target.write_text(json.dumps(spec, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
