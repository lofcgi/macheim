# Art

Everything here is made from code. No game files, no stock pictures, no image generator.

- `scene.js` builds the forest and the notice board in three.js, adds fog and torch light, and shrinks the result to big pixels. `shots.js` holds the framing.
- `goat.js` is the pack goat: a jointed model, posed frame by frame and shrunk the same way.
- `font.py` cuts the heading font. The faces of each letter are separate color layers, so CSS can light them with `font-palette`.
- `finish.py` compresses the renders and draws the fires, planks, stone, crate and the speckled edge.

To draw the pictures again:

1. In this folder, run `npm install three@0.180` and `python3 -m http.server 8000`. Open http://localhost:8000.
2. In the browser console, run `shoot('gate', true)` for a scene (`false` puts the fire out) and `shootGoat('goat-idle')` for a strip. The names are in `shots.js`. Save the scenes as `gate-lit.png`, `gate-dark.png`, `gate-phone-lit.png`, `gate-phone-dark.png`, `camp-lit.png`, `camp-dark.png`, `shut.png`, `open.png` and `morning.png`, and the strips under their own names, in one folder.
3. Run `finish.py` and `font.py` as described at the top of each file.
