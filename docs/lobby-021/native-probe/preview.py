import base64
from pathlib import Path

img = base64.b64encode(Path("frames.png").read_bytes()).decode()
page = Path("preview.template").read_text().replace('ATLAS', img)
Path("rust-inventory.html").write_text(page)
