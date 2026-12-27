#!/usr/bin/env python3
"""Recreate pinned public Kaikki extracts outside the repository."""
import argparse
import gzip
import hashlib
import json
from pathlib import Path
import urllib.request

SHA = {
    "es": "8ca3155e8ecd0f421c1787677e25f5b00b15172c275741f11a71547de2d6df88",
    "pt": "6dd2c2617a625e0eb4dff2acb5973039bf1a10a0197d443c5831481ea9710c43",
    "de": "509e57bd4a92ae2ff7723634bb38d988d3ca86f7d490495b9ffe241aed27a474",
}
TAGS = {"contraction", "contracted", "colloquial", "informal", "nonstandard",
        "pronunciation-spelling", "alternative", "poetic", "umgangssprachlich",
        "Kurzform", "coloquial", "contracción", "contração"}

class DigestReader:
    def __init__(self, stream):
        self.stream, self.digest, self.size = stream, hashlib.sha256(), 0

    def read(self, size=-1):
        data = self.stream.read(size)
        self.digest.update(data)
        self.size += len(data)
        return data

def extract(lang, output):
    url = f"https://kaikki.org/{lang}wiktionary/raw-wiktextract-data.jsonl.gz"
    request = urllib.request.Request(url, headers={"User-Agent": "Verse-public-lexical-audit"})
    total = selected = 0
    target = output / (lang + ".jsonl")
    with urllib.request.urlopen(request, timeout=180) as response, target.open("x") as out:
        reader = DigestReader(response)
        with gzip.GzipFile(fileobj=reader) as data:
            for line in data:
                total += 1
                try:
                    row = json.loads(line)
                except ValueError:
                    continue
                word = row.get("word", "")
                if row.get("lang_code") != lang or not word or len(word) > 60:
                    continue
                senses = row.get("senses", [])
                tags = set(row.get("tags", []))
                for sense in senses:
                    tags.update(sense.get("tags", []))
                if not (set("'’‘") & set(word) or tags & TAGS):
                    continue
                ipa = sorted({s["ipa"] for s in row.get("sounds", []) if s.get("ipa")})
                relations = []
                for sense in senses:
                    for kind in ("form_of", "alt_of"):
                        for item in sense.get(kind, []):
                            if item.get("word"):
                                relations.append([kind, item["word"]])
                out.write(json.dumps({"word": word, "pos": row.get("pos"), "tags": sorted(tags),
                                      "ipa": ipa, "relations": relations}, ensure_ascii=False) + "\n")
                selected += 1
    if reader.digest.hexdigest() != SHA[lang]:
        target.unlink()
        raise SystemExit(f"{lang}: upstream changed; pinned snapshot not reproduced")
    manifest = {"url": url, "source_sha256": reader.digest.hexdigest(), "bytes": reader.size,
                "rows": total, "selected": selected,
                "extract_sha256": hashlib.sha256(target.read_bytes()).hexdigest()}
    (output / (lang + "-manifest.json")).write_text(json.dumps(manifest, indent=2))

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="new directory outside the repository")
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    output = args.output.resolve()
    if output == root or root in output.parents:
        parser.error("output must be outside the repository")
    output.mkdir(parents=True, exist_ok=False)
    for language in SHA:
        extract(language, output)
