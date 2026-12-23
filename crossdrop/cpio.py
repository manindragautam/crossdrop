"""Pure-Python cpio archive reader and writer (odc and newc formats) with optional gzip."""

from __future__ import annotations

import gzip
import io
import os
import stat
from dataclasses import dataclass
from pathlib import Path
from typing import BinaryIO, Iterable, List

CPIO_TRAILER = "TRAILER!!!"
MAGIC_ODC = b"070707"
MAGIC_NEWC = b"070701"
MAGIC_CRC = b"070702"
GZIP_MAGIC = b"\x1f\x8b"


@dataclass
class CpioEntry:
    name: str
    mode: int
    data: bytes


def _safe_target_path(output_dir: Path, entry_name: str) -> Path:
    """Resolve an archive member path inside output_dir, rejecting path traversal."""
    normalized = entry_name.replace("\\", "/").lstrip("/")
    if not normalized or normalized == ".":
        return output_dir
    parts = [p for p in normalized.split("/") if p and p != "."]
    if any(p == ".." for p in parts):
        raise ValueError(f"Unsafe archive entry path: {entry_name!r}")
    target = (output_dir.joinpath(*parts)).resolve()
    root = output_dir.resolve()
    if root != target and root not in target.parents:
        raise ValueError(f"Archive entry escapes output directory: {entry_name!r}")
    return target


def _align4(n: int) -> int:
    return (4 - (n % 4)) % 4


def _read_exact(stream: BinaryIO, n: int) -> bytes:
    chunks: List[bytes] = []
    remaining = n
    while remaining > 0:
        chunk = stream.read(remaining)
        if not chunk:
            raise EOFError(f"Unexpected EOF while reading {n} bytes (missing {remaining})")
        chunks.append(chunk)
        remaining -= len(chunk)
    return b"".join(chunks)


def _iter_cpio_raw(stream: BinaryIO) -> Iterable[CpioEntry]:
    while True:
        magic = stream.read(6)
        if not magic:
            break
        if len(magic) < 6:
            raise ValueError("Truncated cpio header")

        if magic == MAGIC_ODC:
            # POSIX.1 odc: 76-byte ASCII octal header
            rest = _read_exact(stream, 70).decode("ascii")
            # dev(6) ino(6) mode(6) uid(6) gid(6) nlink(6) rdev(6) mtime(11) namesize(6) filesize(11)
            mode = int(rest[12:18], 8)
            namesize = int(rest[53:59], 8)
            filesize = int(rest[59:70], 8)
            name = _read_exact(stream, namesize).rstrip(b"\x00").decode("utf-8", errors="replace")
            data = _read_exact(stream, filesize)
        elif magic in (MAGIC_NEWC, MAGIC_CRC):
            # SVR4 newc/crc: 110-byte ASCII hex header
            rest = _read_exact(stream, 104).decode("ascii")
            # ino(8) mode(8) uid(8) gid(8) nlink(8) mtime(8) filesize(8)
            # devmajor(8) devminor(8) rdevmajor(8) rdevminor(8) namesize(8) check(8)
            mode = int(rest[8:16], 16)
            filesize = int(rest[48:56], 16)
            namesize = int(rest[88:96], 16)
            name = _read_exact(stream, namesize).rstrip(b"\x00").decode("utf-8", errors="replace")
            name_pad = _align4(110 + namesize)
            if name_pad:
                _read_exact(stream, name_pad)
            data = _read_exact(stream, filesize)
            data_pad = _align4(filesize)
            if data_pad:
                _read_exact(stream, data_pad)
        else:
            raise ValueError(f"Unsupported cpio magic: {magic!r}")

        if name == CPIO_TRAILER:
            break
        yield CpioEntry(name=name, mode=mode, data=data)


def read_cpio_entries(raw_bytes: bytes) -> List[CpioEntry]:
    """Read entries from a cpio byte stream (auto-detects gzip compression)."""
    if raw_bytes.startswith(GZIP_MAGIC):
        raw_bytes = gzip.decompress(raw_bytes)
    return list(_iter_cpio_raw(io.BytesIO(raw_bytes)))


def extract_cpio_bytes(raw_bytes: bytes, output_dir: Path) -> List[Path]:
    """Extract a (possibly gzipped) cpio archive into output_dir safely."""
    output_dir.mkdir(parents=True, exist_ok=True)
    extracted: List[Path] = []
    for entry in read_cpio_entries(raw_bytes):
        target = _safe_target_path(output_dir, entry.name)
        if target == output_dir.resolve():
            continue
        if stat.S_ISDIR(entry.mode):
            target.mkdir(parents=True, exist_ok=True)
        else:
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(entry.data)
            extracted.append(target)
    return extracted


def build_cpio_bytes(file_paths: Iterable[Path], compress: bool = True) -> bytes:
    """Build a newc-format cpio archive (optionally gzip-compressed) from file paths."""
    buf = io.BytesIO()
    ino = 1
    for path in file_paths:
        path = Path(path)
        name_bytes = path.name.encode("utf-8") + b"\x00"
        data = path.read_bytes()
        st = path.stat()
        mode = stat.S_IFREG | 0o644
        mtime = int(st.st_mtime)
        _write_newc_entry(buf, ino, mode, mtime, name_bytes, data)
        ino += 1

    # Trailer entry
    _write_newc_entry(buf, 0, 0, 0, CPIO_TRAILER.encode("ascii") + b"\x00", b"")

    payload = buf.getvalue()
    if compress:
        return gzip.compress(payload)
    return payload


def _write_newc_entry(
    buf: BinaryIO, ino: int, mode: int, mtime: int, name_bytes: bytes, data: bytes
) -> None:
    header = (
        f"070701"
        f"{ino:08x}{mode:08x}{0:08x}{0:08x}{1:08x}{mtime:08x}{len(data):08x}"
        f"{0:08x}{0:08x}{0:08x}{0:08x}{len(name_bytes):08x}{0:08x}"
    ).encode("ascii")
    buf.write(header)
    buf.write(name_bytes)
    pad = _align4(110 + len(name_bytes))
    if pad:
        buf.write(b"\x00" * pad)
    buf.write(data)
    dpad = _align4(len(data))
    if dpad:
        buf.write(b"\x00" * dpad)


def normalize_output_name(output_dir: Path, filename: str) -> Path:
    """Return a non-colliding path inside output_dir for an incoming file."""
    base = Path(os.path.basename(filename))
    candidate = output_dir / base
    if not candidate.exists():
        return candidate
    stem, suffix = base.stem, base.suffix
    idx = 1
    while True:
        candidate = output_dir / f"{stem} ({idx}){suffix}"
        if not candidate.exists():
            return candidate
        idx += 1
