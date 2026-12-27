#!/usr/bin/env python3
"""Build a conservative written-form index from local Kaikki candidate snapshots.

No network access. The acquisition script and source hashes are documented in
docs/written-contractions.md. Each accepted spelling must have an explicit
source relation, a pronunciation spelling or contraction tag, and one fully
representable phonemic reading. Existing dictionary keys always win.
"""
import argparse
from collections import defaultdict, Counter
import hashlib
import json
from pathlib import Path
import re
import unicodedata

ROOT = Path(__file__).resolve().parents[1]
FR = {
    "ɑ̃": "en", "ɛ̃": "in", "œ̃": "in", "ɔ̃": "on",
    "ʃ": "sh", "ʒ": "j", "ʁ": "r", "ɡ": "g", "ɲ": "n y", "ɥ": "uy",
    "ə": "ee", "ø": "ee", "e": "eh", "ɛ": "ae", "a": "ah", "ɑ": "ah",
    "i": "ih", "y": "uh", "u": "ou", "o": "oh", "ɔ": "oo", "œ": "oe",
    **{c: c for c in "pbtdkgfsvzlmnrwj"},
}
EN = {
    "t͡ʃ": "ch", "d͡ʒ": "jh", "tʃ": "ch", "dʒ": "jh",
    "aɪ": "ay", "aʊ": "aw", "eɪ": "ey", "oʊ": "ow", "ɔɪ": "oy",
    "ɝ": "er", "ɚ": "er", "ɹ": "r", "ɡ": "g", "ŋ": "ng",
    "θ": "th", "ð": "dh", "ʃ": "sh", "ʒ": "zh", "ʌ": "ah", "ə": "ah",
    "æ": "ae", "ɛ": "eh", "ɪ": "ih", "i": "iy", "ʊ": "uh", "u": "uw",
    "ɑ": "aa", "ɔ": "ao", **{c: c for c in "pbtdkgfvszlmnrwjh"},
}
EN["j"] = "y"
EN["h"] = "hh"
FR["j"] = "y"
VOWELS = {"fr": set("ah eh ae ee oe ih oh oo ou uh en in on".split()),
          "en": set("aa ae ah ao aw ay eh er ey ih iy ow oy uh uw".split())}
TAGS = {"contraction", "contracted", "pronunciation-spelling", "eye-dialect"}
FAMILIAR = {"familiar", "colloquial", "informal", "poetic", "slang"}

BAD = {"misspelling", "proper-noun", "initialism", "acronym", "abbreviation",
       "ellipsis", "clipping", "obsolete", "nonstandard-spelling"}
KEY = re.compile(r"[a-zà-öø-ÿœæ]+(?:'[a-zà-öø-ÿœæ]+)*\Z")

def canonical(s):
    return unicodedata.normalize("NFC", s.lower().replace("’", "'"))

def convert(ipa, lang):
    if not (ipa.startswith("/") and ipa.endswith("/")):
        return None
    s = ipa[1:-1].replace("ˈ", "").replace("ˌ", "").replace(".", "").replace("ː", "")
    if lang == "fr":
        # The source uses ‿ between segments inside a written token.
        s = s.replace("‿", "")
    mapping = FR if lang == "fr" else EN
    keys = sorted(mapping, key=lambda x: (-len(x), x))
    phones = []
    while s:
        k = next((k for k in keys if s.startswith(k)), None)
        if k is None:
            return None
        phones.extend(lang + "/" + p for p in mapping[k].split())
        s = s[len(k):]
    if not any(p.split("/")[1] in VOWELS[lang] for p in phones):
        return None
    return " ".join(phones)

def existing(lang):
    files = ["french-lexicon.tsv", "french-community.tsv"] if lang == "fr" else ["english-lexicon.tsv"]
    base = ROOT / "src-tauri/src/engine/target"
    return {line.split("\t")[0] for f in files for line in (base / f).read_text().splitlines()
            if line and not line.startswith("#")}

def old_hints(lang):
    files = ["french-lexicon.tsv", "french-community.tsv"] if lang == "fr" else ["english-lexicon.tsv"]
    base = ROOT / "src-tauri/src/engine/target"
    result = {}
    for file in files:
        for line in (base / file).read_text().splitlines():
            if line and not line.startswith("#"):
                fields = line.split("\t")
                if len(fields) >= 2:
                    result.setdefault(fields[0], fields[1])
    return result

def nuclei(hint, lang):
    return sum(phone.split("/")[-1] in VOWELS[lang] for phone in hint.split())

def reduced_against_source(word, rows, hint, lang, old):
    for row in rows:
        for _, full in row["relations"]:
            keys = canonical(full).split()
            if keys and all(k in old for k in keys):
                if nuclei(hint, lang) < sum(nuclei(old[k], lang) for k in keys):
                    return True
    return False

def native_variants(lang):
    files = ["french-lexicon.tsv", "french-community.tsv"] if lang == "fr" else ["english-lexicon.tsv"]
    result = defaultdict(set)
    base = ROOT / "src-tauri/src/engine/target"
    for file in files:
        for line in (base / file).read_text().splitlines():
            if not line or line.startswith("#"):
                continue
            fields = line.split("\t")
            if len(fields) >= 2:
                key = re.sub(r"\([0-9]+\)$", "", fields[0])
                result[key].add(fields[1])
    return result

def attested_schwa_variant(word, rows, variants, lang):
    # A source relation proves the written contraction. Require the spelling
    # to replace exactly one written vowel with the apostrophe. The pinned
    # native dictionary must independently attest exactly one reduced reading.
    if word.count("'") != 1:
        return None
    left, right = word.split("'")
    if not left or not right:
        return None
    answers = set()
    for row in rows:
        for kind, full in row["relations"]:
            full = canonical(full)
            if kind not in {"alt_of", "form_of"}:
                continue
            for vowel in "aeiouyéèêàâîôû":
                if full != left + vowel + right:
                    continue
                hints = variants.get(full, set())
                for base in hints:
                    tokens = base.split()
                    for i, phone in enumerate(tokens):
                        if phone != ("fr/ee" if lang == "fr" else "en/ah"):
                            continue
                        reduced = " ".join(tokens[:i] + tokens[i+1:])
                        if reduced in hints and nuclei(reduced, lang) == nuclei(base, lang) - 1:
                            answers.add(reduced)
    return next(iter(answers)) if len(answers) == 1 else None

def proven_written_form(word, rows, hint, lang, variants):
    # A phonetic respelling alone can represent an accent or a speech
    # impediment. Require a multiword contraction or a literal vowel omission
    # independently corroborated by the native dictionary.
    for row in rows:
        tags = set(row["tags"])
        for _, full in row["relations"]:
            full = canonical(full)
            if (tags & {"contraction", "contracted"} and len(full.split()) >= 2
                and not full.startswith("representing ")):
                return True
            if word.count("'") != 1:
                continue
            left, right = word.split("'")
            if not any(full == left + vowel + right for vowel in "aeiouyéèêàâîôû"):
                continue
            for base in variants.get(full, set()):
                tokens = base.split()
                for i, phone in enumerate(tokens):
                    if phone.split("/")[-1] in VOWELS[lang] and " ".join(tokens[:i] + tokens[i+1:]) == hint:
                        return True
    return False

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--fr", type=Path, action="append", required=True)
    parser.add_argument("--en", type=Path, action="append", required=True)
    parser.add_argument("--output", type=Path, required=True, help="New or staging directory")
    args = parser.parse_args()
    expected = {
        "fr": ["9b39afb635fcef1775bf54c00b991fa9a02949bb0aca8144d9777debb92ef291",
               "e59f1fd9b595cba95a1bd6927f2ab7981e1345d18f26f08b37e81946a862cfac"],
        "en": ["af62339b795e9b2923019111c914dfe84cc8828e88cbd22b2ef640480835e0ce"],
    }
    for language in ("fr", "en"):
        hashes = [hashlib.sha256(p.read_bytes()).hexdigest() for p in getattr(args, language)]
        if hashes != expected[language]:
            raise SystemExit("Public input SHA-256 mismatch: " + language)
    args.output.mkdir(parents=True, exist_ok=True)
    report = {}
    for lang in ("fr", "en"):
        paths = getattr(args, lang)
        old = existing(lang)
        if lang == "fr":
            old.update({"p'tit", "p'tits", "p'tite", "p'tites", "maint'nant"})
        else:
            old.add("ev'ry")
        old_readings = old_hints(lang)
        variants = native_variants(lang)
        candidates = defaultdict(list)
        counts = Counter()
        hashes = []
        for path in paths:
            hashes.append(hashlib.sha256(path.read_bytes()).hexdigest())
            for line in path.read_text().splitlines():
                x = json.loads(line)
                word = canonical(x["word"])
                counts["rows"] += 1
                if not KEY.fullmatch(word):
                    counts["non_word"] += 1
                    continue
                x["_snapshot"] = len(hashes) - 1
                candidates[word].append(x)
        counts["distinct"] = len(candidates)
        accepted = []
        for word, rows in sorted(candidates.items()):
            if word in old or re.sub(r"\([0-9]+\)$", "", word) in old:
                counts["existing"] += 1
                continue
            # Ordinary French elisions are already handled by the native
            # lexical policy. They do not prove an informal reduction.
            if lang == "fr" and "'" in word:
                prefix, _, suffix = word.partition("'")
                if prefix in {"l", "d", "j", "t", "m", "n", "s", "c", "qu", "jusqu", "lorsqu", "puisqu"} and suffix in old:
                    counts["ordinary_elision"] += 1
                    continue
            # Exclude phonetic respellings of a single uncontracted word
            # unless the spelling itself marks an omission.
            if not any("'" in word or " " in str(rel[1]) for row in rows for rel in row["relations"]):
                counts["not_reduction"] += 1
                continue
            if lang == "en" and word.endswith("'s"):
                counts["possessive_or_ambiguous"] += 1
                continue
            if word.count("'") > 1 or word in {"s'rait", "r'gardes", "comm'"}:
                counts["protected_counterexample"] += 1
                continue
            def explicit(x):
                tags = set(x["tags"])
                return bool((tags & TAGS and (x["relations"] or x.get("pos") == "contraction"))
                    or ("'" in word and
                        ((lang == "fr" and x["ipa"] and set(x["tags"]) & FAMILIAR)
                         or any(r[0] in {"alt_of", "form_of"} for r in x["relations"]))))
            if not any(explicit(x) for x in rows) or any(set(x["tags"]) & BAD for x in rows):
                counts["not_explicit"] += 1
                continue
            readings = set()
            invalid = False
            for row in rows:
                phonemic = [s for s in row["ipa"] if s.startswith("/") and s.endswith("/")]
                if lang == "fr":
                    phonemic += ["/" + s[1:-1] + "/" for s in row["ipa"]
                                 if s.startswith(chr(92)) and s.endswith(chr(92))]
                if not phonemic:
                    if row["ipa"]:
                        invalid = True
                    continue
                for ipa in phonemic:
                    hint = convert(ipa, lang)
                    if hint is None:
                        invalid = True
                    else:
                        readings.add(hint)
            if invalid or len(readings) != 1:
                # Missing IPA may be filled only from an independently
                # attested native variant. Conflicting IPA is never replaced.
                fallback = (attested_schwa_variant(word, rows, variants, lang)
                            if not readings else None)
                if fallback is None:
                    counts["unmapped_or_ambiguous"] += 1
                    continue
                readings = {fallback}
                counts["native_variant"] += 1
            hint = next(iter(readings))
            explicit_contraction = any(explicit(x) and
                set(x["tags"]) & {"contraction", "contracted"}
                for x in rows)
            if not explicit_contraction and not reduced_against_source(word, rows, hint, lang, old_readings):
                counts["no_proven_reduction"] += 1
                continue
            if not proven_written_form(word, rows, hint, lang, variants):
                counts["no_proven_reduction"] += 1
                continue
            accepted.append((word, hint))
        # Source-attested French plural forms can reuse a contracted
        # reading only when the full singular and plural share that reading
        # in the pinned native dictionary. No spelling is synthesized.
        if lang == "fr":
            accepted_map = dict(accepted)
            for word, rows in sorted(candidates.items()):
                if word in old or word in accepted_map or not KEY.fullmatch(word):
                    continue
                if word.count("'") != 1 or word in {"s'rait", "r'gardes", "comm'"}:
                    continue
                if not all("plural" in x["tags"] for x in rows):
                    continue
                bases = {canonical(full) for x in rows for kind, full in x["relations"]
                         if kind == "form_of"}
                if len(bases) != 1:
                    continue
                base = next(iter(bases))
                if word != base + "s" or base not in accepted_map:
                    continue
                # Require a full-form relation on the base, and independently
                # attested homophony in the existing French dictionary.
                fulls = {canonical(full) for x in candidates[base]
                         for kind, full in x["relations"] if kind == "alt_of"}
                if not any(full in variants and full + "s" in variants
                           and variants[full] & variants[full + "s"] for full in fulls):
                    continue
                accepted_map[word] = accepted_map[base]
                counts["attested_plural"] += 1
            accepted = sorted(accepted_map.items())
        # Keep a word-level attribution ledger, including the source spellings,
        # relations and transcriptions used for each accepted reading.
        with (args.output / ("written-" + lang + "-evidence.jsonl")).open("w") as evidence:
            for word, hint in accepted:
                evidence.write(json.dumps({"word": word, "hint": hint, "sources": [
                    {"snapshot": x["_snapshot"], "ipa": x["ipa"], "relations": x["relations"], "tags": x["tags"]}
                    for x in candidates[word]
                ]}, ensure_ascii=False, sort_keys=True) + "\n")
        counts["new"] = len(accepted)
        (args.output / ("written-" + lang + ".tsv")).write_text(
            "# Kaikki / Wiktionary contributors, CC BY-SA 4.0. See docs/written-contractions.md.\n"
            "# Exact spelling and mapped native phones. No inferred reductions.\n"
            + "".join(w + "\t" + h + "\n" for w, h in accepted))
        report[lang] = {"source_sha256": hashes, "counts": dict(counts)}
    (args.output / "written-audit.json").write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    print(json.dumps(report, indent=2, sort_keys=True))

if __name__ == "__main__":
    main()
