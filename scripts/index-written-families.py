#!/usr/bin/env python3
"""Index public Kaikki examples by token and source page; no example text retained."""
import urllib.request,json,gzip,hashlib,pathlib,re,concurrent.futures,datetime,collections
root=pathlib.Path(__import__('sys').argv[1])
patterns={"fr":re.compile(r"(?<![\w’'])([a-zà-öø-ÿœ]{1,})['’]([a-zà-öø-ÿœ]{2,})(?![\w’'])",re.I),
          "en":re.compile(r"(?<![\w’'])([a-z]{3,}in)['’](?![\w’'])",re.I)}
def run(lang):
 url='https://kaikki.org/frwiktionary/raw-wiktextract-data.jsonl.gz' if lang=='fr' else 'https://kaikki.org/dictionary/English/kaikki.org-dictionary-English.jsonl'
 h=hashlib.sha256(); size=0; rows=0; found=collections.defaultdict(set)
 class Reader:
  def __init__(self,r):self.r=r
  def read(self,n=-1):
   b=self.r.read(n);h.update(b);return b
 with urllib.request.urlopen(url,timeout=120) as response:
  r=Reader(response)
  stream=gzip.GzipFile(fileobj=r) if lang=='fr' else response
  for line in stream:
   if lang=='en':h.update(line)
   rows+=1
   try:x=json.loads(line)
   except ValueError:continue
   if x.get('lang_code')!=lang:continue
   for sense in x.get('senses',[]):
    for ex in sense.get('examples',[]):
     t=ex.get('text','')
     for m in patterns[lang].finditer(t):
      word=m.group(0).lower().replace('’',"'")
      found[word].add(x.get('word',''))
 expected={"fr":"ae220d95994abb63b7d74746af3cf17533c1286ddb8e51dc743b699b3bc66951",
           "en":"ce2b80e5ad1132f14cedd2f531a606e1f0c6aeab422d50515e88db13a16a59a7"}
 if h.hexdigest() != expected[lang]:
  raise SystemExit("Kaikki source hash changed")
 out=root/('families-'+lang+'.jsonl')
 with out.open('w') as f:
  for w,pages in sorted(found.items()):f.write(json.dumps({'word':w,'pages':sorted(pages)},ensure_ascii=False)+'\n')
 print(lang,'rows',rows,'distinct',len(found),'source_sha256',h.hexdigest(),flush=True)
 (root/('families-'+lang+'-manifest.json')).write_text(json.dumps({'url':url,'source_sha256':h.hexdigest(),'rows':rows,'distinct':len(found),'extract_sha256':hashlib.sha256(out.read_bytes()).hexdigest()},indent=2))
if len(__import__("sys").argv) != 3 or __import__("sys").argv[2] not in {"fr", "en"}:
 raise SystemExit("Usage: index-written-families.py OUTPUT_DIRECTORY fr|en")
run(__import__("sys").argv[2])
