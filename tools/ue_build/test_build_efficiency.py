"""Small filesystem fixtures; no Unreal, Cargo, SAPI or ffmpeg launches."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
import package_reuse as reuse


class Fixture(unittest.TestCase):
    def setUp(self):
        parent = ROOT / "target" / "test-build-efficiency"
        parent.mkdir(parents=True, exist_ok=True)
        self.tmp = tempfile.TemporaryDirectory(dir=parent)
        self.root = Path(self.tmp.name)
        self.addCleanup(self.tmp.cleanup)

    def put(self, rel, data=b"data"):
        f = self.root / rel
        f.parent.mkdir(parents=True, exist_ok=True)
        f.write_bytes(data)
        return f

    def git(self, repo, *args):
        return subprocess.run(["git", "-C", str(repo), *args],
                              check=True, capture_output=True, text=True).stdout.strip()

    def init_repo(self, repo):
        repo.mkdir(parents=True, exist_ok=True)
        self.git(repo, "init", "-q")
        self.git(repo, "config", "user.name", "Fixture")
        self.git(repo, "config", "user.email", "fixture@example.invalid")
        hooks = repo / ".git" / "fixture-hooks"
        hooks.mkdir()
        self.git(repo, "config", "core.hooksPath", str(hooks))


class ReuseTests(Fixture):
    def setUp(self):
        super().setUp()
        self.key = "a" * 64
        self.source = "b" * 64
        self.commit = "c" * 40
        self.archive = self.root / ("package_Shipping_" + "1" * 32)
        self.rel = self.archive.name
        self.put(f"{self.rel}/Windows/RaceSpectator.exe", b"executable")
        self.put(f"{self.rel}/Windows/RaceSpectator/Binaries/Win64/sim_ffi.dll", b"dll")
        self.put(f"{self.rel}/Windows/RaceSpectator/Content/Paks/world.ucas", b"cooked-data")
        self.put(f"{self.rel}/Windows/SOURCE_COMMIT.txt", self.commit.encode())
        self.put(f"{self.rel}/Symbols/SOURCE_COMMIT.txt", self.commit.encode())
        self.put(f"{self.rel}/Symbols/game.pdb", b"symbol-file")
        self.put(f"{self.rel}/SOURCE_KEY.txt", self.source.encode())

    def recorded(self):
        reuse.record(self.archive, self.key, self.source, self.commit)
        self.assertTrue(reuse.match(self.archive, self.key, self.source, self.commit))

    def test_missing_record_and_different_inputs(self):
        self.assertIsNone(reuse.find(self.root, self.key, self.source, self.commit))
        self.recorded()
        self.assertEqual(reuse.find(self.root, self.key, self.source, self.commit), self.archive)
        for args in (("f"*64, self.source, self.commit),
                     (self.key, "d"*64, self.commit),
                     (self.key, self.source, "e"*40)):
            self.assertIsNone(reuse.find(self.root, *args))

    def test_same_mtime_same_size_corruption(self):
        self.recorded()
        pak = self.archive / "Windows/RaceSpectator/Content/Paks/world.ucas"
        st = pak.stat()
        pak.write_bytes(b"stale--data")
        self.assertEqual(st.st_size, pak.stat().st_size)
        os.utime(pak, ns=(st.st_atime_ns, st.st_mtime_ns))
        self.assertFalse(reuse.match(self.archive, self.key, self.source, self.commit))

    def test_saved_ignored_but_extra_or_missing_immutable_rejected(self):
        self.recorded()
        (self.archive / "Windows/Saved").mkdir()
        (self.archive / "Windows/Saved/log.txt").write_text("runtime log")
        self.assertTrue(reuse.match(self.archive, self.key, self.source, self.commit))
        extra = self.archive / "Windows/unverified.exe"
        extra.write_bytes(b"extra")
        self.assertFalse(reuse.match(self.archive, self.key, self.source, self.commit))
        extra.unlink()
        (self.archive / "Symbols/game.pdb").unlink()
        self.assertFalse(reuse.match(self.archive, self.key, self.source, self.commit))

    def test_source_and_symbol_stamps_required(self):
        self.recorded()
        (self.archive / "SOURCE_KEY.txt").write_text("d"*64)
        self.assertFalse(reuse.match(self.archive, self.key, self.source, self.commit))
        (self.archive / "SOURCE_KEY.txt").write_text(self.source)
        (self.archive / "Symbols/SOURCE_COMMIT.txt").write_text("d"*40)
        self.assertFalse(reuse.match(self.archive, self.key, self.source, self.commit))

    def test_find_ignores_newer_unrelated_and_incomplete_stages(self):
        self.recorded()
        bad = self.root / ("package_Shipping_" + "2"*32)
        shutil.copytree(self.archive, bad)
        (bad / "Windows/RaceSpectator.exe").write_bytes(b"not valid")
        stage = self.root / ("package_Shipping_" + "3"*32 + ".stage")
        shutil.copytree(self.archive, stage)
        self.assertEqual(reuse.find(self.root, self.key, self.source, self.commit), self.archive)

    def test_deployed_exact_file_set(self):
        self.recorded()
        dist = self.root / "dist"
        shutil.copytree(self.archive / "Windows", dist)
        (dist / "Saved").mkdir()
        (dist / "Saved/settings.ini").write_text("user setting")
        (dist / "README.txt").write_text("installed readme")
        self.assertTrue(reuse.compare(self.archive / "Windows", dist))
        (dist / "RaceSpectator.exe").write_bytes(b"different")
        self.assertFalse(reuse.compare(self.archive / "Windows", dist))

    def test_dirty_commit_and_token(self):
        repo = self.root / "repo"
        self.init_repo(repo)
        p = self.put("repo/ue/Config/DefaultEngine.ini", b"[Engine]\nKey=1\n")
        self.git(repo, "add", ".")
        self.git(repo, "commit", "-qm", "initial")
        commit = reuse.clean_commit(repo)
        p.write_bytes(b"[Engine]\nKey=1\nSecurityToken=ue-generated\n")
        self.assertEqual(reuse.clean_commit(repo), commit)
        p.write_bytes(b"[Engine]\nKey=2\nSecurityToken=ue-generated\n")
        with self.assertRaises(ValueError):
            reuse.clean_commit(repo)
        p.write_bytes(b"[Engine]\nKey=1\n")
        self.put("repo/untracked.cpp")
        with self.assertRaises(ValueError):
            reuse.clean_commit(repo)

    def test_actual_audio_and_dll_bytes_affect_key(self):
        repo = self.root / "repo2"
        engine = self.root / "engine"
        engine.mkdir()
        dll = self.put("repo2/target/release/sim_ffi.dll", b"dll")
        self.put("repo2/target/release/sim_ffi.dll.lib")
        self.put("repo2/tools/ue_build/content-manifest.json", b"exact-content-manifest")
        bank = self.root / "bank"
        self.put("bank/speech-manifest.json", b'[{"file":"voice-1.wav"}]')
        wave = self.put("bank/voice-1.wav", b"voice")
        self.put("bank/unrelated-not-staged.txt", b"irrelevant")
        for name in ("green.wav", "finish.wav", "pa-cache.json"):
            self.put("repo2/build/race-pa/" + name)
        with patch.object(reuse, "clean_commit", return_value=self.commit), \
             patch.object(reuse, "toolchain", return_value={"installed": "fingerprint"}), \
             patch.dict(os.environ, {"RACE_SPEECH_ASSETS": str(bank),
                                      "RACE_PA_ASSETS": "", "RACE_STRATEGY_SPEECH_ASSETS": "",
                                      "RACE_STEWARD_SPEECH_ASSETS": "", "RACE_SPEECH_MODEL_DIR": ""}):
            def key():
                return reuse.input_key(repo, engine, "14.44.35227", self.source, "ready")
            first = key()
            self.assertEqual(first, key())
            self.put("bank/unrelated-not-staged.txt", b"ignore changes")
            self.assertEqual(first, key())
            wave.write_bytes(b"other")
            second = key()
            self.assertNotEqual(first, second)
            dll.write_bytes(b"dll2")
            self.assertNotEqual(second, key())
            wave.unlink()
            with self.assertRaises(OSError):
                key()


@unittest.skipUnless(os.name == "nt" and shutil.which("powershell"), "Windows PowerShell entry points")
class ScriptTests(Fixture):
    def ps(self, *args, ok=True, cwd=ROOT):
        r = subprocess.run(["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", *map(str,args)],
                           cwd=cwd, capture_output=True, text=True, encoding="utf-8", errors="replace",
                           timeout=30)
        if ok:
            self.assertEqual(r.returncode, 0, r.stdout+r.stderr)
        else:
            self.assertNotEqual(r.returncode, 0, r.stdout+r.stderr)
        return r

    def test_real_entry_plans(self):
        main = Path(self.git(ROOT, "rev-parse", "--path-format=absolute", "--git-common-dir")).parent
        run_dir = ROOT / "target/app1/build-runs"
        before = set(run_dir.iterdir()) if run_dir.exists() else set()
        for file,args in (
            ("build_app.ps1", []),
            ("build_dist.ps1", ["-NoMirror"]),
            ("package_app.ps1", ["-Config", "Shipping", "-NoMirror"]),
            ("reflect_to_desktop.ps1", ["-DistRoot", str(main)]),
        ):
            result = self.ps("-File", HERE/file, *args, "-Plan")
            data = json.loads(result.stdout)
            paths = data.get("Paths", data)
            if "Ddc" in paths:
                self.assertEqual(Path(paths["Ddc"]), main / "build/shared/ue-ddc")
                self.assertEqual(Path(paths["CargoTarget"]), ROOT / "target")
                for key in ("Temp", "Uba", "UserDir", "UatLog", "UatFinalLog"):
                    self.assertTrue(Path(paths[key]).is_relative_to(ROOT))
            if "ExternalUeApprovalRequired" in data:
                self.assertFalse(data["ExternalUeApprovalRequired"])
        after = set(run_dir.iterdir()) if run_dir.exists() else set()
        self.assertEqual(before, after)

    def test_new_worktree_actual_environment_in_fixture(self):
        repo = self.root / "fixture"
        self.init_repo(repo)
        for p in ("build/shared/ue-Content", "build/shared/distribution",
                  "build/shared/venue-pa", "build/race-speech-generated"):
            (repo / p).mkdir(parents=True)
        self.put("fixture/.gitignore", b"/build/\n/target/\n/.session-env.ps1\n")
        for rel in ("tools/worktree/new_worktree.ps1", "tools/ue_build/build_environment.ps1"):
            dest = repo / rel
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(ROOT / rel, dest)
        self.git(repo, "add", ".")
        self.git(repo, "commit", "-qm", "fixture")
        script = repo / "tools/worktree/new_worktree.ps1"
        self.ps("-File", script, "-Name","sample","-Base","HEAD","-NoFetch",cwd=repo)
        wt = repo / "build/wt-sample"
        try:
            env = (wt / ".session-env.ps1").read_text("utf-8-sig")
            self.assertIn(str(repo / "build/shared/ue-ddc"), env)
            self.assertIn(str(wt / "target"), env)
            self.assertNotIn("LOCALAPPDATA", env)
            self.assertTrue((repo / "build/shared/ue-ddc").is_dir())
            ex = self.ps("-Command", "$" + "{env:UE-LocalDataCachePath}='other-project-ddc'; $env:CARGO_TARGET_DIR='other-cargo'; "
                         f". '{wt / '.session-env.ps1'}'; "
                         "[pscustomobject]@{ddc=$env:RACE_DDC;cargo=$env:RACE_CARGO_TARGET;temp=$env:RACE_TEMP;otherDdc=$" + "{env:UE-LocalDataCachePath};otherCargo=$env:CARGO_TARGET_DIR} | ConvertTo-Json",
                         cwd=wt)
            paths = json.loads(ex.stdout)
            self.assertEqual(Path(paths["ddc"]), repo / "build/shared/ue-ddc")
            self.assertEqual(Path(paths["cargo"]), wt / "target")
            self.assertTrue(Path(paths["temp"]).is_relative_to(wt))
            self.assertEqual(paths["otherDdc"], "other-project-ddc")
            self.assertEqual(paths["otherCargo"], "other-cargo")
        finally:
            for name in ("ue/Content", "build/distribution", "build/venue-pa", "build/race-speech-generated"):
                link = wt / name
                if link.exists() and not reuse.plain(link):
                    os.rmdir(link)

    def test_package_entry_reuses_its_verified_archive(self):
        # Exercise the real package PS1, content mark and reuse helper through
        # its complete orchestration with an inert fake UAT and package gate.
        # This cannot launch or write to an actual UE installation.
        repo = self.root / "pkg-fixture"
        self.init_repo(repo)
        self.put("pkg-fixture/.gitignore", b"/build/\n/target/\n")
        for rel in ("tools/ue_build/package_app.ps1", "tools/ue_build/build_environment.ps1",
                    "tools/worktree/content_lock.py"):
            dest = repo / rel
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(ROOT / rel, dest)
        helper = (HERE / "package_reuse.py").read_text("utf-8-sig")
        helper = helper.replace('if __name__ == "__main__":',
                                'def toolchain(engine, compiler):\n    return {"fixture": sha(engine / "identity.txt")}\n\nif __name__ == "__main__":')
        self.put("pkg-fixture/tools/ue_build/package_reuse.py", helper.encode())
        self.put("pkg-fixture/tools/check/run_checks.py", b'print("b"*64)\n')
        self.put("pkg-fixture/tools/ue_build/check_content.py", b'print("fixture content match")\n')
        self.put("pkg-fixture/tools/ue_build/distribution.py",
                 b'import sys\nfrom pathlib import Path\nif sys.argv[1]=="package":\n p=Path(sys.argv[sys.argv.index("--archive")+1]); assert (p/"RaceSpectator.exe").is_file(); assert (p/"RaceSpectator/Binaries/Win64/sim_ffi.dll").is_file()\n')
        self.put("pkg-fixture/tools/ue_build/distribution.json",
                 b'{"sim_assets":["audio/sample.wav"],"models":[]}')
        self.put("pkg-fixture/tools/ue_build/content-manifest.json",b'{"fixture":true}')
        self.put("pkg-fixture/ue/RaceSpectator.uproject",b'{}')
        self.put("pkg-fixture/assets/audio/sample.wav",b"fixture audio")
        self.put("pkg-fixture/tools/ue_build/build_race_pa.ps1",
                 b"param([string]$Out,[switch]$Fresh)\nNew-Item -ItemType Directory -Force -Path $Out|Out-Null\nforeach($n in 'green.wav','finish.wav','pa-cache.json'){[IO.File]::WriteAllText((Join-Path $Out $n),'fixture')}\n")
        self.put("pkg-fixture/target/release/sim_ffi.dll",b"fixture dll")
        self.put("pkg-fixture/target/release/sim_ffi.dll.lib",b"fixture lib")
        bank = repo / "build/race-speech-generated"
        bank.mkdir(parents=True)
        rows = []
        for i in range(78):
            name = f"voice-{i}.wav"
            (bank/name).write_bytes(b"fixture")
            rows.append(dict(file=name,lines=[dict(text="fixture",ja="fixture")]))
        (bank/"speech-manifest.json").write_text(json.dumps(rows),"utf-8")
        engine = repo / "build/fake-engine"
        self.put("pkg-fixture/build/fake-engine/identity.txt",b"fixture engine")
        self.put("pkg-fixture/build/fake-engine/Engine/Build/BatchFiles/RunUAT.bat",
                       b'@echo off\r\npy -3 -I -B "%~dp0fixture_uat.py" %*\r\nexit /b %ERRORLEVEL%\r\n')
        self.put("pkg-fixture/build/fake-engine/Engine/Build/BatchFiles/fixture_uat.py",
                 b'''import sys
from pathlib import Path
a=Path(next(x.split("=",1)[1] for x in sys.argv if x.lower().startswith("-archivedirectory=")))
d=a/"Windows/RaceSpectator/Binaries/Win64"
d.mkdir(parents=True)
(a/"Windows/RaceSpectator.exe").write_bytes(b"fake exe")
(d/"sim_ffi.dll").write_bytes(b"fixture dll")
(d/"game.pdb").write_bytes(b"fixture pdb")
stage=Path(str(a)+".stage")
stage.mkdir()
(stage/"temp.txt").write_bytes(b"owned stage")
(a.parent/"fake-uat-count.txt").open("a").write("1\\n")
''')
        self.put("pkg-fixture/build/fake-engine/Engine/Binaries/Win64/UnrealPak.exe", b"inert")
        self.git(repo, "add", ".")
        self.git(repo, "commit", "-qm", "package fixture")
        entry = repo/"tools/ue_build/package_app.ps1"
        args = ("-File",entry,"-EngineDir",engine,"-Config","Shipping","-NoMirror")
        env = {k: "" for k in ("RACE_SPEECH_ASSETS","RACE_PA_ASSETS","RACE_STRATEGY_SPEECH_ASSETS",
                               "RACE_STEWARD_SPEECH_ASSETS","RACE_SPEECH_MODEL_DIR")}
        with patch.dict(os.environ, env):
            first = self.ps(*args,cwd=repo)
            out = [x.split("=",1)[1] for x in first.stdout.splitlines() if x.startswith("PACKAGE_ARCHIVE=")]
            self.assertEqual(len(out), 1, first.stdout+first.stderr)
            archive = Path(out[0])
            self.assertTrue((archive/reuse.RECORD).is_file(), first.stdout+first.stderr)
            self.assertFalse(Path(str(archive)+".stage").exists())
            self.assertFalse((repo/"build/locks/content.lock").exists())
            # Invoke the actual wrapper within the same shell, not only as a
            # separate process. Generic UE/Cargo/TEMP values must be restored.
            other = repo / "build/other-project-temp"
            other.mkdir()
            cmd = (
                f"$env:TEMP='{other}'; $env:CARGO_TARGET_DIR='other-cargo'; $"
                "{env:UE-LocalDataCachePath}='other-ddc'; "
                f"& '{entry}' -EngineDir '{engine}' -Config Shipping -NoMirror; "
                "if ($LASTEXITCODE -ne 0) {exit $LASTEXITCODE}; "
                "if ($" "{env:UE-LocalDataCachePath} -ne 'other-ddc') {throw 'DDC leaked'}; "
                "if ($env:CARGO_TARGET_DIR -ne 'other-cargo') {throw 'Cargo leaked'}; "
                f"if ($env:TEMP -ne '{other}') {{throw 'TEMP leaked'}}; 'wrapper restored'"
            )
            second = self.ps("-Command",cmd,cwd=repo)
            self.assertIn("wrapper restored",second.stdout)
            self.assertIn("package reuse=verified",second.stdout)
            self.assertIn("PACKAGE_ARCHIVE="+str(archive), second.stdout)
            count = archive.parent/"fake-uat-count.txt"
            self.assertEqual(len(count.read_text().splitlines()),1)
            (bank/"voice-1.wav").write_bytes(b"changed")
            third = self.ps(*args,cwd=repo)
            self.assertNotIn("PACKAGE_ARCHIVE="+str(archive),third.stdout)
            self.assertEqual(len(count.read_text().splitlines()),2)
            fourth = self.ps(*args,"-Fresh",cwd=repo)
            self.assertNotIn("package reuse=verified",fourth.stdout)
            self.assertEqual(len(count.read_text().splitlines()),3)
            self.assertFalse((repo/"build/locks/content.lock").exists())

    def test_same_shell_environment_restoration(self):
        repo = self.root / "scoped"
        self.init_repo(repo)
        helper = HERE / "build_environment.ps1"
        original = self.root / "other-project"
        original.mkdir()
        script = (
            f". '{helper}'; "
            f"$env:TEMP='{original}'; $env:CARGO_TARGET_DIR='other-cargo'; "
            "$" + "{env:UE-LocalDataCachePath}='other-project-ddc'; "
            "[Environment]::SetEnvironmentVariable('UE-CloudDataCacheHost',$null,'Process'); "
            "$Before=Save-RacingBuildEnvironment; "
            f"$Paths=Get-RacingBuildPaths '{repo}' 'fixture'; "
            "try { Initialize-RacingBuildEnvironment $Paths; if ($" + "{env:UE-LocalDataCachePath} -ne $Paths.Ddc) {throw 'wrong DDC'} } "
            "finally { Restore-RacingBuildEnvironment $Before }; "
            "if ($" + "{env:UE-LocalDataCachePath} -ne 'other-project-ddc') {throw 'DDC leaked'}; "
            "if ($env:CARGO_TARGET_DIR -ne 'other-cargo') {throw 'Cargo target leaked'}; "
            f"if ($env:TEMP -ne '{original}') {{throw 'TEMP leaked'}}; "
            "if ($null -ne [Environment]::GetEnvironmentVariable('UE-CloudDataCacheHost','Process')) {throw 'missing env leaked'}; 'restored'"
        )
        out = self.ps("-Command", script)
        self.assertIn("restored", out.stdout)

    def test_standard_external_growth_checkpoint(self):
        repo = self.root / "monitor"
        self.init_repo(repo)
        external = self.root / "fake-local"
        ubt = external / "UnrealBuildTool"
        ubt.mkdir(parents=True)
        roaming = self.root / "fake-roaming"
        roaming.mkdir()
        trace = ubt / "Trace.uba"
        trace.write_bytes(b"abc")
        helper = HERE / "build_environment.ps1"
        script = (
            f". '{helper}'; $env:LOCALAPPDATA='{external}'; $env:APPDATA='{roaming}'; "
            f"$Paths=Get-RacingBuildPaths '{repo}' 'monitor'; "
            "New-Item -ItemType Directory -Force -Path $Paths.RunRoot | Out-Null; "
            "Write-RacingExternalFootprint $Paths 'before'; "
            f"[IO.File]::WriteAllText('{trace}','abcdefgh'); "
            "Assert-RacingExternalBudget $Paths 'small' -LimitBytes 8; "
            f"[IO.File]::WriteAllText('{trace}','0123456789ABCDEF'); "
            "try { Assert-RacingExternalBudget $Paths 'large' -LimitBytes 8; throw 'guard returned' } "
            "catch { if ($_.Exception.Message -eq 'guard returned') {throw}; 'growth stopped' }"
        )
        result = self.ps("-Command", script)
        self.assertIn("growth stopped", result.stdout)
        self.assertEqual(trace.read_text(), "0123456789ABCDEF")
        budget = json.loads((repo / "target/app1/build-runs/monitor/external-budget-large.json").read_text("utf-8"))
        self.assertEqual(budget["positiveObservedGrowthBytes"], 13)
        self.assertEqual(budget["limitBytes"], 8)

    def test_fixture_stage_ownership_and_path_guard(self):
        repo = self.root / "fake"
        self.init_repo(repo)
        helper = HERE / "build_environment.ps1"
        archive = repo / "target/app1" / ("package_Shipping_" + "a"*32)
        stage = Path(str(archive) + ".stage")
        stage.mkdir(parents=True)
        (stage / "owned.tmp").write_text("fixture")
        escape = self.root / "external"
        escape.mkdir()
        script = f". '{helper}'; " \
                 f"Remove-RacingOwnedStage '{repo}' '{archive}' $false; " \
                 f"if (!(Test-Path '{stage}')) {{throw 'not-owned stage deleted'}}; " \
                 f"Remove-RacingOwnedStage '{repo}' '{archive}' $true; " \
                 f"if (Test-Path '{stage}') {{throw 'owned stage retained'}}; " \
                 f"try {{ Assert-RacingOutputPath '{repo}' '{escape}'; throw 'guard returned' }} " \
                 "catch { if ($_.Exception.Message -eq 'guard returned') {throw}; 'path blocked' }"
        result = self.ps("-Command", script)
        self.assertIn("path blocked", result.stdout)
        self.assertTrue(escape.is_dir())


if __name__ == "__main__":
    unittest.main()
