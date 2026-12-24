"""
Compares transcripts of Part 1 with the script, word by word.

Usage: python score.py <result.txt> [more results]
"""
import re
import sys
from collections import Counter
from pathlib import Path

import jiwer

HERE = Path(__file__).parent
PART_ONE_SECONDS = 73.6
SAME_THING = [
    (r"\b6 ?h(eures)? ?(et demie|30)\b", "6h30"), (r"\bdeux trois\b", "2 3"), (r"\bdeux ou trois\b", "2 3"),
    (r"\bdix\b", "10"), (r"\bquinze\b", "15"), (r"\bdeux\b", "2"), (r"\bfront end\b", "frontend"),
    (r"\bback end\b", "backend"), (r"\bchu\b", "je suis"), (r"\bj'suis\b", "je suis"),
    (r"\bpuis\b", "pis"), (r"\bqu'il\b", "qu'y"), (r"\bil reste\b", "y reste"), (r"\bokay\b", "ok"),
    (r"\bpostgres sql\b", "postgresql"), (r"\bil y a\b", "y'a"), (r"\by a\b", "y'a"),
]


def normalise(text, forgive_spelling):
    """
    Lowercases, drops punctuation and, if asked, accepts equal spellings.
    """
    text = re.sub(r"[^\w\s']", " ", text.lower().replace("[?]", "").replace("’", "'"))
    text = " ".join(text.split())
    for pattern, replacement in SAME_THING if forgive_spelling else []:
        text = re.sub(pattern, replacement, text)
    return text


def read_transcript(path):
    """
    Joins the text of every line that starts inside Part 1.
    """
    texts = []
    for line in Path(path).read_text(encoding="utf-8").splitlines():
        match = re.match(r"\[([\d:.]+) (?:-->|-) [\d:.]+\]\s*(?:\d: )?(.*)", line)
        match = match or re.match(r"\[([\d:]+)\] [^:]+: (.*)", line)
        if not match:
            continue
        seconds = 0
        for piece in match[1].split(":"):
            seconds = seconds * 60 + float(piece)
        if seconds < PART_ONE_SECONDS - 1.5:
            texts.append(match[2])
    return re.split(r"part (?:2|two)\b", " ".join(texts), flags=re.IGNORECASE)[0]


def main():
    """
    Prints both scores and every real difference for each transcript.
    """
    script = (HERE / "script.txt").read_text(encoding="utf-8")
    script = script.split("(stay on 1)")[1].split("PART 2")[0]
    shared = Counter()
    for path in sys.argv[1:]:
        heard = read_transcript(path)
        strict = jiwer.process_words(normalise(script, False), normalise(heard, False))
        fair = jiwer.process_words(normalise(script, True), normalise(heard, True))
        print(f"\n{Path(path).stem}: strict {strict.wer:.1%}, fair {fair.wer:.1%}")
        reference, hypothesis = fair.references[0], fair.hypotheses[0]
        for chunk in fair.alignments[0]:
            if chunk.type != "equal":
                expected = " ".join(reference[chunk.ref_start_idx:chunk.ref_end_idx]) or "(nothing)"
                got = " ".join(hypothesis[chunk.hyp_start_idx:chunk.hyp_end_idx]) or "(nothing)"
                context = " ".join(reference[max(0, chunk.ref_start_idx - 2):chunk.ref_start_idx])
                print(f"   ...{context} | {expected} -> {got}")
                shared[f"{context} | {expected} -> {got}"] += 1
    print("\nSame difference in every transcript, so probably what was really said:")
    for difference, count in shared.items():
        if count == len(sys.argv) - 1:
            print("  ", difference)


if __name__ == "__main__":
    main()
