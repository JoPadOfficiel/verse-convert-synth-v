#!/usr/bin/env python3
"""Download pinned public Kaikki snapshots to an external directory for offline import."""
import urllib.request,json,hashlib,pathlib,re,concurrent.futures,datetime
root=pathlib.Path(__import__("sys").argv[1])
def run(lang):
 url=f'https://kaikki.org/dictionary/{lang}/kaikki.org-dictionary-{lang}.jsonl'
 h=hashlib.sha256(); count=0; selected=0; size=0
 out=root/(lang+'-candidates.jsonl')
 with urllib.request.urlopen(urllib.request.Request(url,headers={'User-Agent':'Verse-public-lexicon-audit'}),timeout=120) as r,out.open('w') as f:
  for line in r:
   h.update(line);size+=len(line);count+=1
   try: x=json.loads(line)
   except ValueError: continue
   word=x.get('word','').lower().replace('’',"'").replace('‘',"'")
   if not word or len(word)>48 or not re.fullmatch(r"[a-zà-öø-ÿœæ'-]+",word):continue
   senses=x.get('senses',[])
   tags=set(x.get('tags',[]))
   for s in senses:tags.update(s.get('tags',[]))
   # Broad candidate collection; later auditing removes possessives,
   # lexical punctuation, ordinary elisions and unqualified pronunciations.
   if "'" not in word and not tags.intersection({'contraction','colloquial','informal','nonstandard','alternative','poetic','pronunciation-spelling','eye-dialect','slang'}):continue
   phones=sorted({s['ipa'] for s in x.get('sounds',[]) if s.get('ipa')})
   rel=[]
   for s in senses:
    for k in ('form_of','alt_of'):
     for v in s.get(k,[]):
      if v.get('word'):rel.append([k,v['word']])
   f.write(json.dumps({'word':word,'pos':x.get('pos'),'tags':sorted(tags),'ipa':phones,'relations':rel},ensure_ascii=False)+'\n');selected+=1
 expected={"French":"9053b1845fb3e045fa1fbe3f749122fa43e21b49bfa741cadd50255ae6ca0126",
           "English":"ce2b80e5ad1132f14cedd2f531a606e1f0c6aeab422d50515e88db13a16a59a7"}
 if h.hexdigest() != expected[lang]:
  out.unlink()
  raise SystemExit("Kaikki source hash changed")
 report={'url':url,'sha256':h.hexdigest(),'bytes':size,'rows':count,'selected':selected,'date_utc':datetime.datetime.now(datetime.timezone.utc).isoformat()}
 (root/(lang+'-manifest.json')).write_text(json.dumps(report,indent=2));print(lang,report,flush=True)
with concurrent.futures.ThreadPoolExecutor(max_workers=2) as ex: list(ex.map(run,['French','English']))

import urllib.request,json,hashlib,gzip,pathlib,datetime
d=pathlib.Path(__import__("sys").argv[1])
url='https://kaikki.org/frwiktionary/raw-wiktextract-data.jsonl.gz'
class HashReader:
 def __init__(self,r):self.r=r;self.h=hashlib.sha256();self.size=0
 def read(self,n=-1):
  b=self.r.read(n);self.h.update(b);self.size+=len(b);return b
 def readable(self):return True
n=sel=0
with urllib.request.urlopen(url,timeout=120) as response, (d/'French-edition-candidates.jsonl').open('w') as out:
 reader=HashReader(response)
 with gzip.GzipFile(fileobj=reader) as gz:
  for line in gz:
   n+=1
   try:x=json.loads(line)
   except ValueError:continue
   if x.get('lang_code')!='fr':continue
   word=x.get('word','').lower().replace('’',"'").replace('‘',"'")
   if not word or len(word)>48:continue
   tags=set(x.get('tags',[]))
   for s in x.get('senses',[]):tags.update(s.get('tags',[]))
   if "'" not in word and not tags.intersection({'contraction','colloquial','informal','nonstandard','alternative','poetic','pronunciation-spelling','eye-dialect','slang','familier','populaire','informel','contraction'}):continue
   ipa=sorted({s['ipa'] for s in x.get('sounds',[]) if s.get('ipa')})
   rel=[]
   for s in x.get('senses',[]):
    for k in ('form_of','alt_of'):
     for v in s.get(k,[]):
      if v.get('word'):rel.append([k,v['word']])
   out.write(json.dumps({'word':word,'pos':x.get('pos'),'tags':sorted(tags),'ipa':ipa,'relations':rel},ensure_ascii=False)+'\n');sel+=1
 report={'url':url,'sha256':reader.h.hexdigest(),'bytes':reader.size,'rows':n,'selected':sel,'date_utc':datetime.datetime.now(datetime.timezone.utc).isoformat()}
 if reader.h.hexdigest() != "ae220d95994abb63b7d74746af3cf17533c1286ddb8e51dc743b699b3bc66951":
  (d/'French-edition-candidates.jsonl').unlink()
  raise SystemExit("Kaikki source hash changed")
 (d/'French-edition-manifest.json').write_text(json.dumps(report,indent=2));print(report,flush=True)
