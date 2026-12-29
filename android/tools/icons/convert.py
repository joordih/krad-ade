import sys
import xml.etree.ElementTree as ET
from pathlib import Path

SVG = "{http://www.w3.org/2000/svg}"
NAMES = (
    "add-01 ai-magic alert-02 arrow-down-01 arrow-left-01 arrow-right-01 arrow-turn-backward "
    "arrow-up-01 brand-antigravity brand-claude brand-command-code brand-openai brand-opencode "
    "bubble-chat cancel-01 cancel-circle checkmark-circle-02 command-line copy-01 flash "
    "flow-connection folder-01 grid-view home-01 idea-01 information-circle key-01 layers-01 "
    "list-view moon-02 notification-01 notification-off-01 play-circle plug-socket refresh "
    "repeat search-01 settings-02 square-lock-02 stop-circle sun-03 target-02 tick-02"
).split()
STROKE = {
    "stroke-width": "strokeWidth",
    "stroke-linecap": "strokeLineCap",
    "stroke-linejoin": "strokeLineJoin",
}
INHERITED = ("fill", "stroke", "fill-rule", *STROKE)


def outline(node):
    if node.tag == SVG + "path":
        return node.get("d")
    x, y, r = (float(node.get(key)) for key in ("cx", "cy", "r"))
    return f"M{x - r:g},{y:g}a{r:g},{r:g} 0 1,0 {2 * r:g},0a{r:g},{r:g} 0 1,0 {-2 * r:g},0Z"


def paths(node, style):
    style = {**style, **{key: node.get(key) for key in INHERITED if node.get(key)}}
    if node.tag in (SVG + "path", SVG + "circle"):
        lines = [f'        android:pathData="{outline(node)}"']
        if style.get("fill", "black") != "none":
            lines.append('        android:fillColor="#ff000000"')
        if style.get("fill-rule") == "evenodd":
            lines.append('        android:fillType="evenOdd"')
        if style.get("stroke", "none") != "none":
            lines.append('        android:strokeColor="#ff000000"')
            lines += [f'        android:{STROKE[key]}="{style[key]}"' for key in STROKE if key in style]
        yield "    <path\n" + "\n".join(lines) + " />\n"
        return
    if node.tag not in (SVG + "svg", SVG + "g"):
        raise ValueError(f"unsupported element {node.tag}")
    for child in node:
        yield from paths(child, style)


def vector(root):
    _, _, width, height = root.get("viewBox").split()
    return (
        '<vector xmlns:android="http://schemas.android.com/apk/res/android"\n'
        '    android:width="24dp"\n    android:height="24dp"\n'
        f'    android:viewportWidth="{width}"\n    android:viewportHeight="{height}">\n'
        + "".join(paths(root, {}))
        + "</vector>\n"
    )


def main(source, target):
    Path(target).mkdir(parents=True, exist_ok=True)
    for name in NAMES:
        root = ET.parse(Path(source) / f"{name}.svg").getroot()
        (Path(target) / f"ic_{name.replace('-', '_')}.xml").write_text(vector(root))


main(*sys.argv[1:])
