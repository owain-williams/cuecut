#!/usr/bin/env python3
"""Pack square RGBA PNGs into a Windows .ico, using only the standard library.

    python3 -I make-ico.py out.ico 16.png 24.png 32.png ... 256.png

Entries of 256 px are stored as PNG (Vista+). Smaller entries are stored as
classic 32-bit BGRA DIBs with an AND mask, which every Windows tool and the
resource compiler accept.
"""
import struct
import sys
import zlib


def read_png_rgba(path):
    """Decode an 8-bit, non-interlaced RGB/RGBA PNG to (width, height, rows)."""
    data = open(path, "rb").read()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError(f"{path}: not a PNG")
    pos, idat, ihdr = 8, b"", None
    while pos < len(data):
        (length,) = struct.unpack(">I", data[pos : pos + 4])
        kind = data[pos + 4 : pos + 8]
        body = data[pos + 8 : pos + 8 + length]
        if kind == b"IHDR":
            ihdr = struct.unpack(">IIBBBBB", body)
        elif kind == b"IDAT":
            idat += body
        pos += 12 + length
    width, height, depth, colour, _, _, interlace = ihdr
    if depth != 8 or colour not in (2, 6) or interlace:
        raise ValueError(f"{path}: need 8-bit non-interlaced RGB(A), got {ihdr}")
    bpp = 4 if colour == 6 else 3
    raw = zlib.decompress(idat)
    stride = width * bpp
    rows, prev, i = [], bytearray(stride), 0
    for _ in range(height):
        ftype = raw[i]
        line = bytearray(raw[i + 1 : i + 1 + stride])
        i += 1 + stride
        for x in range(stride):
            a = line[x - bpp] if x >= bpp else 0
            b = prev[x]
            c = prev[x - bpp] if x >= bpp else 0
            if ftype == 1:
                line[x] = (line[x] + a) & 0xFF
            elif ftype == 2:
                line[x] = (line[x] + b) & 0xFF
            elif ftype == 3:
                line[x] = (line[x] + (a + b) // 2) & 0xFF
            elif ftype == 4:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                pred = a if pa <= pb and pa <= pc else (b if pb <= pc else c)
                line[x] = (line[x] + pred) & 0xFF
        prev = line
        if bpp == 3:
            line = bytearray(
                b for px in range(width) for b in (*line[px * 3 : px * 3 + 3], 255)
            )
        rows.append(bytes(line))
    return width, height, rows


def dib_entry(width, height, rows):
    header = struct.pack("<IiiHHIIiiII", 40, width, height * 2, 1, 32, 0, 0, 0, 0, 0, 0)
    pixels = bytearray()
    for row in reversed(rows):  # DIBs are bottom-up
        for x in range(width):
            r, g, b, a = row[x * 4 : x * 4 + 4]
            pixels += bytes((b, g, r, a))
    mask_stride = ((width + 31) // 32) * 4
    mask = bytearray()
    for row in reversed(rows):
        bits = bytearray(mask_stride)
        for x in range(width):
            if row[x * 4 + 3] == 0:
                bits[x // 8] |= 0x80 >> (x % 8)
        mask += bits
    return header + bytes(pixels) + bytes(mask)


def main(out, pngs):
    entries = []
    for path in pngs:
        width, height, rows = read_png_rgba(path)
        if width != height or width > 256:
            raise ValueError(f"{path}: icons must be square and at most 256 px")
        blob = open(path, "rb").read() if width == 256 else dib_entry(width, height, rows)
        entries.append((width, blob))
    entries.sort(key=lambda e: e[0])
    offset = 6 + 16 * len(entries)
    head = struct.pack("<HHH", 0, 1, len(entries))
    body = b""
    for width, blob in entries:
        dim = 0 if width == 256 else width
        head += struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(blob), offset + len(body))
        body += blob
    with open(out, "wb") as fh:
        fh.write(head + body)


if __name__ == "__main__":
    if len(sys.argv) < 3:
        sys.exit("usage: make-ico.py out.ico in1.png [in2.png ...]")
    main(sys.argv[1], sys.argv[2:])
