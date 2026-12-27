# Lists the notifications Windows has stored: which program sent them and what they say.
import pathlib, shutil, sqlite3, tempfile, os, re
source = pathlib.Path(os.environ["LOCALAPPDATA"], "Microsoft/Windows/Notifications")
copy = pathlib.Path(tempfile.mkdtemp())
for file in source.glob("wpndatabase.db*"):
    try: shutil.copy(file, copy / file.name)
    except OSError as error: print("NOTICE copy", file.name, error)
database = sqlite3.connect(copy / "wpndatabase.db")
print("NOTICE counts", [(t, database.execute(f"select count(*) from {t}").fetchone()[0]) for t in ("Notification", "NotificationHandler")])
for sender, kind, payload in database.execute("select h.PrimaryId, n.Type, n.Payload from Notification n join NotificationHandler h on h.RecordId = n.HandlerId"):
    text = payload.decode("utf-8", "replace") if isinstance(payload, bytes) else str(payload)
    print("NOTICE", sender, kind, re.findall(r"<text[^>]*>([^<]*)</text>", text))
print("NOTICE end")
