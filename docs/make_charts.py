"""
Draws docs/benchmarks-light.svg and docs/benchmarks-dark.svg for the README.

Usage: python docs/make_charts.py, after changing the measured numbers below.
"""
from pathlib import Path

HERE = Path(__file__).parent
CHARTS = [
    ("Words wrong", [("Cohere", 5.9, "5.9%"), ("Whisper", 6.4, "6.4%"), ("Parakeet", 10.5, "10.5%")]),
    ("Graphics card memory", [("Cohere", 2.5, "2.5 GB"), ("Whisper", 2.1, "2.1 GB"), ("Parakeet", 0.8, "0.8 GB")]),
    ("Time with a graphics card", [("Cohere", 12.3, "12 s"), ("Whisper", 27.5, "28 s"), ("Parakeet", 9.2, "9 s")]),
    ("Time without a graphics card", [("Cohere", 47, "47 s"), ("Whisper", 0, "needs an Nvidia card"), ("Parakeet", 17.4, "17 s")]),
]
LOGOS = {"Cohere": "cohere", "Whisper": "openai", "Parakeet": "nvidia"}
THEMES = {
    "light": {"text": "#191919", "soft": "#666666", "axis": "#d0d4d9",
              "Cohere": "#257de0", "Whisper": "#f47230", "Parakeet": "#00b894"},
    "dark": {"text": "#efefef", "soft": "#9c9c9c", "axis": "#3a4048",
             "Cohere": "#338ced", "Whisper": "#e76624", "Parakeet": "#00a888"},
}
WIDTH, HEIGHT = 736, 272
PANEL_WIDTH, PANEL_HEIGHT, PANEL_GAP = 348, 118, 40
BAR_LEFT, BAR_LONGEST, BAR_HEIGHT, ROW_HEIGHT = 92, 190, 16, 28
LOGO_SIZE = 16


def draw_logo(x, y, model, theme):
    """
    Places the logo of the company behind a model.
    """
    logo = (HERE / "logos" / f"{LOGOS[model]}.svg").read_text(encoding="utf-8")
    shapes = logo[logo.index("</title>") + len("</title>"):logo.rindex("</svg>")]
    return (f'<svg x="{x}" y="{y}" width="{LOGO_SIZE}" height="{LOGO_SIZE}" viewBox="0 0 24 24" '
            f'fill="{theme["text"]}" fill-rule="evenodd">{shapes}</svg>')


def draw_bar(x, y, length, color):
    """
    Draws a bar that is square on the left and rounded on the right.
    """
    straight = length - 4
    return (f'<path fill="{color}" d="M{x} {y}h{straight:.1f}a4 4 0 0 1 4 4v{BAR_HEIGHT - 8}'
            f'a4 4 0 0 1 -4 4h-{straight:.1f}z"/>')


def draw_chart(x, y, title, bars, theme):
    """
    Draws one small chart: a title, then one bar per model.
    """
    longest = max(value for _, value, _ in bars)
    left = x + BAR_LEFT
    parts = [f'<text x="{x}" y="{y + 14}" font-size="14" font-weight="600" fill="{theme["text"]}">{title}</text>']
    for index, (model, value, label) in enumerate(bars):
        top = y + 30 + index * ROW_HEIGHT
        length = value / longest * BAR_LONGEST
        if value:
            parts.append(draw_bar(left, top, length, theme[model]))
        parts.append(draw_logo(x, top, model, theme))
        parts.append(f'<text x="{x + LOGO_SIZE + 8}" y="{top + 12}" font-size="13" fill="{theme["soft"]}">{model}</text>')
        parts.append(f'<text x="{left + length + 8:.1f}" y="{top + 12}" font-size="13" fill="{theme["text"]}">{label}</text>')
    parts.append(f'<path stroke="{theme["axis"]}" d="M{left - .5} {y + 24}v{ROW_HEIGHT * len(bars)}"/>')
    return "\n".join(parts)


def main():
    """
    Saves the four charts once per theme.
    """
    for name, theme in THEMES.items():
        charts = [draw_chart(index % 2 * (PANEL_WIDTH + PANEL_GAP), 4 + index // 2 * (PANEL_HEIGHT + 30), title, bars, theme)
                  for index, (title, bars) in enumerate(CHARTS)]
        svg = (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {WIDTH} {HEIGHT}" width="{WIDTH}" height="{HEIGHT}" '
               f'font-family="-apple-system, Segoe UI, Helvetica, Arial, sans-serif">\n' + "\n".join(charts) + "\n</svg>\n")
        (HERE / f"benchmarks-{name}.svg").write_text(svg, encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
