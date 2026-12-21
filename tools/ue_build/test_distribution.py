"""Small host-only regressions for distribution checks; no Blender/UE/GPU required."""
from __future__ import annotations

import json
from pathlib import Path
import tempfile
import struct
import unittest
from unittest.mock import patch

import distribution as d


class Distribution(unittest.TestCase):
    def setUp(self):
        self.m = d.load_manifest()

    def test_manifest_runtime_and_roster(self):
        d.preflight(self.m)
        self.assertEqual(d.model_count(self.m),
                         dict(crest=4, flare=4, ridge=8, mesa=4, ion=4))
        targets = d.cooked_targets(self.m)
        self.assertIn("Spike/Materials/M_DustPuff.uasset", targets)
        self.assertIn("Spike/Maps/L_Expanded.umap", targets)
        for name in ("mesa","ion"):
            self.assertIn(f"GT3Expansion/gt_grid_{name}/StaticMeshes/body.uasset",targets)
            self.assertIn((d.model_spec(name),d.model_spec(name)),d.files(self.m))

    def test_missing_dust_rejected_before_cook(self):
        with tempfile.TemporaryDirectory() as tmp:
            ue=Path(tmp)
            for rel in d.cooked_targets(self.m):
                if rel.endswith("M_DustPuff.uasset"):
                    continue
                file=ue/"Content"/rel
                file.parent.mkdir(parents=True,exist_ok=True)
                file.write_bytes(b"x")
            with self.assertRaisesRegex(RuntimeError, "M_DustPuff"):
                d.content(self.m,ue)

    def test_skip_glb_requires_fresh_valid_outputs(self):
        with tempfile.TemporaryDirectory() as tmp:
            out=Path(tmp)
            with self.assertRaisesRegex(RuntimeError, "crest"):
                d.generate(self.m,out,skip=True)
            for name in self.m["models"]:
                stem=out/f"gt_grid_{name}"
                spec=json.loads((d.ROOT/"assets"/d.model_spec(name)).read_text(encoding="utf8"))
                summary={"ok":True, "parts":self.m["required_vehicle_parts"],"dimensions_m":spec["dimensions"]}
                stem.with_suffix(".summary.json").write_text(json.dumps(summary))
                payload=json.dumps({"nodes":[{"name":x,"mesh":i} for i,x in enumerate(self.m["required_vehicle_parts"])]}).encode()
                stem.with_suffix(".glb").write_bytes(struct.pack("<4sIII4s", b"glTF",2,20+len(payload),len(payload),b"JSON")+payload)
            d.validate_glb(self.m,out)
            path=(out/"gt_grid_mesa.summary.json")
            data=json.loads(path.read_text(encoding="utf-8"))
            data["dimensions_m"]["wheelbase"]=0
            path.write_text(json.dumps(data))
            with self.assertRaisesRegex(RuntimeError, "mesa invalid Blender output"):
                d.validate_glb(self.m,out)

    def test_packaged_container_membership_failfast(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp)
            arc=root/"Windows"
            game=arc/"RaceSpectator"
            for file in (arc/"RaceSpectator.exe", game/"Binaries/Win64/sim_ffi.dll",
                         game/"Content/Paks/contains.utoc", game/"Content/Paks/contains.ucas",root/"UnrealPak.exe"):
                file.parent.mkdir(parents=True,exist_ok=True)
                file.write_bytes(b"x")
            for src,dst in d.files(self.m):
                file=game/"SimAssets"/dst
                file.parent.mkdir(parents=True,exist_ok=True)
                file.write_bytes((d.ROOT/"assets"/src).read_bytes())
            stage_speech_bank(game)
            expected=d.cooked_targets(self.m)

            def emit(cmd, **kwargs):
                out=Path(next(x.split("=",1)[1] for x in cmd if x.startswith("-CSV=")))
                out.write_text("ChunkType, Filename\n"+"\n".join(
                    f"ExportBundleData, ../../../RaceSpectator/Content/{s}" for s in expected))
            with patch.object(d.subprocess,"run",side_effect=emit):
                d.package(self.m,arc,root/"UnrealPak.exe")
                expected.remove("Spike/Materials/M_DustPuff.uasset")
                with self.assertRaisesRegex(RuntimeError,r"missing cooked packages:[\s\S]*M_DustPuff"):
                    d.package(self.m,arc,root/"UnrealPak.exe")

    def test_packaged_speech_bank_is_checked(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp)
            arc=root/"Windows"
            game=arc/"RaceSpectator"
            for file in (arc/"RaceSpectator.exe", game/"Binaries/Win64/sim_ffi.dll"):
                file.parent.mkdir(parents=True,exist_ok=True)
                file.write_bytes(b"x")
            for src,dst in d.files(self.m):
                file=game/"SimAssets"/dst
                file.parent.mkdir(parents=True,exist_ok=True)
                file.write_bytes((d.ROOT/"assets"/src).read_bytes())
            unrealpak=root/"UnrealPak.exe"  # absent: the speech checks come first
            with self.assertRaisesRegex(RuntimeError,"speech bank"):
                d.package(self.m,arc,unrealpak)
            stage_speech_bank(game, count=77)
            with self.assertRaisesRegex(RuntimeError,"has 77 clips"):
                d.package(self.m,arc,unrealpak)
            stage_speech_bank(game, drop_ja=True)
            with self.assertRaisesRegex(RuntimeError,"bilingual captions"):
                d.package(self.m,arc,unrealpak)
            stage_speech_bank(game, missing_wav=True)
            with self.assertRaisesRegex(RuntimeError,"speech bank clips"):
                d.package(self.m,arc,unrealpak)
            stage_speech_bank(game)
            with self.assertRaisesRegex(RuntimeError,"container analyzer"):
                d.package(self.m,arc,unrealpak)


def stage_speech_bank(game, count=None, drop_ja=False, missing_wav=False):
    """Smallest speech bank package() accepts: one dummy WAV per entry."""
    audio=game/"SimAssets"/"Audio"
    audio.mkdir(parents=True,exist_ok=True)
    for old in audio.glob("voice-*.wav"):
        old.unlink()
    count=d.SPEECH_BANK_SIZES[0] if count is None else count
    entries=[]
    for i in range(count):
        name=f"voice-{i}.wav"
        if not (missing_wav and i==count-1):
            (audio/name).write_bytes(b"RIFF")
        line={"text":f"line {i}","ja":f"行 {i}"}
        if drop_ja and i==0:
            line.pop("ja")
        entries.append({"file":name,"lines":[line]})
    (audio/"speech-manifest.json").write_text(json.dumps(entries,ensure_ascii=False),encoding="utf8")


if __name__=="__main__":
    unittest.main()
