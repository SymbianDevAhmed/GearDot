import sys, struct, pathlib
RVA = 0x4169F3
def sections(b):
    pe = struct.unpack_from("<I", b, 0x3C)[0]; n = struct.unpack_from("<H", b, pe + 6)[0]
    o = pe + 24 + struct.unpack_from("<H", b, pe + 20)[0]
    for i in range(n):
        vs, va, rs, rp = struct.unpack_from("<IIII", b, o + 40 * i + 8)
        yield va, vs, rp, rs
def off(b, rva):
    for va, vs, rp, rs in sections(b):
        if va <= rva < va + max(vs, rs): return rva - va + rp
old = open(sys.argv[1], "rb").read()
p = off(old, RVA)
for exe in sorted(pathlib.Path(sys.argv[2]).glob("*.exe"), key=lambda e: -e.stat().st_size):
    new = exe.read_bytes()
    q = off(new, RVA)
    if q and new[q-24:q+24] == old[p-24:p+24]:
        print(exe); print(hex(0x140000000 + RVA)); print("same place"); sys.exit()
    for n in (48, 32, 20, 14):
        s = old[p-n//2:p+n//2]
        hits = []; i = new.find(s)
        while i >= 0 and len(hits) < 9: hits.append(i); i = new.find(s, i + 1)
        if len(hits) == 1:
            r = next(h - rp + va for h in [hits[0] + n//2] for va, vs, rp, rs in sections(new) if rp <= h < rp + rs)
            print(exe); print(hex(0x140000000 + r)); print("matched", n, "bytes"); sys.exit()
print("none"); print("0x0")
