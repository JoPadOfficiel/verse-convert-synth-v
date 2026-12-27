#!/usr/bin/env python3
"""Download public Kaikki snapshots for offline review. Never called by Verse."""
import urllib.request,json,hashlib,pathlib,concurrent.futures,datetime
import sys
root=pathlib.Path(sys.argv[1])
root.mkdir(parents=True, exist_ok=True)
def run(lang):
 url=f'https://kaikki.org/dictionary/{lang}/kaikki.org-dictionary-{lang}.jsonl'
 h=hashlib.sha256();n=sel=size=0
 with urllib.request.urlopen(urllib.request.Request(url,headers={'User-Agent':'Verse-public-lexicon-audit'}),timeout=120) as r,(root/(lang+'.jsonl')).open('w') as f:
  for line in r:
   h.update(line);size+=len(line);n+=1
   try:x=json.loads(line)
   except ValueError:continue
   tags=set(x.get('tags',[]))
   for s in x.get('senses',[]):tags.update(s.get('tags',[]))
   word=x.get('word','')
   if not word or len(word)>48:continue
   if not tags.intersection({'contraction','contracted','pronunciation-spelling','colloquial','informal','nonstandard','poetic','eye-dialect','slang','alternative'}):continue
   ipa=sorted({s['ipa'] for s in x.get('sounds',[]) if s.get('ipa')})
   rel=[]
   for s in x.get('senses',[]):
    for k in ('form_of','alt_of'):
     for v in s.get(k,[]):
      if v.get('word'):rel.append([k,v['word']])
   f.write(json.dumps({'word':word,'pos':x.get('pos'),'tags':sorted(tags),'ipa':ipa,'relations':rel},ensure_ascii=False)+'\n');sel+=1
 report={'url':url,'sha256':h.hexdigest(),'bytes':size,'rows':n,'selected':sel,'date_utc':datetime.datetime.now(datetime.timezone.utc).isoformat()}
 expected={'Spanish':'336903d1290968d77bd361c620d7d799ad7a7a9bc6ad353ec35954f2e15fbe6f',
           'Portuguese':'eae83ef2e7a683d60e4171514704b462be08b706381c4065a326f4dfa3614a64',
           'German':'4fb15662a125085e1eb6b533a210b45edcdffa7b8e72e07634f46e1485e4e715'}
 if h.hexdigest() != expected[lang]:
  (root/(lang+".jsonl")).unlink()
  raise SystemExit('Kaikki source hash changed: '+lang)
 (root/(lang+'-manifest.json')).write_text(json.dumps(report,indent=2));print(lang,report,flush=True)
with concurrent.futures.ThreadPoolExecutor(max_workers=3) as ex:list(ex.map(run,['Spanish','Portuguese','German']))
