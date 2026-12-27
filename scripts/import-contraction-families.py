#!/usr/bin/env python3
"""Build exact written families from public attestation indexes, offline.

Inputs are outputs of the Kaikki example indexer and Lexique 3.83.
No source sentences are stored. Native dictionary readings take precedence.
"""
import argparse
import csv
import hashlib
import json
from pathlib import Path
import re
import sys
import unicodedata

ROOT = Path(__file__).resolve().parents[1]
TARGET = ROOT / "src-tauri/src/engine/target"
LEX_SHA = "637ba37a767a66679c48371d673ece50cbf541b49a4e40e598963d4f3fbce52b"
# Lexique's phon field uses its documented ASCII phoneme inventory.
LEX = dict(zip("pbtdkgfvszSlmnrj", "p b t d k g f v s z sh l m n r y".split()))
LEX.update({"R":"r", "Z":"j", "a":"ah", "i":"ih", "y":"uh", "u":"ou",
            "e":"eh", "E":"ae", "o":"oh", "O":"oo", "2":"ee", "9":"oe",
            "°":"ee", "@":"en", "5":"in", "§":"on", "w":"w", "8":"uy",
            "N":"ng"})

def digest(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()

def native(file):
    result = {}
    for line in (TARGET / file).read_text().splitlines():
        if line and not line.startswith("#"):
            fields = line.split("\t")
            if len(fields) >= 2:
                result.setdefault(fields[0], fields[1])
    return result

def lexical_phones(s):
    if any(c not in LEX for c in s):
        return None
    return " ".join("fr/" + LEX[c] for c in s)

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--lexique", type=Path, required=True)
    parser.add_argument("--fr", type=Path, required=True)
    parser.add_argument("--en", type=Path, required=True)
    parser.add_argument("--en-entries", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    expected = [(args.lexique, LEX_SHA),
                (args.fr, "ffda2c886fb513b8e74aef842ab200930dbbaaeeec3ede240f487e256bb5d815"),
                (args.en, "9b0ff9586fa1dde359e643add82504fb80d3f95e1f46163fd1f6b6ca0429c5a5"),
                (args.en_entries, "af62339b795e9b2923019111c914dfe84cc8828e88cbd22b2ef640480835e0ce")]
    if any(digest(path) != sha for path, sha in expected):
        raise SystemExit("Public input SHA-256 mismatch")
    args.output.mkdir(parents=True, exist_ok=True)
    fr = native("french-community.tsv")
    fr.update(native("french-lexicon.tsv"))
    en = native("english-lexicon.tsv")
    en_variants = {}
    for line in (TARGET / "english-lexicon.tsv").read_text().splitlines():
        if line and not line.startswith("#"):
            key, hint, *_ = line.split("\t")
            key = re.sub(r"\([0-9]+\)$", "", key)
            en_variants.setdefault(key, set()).add(hint)
    verbs = {}
    lexemes = {}
    with args.lexique.open(encoding="utf-8-sig") as file:
        for row in csv.DictReader(file, delimiter="\t"):
            hint = lexical_phones(row["phon"])
            if hint:
                lexemes.setdefault(row["ortho"].lower(), set()).add((row["phon"], hint))
                if row["cgram"] in {"VER", "AUX"}:
                    verbs.setdefault(row["ortho"].lower(), set()).add(hint)
    counts, output = {}, {}
    protected = {}
    protected_en = {}
    # Protect the full spellings behind the independently audited entries too.
    for language, dictionary, output in [("fr", fr, protected), ("en", en, protected_en)]:
        evidence = ROOT / "docs/written-contractions" / ("written-" + language + "-evidence.jsonl")
        for line in evidence.read_text().splitlines():
            row = json.loads(line)
            for source in row["sources"]:
                for _, full in source["relations"]:
                    full = unicodedata.normalize("NFC", full.lower().replace("’", "'"))
                    if full in dictionary:
                        output[full] = dictionary[full]
    for lang, path, dictionary in [("fr", args.fr, fr), ("en", args.en, en)]:
        accepted = {}
        written = {l.split("\t")[0] for l in (TARGET / ("written-" + lang + ".tsv")).read_text().splitlines()
                   if l and not l.startswith("#")}
        stats = {"candidates": 0, "existing": 0, "reactivated": 0, "unsupported": 0, "new": 0}
        rows = [json.loads(line) for line in path.read_text().splitlines()]
        if lang == "en":
            for line in args.en_entries.read_text().splitlines():
                entry = json.loads(line)
                if re.fullmatch(r"[a-z]{2,}in'", entry["word"]) and any(
                    set(entry["tags"]) & {"pronunciation-spelling", "contraction", "colloquial"}
                    for _ in [0]
                ):
                    rows.append({"word": entry["word"], "pages": [entry["word"]]})
        unique = {row["word"]: row for row in rows}
        for row in unique.values():
            word = unicodedata.normalize("NFC", row["word"].lower().replace("’", "'"))
            stats["candidates"] += 1
            if lang == "en" and re.fullmatch(r"[a-z]{2,}in'", word):
                stem = (word[:-1] + "g")[:-3]
                ambiguous = {"bow", "wind", "read", "tear", "lead", "live", "close",
                             "use", "record", "present", "object", "desert", "content",
                             "minute", "bass", "wound", "row", "sow"}
                if stem in ambiguous or stem + "e" in ambiguous:
                    stats["ambiguous_base"] = stats.get("ambiguous_base", 0) + 1
                    continue
            if word in dictionary or word in written:
                stats["existing"] += 1
                if lang == "en" and re.fullmatch(r"[a-z]{2,}in'", word) and word in dictionary and len(en_variants.get(word, set())) == 1:
                    accepted[word] = {"word":word, "hint":dictionary[word],
                                      "family":"native_ing", "source_pages":row["pages"]}
                    stats["reactivated"] += 1
                    protected_en[word[:-1] + "g"] = en.get(word[:-1] + "g", "")
                continue
            hint = None
            family = "prefix" if lang == "fr" else "ing"
            if lang == "fr" and word.count("'") == 1 and word not in {"s'rait", "r'gardes", "maint'nant", "p'tit", "p'tits", "p'tite", "p'tites"}:
                left, right = word.split("'")
                full = left + "e" + right
                # A single written e and a single Lexique schwa must
                # correspond to the same full native reading.
                entries = lexemes.get(full, set())
                if (left and right and len(entries) == 1 and full in fr
                    and word not in {"comm'"}):
                    phon, native_hint = next(iter(entries))
                    if phon.count("°") == 1 and native_hint == fr[full]:
                        reduced = lexical_phones(phon.replace("°", "", 1))
                        if reduced and reduced != native_hint:
                            hint = reduced
                            family = "internal_e"
            if lang == "fr" and hint is None:
                match = re.fullmatch(r"(j|t|c|m|s|qu)'([a-zà-öø-ÿœ]+)", word)
                if match:
                    prefix, verb = match.groups()
                    if verb[0] in "aeiouyàâéèêëîïôùûüœh":
                        stats["unsupported"] += 1
                        continue
                    # These source words can assimilate in several ways.
                    if verb not in {"suis", "sais", "savais", "savait", "serais", "serait"}:
                        native_hint = dictionary.get(verb)
                        if native_hint and verbs.get(verb) == {native_hint}:
                            first = native_hint.split()[0]
                            initial = first.split("/")[-1]
                            phone = {"t":"t", "c":"s", "m":"m", "s":"s", "qu":"k"}.get(prefix)
                            if prefix == "j":
                                if initial in {"v","b","d","g","m","n","l","r","y","w"}:
                                    phone = "j"
                                elif initial in {"p","t","k","f"}:
                                    phone = "sh"
                            # A vowel or h onset belongs to existing elision rules.
                            if phone and phone != initial and initial in {"p","t","k","f","v","b","d","g","z","m","n","l","r","j","y","w","s","sh"}:
                                hint = "fr/" + phone + " " + native_hint
            elif lang == "en" and re.fullmatch(r"[a-z]{2,}in'", word):
                base = word[:-1] + "g"
                base_hint = dictionary.get(base, "")
                variants = en_variants.get(base, set())
                normalized = {v.removesuffix("en/ng") + "en/n" if v.endswith("en/ih en/ng") else v
                              for v in variants}
                if len(normalized) == 1 and base_hint.endswith("en/ih en/ng"):
                    hint = base_hint.removesuffix("en/ng") + "en/n"
            if hint is None:
                stats["unsupported"] += 1
                continue
            base = (word[:-1] + "g") if lang == "en" else (
                word.replace("'", "e") if family == "internal_e" else word.split("'")[-1])
            if lang == "fr" and family == "internal_e":
                full = word.replace("'", "e")
                protected[full] = fr[full]
            if lang == "en":
                protected_en[base] = en[base]
            accepted[word] = {"word":word, "hint":hint, "family":family, "base":base,
                              "source_pages":row["pages"]}
            stats["new"] += 1
        counts[lang] = dict(stats, extract_sha256=digest(path))
        if lang == "en":
            counts[lang]["entry_sha256"] = digest(args.en_entries)
        (args.output / ("families-" + lang + ".tsv")).write_text(
            "# Wiktionary contributors, CC BY-SA 4.0; Lexique 3.83, CC BY-SA 4.0 (French).\n"
            "# Exact attested spellings; see docs/written-contractions.\n"
            + "".join(w + "\t" + v["hint"] + "\n" for w,v in sorted(accepted.items())))
        (args.output / ("families-" + lang + "-evidence.jsonl")).write_text(
            "".join(json.dumps(v, ensure_ascii=False, sort_keys=True) + "\n" for _,v in sorted(accepted.items())))
    (args.output / "protected-full-fr.tsv").write_text(
        "# Full native French readings protected from automatic schwa deletion.\n"
        + "".join(w + "\t" + h + "\n" for w, h in sorted(protected.items())))
    (args.output / "protected-full-en.tsv").write_text(
        "# Full native English readings protected from automatic reductions.\n"
        + "".join(w + "\t" + h + "\n" for w, h in sorted(protected_en.items()) if h))
    (args.output / "families-audit.json").write_text(json.dumps(counts, indent=2, sort_keys=True) + "\n")
    print(json.dumps(counts, indent=2, sort_keys=True))

if __name__ == "__main__":
    main()
