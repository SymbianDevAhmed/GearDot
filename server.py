"""Stands in for GitHub on a test machine: one release whose installer is a local file."""
import hashlib, http.server, json, os, ssl, sys

setup, version, mode_file = sys.argv[1:4]
data = open(setup, "rb").read()
FILES = "/SymbianDevAhmed/GearDot/releases/download/geardot-" + version + "/"


class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        mode = open(mode_file).read().strip() if os.path.exists(mode_file) else ""
        if self.path == "/repos/SymbianDevAhmed/GearDot/releases/latest":
            asset = {
                "name": "GearDot-Setup-x64.exe",
                "size": len(data),
                "digest": "sha256:" + hashlib.sha256(data).hexdigest(),
                "browser_download_url": "https://github.com" + FILES + "GearDot-Setup-x64.exe",
            }
            body = json.dumps({"tag_name": "geardot-" + version, "assets": [asset]}).encode()
        elif self.path == FILES + "GearDot-Setup-x64.exe":
            body = data if mode != "damaged" else data[:-1] + bytes([data[-1] ^ 1])
        else:
            self.send_error(404)
            return
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


server = http.server.ThreadingHTTPServer(("127.0.0.1", 443), Handler)
context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
context.load_cert_chain("cert.pem", "key.pem")
server.socket = context.wrap_socket(server.socket, server_side=True)
server.serve_forever()
