# Kitty graphics: a virtual placement (U=1) ignores its source rectangle (x, y, w, h)

**Platforms:** macOS (Rex 0.1.0-preview.37) and iOS (Rex 0.1.1), Server & CLI 0.1.0-preview.25.

**What was sent.** An image of 400×200 RGBA, the top half magenta and the bottom half green, sent with `a=t` (transmit only):

```
ESC _G a=t,f=32,o=z,t=d,i=21,s=400,v=200 ; <data> ESC \
```

then a virtual placement cropped to the bottom (green) half, and 20×8 U+10EEEE placeholder cells whose foreground colour names image 21 and whose underline colour names placement 5:

```
ESC _G a=p,U=1,i=21,p=5,x=0,y=100,w=400,h=100,c=20,r=8 ESC \
```

**Expected.** Only the green half, scaled into the 20×8 cells, as kitty draws it.

**What happened.** Both commands answer `OK`, but the whole image is drawn (magenta and green), fitted into the cells. Placing `p=5` again with `y=0` (the magenta half) changes nothing. The same crop as a direct placement (`a=p,i=21,p=5,x=0,y=100,w=400,h=100,c=20,r=8,C=1` at the cursor) draws only the green half, and placing it again with `y=0` moves it to the magenta half, as expected. The Mac and the iPhone behave the same.

**Why it matters.** A program that shows a tall image through placeholders (a document viewer, here stet) could send it once and scroll by changing the source rectangle, keeping the placeholders that `rex capture` and line-by-line scrolling depend on. Without the crop it has to cut the image into pieces.

**To reproduce** (python3 in a Rex pane; press Enter to quit):

```python
import base64, zlib, sys, time
w, h = 400, 200
raw = bytes([255, 0, 255, 255]) * (w * h // 2) + bytes([0, 220, 0, 255]) * (w * h // 2)
b64 = base64.b64encode(zlib.compress(raw)).decode()
out = sys.stdout
out.write("\x1b[2J\x1b[H")
for n in range(0, len(b64), 4096):
    head = "a=t,f=32,o=z,t=d,i=21,s=%d,v=%d," % (w, h) if n == 0 else ""
    out.write("\x1b_G%sm=%d;%s\x1b\\" % (head, n + 4096 < len(b64), b64[n:n + 4096]))
out.write("\x1b_Ga=p,U=1,i=21,p=5,x=0,y=100,w=400,h=100,c=20,r=8,q=2\x1b\\")
marks = [0x305, 0x30D, 0x30E, 0x310, 0x312, 0x33D, 0x33E, 0x33F, 0x346, 0x34A, 0x34B, 0x34C, 0x350,
         0x351, 0x352, 0x357, 0x35B, 0x363, 0x364, 0x365]
for r in range(8):
    out.write("\x1b[38;2;0;0;21m\x1b[58;2;0;0;5m" + "".join(
        "\U0010EEEE" + chr(marks[r]) + chr(marks[c]) for c in range(20)) + "\x1b[39;59m\n")
out.write("only green should show\n")
out.flush()
input()
```
