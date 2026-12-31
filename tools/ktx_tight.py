#!/usr/bin/env python3
"""Squeeze KTX2 files as tight as zstd goes, in place. The pictures come out of it exactly the same.

    ktx_tight.py <file.ktx2>...

It saves a percent or two, which matters because a release's zip has to be under 2 GiB.
Needs `pip install zstandard`. It takes a few seconds for each 4K picture.
"""
import multiprocessing, os, struct, sys

import zstandard


def tight(path):
    b = open(path, "rb").read()
    n, scheme = struct.unpack("<2I", b[40:48])
    if scheme != 2:
        return path, 0
    dfd_at, dfd_len, kvd_at, kvd_len = struct.unpack("<4I", b[48:64])
    body_at = 80 + 24 * n
    assert dfd_at == body_at and (not kvd_len or kvd_at == dfd_at + dfd_len), path
    out = bytearray(b[:body_at + dfd_len + kvd_len])
    # Smallest first in the file, as the format wants.
    for i in reversed(range(n)):
        off, size, full = struct.unpack("<3Q", b[80 + 24 * i:104 + 24 * i])
        was = b[off:off + size]
        raw = zstandard.ZstdDecompressor().decompress(was, max_output_size=full)
        now = min(zstandard.ZstdCompressor(level=19).compress(raw), was, key=len)
        assert len(raw) == full and zstandard.ZstdDecompressor().decompress(now, max_output_size=full) == raw, path
        out += b"\0" * (-len(out) % 16)
        struct.pack_into("<3Q", out, 80 + 24 * i, len(out), len(now), full)
        out += now
    if len(out) >= len(b):
        return path, 0
    with open(path + ".tmp", "wb") as f:
        f.write(out)
    # A new file put in the old one's place, so other names for the old one keep it as it was.
    os.replace(path + ".tmp", path)
    return path, len(b) - len(out)


if __name__ == "__main__":
    with multiprocessing.Pool() as pool:
        saved = 0
        for p, less in pool.imap_unordered(tight, sys.argv[1:]):
            saved += less
            print(f"{p} {less // 1024} KB less", flush=True)
    print(f"{saved / 1e6:.1f} MB saved")
