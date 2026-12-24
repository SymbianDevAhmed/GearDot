import sys, zipfile, pathlib, shutil
root = pathlib.Path(sys.argv[1])
for z in root.rglob("*Portable*.zip"):
    with zipfile.ZipFile(z) as f:
        for n in f.namelist():
            print(n, f.getinfo(n).file_size)
            if n.lower().endswith("geardot.exe"):
                with f.open(n) as s, open(sys.argv[2], "wb") as d: shutil.copyfileobj(s, d)
