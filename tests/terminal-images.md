# Terminal image check

Run this check outside tmux and screen in each terminal you want to support. Automated tests verify
protocol bytes, environment selection, and Kitty query replies through a pseudo terminal; the final visual result needs a real
terminal window. Do not redirect `dcat` output during this check.

Create a visible local test image:

```sh
test_dir="$(mktemp -d)"
python3 - "$test_dir/sample.png" <<'PY'
import struct
import sys
import zlib

width, height = 32, 16
rows = bytearray()
for y in range(height):
    rows.append(0)
    for x in range(width):
        rows.extend((255, 50, 50) if (x // 4 + y // 4) % 2 == 0 else (40, 120, 255))

def chunk(kind, data):
    return struct.pack('>I', len(data)) + kind + data + struct.pack('>I', zlib.crc32(kind + data))

png = b'\x89PNG\r\n\x1a\n'
png += chunk(b'IHDR', struct.pack('>IIBBBBB', width, height, 8, 2, 0, 0, 0))
png += chunk(b'IDAT', zlib.compress(rows))
png += chunk(b'IEND', b'')
open(sys.argv[1], 'wb').write(png)
PY
printf '![checkerboard](%s/sample.png)\n' "$test_dir" > "$test_dir/sample.md"
```

In Kitty, iTerm2, and a Sixel terminal whose `TERM` value contains `sixel`, run:

```sh
dcat --render "$test_dir/sample.md"
```

Check that the colored checkerboard appears once, fits the window, and leaves
the next shell prompt usable. Resize the terminal smaller and larger, then run
the command again. Use `dcat configure` to select the matching protocol and
repeat. An unsupported protocol should show an
`[Image: checkerboard (...)]` label instead of raw escape text.

Check the fallback in the same window:

```sh
env -u KITTY_WINDOW_ID -u ITERM_SESSION_ID -u TERM_PROGRAM TERM=dumb \
  dcat --render "$test_dir/sample.md"
dcat --render --no-images "$test_dir/sample.md"
```

Both commands should show the image label. Remove the fixture after checking:

```sh
rm -r "$test_dir"
```
