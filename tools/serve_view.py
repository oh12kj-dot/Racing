"""Static server for the Engineering View with cross-origin isolation (Phase 6D-3).

WASM threads need SharedArrayBuffer, which browsers give only to cross-origin isolated pages:
every response carries `Cross-Origin-Opener-Policy: same-origin` and
`Cross-Origin-Embedder-Policy: require-corp`. Everything the view loads is same-origin, so
nothing else changes. `.wasm` is served as `application/wasm`. Without these headers (plain
`python -m http.server`) the view still works, on one thread.

Usage (from the repository root): python -I tools/serve_view.py [port]
then open http://localhost:<port>/view-engineering/
"""
import http.server
import os
import sys


class Handler(http.server.SimpleHTTPRequestHandler):
    extensions_map = {
        **http.server.SimpleHTTPRequestHandler.extensions_map,
        ".wasm": "application/wasm",
        ".js": "text/javascript",
        ".mjs": "text/javascript",
    }

    def end_headers(self):
        self.send_header("Cross-Origin-Opener-Policy", "same-origin")
        self.send_header("Cross-Origin-Embedder-Policy", "require-corp")
        self.send_header("Cache-Control", "no-cache")
        super().end_headers()


def main():
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 8080
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    os.chdir(root)
    http.server.ThreadingHTTPServer(("", port), Handler).serve_forever()


if __name__ == "__main__":
    main()
