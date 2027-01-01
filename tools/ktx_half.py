#!/usr/bin/env python3
"""Drop the biggest mip of KTX2 files, in place: a 4K picture becomes the 2K one inside it.

    ktx_half.py [--to SIZE] <file.ktx2>...

For things seen seldom or never close to (shed walls, barn boards), where 4K is a waste of
graphics memory and download. Leaves anything of SIZE (2048 if you don't say) or less alone.
"""
import os, struct, sys


def half(path, most=2048):
    b = open(path, "rb").read()
    w, h = struct.unpack("<2I", b[20:28])
    n = struct.unpack("<I", b[40:44])[0]
    if max(w, h) <= most or n < 2:
        return False
    levels = [struct.unpack("<3Q", b[80 + 24 * i:104 + 24 * i]) for i in range(n)][1:]
    dfd_at, dfd_len, kvd_at, kvd_len = struct.unpack("<4I", b[48:64])
    at = 80 + 24 * len(levels)
    dfd = b[dfd_at:dfd_at + dfd_len]
    kvd = b[kvd_at:kvd_at + kvd_len] if kvd_len else b""
    head = bytearray(b[:80])
    struct.pack_into("<2I", head, 20, w // 2, h // 2)
    struct.pack_into("<I", head, 40, len(levels))
    struct.pack_into("<4I", head, 48, at, dfd_len, at + dfd_len if kvd_len else 0, kvd_len)
    body = dfd + kvd
    # Smallest first in the file, as the format wants, each on a 16-byte step.
    index, data, where = [None] * len(levels), b"", at + len(body)
    for i in reversed(range(len(levels))):
        off, size, full = levels[i]
        pad = -where % 16
        data += b"\0" * pad + b[off:off + size]
        where += pad
        index[i] = struct.pack("<3Q", where, size, full)
        where += size
    tmp = path + ".tmp"
    with open(tmp, "wb") as f:
        f.write(bytes(head) + b"".join(index) + body + data)
    # A new file put in the old one's place, so other names for the old one keep it as it was.
    os.replace(tmp, path)
    return True


if __name__ == "__main__":
    all, most = sys.argv[1:], 2048
    if all[:1] == ["--to"]:
        most, all = int(all[1]), all[2:]
    for p in all:
        print(p, "halved" if half(p, most) else "left alone")
