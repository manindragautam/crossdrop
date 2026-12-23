"""AirDrop binary plist protocol builders and parsers for /Discover, /Ask, /Upload."""

from __future__ import annotations

import json
import mimetypes
import plistlib
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Dict, Iterable, List, Optional


def encode_plist(payload: Dict[str, Any]) -> bytes:
    """Encode a dict as an Apple binary property list."""
    return plistlib.dumps(payload, fmt=plistlib.FMT_BINARY)


def decode_plist(data: bytes) -> Dict[str, Any]:
    """Decode an Apple binary (or XML) property list into a dict."""
    if not data:
        return {}
    loaded = plistlib.loads(data)
    return loaded if isinstance(loaded, dict) else {"value": loaded}


def build_discover_response(
    computer_name: str,
    model_name: str,
    record_data: Optional[bytes] = None,
) -> bytes:
    """Build the binary plist response for POST /Discover."""
    # Omit codec entries so senders default to portable formats (JPEG over HEIF, etc.)
    media_capabilities = {"Version": 1}
    response: Dict[str, Any] = {
        "ReceiverMediaCapabilities": json.dumps(media_capabilities).encode("utf-8"),
        "ReceiverComputerName": computer_name,
        "ReceiverModelName": model_name,
    }
    if record_data:
        response["ReceiverRecordData"] = record_data
    return encode_plist(response)


def build_discover_request(record_data: Optional[bytes] = None) -> bytes:
    payload: Dict[str, Any] = {}
    if record_data:
        payload["SenderRecordData"] = record_data
    return encode_plist(payload)


def build_ask_response(computer_name: str, model_name: str) -> bytes:
    """Build the binary plist response for POST /Ask."""
    return encode_plist(
        {
            "ReceiverComputerName": computer_name,
            "ReceiverModelName": model_name,
        }
    )


def guess_uti_type(path: Path) -> str:
    """Map a file extension to an Apple Uniform Type Identifier (UTI)."""
    mime, _ = mimetypes.guess_type(str(path))
    if not mime:
        return "public.data"
    if mime in ("image/jpeg", "image/jpg"):
        return "public.jpeg"
    if mime == "image/png":
        return "public.png"
    if mime == "image/gif":
        return "com.compuserve.gif"
    if mime.startswith("image/"):
        return "public.image"
    if mime.startswith("audio/"):
        return "public.audio"
    if mime.startswith("video/"):
        return "public.video"
    if mime == "application/pdf":
        return "com.adobe.pdf"
    if mime == "application/zip":
        return "public.zip-archive"
    if mime.startswith("text/"):
        return "public.plain-text"
    return "public.data"


def build_ask_request(
    sender_computer_name: str,
    sender_model_name: str,
    sender_id: str,
    files: Iterable[Path],
) -> bytes:
    """Build the binary plist request for POST /Ask."""
    file_entries: List[Dict[str, Any]] = []
    for p in files:
        p = Path(p)
        file_entries.append(
            {
                "FileName": p.name,
                "FileType": guess_uti_type(p),
                "FileBomPath": f"./{p.name}",
                "FileIsDirectory": p.is_dir(),
                "ConvertMediaFormats": 0,
            }
        )
    return encode_plist(
        {
            "SenderComputerName": sender_computer_name,
            "SenderModelName": sender_model_name,
            "SenderID": sender_id,
            "BundleID": "com.apple.finder",
            "ConvertMediaFormats": 0,
            "Files": file_entries,
        }
    )


@dataclass
class AskSummary:
    sender_name: str
    sender_model: str
    sender_id: str
    file_names: List[str] = field(default_factory=list)


def parse_ask_request(data: bytes) -> AskSummary:
    """Extract human-readable metadata from an incoming POST /Ask plist."""
    payload = decode_plist(data)
    files = payload.get("Files") or []
    names = [str(f.get("FileName", "unknown")) for f in files if isinstance(f, dict)]
    return AskSummary(
        sender_name=str(payload.get("SenderComputerName", "Unknown")),
        sender_model=str(payload.get("SenderModelName", "Unknown")),
        sender_id=str(payload.get("SenderID", "")),
        file_names=names,
    )
