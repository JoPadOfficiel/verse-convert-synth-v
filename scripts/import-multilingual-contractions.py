#!/usr/bin/env python3
"""Audit pinned Kaikki snapshots against OpenUtau 0.1.569 inventories.

Reads public files only. No app or network dependency. German readings require
an independent match with the pinned native dictionary after apostrophe removal.
"""
import argparse
from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path
import re
import unicodedata
import zipfile
from urllib.parse import quote

ROOT = Path(__file__).resolve().parents[1]
TARGET = ROOT / "src-tauri/src/engine/target"
RAW_SHA = {
    "Spanish": "336903d1290968d77bd361c620d7d799ad7a7a9bc6ad353ec35954f2e15fbe6f",
    "Portuguese": "eae83ef2e7a683d60e4171514704b462be08b706381c4065a326f4dfa3614a64",
    "German": "4fb15662a125085e1eb6b533a210b45edcdffa7b8e72e07634f46e1485e4e715",
}
SNAPSHOT_SHA = {
    "Spanish": "3654f9c509b12e87362b14ad303dc4124b2e6c03e4511af81e55816edc966887",
    "Portuguese": "2fd909416a3f377b68e40f4c275c4f3fff218727e7fe039ab0c8fcb19947eec3",
    "German": "11891357fd1fda41dcd77d7bd376e25f114c168f7baabeeb90ab719f5ae1b78c",
}
NATIVE_SHA = {
    "es": "8ad48d9ca68a14c3ce684011c1a1f79db253dabc69878d75dcd208cbf2adad92",
    "pt": "0b53a47165be26b1186bf30553289e4025d01e5e279f057d94ee0c71b1e8f217",
    "de": "632de5830101038765de92679a3fddfcc216c1ad068ff8df7220c1d44bf811ac",
}
ES = {"tʃ":"ch","t̪":"t","d̪":"d","ɟʝ":"Y","ʝ":"y","ɾ":"r","r":"rr","ɲ":"gn",
      "ʎ":"ll","ɡ":"g","β":"B","ð":"D","ɣ":"G","θ":"z","j":"y","w":"w",
      **{c:c for c in "aeioupbtdkgfslmnnx"}}
PT = {"dʒ":"dZ","tʃ":"tS","ɐ̃":"a~","ẽ":"e~","ĩ":"i~","õ":"o~","ũ":"u~",
      "j̃":"j~","w̃":"w~","ɔ":"O","ɛ":"E","ɡ":"g","ɲ":"J","ʎ":"L","ɾ":"r",
      "ʃ":"S","ʒ":"Z","x":"X", **{c:c for c in "aeiou bdfgklmnp rstvwz".replace(" ","")},"j":"j"}
DE = {"t͡s":"ts","ts":"ts","t͡ʃ":"ch","tʃ":"ch","d͡ʒ":"jh","dʒ":"jh",
      "pf":"pf","aɪ̯":"ay","aɪ":"ay","aʊ̯":"aw","aʊ":"aw","ɔʏ̯":"oy","ɔʏ":"oy",
      "eː":"ee","iː":"iy","uː":"uw","oː":"ooh","øː":"ohh","yː":"ue",
      "ɛː":"eh","aː":"aa","ɐ̯":"ex","ɐ":"ex","ə":"ax","ɪ":"ih","ʊ":"uh",
      "ɔ":"ao","œ":"oe","ø":"oe","ʏ":"yy","y":"ue","i":"iy","u":"uw",
      "e":"ee","o":"ooh","ɛ":"eh","a":"aa","ʁ":"r","ʃ":"sh","ç":"cc","x":"x",
      "ʔ":"q","ŋ":"ng","ɡ":"g","ʒ":"zh","j":"y","z":"z","s":"s",
      **{c:c for c in "pbtdkgfvlmnh"}}
MAP = {"es":ES, "pt":PT, "de":DE}

def sha(path): return hashlib.sha256(path.read_bytes()).hexdigest()

def map_ipa(ipa, lang):
    if not (ipa.startswith("/") and ipa.endswith("/")): return None
    s = ipa[1:-1].replace("ˈ","").replace("ˌ","").replace(".","")
    # Length matters in German. Other languages use the existing inventory.
    if lang != "de": s = s.replace("ː","").replace("̪","")
    mapping = MAP[lang]
    keys = sorted(mapping, key=lambda k: (-len(k), k))
    out = []
    while s:
        k = next((k for k in keys if s.startswith(k)), None)
        if k is None: return None
        out.append(mapping[k]); s = s[len(k):]
    vowels = {"es":set("a e i o u".split()), "pt":set("a a~ e e~ i i~ o o~ u u~ E O".split()),
              "de":set("aa ae ah ao aw ax ay ee eh er ex ih iy oe ohh ooh oy ue uh uw yy".split())}[lang]
    return " ".join(out) if any(p in vowels for p in out) else None

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--source", type=Path, required=True)
    parser.add_argument("--native", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    report = {}
    for lang, name in [("es","Spanish"),("pt","Portuguese"),("de","German")]:
        path = args.source / (name+".jsonl")
        manifest = json.loads((args.source/(name+"-manifest.json")).read_text())
        if manifest["sha256"] != RAW_SHA[name] or sha(path) != SNAPSHOT_SHA[name]:
            raise SystemExit("Kaikki source or snapshot hash mismatch")
        native = args.native / ("g2p-"+lang+".zip")
        if sha(native) != NATIVE_SHA[lang]: raise SystemExit("OpenUtau pack hash mismatch")
        with zipfile.ZipFile(native) as z:
            native_words = defaultdict(set)
            for line in z.read("dict.txt").decode("utf-8-sig").splitlines():
                parts = line.split(maxsplit=1)
                if len(parts) != 2: continue
                key = re.sub(r"\([0-9]+\)$", "", parts[0].lower())
                native_words[key].add(parts[1].strip())
        existing = set()
        files = {"es":["spanish-pronunciation.tsv","spanish-community.tsv"],
                 "pt":["portuguese-pronunciation.tsv","portuguese-community.tsv"], "de":[]}[lang]
        for file in files:
            for line in (TARGET/file).read_text().splitlines():
                if line and not line.startswith("#"): existing.add(line.split("\t")[0])
        groups = defaultdict(list); stats = Counter()
        for line in path.read_text().splitlines():
            x = json.loads(line); stats["rows"] += 1
            if lang == "de" and x["word"] != x["word"].lower():
                stats["capitalized"] += 1
                continue
            word = unicodedata.normalize("NFC",x["word"].lower().replace("’","'"))
            if not re.fullmatch(r"[a-zà-öø-ÿüßäö]+(?:'[a-zà-öø-ÿüßäö]*)?",word): continue
            groups[word].append(x)
        stats["distinct"] = len(groups)
        accepted = {}
        refused = {}
        verified = {}
        for word, rows in sorted(groups.items()):
            was_existing = word in existing
            if was_existing and "'" not in word:
                stats["existing"] += 1; continue
            tags = set().union(*(set(x["tags"]) for x in rows))
            if tags & {"misspelling","obsolete","archaic","proper-noun","Internet","initialism","clipping","humorous","euphemistic"}:
                stats["excluded_tags"] += 1; continue
            eligible_tags = {"contraction","contracted","apocopic"}
            if lang == "pt":
                eligible_tags |= {"informal"} if "'" in word else set()
            if not tags & eligible_tags or not any(x["relations"] for x in rows):
                stats["not_contraction"] += 1; continue
            # A bare German spelling can be an unrelated noun after case folding.
            # Native standard contractions already work without an override.
            if lang == "de" and "'" not in word:
                stats["native_or_ambiguous_spelling"] += 1; continue
            readings = set(); bad = False
            for x in rows:
                ipa = [p for p in x["ipa"] if p.startswith("/") and p.endswith("/")]
                if not ipa: bad=True
                for p in ipa:
                    hint=map_ipa(p,lang)
                    if hint is None: bad=True
                    else: readings.add(hint)
            if bad or len(readings) != 1:
                stats["unmapped_or_ambiguous"] += 1
                if "'" in word: refused[word] = "unmapped_or_ambiguous"
                continue
            hint=next(iter(readings))
            # The pinned OpenUtau dictionary corroborates German symbol choices.
            # Do not infer glottal stops, vowel length or rhotic variants.
            if lang == "de":
                matches = native_words.get(word.replace("'",""),set())
                if hint not in matches or len(matches) != 1:
                    stats["native_unconfirmed"] += 1
                    if "'" in word: refused[word] = "native_unconfirmed"
                    continue
                # The stock G2P alphabet can differ from a bank's aliases.
                # The inspected multilingual bank maps ee to de/eh in its
                # dictionary but does not expose de/ee to manual hints.
                # No bank is selected in Verse, so retain native G2P here.
                verified[word] = {"word":word,"hint":hint,
                    "ipa":sorted({p for x in rows for p in x["ipa"]}),
                    "relations":[r for x in rows for r in x["relations"]],
                    "tags":sorted(tags)}
                refused[word] = "bank_dependent_alias"
                stats["verified_native_fallback"] += 1
                continue
            elif word in native_words and native_words[word] != {hint}:
                stats["native_conflict"] += 1; continue
            accepted[word] = {"word":word,"hint":hint,
                "source_url": "https://en.wiktionary.org/wiki/" + quote(word, safe="") + "#" + name,
                "ipa":sorted({p for x in rows for p in x["ipa"]}),
                "relations": [r for x in rows for r in x["relations"]],
                "tags":sorted(tags)}
            if was_existing: stats["existing_reactivated"] += 1
        stats["accepted"] = len(accepted)
        (args.output/("written-"+lang+".tsv")).write_text(
            "# Kaikki / Wiktionary contributors, CC BY-SA 4.0. See docs/multilingual-contractions.md.\n"
            + "".join(w+"\t"+v["hint"]+"\n" for w,v in accepted.items()))
        (args.output/("evidence-"+lang+".jsonl")).write_text(
            "".join(json.dumps(v,ensure_ascii=False,sort_keys=True)+"\n" for v in accepted.values()))
        (args.output/("refused-"+lang+".tsv")).write_text(
            "# Explicit contraction without a qualified native reading.\n"
            + "".join(w+"\t"+reason+"\n" for w,reason in sorted(refused.items())))
        (args.output/("verified-fallback-"+lang+".jsonl")).write_text(
            "".join(json.dumps(v,ensure_ascii=False,sort_keys=True)+"\n" for v in verified.values()))
        report[lang] = {"counts":dict(stats),"snapshot_sha256":sha(path),"source_sha256":RAW_SHA[name],
                        "native_pack_sha256":NATIVE_SHA[lang]}
    (args.output/"audit.json").write_text(json.dumps(report,indent=2,sort_keys=True)+"\n")
    print(json.dumps(report,indent=2))
if __name__ == "__main__": main()
