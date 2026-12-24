"""
Draws docs/willy.gif and docs/logo.png for the README.

Usage: python docs/make_gif.py (needs Pillow)
"""
from pathlib import Path

from PIL import Image

HERE = Path(__file__).parent
SIZE = (184, 74)
SCALE = 5
FRAME_MS = 100
INK, PAPER, WHITE = "#0f1317", "#f3f3ef", "#ffffff"
GREEN, GREEN_RING, GREEN_LIGHT = "#35a865", "#24633e", "#7fd3a0"
WOOD, RULE, SPIRAL, TONGUE = "#e8b04a", "#d5dbe3", "#9aa3ae", "#e7a3a8"
CHAT = [("WILLY", "ON SE VOIT JEUDI?"), ("MIAOUSS", "YES, AT 6H30!"), ("WILLY", "PARFAIT, SEE YOU!")]
NAME_COLOR = {"WILLY": "#6c727c", "MIAOUSS": "#8c5f3a"}
CAT_X = {"WILLY": 3, "MIAOUSS": 43}
CAT_SCALE = 2
FLOOR = 70
PAD_X, PAD_Y, PAD_WIDTH, PAD_HEIGHT = 84, 8, 78, 62
WRITING_DELAY, PAUSE, ENDING, BLANK = 3, 7, 22, 5
FONT = {
    "A": "257 55", "D": "655 56", "E": "746 47", "F": "746 44", "I": "722 27", "J": "111 57", "L": "444 47",
    "M": "hrl hh", "N": "9db 99", "O": "755 57", "P": "757 44", "R": "656 55", "S": "747 17", "T": "722 22",
    "U": "555 57", "V": "555 52", "W": "hhl rh", "Y": "552 22", "H": "557 55", "0": "755 57", "3": "717 17",
    "6": "747 57", ",": "000 24", "!": "222 02", "?": "712 02", " ": "000 00",
}
WIDE_LETTERS = {"M": 5, "W": 5, "N": 4}
BODY = ["....#####....", "..#########..", ".###########.", ".###########.", *["#############"] * 5,
        ".###########.", ".###########.", "..#########..", "....#####...."]
EYE = [".WW.", "WWWW", "WWWW", "WWWW", ".WW."]
EYES = [(2, 3), (7, 3)]


class Canvas:
    """
    A small picture where every colour is solid or see-through.
    """

    def __init__(self):
        self.image = Image.new("RGBA", SIZE)

    def box(self, x, y, width, height, color):
        """
        Fills a rectangle.
        """
        self.image.paste(color, (x, y, x + width, y + height))

    def framed_box(self, x, y, width, height, color):
        """
        Fills a rectangle with a dark outline and cut corners.
        """
        self.box(x + 1, y, width - 2, height, INK)
        self.box(x, y + 1, width, height - 2, INK)
        self.box(x + 1, y + 1, width - 2, height - 2, color)

    def text(self, x, y, text, color):
        """
        Writes in capital letters, 5 pixels high. Each row of a letter is one base 32 digit.
        """
        for letter in text:
            width = WIDE_LETTERS.get(letter, 3)
            for row, bits in enumerate(FONT[letter].replace(" ", "")):
                for column in range(width):
                    if int(bits, 32) >> (width - 1 - column) & 1:
                        self.box(x + column, y + row, 1, 1, color)
            x += width + 1


def text_width(text):
    """
    The room a text takes, with the space after its last letter.
    """
    return sum(WIDE_LETTERS.get(letter, 3) + 1 for letter in text)


def draw_cat(canvas, name, is_talking, are_eyes_closed, height):
    """
    Draws a cat that looks at the other one.
    """
    cat = {"WILLY": Image.open(HERE.parent / "willy.png"), "MIAOUSS": Image.open(HERE / "miaouss.png")}[name].convert("RGBA")
    iris, gaze = {"WILLY": ("#cfe26a", 1), "MIAOUSS": ("#b9c063", 0)}[name]
    for eye in (6, 10):
        cat.paste(INK if are_eyes_closed else iris, (eye, 7, eye + 2, 8))
        cat.paste(INK, (eye + gaze, 7, eye + gaze + 1, 8))
    if is_talking:
        cat.paste(TONGUE, (8, 10, 10, 11))
    cat = cat.resize((cat.width * CAT_SCALE, cat.height * CAT_SCALE), Image.Resampling.NEAREST)
    canvas.image.paste(cat, (CAT_X[name], FLOOR - cat.height - height), cat)


def draw_bubble(canvas, name, text, full_text):
    """
    Draws what a cat says above its head.
    """
    width = text_width(full_text) + 7
    middle = CAT_X[name] + 16
    left = max(1, min(middle - width // 2, PAD_X - 3 - width))
    canvas.framed_box(left, 5, width, 13, WHITE)
    canvas.box(middle - 1, 17, 4, 1, WHITE)
    canvas.box(middle - 2, 18, 1, 1, INK)
    canvas.box(middle - 1, 18, 3, 1, WHITE)
    canvas.box(middle + 2, 18, 1, 1, INK)
    canvas.box(middle - 1, 19, 3, 1, INK)
    canvas.text(left + 4, 9, text, INK)


def draw_pad(canvas, written):
    """
    Draws the notepad with the lines written so far.
    """
    canvas.framed_box(PAD_X, PAD_Y, PAD_WIDTH, PAD_HEIGHT, PAPER)
    for x in range(PAD_X + 5, PAD_X + PAD_WIDTH - 5, 6):
        canvas.box(x, PAD_Y - 2, 2, 5, INK)
        canvas.box(x, PAD_Y - 1, 1, 3, SPIRAL)
    for index, (name, _) in enumerate(CHAT):
        top = line_top(index)
        canvas.box(PAD_X + 4, top + 13, PAD_WIDTH - 8, 1, RULE)
        if index < len(written):
            canvas.text(PAD_X + 5, top, name, NAME_COLOR[name])
            canvas.text(PAD_X + 5, top + 7, written[index], INK)


def line_top(index):
    """
    The height of a line of the chat on the notepad.
    """
    return PAD_Y + 6 + index * 18


def draw_dot(canvas, x, y, frame, is_listening, is_happy):
    """
    Draws the green dot, its sound bars and its pencil. The pencil's tip is at x, y.
    """
    for step in range(6):
        canvas.box(x + step, y - step - 1, 3, 2, INK)
    for step in range(1, 6):
        canvas.box(x + step, y - step, 2, 1, WOOD)
    left, top = x + 7, y - 14
    for row, line in enumerate(BODY):
        for column, mark in enumerate(line):
            if mark == "#":
                canvas.box(left + column, top + row, 1, 1, GREEN)
    for eye_x, eye_y in EYES:
        draw_dot_eye(canvas, left + eye_x, top + eye_y, is_happy)
    for bar, offset in enumerate((-3, 14)):
        half = [1, 3, 2, 4][(frame + bar * 2) % 4] if is_listening else 1
        canvas.box(left + offset, top + 6 - half, 2, half * 2 + 1, GREEN_LIGHT)


def draw_dot_eye(canvas, x, y, is_happy):
    """
    Draws one eye of the dot, looking at its pencil or smiling.
    """
    if is_happy:
        for step, drop in enumerate((3, 2, 2, 3)):
            canvas.box(x + step, y + drop, 1, 1, INK)
        return
    canvas.box(x, y - 1, 4, 7, GREEN_RING)
    canvas.box(x - 1, y, 6, 5, GREEN_RING)
    for row, line in enumerate(EYE):
        for column, mark in enumerate(line):
            if mark == "W":
                canvas.box(x + column, y + row, 1, 1, WHITE)
    canvas.box(x, y + 2, 2, 2, INK)


def draw_frame(frame, line, letters):
    """
    Draws one picture: the cats say a line while the dot writes it.
    With line at the end of the chat, everything is written and everyone is happy.
    """
    canvas = Canvas()
    is_done = line == len(CHAT)
    speaker, said = ("", "") if is_done or line < 0 else CHAT[line]
    is_speaking = 0 < letters <= len(said)
    for name in CAT_X:
        is_talking = name == speaker and is_speaking and frame % 4 < 2
        hop = [0, 2, 3, 2, 0, 0][letters % 6] if is_done and letters < 12 else int(is_talking)
        draw_cat(canvas, name, is_talking, is_done and letters < 12 or frame % 31 == 9, hop)
    if speaker and letters > 0:
        draw_bubble(canvas, speaker, said[:letters], said)
    written = [text for _, text in CHAT[:max(line, 0)]]
    if speaker:
        written.append(said[:max(0, letters - WRITING_DELAY)])
    draw_pad(canvas, written)
    row = max(0, min(line, len(CHAT) - 1))
    column = text_width(written[-1]) if written else 0
    wiggle = frame % 2 if 0 < column < text_width(said) else 0
    draw_dot(canvas, PAD_X + 6 + column, line_top(row) + 12 - wiggle, frame, is_speaking, is_done)
    return canvas.image


def draw_all_frames():
    """
    Lists every picture, starting with the finished page for viewers that do not animate.
    """
    steps = [(len(CHAT), step) for step in range(ENDING)] + [(-1, 0)] * BLANK
    for line, (_, said) in enumerate(CHAT):
        steps += [(line, letters) for letters in range(len(said) + WRITING_DELAY + PAUSE)]
    return [draw_frame(frame, *step) for frame, step in enumerate(steps)]


def to_gif_colors(image, palette):
    """
    Enlarges a picture and gives it the shared colours, with 0 as see-through.
    """
    small = Image.new("P", image.size)
    pixels = [palette.setdefault(pixel[:3], len(palette) + 1) if pixel[3] else 0 for pixel in image.get_flattened_data()]
    small.putdata(pixels)
    return small.resize((image.width * SCALE, image.height * SCALE), Image.Resampling.NEAREST)


def main():
    """
    Saves the animation and the enlarged logo.
    """
    palette = {}
    frames = [to_gif_colors(image, palette) for image in draw_all_frames()]
    colors = [0, 0, 0] + [part for color in palette for part in color]
    for frame in frames:
        frame.putpalette(colors + [0] * (768 - len(colors)))
    frames[0].save(HERE / "willy.gif", save_all=True, append_images=frames[1:], duration=FRAME_MS,
                   loop=0, transparency=0, disposal=2, optimize=False)
    logo = Image.open(HERE.parent / "willy.png").convert("RGBA")
    logo.resize((logo.width * 8, logo.height * 8), Image.Resampling.NEAREST).save(HERE / "logo.png")


if __name__ == "__main__":
    main()
