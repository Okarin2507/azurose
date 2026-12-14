#!/usr/bin/env python3
"""Read the file list and metadata out of the Azurose Linux packages.

Used by packaging/linux/verify-packaging.sh, which needs to inspect .tar.gz, .deb, .rpm and
.pkg.tar.zst archives without root, dpkg-deb, rpm2cpio or libarchive. Only the Python standard
library and `zstd` (already required to build the Arch package) are used.

Commands:
  entries FILE             one "type<TAB>path[<TAB>link]" line per archive member
  file FILE MEMBER         write one member's bytes to stdout
  deb-control FILE         write the Debian control file to stdout
  pkginfo FILE             write the Arch .PKGINFO to stdout
  rpm-requires FILE        write one RPM Requires name per line
"""

import gzip
import io
import posixpath
import stat
import struct
import subprocess
import sys
import tarfile
from pathlib import Path

RPM_MAGIC = b"\x8e\xad\xe8\x01\x00\x00\x00\x00"
RPMTAG_REQUIRENAME = 1049


def norm(name: str) -> str:
    name = name.replace("\\", "/")
    if name.startswith("./"):
        name = name[2:]
    if not name.startswith("/"):
        name = "/" + name
    return posixpath.normpath(name)


def read_tar(raw: bytes, mode: str = "r:*") -> tarfile.TarFile:
    return tarfile.open(fileobj=io.BytesIO(raw), mode=mode)


def tar_entries(tar: tarfile.TarFile):
    for member in tar.getmembers():
        path = norm(member.name)
        if path == "/":
            continue
        if member.issym():
            yield ("link", path, member.linkname)
        elif member.isdir():
            yield ("dir", path, "")
        else:
            yield ("file", path, "")


def read_ar(path: Path):
    """Yield (member name, bytes) from a SysV/GNU ar archive (the .deb container)."""
    data = path.read_bytes()
    if not data.startswith(b"!<arch>\n"):
        raise SystemExit(f"{path}: not an ar archive")
    off = 8
    while off + 60 <= len(data):
        header = data[off : off + 60]
        off += 60
        name = header[:16].decode("utf-8", "replace").strip().rstrip("/")
        size = int(header[48:58].decode("ascii").strip() or "0")
        yield (name, data[off : off + size])
        off += size + (size % 2)


def decompress_member(name: str, raw: bytes) -> bytes:
    if name.endswith(".gz"):
        return gzip.decompress(raw)
    if name.endswith(".xz"):
        import lzma

        return lzma.decompress(raw)
    if name.endswith(".zst"):
        return subprocess.run(
            ["zstd", "-dc"], input=raw, capture_output=True, check=True
        ).stdout
    return raw


def deb_data(path: Path) -> bytes:
    for name, raw in read_ar(path):
        if name.startswith("data.tar"):
            return decompress_member(name, raw)
    raise SystemExit(f"{path}: no data.tar member")


def deb_control(path: Path) -> str:
    for name, raw in read_ar(path):
        if name.startswith("control.tar"):
            tar = read_tar(decompress_member(name, raw))
            for member in tar.getmembers():
                if posixpath.basename(member.name) == "control":
                    return tar.extractfile(member).read().decode("utf-8")
    raise SystemExit(f"{path}: no control file")


def arch_tar(path: Path) -> tarfile.TarFile:
    raw = subprocess.run(
        ["zstd", "-dc", str(path)], capture_output=True, check=True
    ).stdout
    return read_tar(raw, "r:")


def rpm_header(d: bytes, off: int):
    nindex, hsize = struct.unpack(">II", d[off + 8 : off + 16])
    index = d[off + 16 : off + 16 + 16 * nindex]
    store = d[off + 16 + 16 * nindex : off + 16 + 16 * nindex + hsize]
    entries = {}
    for i in range(nindex):
        tag, rtype, voff, count = struct.unpack(">IIII", index[i * 16 : (i + 1) * 16])
        entries[tag] = (rtype, voff, count)
    return entries, store, off + 16 + 16 * nindex + hsize


def rpm_main(path: Path):
    d = path.read_bytes()
    if d[96:104] != RPM_MAGIC:
        raise SystemExit(f"{path}: not an RPM v3 package")
    sig_entries, _, sig_end = rpm_header(d, 96)
    main_off = (sig_end + 7) & ~7
    entries, store, main_end = rpm_header(d, main_off)
    return d, entries, store, main_end


def rpm_payload(path: Path) -> bytes:
    d, _, _, main_end = rpm_main(path)
    # Signature headers are padded to 8 bytes; the main header ends at main_end.
    return d[main_end:]


def iter_cpio(raw: bytes):
    off = 0
    while off + 110 <= len(raw):
        hdr = raw[off : off + 110]
        if hdr[:6] not in (b"070701", b"070702"):
            raise SystemExit("bad cpio header in RPM payload")
        fields = [int(hdr[6 + i * 8 : 14 + i * 8], 16) for i in range(13)]
        mode, filesize, namesize = fields[1], fields[6], fields[11]
        off += 110
        name = raw[off : off + namesize - 1].decode("utf-8")
        off += namesize
        off = (off + 3) & ~3
        data = raw[off : off + filesize]
        off += filesize
        off = (off + 3) & ~3
        if name == "TRAILER!!!":
            return
        if stat.S_ISLNK(mode):
            yield ("link", norm(name), data.decode("utf-8"), data)
        elif stat.S_ISDIR(mode):
            yield ("dir", norm(name), "", data)
        else:
            yield ("file", norm(name), "", data)


def decompress_payload(raw: bytes) -> bytes:
    """RPM payloads are gzip (portable builder), zstd (modern rpmbuild) or xz/cpio."""
    if raw[:2] == b"\x1f\x8b":
        return gzip.decompress(raw)
    if raw[:4] == b"\x28\xb5\x2f\xfd":
        return subprocess.run(
            ["zstd", "-dc"], input=raw, capture_output=True, check=True
        ).stdout
    if raw[:6] == b"\xfd7zXZ\x00":
        import lzma

        return lzma.decompress(raw)
    if raw[:3] == b"BZh":
        import bz2

        return bz2.decompress(raw)
    return raw


def rpm_entries(path: Path):
    yield from iter_cpio(decompress_payload(rpm_payload(path)))


def rpm_requires(path: Path) -> list:
    _, entries, store, _ = rpm_main(path)
    if RPMTAG_REQUIRENAME not in entries:
        return []
    _, voff, count = entries[RPMTAG_REQUIRENAME]
    names = []
    pos = voff
    for _ in range(count):
        end = store.index(b"\x00", pos)
        names.append(store[pos:end].decode("utf-8"))
        pos = end + 1
    return names


def entries(path: Path):
    suffix = path.name
    if suffix.endswith(".tar.gz"):
        yield from tar_entries(read_tar(path.read_bytes()))
    elif suffix.endswith(".deb"):
        yield from tar_entries(read_tar(deb_data(path)))
    elif suffix.endswith(".rpm"):
        for kind, name, link, _ in rpm_entries(path):
            yield (kind, name, link)
    elif suffix.endswith(".pkg.tar.zst"):
        yield from tar_entries(arch_tar(path))
    else:
        raise SystemExit(f"{path}: unsupported package format")


def member(path: Path, wanted: str) -> bytes:
    wanted = norm(wanted)
    suffix = path.name
    if suffix.endswith(".tar.gz"):
        tar = read_tar(path.read_bytes())
    elif suffix.endswith(".deb"):
        tar = read_tar(deb_data(path))
    elif suffix.endswith(".pkg.tar.zst"):
        tar = arch_tar(path)
    elif suffix.endswith(".rpm"):
        for kind, name, _, data in rpm_entries(path):
            if name == wanted and kind != "dir":
                return data
        raise SystemExit(f"{path}: member {wanted} not found")
    else:
        raise SystemExit(f"{path}: unsupported package format")
    for item in tar.getmembers():
        if norm(item.name) == wanted:
            return tar.extractfile(item).read()
    raise SystemExit(f"{path}: member {wanted} not found")


def main():
    if len(sys.argv) < 3:
        raise SystemExit(__doc__)
    command = sys.argv[1]
    path = Path(sys.argv[2])
    if command == "entries":
        for kind, name, link in entries(path):
            if link:
                print(f"{kind}\t{name}\t{link}")
            else:
                print(f"{kind}\t{name}")
    elif command == "file":
        if len(sys.argv) < 4:
            raise SystemExit("usage: package-layout.py file FILE MEMBER")
        sys.stdout.buffer.write(member(path, sys.argv[3]))
    elif command == "deb-control":
        sys.stdout.write(deb_control(path))
    elif command == "pkginfo":
        sys.stdout.buffer.write(member(path, "/.PKGINFO"))
    elif command == "rpm-requires":
        for name in rpm_requires(path):
            print(name)
    else:
        raise SystemExit(f"unknown command: {command}")


if __name__ == "__main__":
    main()
