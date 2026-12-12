---
name: excalidraw
description: Create clean, valid, visually well-laid-out .excalidraw v2 architecture, flow, and system diagrams without overlapping shapes, clipped labels, or disconnected arrows. Load whenever creating or editing Excalidraw visuals.
---

# Excalidraw Diagram Craft Protocol

Never eyeball raw `.excalidraw` JSON freehand without layout math and validation. Follow these rules so every diagram opens cleanly in Excalidraw and stays maintainable when dragged.

## 1. Valid `.excalidraw` v2 Root Envelope
```json
{
  "type": "excalidraw",
  "version": 2,
  "source": "opencode",
  "elements": [],
  "appState": { "gridSize": 20, "viewBackgroundColor": "#ffffff" },
  "files": {}
}
```

## 2. Required Fields on Every Element
Every element MUST include:
`id` (unique string), `type` (`"rectangle" | "ellipse" | "diamond" | "text" | "arrow" | "line"`), `x`, `y`, `width`, `height`, `angle: 0`, `strokeColor`, `backgroundColor`, `fillStyle: "solid"`, `strokeWidth: 2`, `strokeStyle: "solid"`, `roughness: 1`, `opacity: 100`, `groupIds: []`, `frameId: null`, `roundness` (`{ "type": 3 }` on rectangles, `{ "type": 2 }` on arrows, `null` on text), `seed` (unique positive integer), `version: 1`, `versionNonce` (positive integer), `isDeleted: false`, `boundElements: []`, `updated: 1700000000000`, `link: null`, `locked: false`.

Text elements also require: `text`, `fontSize` (`16` body, `20` zone title, `28` diagram title), `fontFamily: 1`, `textAlign: "center"`, `verticalAlign: "middle"`, `containerId` (parent shape `id` or `null`), `originalText` (same as `text`), `autoResize: true`, `lineHeight: 1.25`.

Arrow elements also require: `points: [[0, 0], [dx, dy]]` (relative to arrow `x, y`), `startBinding: { "elementId": "<srcId>", "focus": 0, "gap": 8 }`, `endBinding: { "elementId": "<dstId>", "focus": 0, "gap": 8 }`, `startArrowhead: null`, `endArrowhead: "arrow"`.

## 3. Deterministic Grid Layout Math (Zero Overlaps)
1. **Plan a grid first**: Choose left-to-right columns (`colGap = 100`, e.g. `colX = 80 + col * 320`) or top-to-bottom rows (`rowGap = 90`, e.g. `rowY = 120 + row * 170`).
2. **Size boxes to their text**:
   - `longestLine = max line length in chars`
   - `width = Math.max(200, Math.ceil(longestLine * fontSize * 0.65) + 40)`
   - `height = Math.max(72, lineCount * Math.ceil(fontSize * 1.35) + 32)`
3. **Zone / group background boxes**: Place background containers *earlier* in `elements[]` than child nodes, with `>= 36px` padding around children (and `50px` top padding for the zone title).
4. **Always bind text & arrows properly**:
   - Label inside a box: set text `containerId: box.id` AND add `{ "id": text.id, "type": "text" }` to `box.boundElements`.
   - Arrow from `A` to `B`: start at edge midpoint of `A` (e.g., right edge `[A.x + A.width, A.y + A.height/2]`), end at edge midpoint of `B` (left edge `[B.x, B.y + B.height/2]`), set `points: [[0, 0], [endX - startX, endY - startY]]`, `width: Math.abs(dx)`, `height: Math.abs(dy)`, and add `{ "id": arrow.id, "type": "arrow" }` to BOTH `A.boundElements` and `B.boundElements`.

## 4. Curated Semantic Color Palette (No Neon Slop)
| Layer / Role | `backgroundColor` | `strokeColor` |
| :--- | :--- | :--- |
| User / Frontend / UI | `#dbeafe` (soft blue) | `#1d4ed8` |
| API / Router / Harness | `#ede9fe` (soft violet) | `#6d28d9` |
| Core Logic / Model | `#dcfce7` (soft green) | `#15803d` |
| Storage / DB / Cache | `#fef3c7` (soft amber) | `#b45309` |
| External / Untrusted / Warning | `#fee2e2` (soft rose) | `#b91c1c` |
| Zone / Background Container | `#f8fafc` (`fillStyle: "solid"`, `strokeStyle: "dashed"`) | `#94a3b8` |

## 5. Mandatory Self-Validation Gate
After writing `<diagram>.excalidraw`, ALWAYS run a quick Bun check via `shell` before finishing:
```bash
bun -e '
const d = JSON.parse(await Bun.file("PATH.excalidraw").text());
const byId = new Map(d.elements.map(e => [e.id, e]));
if (byId.size !== d.elements.length) throw new Error("Duplicate element IDs");
for (const e of d.elements) {
  if (e.containerId && !byId.has(e.containerId)) throw new Error(`Missing containerId ${e.containerId}`);
  for (const b of e.boundElements ?? []) if (!byId.has(b.id)) throw new Error(`Missing bound element ${b.id}`);
}
const boxes = d.elements.filter(e => ["rectangle","ellipse","diamond"].includes(e.type) && e.strokeStyle !== "dashed");
for (let i = 0; i < boxes.length; i++) for (let j = i + 1; j < boxes.length; j++) {
  const a = boxes[i], b = boxes[j];
  const overlap = a.x < b.x + b.width && a.x + a.width > b.x && a.y < b.y + b.height && a.y + a.height > b.y;
  if (overlap) throw new Error(`Overlap between ${a.id} and ${b.id}`);
}
console.log("Excalidraw OK:", d.elements.length, "elements");
'
```
Fix any reported overlap or missing binding before presenting the file.
