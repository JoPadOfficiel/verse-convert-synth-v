#!/usr/bin/env python3
"""Compare local Wiktionary editions with Verse's existing pronunciation evidence.

All inputs are public, pinned development files. No runtime network access.
"""
import argparse
from collections import Counter, defaultdict
import csv
import hashlib
import importlib.util
import json
from pathlib import Path
import re
import unicodedata
import zipfile

ROOT = Path(__file__).resolve().parents[1]
TARGET = ROOT / "src-tauri/src/engine/target"
SPEC = importlib.util.spec_from_file_location("prior_import", ROOT / "scripts/import-multilingual-contractions.py")
M = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(M)
LOCAL_SHA = {
    "es": "826faedb79d4d0b14a0c2b3f8e203ae63871f38f8688fff9f05dce83cc7182b6",
    "pt": "123f2019a4688fca23ae35c7a8b8239488bbf453b030c55963a6e7adf450fd4f",
    "de": "f0149e431392fba2902e265dc921abdfbe3d7acbfb1408cd11b48c795d59cad2",
}
RAW_SHA = {
    "es": "8ca3155e8ecd0f421c1787677e25f5b00b15172c275741f11a71547de2d6df88",
    "pt": "6dd2c2617a625e0eb4dff2acb5973039bf1a10a0197d443c5831481ea9710c43",
    "de": "509e57bd4a92ae2ff7723634bb38d988d3ca86f7d490495b9ffe241aed27a474",
}
GERMAN_IPA_SHA = "fbe9e3370cd711a4feb9211987483d0ec55b776a2101170f3ff9aa5b729dbae2"
PT_LEX_SHA = "279e990c7f21794292f9c7334dac33d392cdc0a7f3ecd142768aeb35c3abb20d"
def sha(p): return hashlib.sha256(p.read_bytes()).hexdigest()
def key(s): return unicodedata.normalize("NFC", s.lower().replace("’", "'"))
def bank_qualification(probe, word, hint):
    entry = probe.get(word)
    if not entry or entry.get("native_reference") != hint:
        return None
    reason = entry.get("reason")
    language = entry.get("language")
    if language not in {"es", "pt", "de"} or not entry.get("observed"):
        return None
    # Aliases observed in the qualified local bank. New aliases require a
    # reviewed mapping and a fresh native render, never a guessed fallback.
    aliases = {"es": {}, "pt": {"e~": "en"},
               "de": {"ih": "i", "cc": "ch", "eh": "e", "aa": "a", "x": "xh", "ax": "ex"}}[language]
    expected = " ".join(language + "/" + aliases.get(phone, phone) for phone in hint.split())
    matches = entry["observed"] == expected
    if reason in {"explicit_hint", "bank_dependent_alias"} and matches:
        return reason
    if reason == "native_output_mismatch" and not matches:
        return reason
    return None
def unaccent(s):
    return "".join(c for c in unicodedata.normalize("NFD", s) if not unicodedata.combining(c))
def source_phones(value, lang):
    # Local editions often publish broad IPA in brackets. Accept only the
    # supported segment inventory, without deleting phonetic distinctions.
    if value.startswith("[") and value.endswith("]"):
        value = "/" + value[1:-1] + "/"
    value = value.replace("̪", "").replace("̞", "").replace("̯", "")
    if lang == "pt": value = value.replace("'","ˈ")
    return M.map_ipa(value, lang)

def native_mfa(lang):
    file = {"es":"spanish-pronunciation.tsv","pt":"portuguese-pronunciation.tsv"}[lang]
    mappings = {
        "es": {"a":"a","e":"e","i":"i","o":"o","u":"u","b":"b","β":"B",
               "d̪":"d","ð":"D","ɡ":"g","ɣ":"G","ɾ":"r","r":"rr","ɲ":"gn",
               "ʎ":"ll","ʝ":"y","ɟʝ":"Y","θ":"z","j":"y","w":"w",
               **{c:c for c in "pfskxlmnt"},"tʃ":"ch","t̪":"t"},
        "pt": {"a":"a","e":"e","i":"i","o":"o","u":"u","ɛ":"E","ɔ":"O",
               "ẽ":"e~","ĩ":"i~","õ":"o~","ũ":"u~","ɐ̃":"a~","ɾ":"r","ɡ":"g",
               "ʃ":"S","ʒ":"Z","ɲ":"J","ʎ":"L","x":"X","tʃ":"tS","dʒ":"dZ",
               "j̃":"j~","w̃":"w~",**{c:c for c in "pbtdkgfsvzlm nryw j".replace(" ","")}}
    }[lang]
    result = defaultdict(set)
    for line in (TARGET/file).read_text().splitlines():
        if line.startswith("#") or not line: continue
        w, dialect, phones = line.split("\t")
        seq = phones.split()
        if all(p in mappings for p in seq):
            result[key(w)].add(" ".join(mappings[p] for p in seq))
    return result

def native_resolution(lang):
    # Mirror the strict MFA mappings in diffsinger.rs. Keep unsupported
    # readings in the result: one valid dialect does not resolve a conflict.
    es = {"a":"a","b":"b","β":"B","d̪":"d","ð":"D","e":"e","f":"f",
          "ɡ":"g","ɣ":"G","i":"i","k":"k","l":"l","m":"m","n":"n",
          "o":"o","p":"p","r":"rr","ɾ":"r","s":"s","tʃ":"ch","t̪":"t",
          "u":"u","x":"x","ɲ":"gn","ʎ":"ll","ʝ":"y","ɟʝ":"Y","θ":"z"}
    pt = {"a":"a","b":"b","d":"d","dʒ":"dZ","e":"e","ẽ":"e~","f":"f",
          "i":"i","ĩ":"i~","j":"j","j̃":"j~","k":"k","l":"l","m":"m",
          "n":"n","o":"o","õ":"o~","p":"p","s":"s","t":"t","tʃ":"tS",
          "u":"u","ũ":"u~","v":"v","w":"w","w̃":"w~","x":"X","z":"z",
          "ɐ̃":"a~","ɔ":"O","ɛ":"E","ɡ":"g","ɲ":"J","ɾ":"r","ʃ":"S",
          "ʎ":"L","ʒ":"Z"}
    readings = defaultdict(set)
    for line in (TARGET / {"es":"spanish-pronunciation.tsv","pt":"portuguese-pronunciation.tsv"}[lang]).read_text().splitlines():
        if not line or line.startswith("#"): continue
        word, _, phones = line.split("\t")
        seq = phones.split(); result = []
        for i, phone in enumerate(seq):
            if lang == "es" and phone in {"j","w"}:
                onset = i+1 < len(seq) and seq[i+1] in set("a e i o u ã ẽ ĩ õ ũ".split())
                result.append(({"j":"y","w":"w"} if onset else {"j":"I","w":"U"})[phone])
            else: result.append((es if lang == "es" else pt).get(phone))
        readings[key(word)].add(None if None in result else " ".join(result))
    return {word: ("exact" if len(values) == 1 and None not in values else "unresolved")
            for word, values in readings.items()}

def main():
    p=argparse.ArgumentParser()
    p.add_argument("--source",type=Path,required=True)
    p.add_argument("--prior-pt",type=Path,required=True)
    p.add_argument("--native",type=Path,required=True)
    p.add_argument("--german-ipa",type=Path,required=True)
    p.add_argument("--pt-lex",type=Path,required=True)
    p.add_argument("--output",type=Path,required=True)
    a=p.parse_args()
    if sha(a.prior_pt) != "2fd909416a3f377b68e40f4c275c4f3fff218727e7fe039ab0c8fcb19947eec3":
        raise SystemExit("English edition Portuguese snapshot mismatch")
    if sha(a.german_ipa) != GERMAN_IPA_SHA or sha(a.pt_lex) != PT_LEX_SHA:
        raise SystemExit("Independent lexicon hash mismatch")
    german_ipa = defaultdict(set)
    with a.german_ipa.open(newline="") as f:
        for row in csv.reader(f):
            if len(row) == 2:
                german_ipa[key(row[0])].add(row[1])
    # The manually revised European Portuguese lexicon is corroboration,
    # not a source of new spellings or a Brazil/Portugal dialect selector.
    pt_lex = {}
    for line in a.pt_lex.read_text().splitlines():
        fields = line.split(maxsplit=1)
        if len(fields) == 2: pt_lex[key(fields[0])] = fields[1]
    probe = json.loads((ROOT / "docs/local-contractions/native-bank-probe.json").read_text())
    a.output.mkdir(parents=True,exist_ok=True)
    report={}
    for lang in ("es","pt","de"):
        if lang in {"es", "pt"}:
            MFA = native_mfa(lang)
            resolution = native_resolution(lang)
        path=a.source/(lang+".jsonl")
        manifest=json.loads((a.source/(lang+"-manifest.json")).read_text())
        if sha(path) != LOCAL_SHA[lang] or manifest["extract_sha256"] != LOCAL_SHA[lang] or manifest["source_sha256"] != RAW_SHA[lang]:
            raise SystemExit("Local edition hash mismatch: "+lang)
        pack=a.native/("g2p-"+lang+".zip")
        if sha(pack) != M.NATIVE_SHA[lang]: raise SystemExit("Native pack hash mismatch")
        with zipfile.ZipFile(pack) as z:
            native=defaultdict(set)
            for l in z.read("dict.txt").decode("utf-8-sig").splitlines():
                parts=l.split(maxsplit=1)
                if len(parts)==2: native[re.sub(r"\([0-9]+\)$","",key(parts[0]))].add(parts[1])
        old={l.split("\t")[0] for l in (TARGET/("written-"+lang+".tsv")).read_text().splitlines()
             if l and not l.startswith("#")}
        prior_refused={l.split("\t")[0] for l in (TARGET/("refused-"+lang+".tsv")).read_text().splitlines()
                       if l and not l.startswith("#")}
        groups=defaultdict(list);counts=Counter()
        for line in path.read_text().splitlines():
            x=json.loads(line);counts["records"]+=1
            if lang=="de" and x["word"] != x["word"].lower(): continue
            word=key(x["word"])
            if re.fullmatch(r"[a-zà-öø-ÿüßäö]+(?:'[a-zà-öø-ÿüßäö]*)?| '[a-zà-öø-ÿüßäö]+",word):
                groups[word].append(x)
            elif re.fullmatch(r"'[a-zà-öø-ÿüßäö]+",word):
                groups[word].append(x)
        counts["distinct"]=len(groups)
        accepted={};fallback={};already={}
        for word,rows in sorted(groups.items()):
            if word in old: counts["prior_index"]+=1;continue
            if lang in {"es","pt"} and word in MFA:
                counts["native_inventory_present"]+=1
                continue
            tags=set().union(*(set(x["tags"]) for x in rows))
            if tags & {"genitive","proper-noun","noun","phrase","morpheme","misspelling","archaic","obsolete"}:
                counts["excluded_tags"]+=1;continue
            ipa={s for x in rows for s in x["ipa"]}
            if not ipa:counts["no_ipa"]+=1;continue
            mapped={source_phones(s,lang) for s in ipa}
            if None in mapped or len(mapped)!=1:counts["unmapped_or_ambiguous"]+=1;continue
            hint=next(iter(mapped))
            if lang=="de":
                if "'" not in word:continue
                match=native.get(word.replace("'",""),set())
                candidates={hint}
                if hint.split()[0] in {"aa","ae","ah","ao","aw","ax","ay","ee","eh","er","ex","ih","iy","oe","ohh","ooh","oy","ue","uh","uw","yy"}:
                    candidates.add("q "+hint)
                exact=match & candidates
                if len(match)!=1 or len(exact)!=1:counts["native_unconfirmed"]+=1;continue
                reason = bank_qualification(probe, word, next(iter(exact)))
                if reason not in {"bank_dependent_alias", "native_output_mismatch"}:
                    counts["native_unconfirmed"] += 1
                    continue
                corroboration = sorted(p for p in german_ipa.get(word.replace("'", ""), set())
                                       if source_phones(p, lang) == hint)
                fallback[word]={"word":word,"source_ipa":sorted(ipa),"native_reference":next(iter(exact)),
                    "reason":reason,"github_ipa":corroboration,
                    "source_url":"https://de.wiktionary.org/wiki/"+word.replace("'","%27"),
                    "previously_refused":word in prior_refused}
                if reason == "bank_dependent_alias":
                    counts["native_fallback"]+=1
                    if word in prior_refused: counts["reactivated_fallback"]+=1
                else: counts["native_output_mismatch"] += 1
                continue
            # A written Spanish d-elision must match an independently
            # attested native full word with precisely that d removed.
            if lang=="es" and word.count("'")==1 and word[0]!="'" and not word.endswith("'"):
                full=unaccent(word.replace("'","d"))
                full_readings=MFA.get(full,set())
                if not any(" ".join(p for j,p in enumerate(h.split()) if j!=i)==hint
                    for h in full_readings for i,p in enumerate(h.split()) if p in {"d","D"}):
                    counts["no_native_base_match"]+=1;continue
                base=full
            else:
                counts["not_proven"]+=1;continue
            if bank_qualification(probe, word, hint) != "explicit_hint":
                counts["bank_unconfirmed"] += 1
                continue
            accepted[word]={"word":word,"hint":hint,"base":base,"source_ipa":sorted(ipa),
                "source_url":"https://es.wiktionary.org/wiki/"+word.replace("'","%27")}
        if lang=="pt":
            # The English edition supplies explicit phonemic readings and
            # relations for these Portuguese spellings. Require a matching
            # suffix in a native reading of the attested full form.
            for line in a.prior_pt.read_text().splitlines():
                x=json.loads(line);word=key(x["word"])
                if word in old or word in MFA or word in accepted or not re.fullmatch(r"[a-zà-öø-ÿ]+",word):continue
                if set(x["tags"]) & {"misspelling","archaic","obsolete","proper-noun"}:continue
                fulls=[key(v) for kind,v in x["relations"] if kind=="alt_of"]
                if word=="brigado":fulls.append("obrigado") # Independently documented clipping.
                if not fulls or not any(word!=f and f.endswith(word) for f in fulls):continue
                mapped={source_phones(s,lang) for s in x["ipa"] if s.startswith("/") and s.endswith("/")}
                if None in mapped or len(mapped)!=1:continue
                hint=next(iter(mapped)); tokens=hint.split()
                bases=[f for f in fulls if any(h.split()[-len(tokens):]==tokens and len(h.split())>len(tokens)
                            for h in MFA.get(f,set()))]
                if not bases:continue
                entry={"word":word,"hint":hint,"base":sorted(set(bases)),
                    "source_ipa":x["ipa"],"source_url":"https://en.wiktionary.org/wiki/"+word+"#Portuguese"}
                qualification = bank_qualification(probe, word, hint)
                if qualification == "bank_dependent_alias":
                    entry["reason"] = "bank_dependent_alias"
                    fallback[word] = entry
                    counts["native_fallback"] += 1
                elif qualification == "explicit_hint":
                    accepted[word] = entry
                else:
                    counts["bank_unconfirmed"] += 1
            counts["qualified_from_native_base"]=len(accepted)
            counts["manual_pt_lex_entries"] = len(pt_lex)
            counts["manual_pt_lex_candidate_overlap"] = sum(w in pt_lex for w in groups)
        else: counts["qualified_from_native_base"]=len(accepted)
        (a.output/("local-written-"+lang+".tsv")).write_text(
            "# Kaikki / Wiktionary contributors, CC BY-SA 4.0. See docs/local-contractions.md.\n"
            +"".join(w+"\t"+v["hint"]+"\n" for w,v in sorted(accepted.items())))
        (a.output/("local-refused-"+lang+".tsv")).write_text(
            "# Native fallback and rejected readings; see local evidence.\n"
            +"".join(w+"\t"+v["reason"]+"\n" for w,v in sorted(fallback.items())))
        (a.output/("local-evidence-"+lang+".jsonl")).write_text(
            "".join(json.dumps(v,ensure_ascii=False,sort_keys=True)+"\n" for _,v in sorted({**accepted,**fallback}.items())))
        if lang == "de":
            # Exact spelling occupancy is not proof of a contraction or of
            # a bank-compatible hint. Keep it separate from qualified fallbacks.
            coverage = Counter(
                "absent" if w not in native else "unique" if len(native[w]) == 1 else "multiple"
                for w in groups
            )
        else:
            coverage = Counter(resolution.get(w, "absent") for w in groups)
        report[lang]={"counts":dict(counts),"native_inventory_coverage":dict(coverage),
                      "snapshot_sha256":LOCAL_SHA[lang],"source_sha256":RAW_SHA[lang],
                      "german_ipa_sha256":GERMAN_IPA_SHA,"pt_lex_sha256":PT_LEX_SHA}
    (a.output/"local-audit.json").write_text(json.dumps(report,indent=2,sort_keys=True)+"\n")
    print(json.dumps(report,indent=2,sort_keys=True))
if __name__=="__main__":
    main()
