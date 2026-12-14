#!/usr/bin/env python3
"""Minimal, standards-compliant RPM v3.0 binary package builder (SVR4 CPIO + gzip).

Used as a portable fallback by packaging/linux/package-rpm.sh when `rpmbuild` is not
installed on the host (for example when cross-packaging Fedora/openSUSE RPMs on Arch).
"""

import argparse
import gzip
import hashlib
import io
import os
import stat
import struct
import time
from pathlib import Path

# RPM header data types
RPM_CHAR = 1
RPM_INT16 = 3
RPM_INT32 = 4
RPM_STRING = 6
RPM_BIN = 7
RPM_STRING_ARRAY = 8
RPM_I18NSTRING = 9

# Signature header tags
RPMSIGTAG_SIZE = 1000
RPMSIGTAG_MD5 = 1004
RPMSIGTAG_SHA1 = 269
RPMSIGTAG_PAYLOADSIZE = 1007
RPMSIGTAG_SHA256 = 273

# Main header tags
RPMTAG_HEADERIMMUTABLE = 63
RPMTAG_NAME = 1000
RPMTAG_VERSION = 1001
RPMTAG_RELEASE = 1002
RPMTAG_SUMMARY = 1004
RPMTAG_DESCRIPTION = 1005
RPMTAG_BUILDTIME = 1006
RPMTAG_BUILDHOST = 1007
RPMTAG_SIZE = 1009
RPMTAG_LICENSE = 1014
RPMTAG_GROUP = 1016
RPMTAG_URL = 1020
RPMTAG_OS = 1021
RPMTAG_ARCH = 1022
RPMTAG_FILESIZES = 1028
RPMTAG_FILEMODES = 1030
RPMTAG_FILERDEVS = 1033
RPMTAG_FILEMTIMES = 1034
RPMTAG_FILEDIGESTS = 1035
RPMTAG_FILELINKTOS = 1036
RPMTAG_FILEFLAGS = 1037
RPMTAG_FILEUSERNAME = 1039
RPMTAG_FILEGROUPNAME = 1040
RPMTAG_SOURCERPM = 1044
RPMTAG_FILEVERIFYFLAGS = 1045
RPMTAG_PROVIDENAME = 1047
RPMTAG_REQUIREFLAGS = 1048
RPMTAG_REQUIRENAME = 1049
RPMTAG_REQUIREVERSION = 1050
RPMTAG_RPMVERSION = 1064
RPMTAG_FILEDEVICES = 1095
RPMTAG_FILEINODES = 1096
RPMTAG_FILELANGS = 1097
RPMTAG_PROVIDEFLAGS = 1112
RPMTAG_PROVIDEVERSION = 1113
RPMTAG_DIRINDEXES = 1116
RPMTAG_BASENAMES = 1117
RPMTAG_DIRNAMES = 1118
RPMTAG_PAYLOADFORMAT = 1124
RPMTAG_PAYLOADCOMPRESSOR = 1125
RPMTAG_PAYLOADFLAGS = 1126
RPMTAG_FILEDIGESTALGO = 5011

ALIGN_FOR = {
    RPM_CHAR: 1,
    RPM_INT16: 2,
    RPM_INT32: 4,
    RPM_STRING: 1,
    RPM_BIN: 1,
    RPM_STRING_ARRAY: 1,
    RPM_I18NSTRING: 1,
}


def build_header(entries, region_tag=None):
    """Encode an RPM header (magic + counts + index + store)."""
    entries = sorted(entries, key=lambda e: e[0])
    index = bytearray()
    store = bytearray()

    for tag, rtype, val in entries:
        align = ALIGN_FOR[rtype]
        pad = (-len(store)) % align
        if pad:
            store.extend(b"\x00" * pad)
        offset = len(store)

        if rtype == RPM_INT16:
            vals = val if isinstance(val, (list, tuple)) else [val]
            for v in vals:
                store.extend(struct.pack(">H", v))
            count = len(vals)
        elif rtype == RPM_INT32:
            vals = val if isinstance(val, (list, tuple)) else [val]
            for v in vals:
                store.extend(struct.pack(">I", v))
            count = len(vals)
        elif rtype in (RPM_STRING, RPM_I18NSTRING):
            store.extend(val.encode("utf-8") + b"\x00")
            count = 1
        elif rtype == RPM_STRING_ARRAY:
            for s in val:
                store.extend(s.encode("utf-8") + b"\x00")
            count = len(val)
        elif rtype == RPM_BIN:
            store.extend(val)
            count = len(val)
        else:
            raise ValueError(f"unsupported rpm type {rtype}")

        index.extend(struct.pack(">IIII", tag, rtype, offset, count))

    if region_tag is not None:
        reg_offset = len(store)
        num_entries = len(entries) + 1
        store.extend(
            struct.pack(">IIII", region_tag, RPM_BIN, (-num_entries * 16) & 0xFFFFFFFF, 16)
        )
        reg_entry = struct.pack(">IIII", region_tag, RPM_BIN, reg_offset, 16)
        index = reg_entry + index
        nindex = num_entries
    else:
        nindex = len(entries)

    magic = b"\x8e\xad\xe8\x01\x00\x00\x00\x00"
    return magic + struct.pack(">II", nindex, len(store)) + bytes(index) + bytes(store)


def build_cpio(root: Path, mtime: int):
    """Build an SVR4 newc CPIO archive and return (cpio_bytes, file_records)."""
    buf = io.BytesIO()
    records = []
    ino = 1

    for path in sorted(root.rglob("*")):
        rel = "/" + path.relative_to(root).as_posix()
        linkto = ""
        if path.is_symlink():
            linkto = os.readlink(path)
            st = path.lstat()
            mode = stat.S_IFLNK | 0o777
            data = linkto.encode("utf-8")
            sha256_hex = ""
            cpio_name = "." + rel
        elif path.is_dir():
            # Emit only package-owned directories (matching azurose.spec) so `rpm -e`
            # removes /usr/lib/azurose without conflicting with Fedora's `filesystem`
            # package on shared system directories like /usr/bin or /usr/lib.
            if not (
                rel == "/usr/lib/azurose"
                or rel.startswith("/usr/lib/azurose/")
                or rel == "/usr/share/licenses/azurose"
                or rel.startswith("/usr/share/licenses/azurose/")
            ):
                continue
            st = path.lstat()
            mode = stat.S_IFDIR | stat.S_IMODE(st.st_mode)
            data = b""
            sha256_hex = ""
            cpio_name = "." + rel
        elif path.is_file():
            st = path.stat()
            mode = stat.S_IFREG | stat.S_IMODE(st.st_mode)
            data = path.read_bytes()
            sha256_hex = hashlib.sha256(data).hexdigest()
            cpio_name = "." + rel
        else:
            continue

        name_bytes = cpio_name.encode("utf-8") + b"\x00"
        hdr = (
            "070701"
            f"{ino:08x}{mode:08x}{0:08x}{0:08x}"
            f"{1:08x}{mtime:08x}{len(data):08x}"
            f"{0:08x}{0:08x}{0:08x}{0:08x}"
            f"{len(name_bytes):08x}{0:08x}"
        ).encode("ascii")
        buf.write(hdr)
        buf.write(name_bytes)
        buf.write(b"\x00" * ((-buf.tell()) % 4))
        buf.write(data)
        buf.write(b"\x00" * ((-buf.tell()) % 4))

        records.append(
            {
                "ino": ino,
                "rel": rel,
                "dirname": os.path.dirname(rel).rstrip("/") + "/",
                "basename": os.path.basename(rel),
                "size": len(data),
                "mode": mode,
                "mtime": mtime,
                "sha256": sha256_hex,
                "linkto": linkto,
            }
        )
        ino += 1

    trailer_name = b"TRAILER!!!\x00"
    hdr = (
        "070701"
        f"{0:08x}{0:08x}{0:08x}{0:08x}"
        f"{1:08x}{0:08x}{0:08x}"
        f"{0:08x}{0:08x}{0:08x}{0:08x}"
        f"{len(trailer_name):08x}{0:08x}"
    ).encode("ascii")
    buf.write(hdr)
    buf.write(trailer_name)
    buf.write(b"\x00" * ((-buf.tell()) % 4))
    return buf.getvalue(), records


def build_lead(name_ver_rel: str, arch: str) -> bytes:
    arch_num = 1 if arch in ("x86_64", "amd64") else 19 if arch == "aarch64" else 1
    name_bytes = name_ver_rel.encode("utf-8")[:65].ljust(66, b"\x00")
    return struct.pack(
        ">4sBBHH66sHH16s",
        b"\xed\xab\xee\xdb",
        3,
        0,
        0,  # binary rpm
        arch_num,
        name_bytes,
        1,  # Linux
        5,  # header-style signature
        b"\x00" * 16,
    )


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", required=True, type=Path)
    ap.add_argument("--name", default="azurose")
    ap.add_argument("--version", required=True)
    ap.add_argument("--release", default="1")
    ap.add_argument("--arch", required=True)
    ap.add_argument("--output", required=True, type=Path)
    args = ap.parse_args()

    now = int(os.environ.get("SOURCE_DATE_EPOCH", int(time.time())))
    cpio_raw, records = build_cpio(args.root, now)
    payload_gz = gzip.compress(cpio_raw, compresslevel=6, mtime=now)

    dirnames = sorted({r["dirname"] for r in records})
    dir_idx_map = {d: i for i, d in enumerate(dirnames)}
    total_size = sum(r["size"] for r in records)

    # RPM dependencies (portable across Fedora & openSUSE)
    # RPMSENSE_RPMLIB | LESS | EQUAL = 0x0100000A; plain Require = 0
    req_names = [
        "rpmlib(FileDigests)",
        "rpmlib(PayloadFilesHavePrefix)",
        "rpmlib(CompressedFileNames)",
        "gtk3",
        "(mpv-libs or libmpv2)",
        "(alsa-lib or libasound2)",
        "libpipewire-0.3.so.0()(64bit)",
    ]
    req_flags = [0x0100000A, 0x0100000A, 0x0100000A, 0, 0, 0, 0]
    req_vers = ["4.6.0-1", "4.0-1", "3.0.4-1", "", "", "", ""]

    prov_names = [args.name, f"{args.name}({args.arch})"]
    prov_flags = [0x08, 0x08]  # EQUAL
    prov_vers = [f"{args.version}-{args.release}", f"{args.version}-{args.release}"]

    nfiles = len(records)
    main_entries = [
        (RPMTAG_NAME, RPM_STRING, args.name),
        (RPMTAG_VERSION, RPM_STRING, args.version),
        (RPMTAG_RELEASE, RPM_STRING, args.release),
        (RPMTAG_SUMMARY, RPM_I18NSTRING, "Native, bit-perfect music player for Linux"),
        (
            RPMTAG_DESCRIPTION,
            RPM_I18NSTRING,
            "Azurose is a native Linux music player featuring gapless and Direct ALSA "
            "bit-perfect playback on libmpv and PipeWire, a 32-band parametric equalizer, "
            "synced lyrics, local listening statistics and recaps, optional YouTube Music "
            "streaming, and a Material 3 Expressive GPU-accelerated interface.",
        ),
        (RPMTAG_BUILDTIME, RPM_INT32, now),
        (RPMTAG_BUILDHOST, RPM_STRING, "localhost"),
        (RPMTAG_SIZE, RPM_INT32, total_size),
        (RPMTAG_LICENSE, RPM_STRING, "EUPL-1.2"),
        (RPMTAG_GROUP, RPM_I18NSTRING, "Applications/Multimedia"),
        (RPMTAG_URL, RPM_STRING, "https://github.com/Okarin2507/azurose"),
        (RPMTAG_OS, RPM_STRING, "linux"),
        (RPMTAG_ARCH, RPM_STRING, args.arch),
        (RPMTAG_SOURCERPM, RPM_STRING, f"{args.name}-{args.version}-{args.release}.src.rpm"),
        (RPMTAG_RPMVERSION, RPM_STRING, "4.19.0"),
        (RPMTAG_FILESIZES, RPM_INT32, [r["size"] for r in records]),
        (RPMTAG_FILEMODES, RPM_INT16, [r["mode"] for r in records]),
        (RPMTAG_FILERDEVS, RPM_INT16, [0] * nfiles),
        (RPMTAG_FILEMTIMES, RPM_INT32, [r["mtime"] for r in records]),
        (RPMTAG_FILEDIGESTS, RPM_STRING_ARRAY, [r["sha256"] for r in records]),
        (RPMTAG_FILELINKTOS, RPM_STRING_ARRAY, [r["linkto"] for r in records]),
        (RPMTAG_FILEFLAGS, RPM_INT32, [0] * nfiles),
        (RPMTAG_FILEUSERNAME, RPM_STRING_ARRAY, ["root"] * nfiles),
        (RPMTAG_FILEGROUPNAME, RPM_STRING_ARRAY, ["root"] * nfiles),
        (RPMTAG_FILEVERIFYFLAGS, RPM_INT32, [0xFFFFFFFF] * nfiles),
        (RPMTAG_FILEDEVICES, RPM_INT32, [1] * nfiles),
        (RPMTAG_FILEINODES, RPM_INT32, [r["ino"] for r in records]),
        (RPMTAG_FILELANGS, RPM_STRING_ARRAY, [""] * nfiles),
        (RPMTAG_PROVIDENAME, RPM_STRING_ARRAY, prov_names),
        (RPMTAG_PROVIDEFLAGS, RPM_INT32, prov_flags),
        (RPMTAG_PROVIDEVERSION, RPM_STRING_ARRAY, prov_vers),
        (RPMTAG_REQUIREFLAGS, RPM_INT32, req_flags),
        (RPMTAG_REQUIRENAME, RPM_STRING_ARRAY, req_names),
        (RPMTAG_REQUIREVERSION, RPM_STRING_ARRAY, req_vers),
        (RPMTAG_DIRINDEXES, RPM_INT32, [dir_idx_map[r["dirname"]] for r in records]),
        (RPMTAG_BASENAMES, RPM_STRING_ARRAY, [r["basename"] for r in records]),
        (RPMTAG_DIRNAMES, RPM_STRING_ARRAY, dirnames),
        (RPMTAG_PAYLOADFORMAT, RPM_STRING, "cpio"),
        (RPMTAG_PAYLOADCOMPRESSOR, RPM_STRING, "gzip"),
        (RPMTAG_PAYLOADFLAGS, RPM_STRING, "6"),
        (RPMTAG_FILEDIGESTALGO, RPM_INT32, 8),  # PGPHASHALGO_SHA256
    ]

    header_bytes = build_header(main_entries, region_tag=RPMTAG_HEADERIMMUTABLE)
    header_and_payload = header_bytes + payload_gz

    sig_entries = [
        (RPMSIGTAG_SHA1, RPM_STRING, hashlib.sha1(header_bytes).hexdigest()),
        (RPMSIGTAG_SHA256, RPM_STRING, hashlib.sha256(header_bytes).hexdigest()),
        (RPMSIGTAG_SIZE, RPM_INT32, len(header_and_payload)),
        (RPMSIGTAG_MD5, RPM_BIN, hashlib.md5(header_and_payload).digest()),
        (RPMSIGTAG_PAYLOADSIZE, RPM_INT32, len(cpio_raw)),
    ]
    sig_bytes = build_header(sig_entries, region_tag=62)
    sig_pad = b"\x00" * ((-len(sig_bytes)) % 8)

    lead = build_lead(f"{args.name}-{args.version}-{args.release}", args.arch)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_bytes(lead + sig_bytes + sig_pad + header_and_payload)


if __name__ == "__main__":
    main()
