"""Проверка комплекта релиза без распаковки недоверенных путей."""
import hashlib
import pathlib
import re
import sys
import tarfile
import tomllib

def verify(directory, version):
    root = pathlib.Path(directory)
    source = f"systemrevive-{version}-source.tar.gz"
    binary = f"systemrevive-{version}-linux-x86_64.tar.gz"
    android = f"systemrevive-{version}-android-arm64.tar.gz"
    expected = {source, binary, android, "SHA256SUMS"}
    if {p.name for p in root.iterdir()} != expected or any(not p.is_file() or p.is_symlink() for p in root.iterdir()):
        raise ValueError("Неверный комплект файлов")
    checked = set()
    for line in (root / "SHA256SUMS").read_text().splitlines():
        m = re.fullmatch(r"([0-9a-f]{64})  ([A-Za-z0-9_.-]+)", line)
        if not m or m[2] not in {source,binary,android} or m[2] in checked:
            raise ValueError("Неверная запись SHA256SUMS")
        with (root / m[2]).open("rb") as stream:
            if hashlib.file_digest(stream, "sha256").hexdigest() != m[1]:
                raise ValueError("Контрольная сумма не совпала")
        checked.add(m[2])
    if checked != {source,binary,android}:
        raise ValueError("Неполный SHA256SUMS")
    for name in (source,binary,android):
        with tarfile.open(root / name, "r:gz") as archive:
            members = {}
            total = 0
            for item in archive:
                path = pathlib.PurePosixPath(item.name)
                key = str(path)
                if path.is_absolute() or ".." in path.parts or "\\" in item.name or key in members or not (item.isdir() or item.isfile()):
                    raise ValueError("Небезопасный путь, тип или дубликат в архиве")
                total += item.size
                if len(members) >= 10000 or total > 128*1024*1024:
                    raise ValueError("Превышен лимит архива")
                members[key] = item
            if name in (binary,android):
                required = {".","systemrevive","README.md","CHANGELOG.md"}
                if name == android:
                    required.update({"android-distribution.md","acceptance-local.sh"})
                if set(members) != required:
                    raise ValueError("Неверный состав бинарного пакета")
                item = members["systemrevive"]
                if not item.isfile() or not item.mode & 0o111:
                    raise ValueError("Нет исполняемого бинарника")
                with archive.extractfile(item) as f:
                    header = f.read(20)
                machine = 183 if name == android else 62
                if len(header)!=20 or header[:6]!=b"\x7fELF\x02\x01" or int.from_bytes(header[18:20],"little")!=machine:
                    raise ValueError("Неверная архитектура ELF64")
            else:
                prefix = f"SystemRevive-{version}"
                if any(key != prefix and not key.startswith(prefix+"/") for key in members):
                    raise ValueError("Неверный корень исходного архива")
                required = ["Cargo.lock","README.md","CHANGELOG.md","crates/systemrevive/Cargo.toml",f"docs/releases/v{version}.md"]
                if any(prefix+"/"+p not in members or not members[prefix+"/"+p].isfile() for p in required):
                    raise ValueError("Неполный исходный архив")
                with archive.extractfile(members[prefix+"/crates/systemrevive/Cargo.toml"]) as f:
                    manifest=tomllib.load(f)
                if manifest["package"]["version"] != version:
                    raise ValueError("Версия исходников не совпала")
    print("Проверка комплекта релиза: PASS")

if __name__ == "__main__":
    verify(sys.argv[1], sys.argv[2])
