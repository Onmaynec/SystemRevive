"""Публикация только из доверенного main после двух успешных проверок."""
import json
import os
import pathlib
import re
import subprocess
import tempfile
import tomllib

repo = os.environ["GH_REPO"]
root = pathlib.Path.cwd()
version_re = re.compile(r"[0-9]+\.[0-9]+\.[0-9]+(?:-(?:alpha|beta|rc)\.[0-9]+)?")

def run(*args, check=True):
    return subprocess.run(args, text=True, capture_output=True, check=check)

def out(*args):
    return run(*args).stdout.strip()

def api(path):
    return json.loads(out("gh", "api", f"repos/{repo}/{path}"))

def main_sha():
    return out("git", "ls-remote", "origin", "refs/heads/main").split()[0]

def tag_sha(tag):
    rows = out("git", "ls-remote", "origin", f"refs/tags/{tag}", f"refs/tags/{tag}^{{}}").splitlines()
    if not rows:
        return None
    return next((r.split()[0] for r in rows if r.endswith("^{}")), rows[0].split()[0])

def release_exists(tag):
    result = run("gh", "api", f"repos/{repo}/releases/tags/{tag}", check=False)
    if result.returncode == 0:
        return True
    if "HTTP 404" in result.stderr:
        return False
    raise RuntimeError(f"Не удалось проверить релиз {tag}: {result.stderr}")

def publish(tag, sha, title, notes, prerelease, assets=()):
    if not re.fullmatch(r"[0-9a-f]{40}", sha) or not version_re.fullmatch(tag[1:]):
        raise RuntimeError("Некорректный SHA или версия")
    current = tag_sha(tag)
    if current and current != sha:
        raise RuntimeError(f"Конфликт тега {tag}; история не изменена")
    if release_exists(tag):
        if not current:
            raise RuntimeError(f"У существующего релиза {tag} не найден тег")
        print(f"{tag}: уже опубликован; без изменений")
        return
    args = ["gh", "release", "create", tag, "--repo", repo, "--title", f"SystemRevive {tag} — {title}", "--notes-file", str(notes)]
    args += ["--verify-tag"] if current else ["--target", sha]
    args += ["--prerelease", "--latest=false"] if prerelease else ["--latest"]
    subprocess.run(args + [str(p) for p in assets], check=True)
    if tag_sha(tag) != sha:
        raise RuntimeError(f"Не удалось подтвердить точный тег {tag}")
    print(f"{tag}: опубликован")

def verified_runs(sha):
    runs = api(f"actions/runs?head_sha={sha}&event=push&branch=main&per_page=100")["workflow_runs"]
    result = {}
    for name in ("Rust CI", "Dependency audit"):
        candidates = [r for r in runs if r["name"] == name and r["head_sha"] == sha and r["head_branch"] == "main" and r["event"] == "push"]
        if not candidates:
            return None
        latest = max(candidates, key=lambda r: (r["id"], r.get("run_attempt", 1)))
        if latest["status"] != "completed" or latest["conclusion"] != "success":
            return None
        result[name] = latest["id"]
    return result

def verify_history(entry):
    sha, version = entry["sha"], entry["version"]
    if not version_re.fullmatch(version) or entry["tag"] != "v" + version:
        raise RuntimeError("Неверная запись истории")
    if not re.fullmatch(r"[0-9a-f]{40}", sha):
        raise RuntimeError("Неверный исторический SHA")
    run("git", "merge-base", "--is-ancestor", sha, "HEAD")
    manifest = tomllib.loads(out("git", "show", f"{sha}:crates/systemrevive/Cargo.toml"))
    if manifest["package"]["version"] != version:
        raise RuntimeError("Версия не соответствует историческому коммиту")
    ci = api(f"actions/runs/{entry['ci_run']}")
    if ci["head_sha"] != sha or ci["status"] != "completed" or ci["conclusion"] != entry["ci"]:
        raise RuntimeError("Исторический результат CI не совпадает")
    if entry["ci"] != "success" and version != "0.1.0-alpha.3":
        raise RuntimeError("Неожиданная ошибка CI")

def main():
    sha = out("git", "rev-parse", "HEAD")
    if sha != main_sha():
        print("Устаревший SHA, публикация пропущена.")
        return
    runs = verified_runs(sha)
    if not runs:
        print("Ожидаются успешные CI и RustSec этого SHA; второй завершившийся workflow запустит проверку.")
        return
    history = json.loads((root / ".github/release-history.json").read_text())
    for entry in history:
        # Existing published history is immutable. Verify its exact tag, not a mutable rerun status.
        if release_exists(entry["tag"]):
            if tag_sha(entry["tag"]) != entry["sha"]:
                raise RuntimeError("Конфликт исторического тега")
            print(f"{entry['tag']}: история уже опубликована")
            continue
        verify_history(entry)
        if sha != main_sha():
            raise RuntimeError("main изменился, повторите публикацию на новом SHA")
        publish(entry["tag"], entry["sha"], entry["title"], root / entry["notes"], True)
    version = tomllib.loads((root / "crates/systemrevive/Cargo.toml").read_text())["package"]["version"]
    if not version_re.fullmatch(version):
        raise RuntimeError("Неподдерживаемая версия")
    tag = "v" + version
    if any(entry["tag"] == tag for entry in history):
        print("Текущая версия относится к истории; не переносим её тег на новый коммит.")
        return
    # Для уже выпущенного номера не передвигаем тег при изменении документации.
    current = tag_sha(tag)
    if current and release_exists(tag):
        print("Версия уже опубликована; для нового выпуска увеличьте версию.")
        return
    prerelease = "-" in version
    if not prerelease:
        # Стабильный выпуск требует явного отдельного решения владельца.
        approval = root / "docs/stable-release-approval.json"
        if not approval.is_file() or json.loads(approval.read_text()).get("version") != version or not (root / "LICENSE").is_file():
            raise RuntimeError("Стабильный выпуск заблокирован: нет утверждённой версии и LICENSE")
    notes = root / "docs/releases" / f"{tag}.md"
    if not notes.is_file():
        raise RuntimeError("Отсутствует русскоязычное описание выпуска")
    first = notes.read_text().splitlines()[0]
    prefix = f"# SystemRevive {tag} — "
    if not first.startswith(prefix) or not first[len(prefix):].strip():
        raise RuntimeError("Неверный заголовок release notes")
    with tempfile.TemporaryDirectory() as tmp:
        dest = pathlib.Path(tmp)
        subprocess.run(["gh", "run", "download", str(runs["Rust CI"]), "--repo", repo, "--name", "release-package", "--dir", tmp], check=True)
        import sys
        subprocess.run([sys.executable, str(root / ".github/scripts/verify-release-package.py"), tmp, version], check=True)
        names = {f"systemrevive-{version}-linux-x86_64.tar.gz", f"systemrevive-{version}-android-arm64.tar.gz", f"systemrevive-{version}-source.tar.gz", "SHA256SUMS"}
        if {p.name for p in dest.iterdir()} != names or any(not p.is_file() or p.is_symlink() for p in dest.iterdir()):
            raise RuntimeError("Неверный комплект артефактов")
        sums = (dest / "SHA256SUMS").read_text().splitlines()
        expected = names - {"SHA256SUMS"}
        checked = set()
        import hashlib
        for line in sums:
            match = re.fullmatch(r"([0-9a-f]{64})  ([A-Za-z0-9_.-]+)", line)
            if not match or match[2] not in expected or match[2] in checked:
                raise RuntimeError("Неверный SHA256SUMS")
            with (dest / match[2]).open("rb") as f:
                if hashlib.file_digest(f, "sha256").hexdigest() != match[1]:
                    raise RuntimeError("Контрольная сумма не совпала")
            checked.add(match[2])
        if checked != expected or sha != main_sha():
            raise RuntimeError("Неполный комплект или main изменился")
        publish(tag, sha, first[len(prefix):], notes, prerelease, [dest / name for name in sorted(names)])

if __name__ == "__main__":
    main()
