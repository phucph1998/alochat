"""Read-only audit of opaque base palette pairs; glass requires pixel/backdrop QA."""
from pathlib import Path
import csv
import re

SOURCE = Path(__file__).resolve().parents[2] / "vendor/zalo-rust/crates/zalo-app/src/theme.rs"

def luminance(rgb):
    channels = [v / 255 for v in rgb]
    linear = [v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4 for v in channels]
    return sum(a * b for a, b in zip(linear, (0.2126, 0.7152, 0.0722)))

def contrast(a, b):
    x, y = sorted((luminance(a), luminance(b)))
    return (y + 0.05) / (x + 0.05)

source = SOURCE.read_text()
rows = []
for mode in ("LIGHT", "DARK"):
    body = re.search(r"pub const " + mode + r"_PALETTE: ZaloPalette = ZaloPalette \{(.*?)\n\};", source, re.S).group(1)
    tokens = {k: tuple(int(x.strip(), 0) for x in v.split(",")) for k, v in re.findall(r"(\w+): Color32::from_rgb\(([^)]+)\)", body)}
    for fg in ("text_primary", "text_secondary", "text_muted"):
        for bg in ("card_bg", "input_bg", "chat_bg", "selected_bg"):
            ratio = contrast(tokens[fg], tokens[bg])
            rows.append([mode, fg, bg, f"{ratio:.3f}", 4.5, ratio >= 4.5, "source token pair; actual widget use must be checked"])
    for bg in ("card_bg", "input_bg"):
        ratio = contrast(tokens["control_border"], tokens[bg])
        rows.append([mode, "control_border", bg, f"{ratio:.3f}", 3.0, ratio >= 3, "boundary benchmark; decorative borders exempt"])
    ratio = contrast((255, 255, 255), tokens["primary_btn_bg"])
    rows.append([mode, "white", "primary_btn_bg", f"{ratio:.3f}", 4.5, ratio >= 4.5, "primary button label"])

with Path(__file__).with_name("palette-contrast.csv").open("w") as f:
    writer = csv.writer(f)
    writer.writerow(["theme", "foreground", "background", "ratio", "benchmark", "meets_benchmark", "scope"])
    writer.writerows(rows)
for row in rows:
    if not row[5]:
        print(*row, sep=" | ")
print(f"Checked {len(rows)} source pairs; no rendered/glass/OS accessibility compliance claim.")
