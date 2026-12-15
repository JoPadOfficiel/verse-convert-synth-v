# Changelog

All notable changes to Verse are documented in this file.

The project follows [Semantic Versioning](https://semver.org/), and release
entries are maintained by Release Please from Conventional Commits.

## [0.10.6](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.6.0...v0.10.6) (2026-12-15)


### Features

* add automatic four-language pronunciation ([47b7791](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/47b779148b819dff6014c01b9e228470242fd86b))
* add Lectura API liaison prediction ([eaf0277](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/eaf027790239de4e12bbc6680a2c16692833a1f6))
* add Lectura API liaison prediction ([59467da](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/59467daa4e4dfe01717767358d1cb03d4317d44b))
* add local pronunciation correction memory ([85b44f5](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/85b44f58641203204e8e7be47337f635c61e0908))
* add local pronunciation correction memory ([4f0e0fd](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/4f0e0fdc36e8751cba49e64296d78662b2b02e6d))
* add source-aware French and English DiffSinger profiles ([425dab1](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/425dab11208c3a8663b41aaa41defe601bac13aa))
* add Spanish and Portuguese automatic pronunciation ([7eebd21](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/7eebd2161c6a76244fbf932ae918d85697a0abf8))
* **fidelity:** preserve score intensity and sung continuations ([2ae3d81](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/2ae3d813d360fe3503a56cb6e75ee31d52aa2607))
* **fidelity:** preserve score intensity and sung continuations ([1a7a62a](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/1a7a62a263c58a20b805c413bc5c9e0e1e765408))
* import pinned French and English pronunciation lexicons ([e0c6325](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/e0c6325e75e06b9b180cc3eb524575a4e188e9cc))
* **performance:** preserve authored MIDI pitch and gain curves ([277f8bf](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/277f8bfefa017d3d775fd6f616128a8a5c455b06))
* **phonetics:** preserve contextual French and English DiffSinger lyrics ([b3a5c78](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/b3a5c786b942cc78f6e701309f1772288262173f))
* **ustx:** preserve explicit MIDI pitch and gain curves ([28abaea](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/28abaea44e20951a32d26a61de68c10139d34712))


### Bug Fixes

* accept aligned French Lectura v1 responses ([96aedbf](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/96aedbfb3409360858f55df758d2fc64d7240583))
* accept aligned French Lectura v1 responses ([157d207](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/157d2072ec85991d57f0f846fc5e48bd26cbd312))
* accept prefixed and case-varied score ZIPs ([b803c66](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/b803c660178a350b4b72bfc7f0c92cc2ae8789bf))
* add edited USTX browse and drop import ([6fbf986](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/6fbf98676b416478a840c6018a286fd72f453d27))
* **audio:** preserve MuseScore drum timbre in bundle renders ([1c6d6be](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/1c6d6be52de9bb9f69523bb88aac491621ab4258))
* **audio:** preserve MuseScore drum timbre in bundle renders ([65d498b](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/65d498b93a0ddebe5e8962ed94cce60e5dbc2b2b))
* await pending Lectura checks only for eligible analyses ([93feecd](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/93feecd3784acd23526f85c96276a4d7f2d1a75c))
* **bundle:** preserve decodable MuseScore audio ([dc07495](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/dc0749520d0d2edd10498916fa034aac77a5d3c4))
* **ci:** run lexicon tests without local rtk ([956a290](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/956a290e2b6e606bb14a76033316735347d01c56))
* **ci:** run lexicon tests without local rtk ([a3623b3](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/a3623b3b80768b367006728c3fe6e2fb655ced55))
* defer Lectura lookups and bound pronunciation requests ([a37e1b6](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/a37e1b684373ebe183f46ae6ff01dd148f7ba00e))
* defer Lectura lookups and bound pronunciation requests ([3ea53d8](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/3ea53d843989b5aa8cb7191d7c6bae5653e98251))
* dispatch MuseScore archives by score root ([4d9ffe5](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/4d9ffe59834485932ee4ed05c4d0d2a0f53cd247))
* **fidelity:** collect evidence from retained vocal notes ([1043b1f](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/1043b1fc8a08826f31d00d757746e1edc63970f1))
* **fidelity:** preserve source note evidence and linked staves ([9a715b2](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/9a715b29b4dc1feb66eade365f04addd9eef7ddf))
* handle missing release assets and check draft status before editing releases in build workflow ([5a5d478](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/5a5d478b6149ff5336dd78143325696b1c0de158))
* harden automatic pronunciation routing ([6700012](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/67000127fe51b152e14ebeb6426a5f58dca07f32))
* harden automatic pronunciation routing ([f3ef8d5](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/f3ef8d5f1937949f644d36a10b7a3387d8ead7a3))
* harden automatic pronunciation routing ([3640b3f](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/3640b3fa1c6ed056f3c4a686f84a439d9ab12638))
* harden phonetic export and OpenUtau compatibility ([b2eb0ef](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/b2eb0ef4cbf4cafa60965704003a12c7e195ea46))
* keep audio export outside pronunciation timer ([73adaee](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/73adaeea60b6203d005a353e9d8c188d3d9cb6d2))
* keep audio export outside pronunciation timer ([8893696](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/889369661d56b7c45a40094c9a21ededbf64f760))
* **musescore:** retain standalone staves with external links ([35b3de2](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/35b3de22f4f878a3ecff3d98022042979ae52666))
* **phonetics:** preserve contextual French syllable readings ([05d4b35](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/05d4b359ef0a43ca46182462d63bbd10a86f3391))
* preserve arbitrary multi-tempo maps across vocal lanes ([9534654](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/9534654fd773b5260e102c709b86b76b640a7a92))
* preserve explicit score timing across versions ([e1920f2](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/e1920f296f14bd58a4a7ac81e2ef031b2fd42b18))
* preserve explicit score timing across versions ([a46364d](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/a46364d8b486b250c363817e656d7c9d710a6a95))
* preserve French liaison before yeux ([fef8790](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/fef879054f578d91373034354e182dc51eda17be))
* preserve French pronunciation ownership ([12b1404](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/12b140453e1e431ea1554d40a89bedcf5f2e9c73))
* preserve French pronunciation ownership ([2c133ef](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/2c133efde8e1a36fca2b658b8f75fad19699939d))
* preserve French silent endings and sung plural liaisons in OpenUtau ([1f5cf62](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/1f5cf62287a95d403d7fb81383f0d3c60a99124b))
* preserve French silent endings and sung plural liaisons in OpenUtau ([9c88a07](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/9c88a07c16815568171cacef397404a84666137c))
* preserve French sung syllables for DiffSinger ([f6133a5](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/f6133a50fdfbb913cc762abca8085642b3b272ad))
* preserve lyric pronunciation and restore Lectura ([f2aeeb6](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/f2aeeb643b9ddab66eb9b13b3d79d8cf42ed6cb9))
* preserve multilingual pronunciation and restore Lectura v1 ([d09d1e8](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/d09d1e87f62f3d66624c8163fde554156650142f))
* preserve multilingual pronunciation context ([43edb08](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/43edb08cd0188c77979adef841c04112d17706b2))
* preserve MuseScore part timing in bundles ([ac88163](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/ac88163447f70fa94681ddb1f3f5b082dce4192d))
* preserve MuseScore parts and playable stem audio ([70a688f](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/70a688fc25b23608377474735498e5eebcb2a528))
* preserve pronunciation coverage across vocal parts ([4bce220](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/4bce22067834534c4211aab88f0b9c3bc7875d35))
* preserve pronunciation preferences and validate phonetic exports ([db91fdf](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/db91fdf75692169ae627d9c9b50a2b07798e7346))
* preserve shared refrains and qualify English Lectura readings before export ([8e43d42](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/8e43d428e30a1b6c5b67eb915985d46744d26cec))
* preserve source rhythm across rendering ([4b89381](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/4b893817dc03cc2c652c3b1c2c4b687b22e59415))
* preserve sung words and route multilingual pronunciation across exports ([7c57781](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/7c57781fd6e0d2d4bf99ac4808ac034853be5ae6))
* preserve V3/V4 timing and nasal readings ([1e46a77](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/1e46a77151c4312afa09a19449ffcc97a608fb60))
* prioritize validated Lectura readings and limit repeated OpenUtau requests ([27f5535](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/27f5535c057fd3ee216e351e247a699bb7064e9a))
* queue Lectura requests in FIFO and retain partial word readings ([ed458ea](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/ed458ea5bd21d7f9521b4cd4b8d0748295017f42))
* read lyric rows that never share an instant as one sung line ([#31](https://github.com/JoPadOfficiel/verse-convert-synth-v/issues/31)) ([3e86ef8](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/3e86ef8c2a33a874ac4e50a1aac55b826f3b3542))
* render faithful stems for every source format ([049ef94](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/049ef94ffed1940630230646d3b451335d53b37e))
* render faithful stems for every source format ([9a12a62](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/9a12a62522fbefcde5ebe98ea55b89006536f298))
* report skipped release preparation ([a99d66a](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/a99d66af2d83e8145134ec9c53947b53240647f9))
* report skipped release preparation ([0ffd752](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/0ffd7529db6e74ebd13e856d2e24148673b86fc1))
* route mixed French and English lyrics automatically ([9338286](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/93382860256c379132f78922dccaa843988de6ee))
* simplify pronunciation correction steps ([384a8a7](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/384a8a7fdcf6f4055e197e68ae7172fe7b2d02af))
* sing the word a score spells across several notes ([#27](https://github.com/JoPadOfficiel/verse-convert-synth-v/issues/27)) ([c4674e5](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/c4674e519a7ed4c2192f5a7d99c57f339e4c4ae1))
* three shapes a score writes that the conversion read wrong ([#29](https://github.com/JoPadOfficiel/verse-convert-synth-v/issues/29)) ([7d4d0e8](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/7d4d0e8c10f55123e986e008411bb6bd6b7b69a1))
* **ustx:** clean French syllable separators without lexical guesses ([e04120e](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/e04120ee94cc520aeeec72db246074204eb102f4))
* **ustx:** protect controls and numeric signs during syllable cleanup ([5e4c436](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/5e4c436fc1fcd71a5c070fa64051a4bb34b5f76c))

## [0.6.0](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.10.5...v0.6.0) (2026-12-15)


### Features

* add automatic four-language pronunciation ([47b7791](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/47b779148b819dff6014c01b9e228470242fd86b))
* add Lectura API liaison prediction ([eaf0277](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/eaf027790239de4e12bbc6680a2c16692833a1f6))
* add Lectura API liaison prediction ([59467da](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/59467daa4e4dfe01717767358d1cb03d4317d44b))
* add local pronunciation correction memory ([85b44f5](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/85b44f58641203204e8e7be47337f635c61e0908))
* add local pronunciation correction memory ([4f0e0fd](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/4f0e0fdc36e8751cba49e64296d78662b2b02e6d))
* add source-aware French and English DiffSinger profiles ([425dab1](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/425dab11208c3a8663b41aaa41defe601bac13aa))
* add source-faithful preservation bundles ([8b9b15d](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/8b9b15d674dae4e60e5d311e2d85da6e52188be4))
* add Spanish and Portuguese automatic pronunciation ([7eebd21](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/7eebd2161c6a76244fbf932ae918d85697a0abf8))
* **engine:** MIDI and karaoke parsing with score playback unrolling ([37a5e4d](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/37a5e4d47ffe55c074ceaeae1add15f065ffee68))
* **engine:** move untexted notes to a muted companion lane ([0124b50](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/0124b50d8e2425891162d9305f9b7c9c0cc3bd80))
* **engine:** multi-track conversion, voice detection and .svp serialization ([20720b2](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/20720b2cde6c99d1c26d86de763898b2f9f05b7e))
* **engine:** MusicXML and native MuseScore importers with repeats, voltas and D.S./D.C. unrolling ([1f9a3e7](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/1f9a3e7b15663c895f5c6ddadf2e7dc640dedd58))
* **engine:** recognize French instrument and voice names in track classification ([2caaa61](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/2caaa61ec4b8f6b5d34dbfd5b514c9daa8faedf0))
* **fidelity:** preserve score intensity and sung continuations ([2ae3d81](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/2ae3d813d360fe3503a56cb6e75ee31d52aa2607))
* **fidelity:** preserve score intensity and sung continuations ([1a7a62a](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/1a7a62a263c58a20b805c413bc5c9e0e1e765408))
* import pinned French and English pronunciation lexicons ([e0c6325](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/e0c6325e75e06b9b180cc3eb524575a4e188e9cc))
* OpenUtau target, and a vocal project that matches the score ([6434774](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/6434774835036315a8814e7ea9c688fac2262a0e))
* OpenUtau target, and a vocal project that matches the score ([#22](https://github.com/JoPadOfficiel/verse-convert-synth-v/issues/22)) ([6434774](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/6434774835036315a8814e7ea9c688fac2262a0e))
* per-file Download opens a Save dialog with explicit destination ([bf172a1](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/bf172a1c0371cd2f3ff8078a276ebfa26d5ffa41))
* **performance:** preserve authored MIDI pitch and gain curves ([277f8bf](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/277f8bfefa017d3d775fd6f616128a8a5c455b06))
* **phonetics:** preserve contextual French and English DiffSinger lyrics ([b3a5c78](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/b3a5c786b942cc78f6e701309f1772288262173f))
* preserve source parts and KAR lyrics ([bca0da7](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/bca0da7b32f60ad360a59642df9fca99a7623786))
* put the MuseScore stems inside the OpenUtau project ([2c30426](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/2c30426ccffa82f021bc8168cd3e9e097ec24db0))
* source-faithful conversion, track decomposition and release 0.4.0 ([25b488a](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/25b488a4bc2018b35e22c70e6299b667e02f7227))
* Tauri command layer with per-track overrides and input hardening ([2329d73](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/2329d7351d1e79d263b3ebb4431bd27bd0789f08))
* **ui:** direct per-file Download button ([d50ca52](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/d50ca523f2b95b34abcf32dc29f38d5fe9eaed8a))
* **ui:** shadcn interface with light/dark theming, batch conversion and Sings/Muted toggles ([5a1b1f3](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/5a1b1f3b9df287e91172ee5a9d1213ac3f6f5266))
* **ui:** show the saved .svp path after conversion ([2786f67](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/2786f67d43251177f624e1617d829ae9ce5121c5))
* **ustx:** preserve explicit MIDI pitch and gain curves ([28abaea](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/28abaea44e20951a32d26a61de68c10139d34712))
* write OpenUtau .ustx projects beside Synthesizer V ones ([b80862a](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/b80862aa101250f96be743708ffda0fde50ee8f7))


### Bug Fixes

* accept aligned French Lectura v1 responses ([96aedbf](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/96aedbfb3409360858f55df758d2fc64d7240583))
* accept aligned French Lectura v1 responses ([157d207](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/157d2072ec85991d57f0f846fc5e48bd26cbd312))
* accept prefixed and case-varied score ZIPs ([b803c66](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/b803c660178a350b4b72bfc7f0c92cc2ae8789bf))
* add edited USTX browse and drop import ([6fbf986](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/6fbf98676b416478a840c6018a286fd72f453d27))
* **audio:** preserve MuseScore drum timbre in bundle renders ([1c6d6be](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/1c6d6be52de9bb9f69523bb88aac491621ab4258))
* **audio:** preserve MuseScore drum timbre in bundle renders ([65d498b](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/65d498b93a0ddebe5e8962ed94cce60e5dbc2b2b))
* await pending Lectura checks only for eligible analyses ([93feecd](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/93feecd3784acd23526f85c96276a4d7f2d1a75c))
* **bundle:** preserve decodable MuseScore audio ([dc07495](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/dc0749520d0d2edd10498916fa034aac77a5d3c4))
* **ci:** run lexicon tests without local rtk ([956a290](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/956a290e2b6e606bb14a76033316735347d01c56))
* **ci:** run lexicon tests without local rtk ([a3623b3](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/a3623b3b80768b367006728c3fe6e2fb655ced55))
* defer Lectura lookups and bound pronunciation requests ([a37e1b6](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/a37e1b684373ebe183f46ae6ff01dd148f7ba00e))
* defer Lectura lookups and bound pronunciation requests ([3ea53d8](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/3ea53d843989b5aa8cb7191d7c6bae5653e98251))
* dispatch MuseScore archives by score root ([4d9ffe5](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/4d9ffe59834485932ee4ed05c4d0d2a0f53cd247))
* divide a MIDI into stems instead of asking MuseScore to ([#16](https://github.com/JoPadOfficiel/verse-convert-synth-v/issues/16)) ([c7c28fe](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/c7c28fea2e8e5f637d021b814371eaa7cea23e86))
* **engine:** robust rich-text extraction across all score formats ([0e7abfd](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/0e7abfdf04e7822186a74156cb616f7cc8dfdea2))
* **fidelity:** collect evidence from retained vocal notes ([1043b1f](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/1043b1fc8a08826f31d00d757746e1edc63970f1))
* **fidelity:** preserve source note evidence and linked staves ([9a715b2](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/9a715b29b4dc1feb66eade365f04addd9eef7ddf))
* finalize conversion paths, documentation and release 0.4.0 ([9d20747](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/9d207471e992e17e2224d188b15dfeb9c24cf2e3))
* give every macOS MuseScore 4 the score-load cooldown ([579b7e2](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/579b7e280566ffd0e10b2d1b62bb5db398579009))
* handle missing release assets and check draft status before editing releases in build workflow ([5a5d478](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/5a5d478b6149ff5336dd78143325696b1c0de158))
* harden automatic pronunciation routing ([6700012](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/67000127fe51b152e14ebeb6426a5f58dca07f32))
* harden automatic pronunciation routing ([f3ef8d5](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/f3ef8d5f1937949f644d36a10b7a3387d8ead7a3))
* harden automatic pronunciation routing ([3640b3f](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/3640b3fa1c6ed056f3c4a686f84a439d9ab12638))
* harden phonetic export and OpenUtau compatibility ([b2eb0ef](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/b2eb0ef4cbf4cafa60965704003a12c7e195ea46))
* harden source-faithful conversion and release ([74362e8](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/74362e80752907fc85f80ad773a0cfb2a7b475f6))
* inventory a chord's lyric once, not once per lane ([a25b268](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/a25b2684737d4ecee905668b160b1f2c5487bc79))
* keep audio export outside pronunciation timer ([73adaee](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/73adaeea60b6203d005a353e9d8c188d3d9cb6d2))
* keep audio export outside pronunciation timer ([8893696](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/889369661d56b7c45a40094c9a21ededbf64f760))
* keep renderer work off shared destinations ([#6](https://github.com/JoPadOfficiel/verse-convert-synth-v/issues/6)) ([a6201c1](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/a6201c150154d27e317dd36588b82a50fdc3d5ca))
* keep the bundle reachable under the OpenUtau target ([ea1ae20](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/ea1ae20e719e2cbe96afd854fe4f788b4806870d))
* let the window drive the layout instead of a fixed column ([#20](https://github.com/JoPadOfficiel/verse-convert-synth-v/issues/20)) ([afe1ba9](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/afe1ba978bfb63d1a046e86a8c394d5871b1772a))
* **musescore:** one sung lane per written line, and a syllable sung once ([d587219](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/d587219fb745063b7f0e069963c274075b059c68))
* **musescore:** read lyrics wrapped in inline formatting elements ([2fc142d](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/2fc142df5d2a326979550d0f4e4f8d8134420e35))
* **musescore:** retain standalone staves with external links ([35b3de2](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/35b3de22f4f878a3ecff3d98022042979ae52666))
* never open a bundle with every track muted ([1c79f6c](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/1c79f6cf61086eff0c2c10a8760e34c9341a1e52))
* never write a note with no word into a vocal project ([c5d90e8](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/c5d90e814ba6b0da3c2ba4f2fff2887b9f577657))
* one monophonic lane per voice, and an OpenUtau file that opens and sings ([#25](https://github.com/JoPadOfficiel/verse-convert-synth-v/issues/25)) ([7741de7](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/7741de79de2c4ad44a2c287283602582edab0f5c))
* **phonetics:** preserve contextual French syllable readings ([05d4b35](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/05d4b359ef0a43ca46182462d63bbd10a86f3391))
* preserve arbitrary multi-tempo maps across vocal lanes ([9534654](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/9534654fd773b5260e102c709b86b76b640a7a92))
* preserve explicit score timing across versions ([e1920f2](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/e1920f296f14bd58a4a7ac81e2ef031b2fd42b18))
* preserve explicit score timing across versions ([a46364d](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/a46364d8b486b250c363817e656d7c9d710a6a95))
* preserve French liaison before yeux ([fef8790](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/fef879054f578d91373034354e182dc51eda17be))
* preserve French pronunciation ownership ([12b1404](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/12b140453e1e431ea1554d40a89bedcf5f2e9c73))
* preserve French pronunciation ownership ([2c133ef](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/2c133efde8e1a36fca2b658b8f75fad19699939d))
* preserve French silent endings and sung plural liaisons in OpenUtau ([1f5cf62](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/1f5cf62287a95d403d7fb81383f0d3c60a99124b))
* preserve French silent endings and sung plural liaisons in OpenUtau ([9c88a07](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/9c88a07c16815568171cacef397404a84666137c))
* preserve French sung syllables for DiffSinger ([f6133a5](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/f6133a50fdfbb913cc762abca8085642b3b272ad))
* preserve lyric pronunciation and restore Lectura ([f2aeeb6](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/f2aeeb643b9ddab66eb9b13b3d79d8cf42ed6cb9))
* preserve multilingual pronunciation and restore Lectura v1 ([d09d1e8](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/d09d1e87f62f3d66624c8163fde554156650142f))
* preserve multilingual pronunciation context ([43edb08](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/43edb08cd0188c77979adef841c04112d17706b2))
* preserve MuseScore part timing in bundles ([ac88163](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/ac88163447f70fa94681ddb1f3f5b082dce4192d))
* preserve MuseScore parts and playable stem audio ([70a688f](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/70a688fc25b23608377474735498e5eebcb2a528))
* preserve pronunciation coverage across vocal parts ([4bce220](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/4bce22067834534c4211aab88f0b9c3bc7875d35))
* preserve pronunciation preferences and validate phonetic exports ([db91fdf](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/db91fdf75692169ae627d9c9b50a2b07798e7346))
* preserve shared refrains and qualify English Lectura readings before export ([8e43d42](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/8e43d428e30a1b6c5b67eb915985d46744d26cec))
* preserve source rhythm across rendering ([4b89381](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/4b893817dc03cc2c652c3b1c2c4b687b22e59415))
* preserve sung words and route multilingual pronunciation across exports ([7c57781](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/7c57781fd6e0d2d4bf99ac4808ac034853be5ae6))
* preserve V3/V4 timing and nasal readings ([1e46a77](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/1e46a77151c4312afa09a19449ffcc97a608fb60))
* prioritize validated Lectura readings and limit repeated OpenUtau requests ([27f5535](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/27f5535c057fd3ee216e351e247a699bb7064e9a))
* queue Lectura requests in FIFO and retain partial word readings ([ed458ea](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/ed458ea5bd21d7f9521b4cd4b8d0748295017f42))
* read lyric rows that never share an instant as one sung line ([#31](https://github.com/JoPadOfficiel/verse-convert-synth-v/issues/31)) ([3e86ef8](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/3e86ef8c2a33a874ac4e50a1aac55b826f3b3542))
* **release:** synchronize 0.3.0 metadata ([c0eeaea](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/c0eeaead8f54c64ae59bbc4f7c9c155330c47b35))
* render faithful stems for every source format ([049ef94](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/049ef94ffed1940630230646d3b451335d53b37e))
* render faithful stems for every source format ([9a12a62](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/9a12a62522fbefcde5ebe98ea55b89006536f298))
* report skipped release preparation ([a99d66a](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/a99d66af2d83e8145134ec9c53947b53240647f9))
* report skipped release preparation ([0ffd752](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/0ffd7529db6e74ebd13e856d2e24148673b86fc1))
* resolve the release branch without fromJson ([#14](https://github.com/JoPadOfficiel/verse-convert-synth-v/issues/14)) ([b0abadb](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/b0abadb59061deab29065e45681ac626a272114d))
* restore MuseScore projection fidelity — tie merging, score-level repeats, verse-per-pass ([#8](https://github.com/JoPadOfficiel/verse-convert-synth-v/issues/8)) ([7587f59](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/7587f59e5424fd29d5ee6ec91c592a8aec4e1287))
* route mixed French and English lyrics automatically ([9338286](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/93382860256c379132f78922dccaa843988de6ee))
* show a warning count without expanding a row ([bea4a47](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/bea4a47170eda1a44e2b952cee7af3d0af2d2b7f))
* simplify pronunciation correction steps ([384a8a7](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/384a8a7fdcf6f4055e197e68ae7172fe7b2d02af))
* sing the refrain a repeated passage writes once ([#10](https://github.com/JoPadOfficiel/verse-convert-synth-v/issues/10)) ([8dc9919](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/8dc9919507bbdae9757c95d9693914c3940d8df5))
* sing the word a score spells across several notes ([#27](https://github.com/JoPadOfficiel/verse-convert-synth-v/issues/27)) ([c4674e5](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/c4674e519a7ed4c2192f5a7d99c57f339e4c4ae1))
* split every source voice and lose no lyric ([#18](https://github.com/JoPadOfficiel/verse-convert-synth-v/issues/18)) ([4383c9f](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/4383c9fce95849da8685479799895de4bcf1e28d))
* stabilize cross-platform conversion and progress ([#4](https://github.com/JoPadOfficiel/verse-convert-synth-v/issues/4)) ([72bc05f](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/72bc05f5c8ec793625edb8b251cf8fcd1f6ab596))
* stop claiming a voice-database language ([09b95bc](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/09b95bc9c44e4d61c4acb7e471d95a0ad9fd927a))
* three shapes a score writes that the conversion read wrong ([#29](https://github.com/JoPadOfficiel/verse-convert-synth-v/issues/29)) ([7d4d0e8](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/7d4d0e8c10f55123e986e008411bb6bd6b7b69a1))
* **ui:** count informational diagnostics apart from warnings ([1a1ff69](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/1a1ff69edc6190b4007f187db30f540b4a71169a))
* unroll MusicXML repeats score-wide and keep Cargo.lock released ([#12](https://github.com/JoPadOfficiel/verse-convert-synth-v/issues/12)) ([08f6977](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/08f6977acf7c66b4449698463f46cdff59665d76))
* **ustx:** clean French syllable separators without lexical guesses ([e04120e](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/e04120ee94cc520aeeec72db246074204eb102f4))
* **ustx:** protect controls and numeric signs during syllable cleanup ([5e4c436](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/5e4c436fc1fcd71a5c070fa64051a4bb34b5f76c))


### Miscellaneous Chores

* release 0.6.0 ([a4f2136](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/a4f2136918d661a26ef232ea06536ca0df95bc66))

## [0.10.5](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.10.4...v0.10.5) (2026-12-15)


### Bug Fixes

* defer Lectura lookups and bound pronunciation requests ([a37e1b6](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/a37e1b684373ebe183f46ae6ff01dd148f7ba00e))
* defer Lectura lookups and bound pronunciation requests ([3ea53d8](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/3ea53d843989b5aa8cb7191d7c6bae5653e98251))

## [0.10.4](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.10.3...v0.10.4) (2026-12-15)


### Bug Fixes

* preserve French silent endings and sung plural liaisons in OpenUtau ([1f5cf62](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/1f5cf62287a95d403d7fb81383f0d3c60a99124b))
* preserve French silent endings and sung plural liaisons in OpenUtau ([9c88a07](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/9c88a07c16815568171cacef397404a84666137c))
* prioritize validated Lectura readings and limit repeated OpenUtau requests ([27f5535](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/27f5535c057fd3ee216e351e247a699bb7064e9a))
* queue Lectura requests in FIFO and retain partial word readings ([ed458ea](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/ed458ea5bd21d7f9521b4cd4b8d0748295017f42))

## [0.10.3](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.10.2...v0.10.3) (2026-12-13)


### Bug Fixes

* accept aligned French Lectura v1 responses ([96aedbf](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/96aedbfb3409360858f55df758d2fc64d7240583))
* accept aligned French Lectura v1 responses ([157d207](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/157d2072ec85991d57f0f846fc5e48bd26cbd312))

## [0.10.2](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.10.1...v0.10.2) (2026-12-13)


### Bug Fixes

* await pending Lectura checks only for eligible analyses ([93feecd](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/93feecd3784acd23526f85c96276a4d7f2d1a75c))
* preserve lyric pronunciation and restore Lectura ([f2aeeb6](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/f2aeeb643b9ddab66eb9b13b3d79d8cf42ed6cb9))
* preserve multilingual pronunciation and restore Lectura v1 ([d09d1e8](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/d09d1e87f62f3d66624c8163fde554156650142f))
* preserve shared refrains and qualify English Lectura readings before export ([8e43d42](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/8e43d428e30a1b6c5b67eb915985d46744d26cec))
* preserve sung words and route multilingual pronunciation across exports ([7c57781](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/7c57781fd6e0d2d4bf99ac4808ac034853be5ae6))

## [0.10.1](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.10.0...v0.10.1) (2026-10-20)


### Bug Fixes

* accept prefixed and case-varied score ZIPs ([b803c66](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/b803c660178a350b4b72bfc7f0c92cc2ae8789bf))
* dispatch MuseScore archives by score root ([4d9ffe5](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/4d9ffe59834485932ee4ed05c4d0d2a0f53cd247))

## [0.10.0](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.9.4...v0.10.0) (2026-10-07)


### Features

* add Lectura API liaison prediction ([eaf0277](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/eaf027790239de4e12bbc6680a2c16692833a1f6))
* add Lectura API liaison prediction ([59467da](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/59467daa4e4dfe01717767358d1cb03d4317d44b))

## [0.9.4](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.9.3...v0.9.4) (2026-10-07)


### Bug Fixes

* add edited USTX browse and drop import ([6fbf986](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/6fbf98676b416478a840c6018a286fd72f453d27))
* preserve French liaison before yeux ([fef8790](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/fef879054f578d91373034354e182dc51eda17be))
* simplify pronunciation correction steps ([384a8a7](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/384a8a7fdcf6f4055e197e68ae7172fe7b2d02af))

## [0.9.3](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.9.2...v0.9.3) (2026-10-06)


### Bug Fixes

* preserve explicit score timing across versions ([e1920f2](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/e1920f296f14bd58a4a7ac81e2ef031b2fd42b18))
* preserve explicit score timing across versions ([a46364d](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/a46364d8b486b250c363817e656d7c9d710a6a95))

## [0.9.2](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.9.1...v0.9.2) (2026-10-05)


### Bug Fixes

* keep audio export outside pronunciation timer ([73adaee](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/73adaeea60b6203d005a353e9d8c188d3d9cb6d2))
* keep audio export outside pronunciation timer ([8893696](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/889369661d56b7c45a40094c9a21ededbf64f760))

## [0.9.1](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.9.0...v0.9.1) (2026-10-05)


### Bug Fixes

* preserve source rhythm across rendering ([4b89381](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/4b893817dc03cc2c652c3b1c2c4b687b22e59415))
* preserve V3/V4 timing and nasal readings ([1e46a77](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/1e46a77151c4312afa09a19449ffcc97a608fb60))

## [0.9.0](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.8.6...v0.9.0) (2026-10-05)


### Features

* add local pronunciation correction memory ([85b44f5](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/85b44f58641203204e8e7be47337f635c61e0908))
* add local pronunciation correction memory ([4f0e0fd](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/4f0e0fdc36e8751cba49e64296d78662b2b02e6d))

## [0.8.6](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.8.5...v0.8.6) (2026-10-05)


### Bug Fixes

* preserve French pronunciation ownership ([12b1404](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/12b140453e1e431ea1554d40a89bedcf5f2e9c73))
* preserve French pronunciation ownership ([2c133ef](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/2c133efde8e1a36fca2b658b8f75fad19699939d))

## [0.8.5](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.8.4...v0.8.5) (2026-10-02)


### Bug Fixes

* preserve pronunciation coverage across vocal parts ([4bce220](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/4bce22067834534c4211aab88f0b9c3bc7875d35))

## [0.8.4](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.8.3...v0.8.4) (2026-10-01)


### Bug Fixes

* **audio:** preserve MuseScore drum timbre in bundle renders ([1c6d6be](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/1c6d6be52de9bb9f69523bb88aac491621ab4258))
* **audio:** preserve MuseScore drum timbre in bundle renders ([65d498b](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/65d498b93a0ddebe5e8962ed94cce60e5dbc2b2b))

## [0.8.3](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.8.2...v0.8.3) (2026-09-23)


### Bug Fixes

* render faithful stems for every source format ([049ef94](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/049ef94ffed1940630230646d3b451335d53b37e))
* render faithful stems for every source format ([9a12a62](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/9a12a62522fbefcde5ebe98ea55b89006536f298))

## [0.8.2](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.8.1...v0.8.2) (2026-09-23)


### Bug Fixes

* report skipped release preparation ([a99d66a](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/a99d66af2d83e8145134ec9c53947b53240647f9))
* report skipped release preparation ([0ffd752](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/0ffd7529db6e74ebd13e856d2e24148673b86fc1))

## [0.8.1](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.8.0...v0.8.1) (2026-09-18)


### Bug Fixes

* harden automatic pronunciation routing ([6700012](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/67000127fe51b152e14ebeb6426a5f58dca07f32))
* harden automatic pronunciation routing ([f3ef8d5](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/f3ef8d5f1937949f644d36a10b7a3387d8ead7a3))
* harden automatic pronunciation routing ([3640b3f](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/3640b3fa1c6ed056f3c4a686f84a439d9ab12638))

## [0.8.0](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.7.5...v0.8.0) (2026-09-15)


### Features

* add automatic four-language pronunciation ([47b7791](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/47b779148b819dff6014c01b9e228470242fd86b))
* add Spanish and Portuguese automatic pronunciation ([7eebd21](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/7eebd2161c6a76244fbf932ae918d85697a0abf8))


### Bug Fixes

* preserve multilingual pronunciation context ([43edb08](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/43edb08cd0188c77979adef841c04112d17706b2))

## [0.7.5](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.7.4...v0.7.5) (2026-09-14)


### Bug Fixes

* handle missing release assets and check draft status before editing releases in build workflow ([5a5d478](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/5a5d478b6149ff5336dd78143325696b1c0de158))

## [0.7.4](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.7.3...v0.7.4) (2026-09-14)


### Bug Fixes

* route mixed French and English lyrics automatically ([9338286](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/93382860256c379132f78922dccaa843988de6ee))

## [0.7.3](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.7.2...v0.7.3) (2026-09-14)


### Bug Fixes

* preserve arbitrary multi-tempo maps across vocal lanes ([9534654](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/9534654fd773b5260e102c709b86b76b640a7a92))

## [0.7.2](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.7.1...v0.7.2) (2026-09-11)


### Bug Fixes

* **bundle:** preserve decodable MuseScore audio ([dc07495](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/dc0749520d0d2edd10498916fa034aac77a5d3c4))
* preserve MuseScore part timing in bundles ([ac88163](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/ac88163447f70fa94681ddb1f3f5b082dce4192d))
* preserve MuseScore parts and playable stem audio ([70a688f](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/70a688fc25b23608377474735498e5eebcb2a528))

## [0.7.1](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.7.0...v0.7.1) (2026-09-11)


### Bug Fixes

* harden phonetic export and OpenUtau compatibility ([b2eb0ef](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/b2eb0ef4cbf4cafa60965704003a12c7e195ea46))
* preserve pronunciation preferences and validate phonetic exports ([db91fdf](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/db91fdf75692169ae627d9c9b50a2b07798e7346))

## [0.7.0](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.6.3...v0.7.0) (2026-09-10)


### Features

* add source-aware French and English DiffSinger profiles ([425dab1](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/425dab11208c3a8663b41aaa41defe601bac13aa))
* **fidelity:** preserve score intensity and sung continuations ([2ae3d81](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/2ae3d813d360fe3503a56cb6e75ee31d52aa2607))
* **fidelity:** preserve score intensity and sung continuations ([1a7a62a](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/1a7a62a263c58a20b805c413bc5c9e0e1e765408))
* import pinned French and English pronunciation lexicons ([e0c6325](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/e0c6325e75e06b9b180cc3eb524575a4e188e9cc))
* **performance:** preserve authored MIDI pitch and gain curves ([277f8bf](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/277f8bfefa017d3d775fd6f616128a8a5c455b06))
* **phonetics:** preserve contextual French and English DiffSinger lyrics ([b3a5c78](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/b3a5c786b942cc78f6e701309f1772288262173f))
* **ustx:** preserve explicit MIDI pitch and gain curves ([28abaea](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/28abaea44e20951a32d26a61de68c10139d34712))


### Bug Fixes

* **ci:** run lexicon tests without local rtk ([956a290](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/956a290e2b6e606bb14a76033316735347d01c56))
* **ci:** run lexicon tests without local rtk ([a3623b3](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/a3623b3b80768b367006728c3fe6e2fb655ced55))
* **fidelity:** collect evidence from retained vocal notes ([1043b1f](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/1043b1fc8a08826f31d00d757746e1edc63970f1))
* **fidelity:** preserve source note evidence and linked staves ([9a715b2](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/9a715b29b4dc1feb66eade365f04addd9eef7ddf))
* **musescore:** retain standalone staves with external links ([35b3de2](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/35b3de22f4f878a3ecff3d98022042979ae52666))
* **phonetics:** preserve contextual French syllable readings ([05d4b35](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/05d4b359ef0a43ca46182462d63bbd10a86f3391))
* preserve French sung syllables for DiffSinger ([f6133a5](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/f6133a50fdfbb913cc762abca8085642b3b272ad))
* **ustx:** clean French syllable separators without lexical guesses ([e04120e](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/e04120ee94cc520aeeec72db246074204eb102f4))
* **ustx:** protect controls and numeric signs during syllable cleanup ([5e4c436](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/5e4c436fc1fcd71a5c070fa64051a4bb34b5f76c))

## [Unreleased] (2026-09-10)

This section records the current incremental fidelity work. It is intentionally
unreleased: the package version remains 0.6.3 until the remaining review items
are resolved and accepted.

### Features

* **phonetics:** add source-aware French and English DiffSinger profiles,
  contextual readings, French lexical data, liaison and silent-ending handling,
  and safe USTX syllable-separator cleanup. Explicit source readings remain
  authoritative; unknown words and unsupported voicebank phonemes stay visible
  as diagnostics instead of being guessed.
* **performance:** preserve authored MIDI/KAR pitch-bend and CC7/CC11
  performance data with physical port/channel ownership, exact source bounds,
  target-grid rounding, bounded sampling and explicit mapped/unsupported
  evidence.
* **score fidelity:** retain original note evidence, linked-staff topology,
  source-owned lyric continuations, repeat occurrences and typed Tie versus
  Extension provenance across projection and target routing.
* **score intensity:** interpret source dynamics, numeric note velocities,
  hairpins, text-line fades, niente tails, controller evidence and repeated
  playback routes with bounded cumulative provenance accounting for both USTX
  and SVP ledgers.

### Bug Fixes

* **openutau:** keep French contextual syllables and source pronunciation
  boundaries intact while avoiding unsupported DiffSinger phoneme labels such as
  raw English words or malformed separator fragments.
* **conversion:** preserve original note IDs, timing, pitch, lyrics, source
  tracks, backing parts and source bytes while moving eligible notes through
  polyphonic and linked-staff projections.
* **score parsing:** retain disabled, malformed, unmatched, source-only and
  zero-width expression declarations with typed ownership and explicit
  unresolved diagnostics; never invent a performed occurrence.
* **ledger validation:** validate schema-3 intensity context, exact rational
  bounds, source ownership, target placement, controller provenance and bounded
  evidence before publication, while keeping schema-2 and schema-3 records
  without intensity compatible.

### Verification

* The frozen iteration-5 candidate passed 834 Rust tests, strict Clippy,
  formatting and whitespace checks, the frontend gates, the native OpenUtau
  consumer suite, the private 264-case matrix, the pinned public OpenScore
  audit and the deterministic MuseScore render.
* The independent iteration-5 review also found additional route, provenance
  and bundle-adoption cases. They are recorded for the next incremental pass;
  the current implementation remains paused for review-limit handling. These
  checks do not claim acoustic equivalence across DiffSinger voices.

## [0.6.3](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.6.2...v0.6.3) (2026-09-03)


### Bug Fixes

* read lyric rows that never share an instant as one sung line ([#31](https://github.com/JoPadOfficiel/verse-convert-synth-v/issues/31)) ([3e86ef8](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/3e86ef8c2a33a874ac4e50a1aac55b826f3b3542))

## [0.6.2](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.6.1...v0.6.2) (2026-08-25)


### Bug Fixes

* three shapes a score writes that the conversion read wrong ([#29](https://github.com/JoPadOfficiel/verse-convert-synth-v/issues/29)) ([7d4d0e8](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/7d4d0e8c10f55123e986e008411bb6bd6b7b69a1))

## [0.6.1](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.6.0...v0.6.1) (2026-08-23)


### Bug Fixes

* sing the word a score spells across several notes ([#27](https://github.com/JoPadOfficiel/verse-convert-synth-v/issues/27)) ([c4674e5](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/c4674e519a7ed4c2192f5a7d99c57f339e4c4ae1))

## [0.6.0](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.5.0...v0.6.0) (2026-08-18)


Regenerating a project from this release does not reproduce the previous file:
note portamento and MuseScore part names both change. All of it landed in
[#25](https://github.com/JoPadOfficiel/verse-convert-synth-v/pull/25), squashed
into one commit
([7741de7](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/7741de79de2c4ad44a2c287283602582edab0f5c)).

### Bug Fixes

* **openutau:** state the opening tempo, so the file opens at all.
  `TimeAxis.BuildSegments` throws `First tempo must be at tick 0.` and abandons
  the load without saying why. 25 of 2645 corpus scores state their first tempo
  mark after the start and wrote exactly that map.
* **openutau:** give a note the portamento OpenUtau gives every note. The two
  pitch points were `±1 ms`, which is OpenUtau's own `Snap` preset — deliberately
  no portamento — while `UProject.CreateNote` uses `±40 ms`. Measured against a
  built 0.1.568, the rendered f0 stepped in one sample where the default glides
  over ~83 ms. That f0 is the tensor DiffSinger sings from.
* **engine:** split a voice that sounds two notes at once into one lane each. A
  vocal lane is monophonic in both targets; 21 lanes across 17 corpus scores were
  not. Synthesizer V sang one note of the stack and OpenUtau refused the export.
  The split runs on the lane that is sung, so an instrumental part is untouched.
* **engine:** prove the monophonic lane at the analysis gate rather than trust
  it, with its own wording — a lane sounding two notes at once is not a timing
  fault.
* **musescore:** keep the part names the author wrote. Names came from
  `trackName`, the template's instrument, so a score whose three sung parts were
  left as `Piano` produced three identical lanes while the author's names sat in
  `longName`.
* **musescore:** read a lyric extension written only as `ticks_f`. The unit was
  measured, not assumed: all 10968 corpus lyrics stating both agree on
  `ticks = ticks_f × 4 × Division`.
* **musicxml:** merge a tie only where the head ends exactly where the tail
  begins, the contiguity `musescore.rs` already required. A tie reopened across a
  rest sustained a note the score never sustains. A tail with nothing to merge
  into keeps its own pitch instead of leaving the score.
* **midi:** read a track's words once when it writes them in both encodings, and
  let the lyric event win over generic karaoke text. A track qualifies as karaoke
  on a line control plus two payloads, which two section markers satisfy: reading
  the text stream there sang `Chorus` and left seven of eight real words out.


### Features

* **ui:** say which source carries the most, where the source is chosen. The drop
  target separates scores from MIDI and names the evidence that differs — which
  note owns a syllable, which verse it belongs to, where a word is held.


### Tests

* add a generated MusicXML rhythm corpus and its invariants: four scores written
  by music21 covering 3-, 5-, 7-, 9- and 11-tuplets, a meter change per bar and
  ties across every barline. The generator runs out of CI and its output is the
  fixture, so CI stays offline and Python-free.
* all nine private parity tests pass, a first. Two were recorded as unfixable
  fixture mismatches; the `.mxl` of the same file projects the names the `.mscz`
  was dropping, which refutes that reading.


### Verified

Every projected note of 2645 corpus scores was compared against the file
written for it: 518138 Synthesizer V notes and 507521 OpenUtau notes, with no
divergence in pitch, onset, duration or lyric. Synthesizer V accepts all 2645;
OpenUtau accepts 2613, refusing 30 for a held syllable across a gap and 2 for a
rhythm its fixed 480-tick grid cannot state. Files OpenUtau would refuse to
open: 0, previously 25. Lanes sounding two notes at once: 0, previously 21.

## [0.5.0](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.4.9...v0.5.0) (2026-07-29)


### Features

* **engine:** move untexted notes to a muted companion lane ([0124b50](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/0124b50d8e2425891162d9305f9b7c9c0cc3bd80))
* OpenUtau target, and a vocal project that matches the score ([#22](https://github.com/JoPadOfficiel/verse-convert-synth-v/issues/22)) ([6434774](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/6434774835036315a8814e7ea9c688fac2262a0e))
* put the MuseScore stems inside the OpenUtau project ([2c30426](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/2c30426ccffa82f021bc8168cd3e9e097ec24db0))
* write OpenUtau .ustx projects beside Synthesizer V ones ([b80862a](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/b80862aa101250f96be743708ffda0fde50ee8f7))


### Bug Fixes

* give every macOS MuseScore 4 the score-load cooldown ([579b7e2](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/579b7e280566ffd0e10b2d1b62bb5db398579009))
* inventory a chord's lyric once, not once per lane ([a25b268](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/a25b2684737d4ecee905668b160b1f2c5487bc79))
* keep the bundle reachable under the OpenUtau target ([ea1ae20](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/ea1ae20e719e2cbe96afd854fe4f788b4806870d))
* **musescore:** one sung lane per written line, and a syllable sung once ([d587219](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/d587219fb745063b7f0e069963c274075b059c68))
* never open a bundle with every track muted ([1c79f6c](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/1c79f6cf61086eff0c2c10a8760e34c9341a1e52))
* never write a note with no word into a vocal project ([c5d90e8](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/c5d90e814ba6b0da3c2ba4f2fff2887b9f577657))
* show a warning count without expanding a row ([bea4a47](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/bea4a47170eda1a44e2b952cee7af3d0af2d2b7f))
* stop claiming a voice-database language ([09b95bc](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/09b95bc9c44e4d61c4acb7e471d95a0ad9fd927a))
* **ui:** count informational diagnostics apart from warnings ([1a1ff69](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/1a1ff69edc6190b4007f187db30f540b4a71169a))

## [0.4.9](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.4.8...v0.4.9) (2026-07-27)


### Bug Fixes

* let the window drive the layout instead of a fixed column ([#20](https://github.com/JoPadOfficiel/verse-convert-synth-v/issues/20)) ([afe1ba9](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/afe1ba978bfb63d1a046e86a8c394d5871b1772a))

## [0.4.8](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.4.7...v0.4.8) (2026-07-26)


### Bug Fixes

* split every source voice and lose no lyric ([#18](https://github.com/JoPadOfficiel/verse-convert-synth-v/issues/18)) ([4383c9f](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/4383c9fce95849da8685479799895de4bcf1e28d))

## [0.4.7](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.4.6...v0.4.7) (2026-07-26)


### Bug Fixes

* divide a MIDI into stems instead of asking MuseScore to ([#16](https://github.com/JoPadOfficiel/verse-convert-synth-v/issues/16)) ([c7c28fe](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/c7c28fea2e8e5f637d021b814371eaa7cea23e86))

## [0.4.6](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.4.5...v0.4.6) (2026-07-26)


### Bug Fixes

* resolve the release branch without fromJson ([#14](https://github.com/JoPadOfficiel/verse-convert-synth-v/issues/14)) ([b0abadb](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/b0abadb59061deab29065e45681ac626a272114d))

## [0.4.5](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.4.4...v0.4.5) (2026-07-26)


### Bug Fixes

* unroll MusicXML repeats score-wide and keep Cargo.lock released ([#12](https://github.com/JoPadOfficiel/verse-convert-synth-v/issues/12)) ([08f6977](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/08f6977acf7c66b4449698463f46cdff59665d76))

## [0.4.4](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.4.3...v0.4.4) (2026-07-26)


### Bug Fixes

* sing the refrain a repeated passage writes once ([#10](https://github.com/JoPadOfficiel/verse-convert-synth-v/issues/10)) ([8dc9919](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/8dc9919507bbdae9757c95d9693914c3940d8df5))

## [0.4.3](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.4.2...v0.4.3) (2026-07-26)


### Bug Fixes

* restore MuseScore projection fidelity — tie merging, score-level repeats, verse-per-pass ([#8](https://github.com/JoPadOfficiel/verse-convert-synth-v/issues/8)) ([7587f59](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/7587f59e5424fd29d5ee6ec91c592a8aec4e1287))

## [0.4.2](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.4.1...v0.4.2) (2026-07-25)


### Bug Fixes

* keep renderer work off shared destinations ([#6](https://github.com/JoPadOfficiel/verse-convert-synth-v/issues/6)) ([a6201c1](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/a6201c150154d27e317dd36588b82a50fdc3d5ca))

## [0.4.1](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.4.0...v0.4.1) (2026-07-25)


### Bug Fixes

* stabilize cross-platform conversion and progress ([#4](https://github.com/JoPadOfficiel/verse-convert-synth-v/issues/4)) ([72bc05f](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/72bc05f5c8ec793625edb8b251cf8fcd1f6ab596))

## [0.4.0](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.3.0...v0.4.0) (2026-07-25)


### Features

* preserve source parts and KAR lyrics ([bca0da7](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/bca0da7b32f60ad360a59642df9fca99a7623786))
* source-faithful conversion, track decomposition and release 0.4.0 ([25b488a](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/25b488a4bc2018b35e22c70e6299b667e02f7227))


### Bug Fixes

* finalize conversion paths, documentation and release 0.4.0 ([9d20747](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/9d207471e992e17e2224d188b15dfeb9c24cf2e3))

## [0.4.0](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.3.0...v0.4.0) (2026-07-25)

### Added

- Preserve the original Part → staff → source voice → projection-lane
  topology for MusicXML and MuseScore inputs instead of presenting technical
  chord lanes as independent source tracks.
- Bind detached KAR lyric streams to a melody only when the complete mapping
  is unique, injective, monotonic, timing-compatible, and non-percussive.
- Publish `.versebundle` schema v2 with one validated MuseScore WAV stem per
  note-bearing source Part plus a muted full-score reference mix.
- Support one user-installed MuseScore Studio 3.6.2+ or 4.x renderer, including
  strict master-score/Part extraction, executable identity checks, and bounded
  macOS MuseScore 4 shutdown retries.
- Add private multi-format regression gates and a pinned CC0 OpenScore Lieder
  auditor covering 1,352 scores and deterministic real-audio render samples.
- Add complete tracked documentation for architecture, supported formats,
  bundle schema, renderer setup, IPC contracts, development, testing,
  security, troubleshooting, deployment, and contribution.

### Fixed

- Keep genuinely lyricless notes empty instead of generating `la`, Japanese
  text, continuation markers, fallback pitches, or a synthetic C4 melody.
- Apply the `.kar` container profile consistently during analysis, direct SVP
  export, and complete bundle export.
- Report `nTracks` as the actual number of detailed projection lanes rather
  than copying the source Part count.
- Reject source timing that cannot map to integral Synthesizer V blick
  positions instead of silently rounding note or tempo positions.
- Preserve every source lyric lane, formatted MuseScore text, source voice,
  rest-only topology item, percussion identity, and ambiguous chord lyric as
  source evidence without inventing a target representation.
- Prevent incomplete, silent, misaligned, duplicate, oversized, or
  identity-mismatched Part renders from publishing a partial bundle.

### Reliability and compatibility

- Validate complete Part coverage, WAV headers/frame alignment, SHA-256
  identities, relative SVP audio references, preservation-ledger dispositions,
  and the final no-replace bundle after publication.
- Bound source parsing, MuseScore extraction, renderer logs/process trees,
  per-WAV size, aggregate audio size, Part count, and total render time.
- Keep analysis and vocal-only export available without MuseScore; fail
  complete bundle export explicitly when no compatible renderer is available.
- Build release artifacts for macOS, Windows, and build-qualified Linux on
  ARM64 and x86_64 with stable names and `SHA256SUMS`.

## [0.3.0](https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.2.0...v0.3.0) (2026-07-24)


### Features

* add source-faithful preservation bundles ([8b9b15d](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/8b9b15d674dae4e60e5d311e2d85da6e52188be4))
* **engine:** MIDI and karaoke parsing with score playback unrolling ([37a5e4d](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/37a5e4d47ffe55c074ceaeae1add15f065ffee68))
* **engine:** multi-track conversion, voice detection and .svp serialization ([20720b2](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/20720b2cde6c99d1c26d86de763898b2f9f05b7e))
* **engine:** MusicXML and native MuseScore importers with repeats, voltas and D.S./D.C. unrolling ([1f9a3e7](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/1f9a3e7b15663c895f5c6ddadf2e7dc640dedd58))
* **engine:** recognize French instrument and voice names in track classification ([2caaa61](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/2caaa61ec4b8f6b5d34dbfd5b514c9daa8faedf0))
* per-file Download opens a Save dialog with explicit destination ([bf172a1](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/bf172a1c0371cd2f3ff8078a276ebfa26d5ffa41))
* Tauri command layer with per-track overrides and input hardening ([2329d73](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/2329d7351d1e79d263b3ebb4431bd27bd0789f08))
* **ui:** direct per-file Download button ([d50ca52](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/d50ca523f2b95b34abcf32dc29f38d5fe9eaed8a))
* **ui:** shadcn interface with light/dark theming, batch conversion and Sings/Muted toggles ([5a1b1f3](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/5a1b1f3b9df287e91172ee5a9d1213ac3f6f5266))
* **ui:** show the saved .svp path after conversion ([2786f67](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/2786f67d43251177f624e1617d829ae9ce5121c5))


### Bug Fixes

* **engine:** robust rich-text extraction across all score formats ([0e7abfd](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/0e7abfdf04e7822186a74156cb616f7cc8dfdea2))
* harden source-faithful conversion and release ([74362e8](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/74362e80752907fc85f80ad773a0cfb2a7b475f6))
* **musescore:** read lyrics wrapped in inline formatting elements ([2fc142d](https://github.com/JoPadOfficiel/verse-convert-synth-v/commit/2fc142df5d2a326979550d0f4e4f8d8134420e35))

## [0.2.0] - 2026-07-24

### Added

- Preservation bundles containing the byte-identical source, editable vocal
  project, full-score reference audio, manifest, checksums, and disposition
  ledger.
- Native source-fidelity coverage for MIDI/KAR, MusicXML/MXL, and
  MuseScore/MSCZ projects.
- Explicit per-track vocal export overrides and separate projection of every
  source lyric lane.

### Fixed

- Preserve source-owned lyrics instead of filling missing syllables with
  synthetic `la` text.
- Keep instrumental and percussion material in the full-score reference mix
  without inventing vocal notes or pitches.
- Preserve supported repeat occurrences, offset/metronome tempos, additive
  meters, ties, grace notes, MIDI text bytes, and MusicXML elisions without
  heuristic reassignment; unsupported navigation now fails instead of
  truncating playback.
- Reject malformed or ambiguous timing and pitch data instead of silently
  substituting musical values.

### Security

- Bound archive/XML parsing and external rendering.
- Validate rendered audio and commit preservation bundles transactionally.
- Pin release workflow actions to immutable commits and verify tag, commit, and
  application versions before packaging.

[0.2.0]: https://github.com/JoPadOfficiel/verse-convert-synth-v/compare/v0.1.4...v0.2.0
