"""Read and preserve measurement inputs and receipts without replacing evidence."""
from hmac import compare_digest
import json

from study_command import digest


def read(path):
    try:
        return json.loads(path.read_bytes())
    except ValueError as err:
        raise ValueError(f"invalid JSON in {path}") from err


def store(path, obj):
    with path.open("x", encoding="utf8") as f:
        json.dump(obj, f, indent=2, sort_keys=True, allow_nan=False)
        f.write("\n")


def matches(path, expected):
    return compare_digest(digest(path), expected)
