# Changelog

## [0.9.2](https://github.com/404Simon/mukke/compare/v0.9.1...v0.9.2) (2027-01-01)


### Bug Fixes

* **auth:** adapt to the argon2 0.6 api ([1a7332d](https://github.com/404Simon/mukke/commit/1a7332dd2fbaedcc56a5b4c190e27ec6baaa7670))
* **eternal:** reject jumps past the last beat ([83293ac](https://github.com/404Simon/mukke/commit/83293ac6f8a807dc72477be51c5a530253bd8a6a))
* **ingest:** cut artist names at the right byte ([2d968f2](https://github.com/404Simon/mukke/commit/2d968f22767ef274d3f35e16de17f88c17870c6b))
* **playlists:** return errors for bad positions ([4d46fc5](https://github.com/404Simon/mukke/commit/4d46fc5aa97f629759a0a3772b550331e0960b5b))
* **web:** keep subscribers when the player swaps ([6314e7a](https://github.com/404Simon/mukke/commit/6314e7a39bd5cd66c5d4c7819fe8a699b27aa126))

## [0.9.1](https://github.com/404Simon/mukke/compare/v0.9.0...v0.9.1) (2027-01-01)


### Bug Fixes

* **analyser:** return to CUDA 12 ([48ceb9c](https://github.com/404Simon/mukke/commit/48ceb9c87ee8784ff133024333345f9c50b1f64d))

## [0.9.0](https://github.com/404Simon/mukke/compare/v0.8.0...v0.9.0) (2027-01-01)


### Features

* **desktop:** add sidebar and card hover effects ([1128ec6](https://github.com/404Simon/mukke/commit/1128ec66d8bcc1178140ad455b81f7baadfe4c1d))
* **desktop:** unify hover styles across the app ([0903c65](https://github.com/404Simon/mukke/commit/0903c6552fadd178dbc248c1cbd7fc683bb1e7ca))
* **web:** add sidebar and card hover effects ([598c48d](https://github.com/404Simon/mukke/commit/598c48d35ff99053638a8b53e02dce66b208758d))
* **web:** unify hover styles across the app ([a015542](https://github.com/404Simon/mukke/commit/a01554249a9d6322deaf2f982e2bb2523cfd6353))


### Bug Fixes

* **android:** port the eternal bridge to jni 0.22 ([5cc53f5](https://github.com/404Simon/mukke/commit/5cc53f5698e5f9b91934584ade9f6e57c72f7769))
* **desktop:** format the sha2 0.11 digest ([b47a583](https://github.com/404Simon/mukke/commit/b47a58369ac9af2b416c8bc7889c1df2491bf8e1))
* **desktop:** refresh the lockfile ([e361163](https://github.com/404Simon/mukke/commit/e36116356162ace52905a95192fd7bd849617a26))
* **desktop:** update zbus to 6.12.0 ([5790693](https://github.com/404Simon/mukke/commit/579069395056023e5f3b4d401587a06ef9b99a14))

## [0.8.0](https://github.com/404Simon/mukke/compare/v0.7.0...v0.8.0) (2026-12-31)


### Features

* **desktop:** install released builds with Nix ([540f31b](https://github.com/404Simon/mukke/commit/540f31bdc7b319344928be9439a31af7489faec9))
* **server:** limit storage and imports per user ([fb659b2](https://github.com/404Simon/mukke/commit/fb659b27b3ba21cd4030894cdcea01c11d00c1d0))
* **server:** warn about untrusted proxies ([d359d10](https://github.com/404Simon/mukke/commit/d359d1042488ebc3c982478187710b6288bb7818))


### Bug Fixes

* **desktop:** open the file dialog for uploads ([f642ef7](https://github.com/404Simon/mukke/commit/f642ef7302a2474d19d1bbcfc3934ef37f363e83))
* **desktop:** update zbus ([d4ee98b](https://github.com/404Simon/mukke/commit/d4ee98b1d19a0276dfd1c807bbafde7e9c7a90ca))
* keep strangers from blocking logins ([5de72ea](https://github.com/404Simon/mukke/commit/5de72ea729b618769bce2bbf5ad27cec031dbee7))
* **server:** apply role changes to open sockets ([4555578](https://github.com/404Simon/mukke/commit/4555578257af37484d67e576ac4a7c62fb6108f9))
* **server:** bound the size of resized artwork ([d9ae95e](https://github.com/404Simon/mukke/commit/d9ae95e3e7c44fff26ab9d5bd1444a6ec0a61d9e))
* **server:** decode at most 15 minutes for analysis ([c4a4c3e](https://github.com/404Simon/mukke/commit/c4a4c3e4935e8f41be5316acd04a5c9ac9f42603))
* **server:** end stolen and unused sessions ([6ca88b8](https://github.com/404Simon/mukke/commit/6ca88b8c180a4ba4519a7068e0474a6e9a1e7742))
* **server:** import only from supported sites ([5f02e48](https://github.com/404Simon/mukke/commit/5f02e480a82ffd23e68050a6ab7d57bb085b184b))
* **server:** limit logins and password guesses ([1aaed91](https://github.com/404Simon/mukke/commit/1aaed914ad431890bec00775518c45a2460970b6))
* **server:** limit text fields in uploads ([99147df](https://github.com/404Simon/mukke/commit/99147df5deb09b94c02fc9a711905bbb6b38969b))
* **server:** run at most four transcodes at once ([163d762](https://github.com/404Simon/mukke/commit/163d762489a4ac98b49379044e5cd68bb79495e1))
* **server:** search for at most 16 words ([e26a4dc](https://github.com/404Simon/mukke/commit/e26a4dc5d523d0c56362b91a31a65faa8e620765))
* **server:** use at most 50 radio seeds ([4e93501](https://github.com/404Simon/mukke/commit/4e93501d40b9f15da694216f3784d40ff559649e))

## [0.7.0](https://github.com/404Simon/mukke/compare/v0.6.0...v0.7.0) (2026-12-30)


### Features

* **ops:** add Grafana dashboard and test stack ([b75e8f6](https://github.com/404Simon/mukke/commit/b75e8f61b0b1a7551b69500c76d979e50e20020c))
* **ops:** export detailed server metrics ([713536b](https://github.com/404Simon/mukke/commit/713536b27a88fc2767f06766310ab43ba540ced8))
* **ops:** serve metrics on a separate port ([a9d555a](https://github.com/404Simon/mukke/commit/a9d555a48318b8687b9f7d3b8f947d8a6a0f7619))

## [0.6.0](https://github.com/404Simon/mukke/compare/v0.5.0...v0.6.0) (2026-12-27)


### Features

* **library:** store who added a song ([0970a65](https://github.com/404Simon/mukke/commit/0970a657746b22cd3aaf544e6eb0c7ff66b07b57))
* show songs per period for every user ([5365117](https://github.com/404Simon/mukke/commit/536511735cfcbe369e4ddf3b598ad0425314e3a9))


### Bug Fixes

* **sync:** keep one like change per user ([fcebd52](https://github.com/404Simon/mukke/commit/fcebd52b47a918624ce81a3b9f0ad4709bc311ff))

## [0.5.0](https://github.com/404Simon/mukke/compare/v0.4.0...v0.5.0) (2026-12-26)


### Features

* **android:** send custom HTTP headers ([4bb9221](https://github.com/404Simon/mukke/commit/4bb9221611e530af36db012536c3d31056d0b2a1))
* **apps:** send custom HTTP headers ([165f958](https://github.com/404Simon/mukke/commit/165f958ff5fd966ba2571b801bc0941d5d641361))
* **desktop:** build signed deb and rpm packages ([744b57c](https://github.com/404Simon/mukke/commit/744b57cb4b4434e5681f9179995c88d86c48634f))
* **desktop:** send custom HTTP headers ([c147d1e](https://github.com/404Simon/mukke/commit/c147d1e64e9cd118dba66344da66ca9990dfe079))
* **docker:** log the version at startup ([b391469](https://github.com/404Simon/mukke/commit/b391469f8051932643eabe5b7b04ef359a7d4180))
* **docker:** make the proxy network a setting ([8de219d](https://github.com/404Simon/mukke/commit/8de219d72f763a741df58c6920fd0bf0d2838325))
* **docker:** run the analyser without a GPU ([0c82f55](https://github.com/404Simon/mukke/commit/0c82f552c6ef43b063da872b2c771156f883c4c4))
* **docker:** set up a server without editing compose.yml ([66c8b3c](https://github.com/404Simon/mukke/commit/66c8b3c7a6d089bcf773120a3bfb986b9de9bfb8))


### Bug Fixes

* **desktop:** make the service path portable ([1e2cf08](https://github.com/404Simon/mukke/commit/1e2cf084b75864fae6bd2a1ee5c39f2d239236a1))
* **desktop:** replace an outdated daemon ([216ab4e](https://github.com/404Simon/mukke/commit/216ab4e84d8bde622609039b507d7224fad80579))
* **desktop:** replace an outdated daemon ([ce20585](https://github.com/404Simon/mukke/commit/ce205857d50d1305fda67510b0d7f71ea7d7b2e8))
* **desktop:** support glibc 2.35 and newer ([3b1bd19](https://github.com/404Simon/mukke/commit/3b1bd19f7441df0e2f06c78335ea82830edd4f90))
* **desktop:** support glibc 2.35 and newer ([d75317e](https://github.com/404Simon/mukke/commit/d75317e2fb491d3838e7cda2e58b953ff9c12f0b))
* **docker:** wait for the analyser ([bb74aad](https://github.com/404Simon/mukke/commit/bb74aad894712e0241851d54f231ff8b0b5c45c3))

## [0.4.0](https://github.com/404Simon/mukke/compare/v0.3.0...v0.4.0) (2026-12-25)


### Features

* **android:** find similar songs from the menu ([f2b350a](https://github.com/404Simon/mukke/commit/f2b350a06f5394b51778063d60b3a4def6b49b47))
* count playlists and plays in user storage ([1a58c96](https://github.com/404Simon/mukke/commit/1a58c9683072a3ac09b8dfda9f9ffc7105f21647))
* **desktop:** find similar songs from the menu ([c6ac462](https://github.com/404Simon/mukke/commit/c6ac462cacd26e9d76a7cd8088583528dff04857))
* find similar and new songs with Taste::of_song ([99a65b2](https://github.com/404Simon/mukke/commit/99a65b28dcea66d1a35214b72408b87f882d2c69))
* **server:** count playlists and plays in storage_usage ([72e66f6](https://github.com/404Simon/mukke/commit/72e66f64595acd627e007da1d30ecf8400f67b41))
* **server:** discover new music for one song ([11ab669](https://github.com/404Simon/mukke/commit/11ab66927b68f194a91d6a5dfe51647d2d9e4cdc))
* **web:** find similar songs from the song menu ([275c18e](https://github.com/404Simon/mukke/commit/275c18e0bdb01ddee5d527e325547693cea8a9ad))


### Bug Fixes

* **android:** load admin sections independently ([4b4bbeb](https://github.com/404Simon/mukke/commit/4b4bbebe94b268103dd8cc4b8d0c3e19a731b571))
* **android:** show admin data as Admin.load fetches it ([11de9f4](https://github.com/404Simon/mukke/commit/11de9f479f51eb8f6708be55ba10957af95c218d))
* **android:** show admin data as it loads ([c10db78](https://github.com/404Simon/mukke/commit/c10db78b428369cd5293ebb500e018aedf3ea436))
* **server:** ignore reads in watcher::start ([2195a41](https://github.com/404Simon/mukke/commit/2195a41ea37f86b9de6ef7a7a91a780fc3faa254))
* **server:** stop rescanning when music is read ([ddaaac1](https://github.com/404Simon/mukke/commit/ddaaac1d4671508dba146db19aa49ab07258e22d))

## [0.3.0](https://github.com/404Simon/mukke/compare/v0.2.2...v0.3.0) (2026-12-24)


### Features

* **android:** add AdminScreen, stats and account settings ([f22eba0](https://github.com/404Simon/mukke/commit/f22eba0cc50ba1727a81bd63e51da0bbdecf9336))
* **android:** add the admin screen ([9b97b66](https://github.com/404Simon/mukke/commit/9b97b66a1ab1fd5980f0b586368838d38f90cbf1))
* **android:** change the password ([166dcf7](https://github.com/404Simon/mukke/commit/166dcf77fce045856387c2628e5465351883af9c))
* **android:** count running downloads ([da6c8fd](https://github.com/404Simon/mukke/commit/da6c8fd32f3b446e0764b4cf047f87033c4240b0))
* **android:** edit playlist descriptions ([b185af2](https://github.com/404Simon/mukke/commit/b185af2c48c366bb10c1cc5c2c92d0afff78383a))
* **android:** follow role changes ([802350b](https://github.com/404Simon/mukke/commit/802350b63d83a6d79f26fdb8e31ca973bbbfd26f))
* **android:** follow the beat map of other devices ([193850f](https://github.com/404Simon/mukke/commit/193850f9486b03a053a92ea00ea1ce4f01376a53))
* **android:** list and log out devices ([46de6dc](https://github.com/404Simon/mukke/commit/46de6dcc639576814eabef88c589e95d5915652b))
* **android:** load older downloads ([e14fe0f](https://github.com/404Simon/mukke/commit/e14fe0f80f31541b513ce1d652992a7c2df5e844))
* **android:** rename the device ([762cec3](https://github.com/404Simon/mukke/commit/762cec34330f632f71c6489d5137d1b98d789c5c))
* **android:** set the eternal threshold ([0f44983](https://github.com/404Simon/mukke/commit/0f449837b4d46b8c2a5c3305c085cff3824cc35c))
* **android:** show plays by day and top stats ([ae9ac6e](https://github.com/404Simon/mukke/commit/ae9ac6ebb27d649a31406bbe7de57ebc9a3ae2d9))
* **android:** show the beat map as a timeline ([3a502d3](https://github.com/404Simon/mukke/commit/3a502d39abf2e3b8b607d17b69d61dd082bdbff8))
* **android:** show upload progress ([179c73d](https://github.com/404Simon/mukke/commit/179c73d8a96abcf15c85520d9d359bcff32f3b2b))
* **android:** start a radio from an artist ([39338a5](https://github.com/404Simon/mukke/commit/39338a5ef30426eaf568a63e865626fcf7634f73))
* **desktop:** add queue and theme commands ([c4aa0f3](https://github.com/404Simon/mukke/commit/c4aa0f30493f92f2e6b5367d51cf05eb8705914f))
* **desktop:** add Route::Admin ([31acdae](https://github.com/404Simon/mukke/commit/31acdaece85ba7c35e1f716d49079f129d174ded))
* **desktop:** add the admin pages ([e100610](https://github.com/404Simon/mukke/commit/e100610e7adaca5f6facc0cd1029b3ed01209eb1))
* **desktop:** clear the music search ([8e1700b](https://github.com/404Simon/mukke/commit/8e1700b80b5eb47ed9c1825fb9a6f95a8e049b2d))
* **desktop:** close the small gaps to the web app ([e1d7351](https://github.com/404Simon/mukke/commit/e1d73519a9ded15ceda5b248e09cad67b1735171))
* **desktop:** count running downloads ([561ab7f](https://github.com/404Simon/mukke/commit/561ab7fc184afefd78f29162e9bc65c04cc8acd1))
* **desktop:** find songs or albums to download ([59fa13d](https://github.com/404Simon/mukke/commit/59fa13d50ffb8862d978649e131e5c47d803c8a1))
* **desktop:** follow role changes ([33b222a](https://github.com/404Simon/mukke/commit/33b222ad4f3fcb99e0c63ba90eb162d64ff365cf))
* **desktop:** follow the beat map of other devices ([dfe86c2](https://github.com/404Simon/mukke/commit/dfe86c2e8284c4d575a32e03a2a7f79f2cd25456))
* **desktop:** list page actions in the search ([3adb5e3](https://github.com/404Simon/mukke/commit/3adb5e3d0f724e45abe003fcff9eb60caf2333fe))
* **desktop:** load older downloads ([5bcc07d](https://github.com/404Simon/mukke/commit/5bcc07d4f9c82fb3d4c7dc652eed85c4cc44bf46))
* **desktop:** note that eternal mode restarts ([11d889d](https://github.com/404Simon/mukke/commit/11d889dfab4da14bde94e06e6e3512ac3084f890))
* **desktop:** remember the import playlist ([a07d819](https://github.com/404Simon/mukke/commit/a07d8194542cc923251235c9751bd86a26e89635))
* **desktop:** reveal passwords in settings ([f9fc023](https://github.com/404Simon/mukke/commit/f9fc02306654e291b5a435177024a56bf853dd37))
* **desktop:** search shortcuts with matches_shortcut ([94b51a4](https://github.com/404Simon/mukke/commit/94b51a4fbaed1620603fa9dd0ea877d17fc13d10))
* **desktop:** search the keyboard shortcuts ([4933303](https://github.com/404Simon/mukke/commit/4933303a619f64d6b46cd75cef3f5b5713d1bd0a))
* **desktop:** seek with more keys ([c9a60d0](https://github.com/404Simon/mukke/commit/c9a60d0c199b48d4feafb9cb1f60c4a2b5d99dfa))
* **desktop:** show library sizes to admins ([7bac093](https://github.com/404Simon/mukke/commit/7bac0938c37adc189dcee9a957a5f6b6a4583b11))
* **desktop:** show the first sync progress ([9943475](https://github.com/404Simon/mukke/commit/99434757efbc1b4d0a7060b6884a6501ebe1aacf))
* **desktop:** show upload progress ([34dc013](https://github.com/404Simon/mukke/commit/34dc013b58b4586310690664247f1a933fad8505))
* **desktop:** sort tracks in narrow windows ([1386905](https://github.com/404Simon/mukke/commit/1386905bea0ae2ac9870b1c3a0fd3d47f3e32b03))
* relay EternalMode.jump to every device ([b9fda4c](https://github.com/404Simon/mukke/commit/b9fda4c37a40611fb8daa1e4c9afcd921925147f))
* **server:** add GET /admin/storage ([83def73](https://github.com/404Simon/mukke/commit/83def73e2a77d8fb9717e81d0e35fb70fbf69bd9))
* **server:** relay eternal jumps ([1b20a52](https://github.com/404Simon/mukke/commit/1b20a52571c7ac34cbfd8e957c58c41f28bd5cad))
* **server:** report library sizes ([8571cb1](https://github.com/404Simon/mukke/commit/8571cb14fd6ff14b419e421f80afc0e6200f3578))
* **web:** follow the beat map of other devices ([6822fac](https://github.com/404Simon/mukke/commit/6822face83f73e6d12f16f44a2d043611eda3303))
* **web:** show library sizes to admins ([4207460](https://github.com/404Simon/mukke/commit/4207460e965d676558238eec1e309982e0db18f3))


### Bug Fixes

* **desktop:** announce each beat once ([ece1f28](https://github.com/404Simon/mukke/commit/ece1f2867c6d3062e368a347daa42f603b93e828))
* **desktop:** enlarge small click targets ([104139b](https://github.com/404Simon/mukke/commit/104139b67e7de7c9bc9c66d3ca10a1a5240b6dc9))
* **desktop:** reach track checkboxes by keyboard ([3ac5b91](https://github.com/404Simon/mukke/commit/3ac5b91e1815ffacef1f4ee48af5f1f45af0f00d))
* **desktop:** shorten the beat map summary ([5a8fb84](https://github.com/404Simon/mukke/commit/5a8fb84166e0d360fd03f98947bee0b27bdb6873))

## [0.2.2](https://github.com/404Simon/mukke/compare/v0.2.1...v0.2.2) (2026-12-24)


### Bug Fixes

* **server:** bound what one client can make the server do ([7f297b1](https://github.com/404Simon/mukke/commit/7f297b1a56c18baeb6a8b07e165047ebda5e3172))
* **server:** end sessions that should no longer work ([b971480](https://github.com/404Simon/mukke/commit/b971480b7cd31d7bb3e1db9f97d94f09a74419a7))
* **server:** keep imports out of hidden folders ([ea0a1d2](https://github.com/404Simon/mukke/commit/ea0a1d21d5b6af3826baae43b068f278368342b8))
* **server:** keep media out of shared caches ([e5e0779](https://github.com/404Simon/mukke/commit/e5e0779516a0c298ed78de6b1adfbbc0790cf440))
* **server:** keep media out of shared caches ([77eacc5](https://github.com/404Simon/mukke/commit/77eacc526f3d9d3462829bde83d28624fc2c2ef5))
* **server:** keep metrics off the public proxy ([c67db1e](https://github.com/404Simon/mukke/commit/c67db1e24c5afface54ef0c7c1780ffdf8461633))
* **server:** limit the size of socket messages ([390d9bd](https://github.com/404Simon/mukke/commit/390d9bdb7aabff864376cf16c56ee175f5af38fa))
* **server:** only embed thumbnails that are images ([77662f8](https://github.com/404Simon/mukke/commit/77662f8f249919de9397799134ec632e3052250c))
* **server:** only embed thumbnails that are images ([c7342a9](https://github.com/404Simon/mukke/commit/c7342a9961c7c045c9c3b46e2ce71cbbba181ba7))
* **server:** pass yt-dlp URLs after `--` ([f491ff5](https://github.com/404Simon/mukke/commit/f491ff5cabba8bf5561d4389b5cf1e2060414680))
* **server:** rate limit the address the proxy saw ([b7a0594](https://github.com/404Simon/mukke/commit/b7a0594bd73fa310ca1f1a464d9480b35746100e))
* **server:** round the eternal threshold ([a73c905](https://github.com/404Simon/mukke/commit/a73c905049a33463a026d50cc5dd99e9968e4a4e))
* **server:** strip leading dots in sanitize_segment ([e1b13da](https://github.com/404Simon/mukke/commit/e1b13dac9bedcd1f46af19892cab14bd293eb877))

## [0.2.1](https://github.com/404Simon/mukke/compare/v0.2.0...v0.2.1) (2026-12-24)


### Bug Fixes

* **server:** remove artists nothing refers to ([e26a6ea](https://github.com/404Simon/mukke/commit/e26a6eaad009fa201688c939e4de5bcd261c23f2))
* **server:** remove artists nothing refers to in run_scan ([1992e40](https://github.com/404Simon/mukke/commit/1992e4044108c0aa7ae8af9dbbc4667c34d9ec0e))

## [0.2.0](https://github.com/404Simon/mukke/compare/v0.1.2...v0.2.0) (2026-12-23)


### Features

* **desktop:** add the background player and CLI ([61ccf56](https://github.com/404Simon/mukke/commit/61ccf56499da529a6ea30e7f5d4e68f0189e185a))
* **desktop:** add the native app ([43f3f41](https://github.com/404Simon/mukke/commit/43f3f41ff986f26e8a5a1a0c13a61edc7c6838c0))
* **desktop:** customizable keys with a Vim profile ([57f7257](https://github.com/404Simon/mukke/commit/57f7257c192f65ec3e96f4814befe3034630d7bd))
* **desktop:** customizable keys with a Vim profile ([b78e9b4](https://github.com/404Simon/mukke/commit/b78e9b42f0b9eef2672bf02bd6ced8761167369c))
* **desktop:** Linux player, CLI and native app ([c8b6dd5](https://github.com/404Simon/mukke/commit/c8b6dd5cebec2b04efa13865084635686950c57c))
* **desktop:** list the library from the CLI ([70c601d](https://github.com/404Simon/mukke/commit/70c601d4645795853382ce751aab0ac5fdd1231e))
* **desktop:** open the menu by right click everywhere ([17e450b](https://github.com/404Simon/mukke/commit/17e450b9b9e9a398f88abfd973f2a9c7be3e2b2f))
* **desktop:** package it with Nix ([8abd8f2](https://github.com/404Simon/mukke/commit/8abd8f22aeaa4c6c14b414af9fbcb63f2bbd7d01))
* **desktop:** play and pause with space ([887c20d](https://github.com/404Simon/mukke/commit/887c20df8f27756b4a8bf4bb9ee998328c7fe576))
* **server:** import chosen tracks of an album ([c2620c6](https://github.com/404Simon/mukke/commit/c2620c6d49d39764f248d8df6fb0245363c96b17))
* **server:** let admins delete a track ([158d871](https://github.com/404Simon/mukke/commit/158d8712e3e6d38071e4b310705953c726529114))


### Bug Fixes

* **api:** shuffle the whole queue after a song ([e9ca000](https://github.com/404Simon/mukke/commit/e9ca0003e4932e5c21a679394e12bc9df3373e62))
* **desktop:** align settings and home with the web ([ec7dd73](https://github.com/404Simon/mukke/commit/ec7dd73fe535bd978bc74aa297daec83ec4dc262))
* **desktop:** brighten text instead of filling it ([eda3bf0](https://github.com/404Simon/mukke/commit/eda3bf03cdecb991ebbae1a97a8237d214c1fc9e))
* **desktop:** close menus on an outside click ([0c4b8b1](https://github.com/404Simon/mukke/commit/0c4b8b1544d5171f6e8253b2c4ec7397af7934eb))
* **desktop:** cut long artist lists off at the end ([fef0463](https://github.com/404Simon/mukke/commit/fef0463a7e8ee847ef6504b14767988f4e39bc1b))
* **desktop:** fit small windows ([23250cc](https://github.com/404Simon/mukke/commit/23250cce272d94d5397de7585182bafcc3b8460e))
* **desktop:** keep the top bar above the page title ([e93337f](https://github.com/404Simon/mukke/commit/e93337f624173619b66f00d69ac64bec11436c68))
* **desktop:** make filters and playlist drops work ([ffc5172](https://github.com/404Simon/mukke/commit/ffc5172ada28c5799285d9bb6a7cb8198d9f54e6))
* **desktop:** match the web cover size ([dfe4e2e](https://github.com/404Simon/mukke/commit/dfe4e2e237e725d84736438ea7dc85820ebfca94))
* **desktop:** play AAC files without gaps ([83ae787](https://github.com/404Simon/mukke/commit/83ae78788174d8f4cd0747f7c1e97081d94a97ea))
* **desktop:** reconnect when the player restarts ([3a1ebc3](https://github.com/404Simon/mukke/commit/3a1ebc37e7a145743aa727570ac61950c678ceff))
* **desktop:** show covers as soon as they load ([86eb5aa](https://github.com/404Simon/mukke/commit/86eb5aafb67bb28848af75048cc175f072ed9f7b))
* **desktop:** survive a closed pipe in the CLI ([1e56498](https://github.com/404Simon/mukke/commit/1e564980dfa6de5209fff1cc0266edb52efb5536))
* **desktop:** wait for slow uploads and analysis ([2f78004](https://github.com/404Simon/mukke/commit/2f78004df867fe863541265d31735de10edcca04))
* import album audio instead of music videos ([4c07ab0](https://github.com/404Simon/mukke/commit/4c07ab0b92881e438112438d455811d7f471318a))
* **server:** identify artists and albums by name ([0ee8350](https://github.com/404Simon/mukke/commit/0ee835036842beb37e371a5f870dd70aab632ac2))
* **server:** import clean albums without duplicate artists ([1753738](https://github.com/404Simon/mukke/commit/1753738cf6f21e4686e5200baf3037477100ab93))
* **server:** keep the artist names of albums ([1519141](https://github.com/404Simon/mukke/commit/151914109d81cc8da7fb74d78f92f28eaa44bc66))


### Performance Improvements

* **desktop:** build Nix dependencies only once ([626042d](https://github.com/404Simon/mukke/commit/626042dab2ff0277d9345632f1344b91a568d04f))

## [0.1.2](https://github.com/404Simon/mukke/compare/v0.1.1...v0.1.2) (2026-12-23)


### Bug Fixes

* **android:** slide NavHost pages on predictive back ([7790061](https://github.com/404Simon/mukke/commit/7790061dc5006b5841d57757314cab8a858e73e5))
* **android:** slide pages on predictive back ([f34ad8a](https://github.com/404Simon/mukke/commit/f34ad8a3b8355268c3cf66bd22e87c14f9a0e85c))

## [0.1.1](https://github.com/404Simon/mukke/compare/v0.1.0...v0.1.1) (2026-12-23)


### Bug Fixes

* **android:** install the NDK for release builds ([795517c](https://github.com/404Simon/mukke/commit/795517cfbaeb27a6076d02d7479870d104bed2e1))
* **android:** install the NDK for release builds ([9ff6ac7](https://github.com/404Simon/mukke/commit/9ff6ac70e130c7cef9c18b66ee50137330ca6ce0))

## 0.1.0 (2026-12-23)


### Features

* **android:** add connect, eternal and crossfade ([312af7d](https://github.com/404Simon/mukke/commit/312af7d5831babb909788c7ca3cd8604b9584a1e))
* **android:** add radio and autoplay ([7d622f6](https://github.com/404Simon/mukke/commit/7d622f6ebee11d67a3fd905fa9ade925c8cef640))
* **android:** add the discover screen ([9259925](https://github.com/404Simon/mukke/commit/9259925561f5d21997f58078bb055644f97e4ff0))
* **android:** add the offline-capable app ([0de1085](https://github.com/404Simon/mukke/commit/0de1085286b90394b996d670cbfb5a07863801d3))
* **android:** connect SoundCloud in settings ([c30363d](https://github.com/404Simon/mukke/commit/c30363ddf66f52b5f0d72d2362337ee4b55649f1))
* **android:** overhaul motion across the app ([0628cf8](https://github.com/404Simon/mukke/commit/0628cf85092b2e051e3961b74618c56799a4a8ba))
* **android:** reorder the queue by holding a song ([d55f4df](https://github.com/404Simon/mukke/commit/d55f4df44b27990e9582863e307a90bfec516887))
* **android:** swipe music into the queue ([2e34c28](https://github.com/404Simon/mukke/commit/2e34c28d075745c7ab21d69c69c3b6488e689a59))
* **discover:** suggest new music that fits the taste ([8bb0a93](https://github.com/404Simon/mukke/commit/8bb0a933a47cdcb8041dd64ec86ae29cca851602))
* **docker:** add the optional analyser ([e12b459](https://github.com/404Simon/mukke/commit/e12b459fde827a0d26ecbbe2536e92d9e9aa4ea3))
* **eternal:** add the Android playback core ([fa36be7](https://github.com/404Simon/mukke/commit/fa36be718ff9f33991391660fd44c0d63c1e5bb6))
* **eternal:** analyse tracks on the server ([3b8801f](https://github.com/404Simon/mukke/commit/3b8801f35adaec25f87592fd9b65f67788f80edd))
* **ingest:** sync liked songs from SoundCloud ([eb6ce88](https://github.com/404Simon/mukke/commit/eb6ce889b52402752d4f772c7aa94c4afd730baf))
* **motion:** unify motion across both apps ([2cad46a](https://github.com/404Simon/mukke/commit/2cad46a440a62d977e9d33cc09ee225b3aba8a64))
* **queue:** reorder by holding a song ([ab83c0e](https://github.com/404Simon/mukke/commit/ab83c0ee7f97833a19c31abbdb10c6ab43621e28))
* **queue:** swipe music into the queue ([a197929](https://github.com/404Simon/mukke/commit/a1979297d0d8660393804eaa1b5af1ab6df0c099))
* S9 container, embedded web app, health, metrics, backup ([673ff24](https://github.com/404Simon/mukke/commit/673ff240822daae4ab679fbbedd9fbb656bdfc29))
* **server:** discover music that fits the taste ([190e3f3](https://github.com/404Simon/mukke/commit/190e3f301573fcda0f580fa1ab666617cf284c4f))
* **server:** dismiss finished ingest jobs, fill playlists with duplicates, real song artists ([f41a1cf](https://github.com/404Simon/mukke/commit/f41a1cfe07d5b565b577b2e4a18642ce21c1f73d))
* **server:** find songs that sound alike ([ad54311](https://github.com/404Simon/mukke/commit/ad5431119903ec6bac0d3500f7e18771929ad57c))
* **server:** module start hooks and peer address for handlers ([7a32a75](https://github.com/404Simon/mukke/commit/7a32a7556f4eff0ecd53cc2c0b6bc6d76f413775))
* **server:** MUKKE_LOGIN_LIMIT, Playwright raises it ([157d69b](https://github.com/404Simon/mukke/commit/157d69b6266220e433f20a690666f217bc7c364f))
* **server:** resume downloads and fetch high-resolution artwork ([c444b87](https://github.com/404Simon/mukke/commit/c444b87c71e8ecbb29f76ffb81798a532219e139))
* **server:** S1 auth, users, devices, guest PINs ([a78704a](https://github.com/404Simon/mukke/commit/a78704a86133b07f4a8281587ab30dd51b414898))
* **server:** S2 library scanner and importer ([003e3fd](https://github.com/404Simon/mukke/commit/003e3fdc71af616d322d0dccab2ced728d175d6f))
* **server:** S3 streaming, transcoding, artwork ([9bc08ac](https://github.com/404Simon/mukke/commit/9bc08ac0a32c73b19556d0f159a5a95f88b58fc7))
* **server:** S4 catalog reads, search, lyrics, eternal store ([d6ff64c](https://github.com/404Simon/mukke/commit/d6ff64c0e6f715a7a4c73e6b57ed97aac3787672))
* **server:** S5 sync log and sync endpoint ([5cb289a](https://github.com/404Simon/mukke/commit/5cb289a84fe52ef73765ccef7a918cd5b4e03c0b))
* **server:** S6 playlists, likes, plays, stats ([bfa785b](https://github.com/404Simon/mukke/commit/bfa785b18a042f9c4d9894212cba077fe54647d6))
* **server:** S7 WebSocket hub and Connect sessions ([c92212b](https://github.com/404Simon/mukke/commit/c92212b7e199ea07ffc5a693dd21f129af505758))
* **server:** S8 downloads and uploads ([bd09016](https://github.com/404Simon/mukke/commit/bd09016326a31555281c9b0baad61a1b890d8107))
* **server:** serve track waveforms ([6933202](https://github.com/404Simon/mukke/commit/69332027466b106d622fbc6a365725ed9411ed06))
* **server:** sync liked songs from SoundCloud ([339c2f5](https://github.com/404Simon/mukke/commit/339c2f5a97907895996692eac107fc16a1d4727b))
* **similar:** add song radio, similar songs and autoplay ([7363c8c](https://github.com/404Simon/mukke/commit/7363c8cb88597dc292e66336de82ec3b6287ae18))
* **web:** adapt command palette and shortcut help for touch ([6d84574](https://github.com/404Simon/mukke/commit/6d8457441c1884e00d25cfe25731fde5e1c0ada0))
* **web:** adapt ingest layout for small touch screens ([f2be201](https://github.com/404Simon/mukke/commit/f2be20106a1eafb3bbceafb8026877787e88f35b))
* **web:** add clear button to download search ([69378c6](https://github.com/404Simon/mukke/commit/69378c67e0b27ae54ebc041f606747a8a438071d))
* **web:** add mobile keyboard attributes to form fields ([c3ce4d8](https://github.com/404Simon/mukke/commit/c3ce4d873829b238c55d598f4195acfdaf839d30))
* **web:** add password visibility toggle and hidden username fields ([32f4368](https://github.com/404Simon/mukke/commit/32f4368d7e444261c59a0b9c1691ffb780a29f9d))
* **web:** add radio, similar songs and autoplay ([0a6a11d](https://github.com/404Simon/mukke/commit/0a6a11d8262dd02821ebcbcddfebd4ad3f85dc50))
* **web:** add splash, manifest and service worker ([830cae9](https://github.com/404Simon/mukke/commit/830cae9e30df1505fad23a02934f559155b89a37))
* **web:** add the discover page ([d269ba3](https://github.com/404Simon/mukke/commit/d269ba39e097b4e1ca00a8611eb7f792f10c9b38))
* **web:** add touch press states and app-like selection ([bcf26d5](https://github.com/404Simon/mukke/commit/bcf26d54df0b6c12884ee2cbd6b2b174196853eb))
* **web:** anchor toasts top on phones and above player on desktop ([b33ee45](https://github.com/404Simon/mukke/commit/b33ee45262bd416a092db5bd1a836119ba3fc1cc))
* **web:** base css dvh touch hygiene and reduced-motion spinner ([1b53e5a](https://github.com/404Simon/mukke/commit/1b53e5a3cadb5d2165179bd6e84836184476428a))
* **web:** bound popups to viewport and add touch context-menu trigger ([6ca088b](https://github.com/404Simon/mukke/commit/6ca088bddc556ed7f423b2ce9773dcf4d381bf9c))
* **web:** click plays and token rows in liked, history and playlist lists ([d13e0e0](https://github.com/404Simon/mukke/commit/d13e0e00dd6aaa34feddd8670021b82221e5ae4a))
* **web:** click plays, token-sized rows and shared menu in TrackList ([66a474c](https://github.com/404Simon/mukke/commit/66a474c448ebf39be8d2aae56bd49b494b3ab069))
* **web:** compact album and artist headers, one scroller on artist page ([7122fbf](https://github.com/404Simon/mukke/commit/7122fbfaa5e07c31b6688c430f6b384831f33b1a))
* **web:** connect SoundCloud in settings ([0414634](https://github.com/404Simon/mukke/commit/0414634c854a997c381ac55ad609f9968897c6e6))
* **web:** device picker in topbar with icon trigger ([155da3f](https://github.com/404Simon/mukke/commit/155da3fec3f58f42b56c32c26c1f01b24a3a801b))
* **web:** dialog back-dismiss and bottom-sheet layout below sm ([9149eaa](https://github.com/404Simon/mukke/commit/9149eaaf53dde784eb2084309e69a8510957b2b2))
* **web:** dismiss finished jobs and clear finished ([7e6e948](https://github.com/404Simon/mukke/commit/7e6e948930e0b0877a37f318a6d5ad952c70ca6a))
* **web:** download song or album from any palette search ([f6e3757](https://github.com/404Simon/mukke/commit/f6e37576213417ed5f88e51b37705ee48dfe2ecb))
* **web:** eternal canvas draws only when beat, jumps or size change; cap DPR at 2 ([0af5e56](https://github.com/404Simon/mukke/commit/0af5e56d53727976e5d4b15ec4d0461e2fa49102))
* **web:** full player transport, md side-by-side layout and hinge postures ([ddb6107](https://github.com/404Simon/mukke/commit/ddb6107ea4ee7e8dcd7bf8a2aa5afb13353ab76b))
* **web:** lyrics paint-once when paused, smooth auto-scroll with back-to-line ([823731b](https://github.com/404Simon/mukke/commit/823731b193175abed3ec978583c9bd52006dbcee))
* **web:** M1 base CSS, primitives and overlays ([a9f4f05](https://github.com/404Simon/mukke/commit/a9f4f058c73a69b5d59562bdfb5b4fd52678ea89))
* **web:** M2 shell, navigation and PWA ([bb61300](https://github.com/404Simon/mukke/commit/bb6130038b1d2910603c01004b64621f679cb930))
* **web:** M3 adaptive player ([7d7b37e](https://github.com/404Simon/mukke/commit/7d7b37ea19343ffa46ca1cb0232abfb172c15923))
* **web:** M5 library and playlist lists on touch ([8166980](https://github.com/404Simon/mukke/commit/81669800131d9fb6b3ef7b8929ff795bd3b68276))
* **web:** M7 forms, admin and downloads on touch ([cee61f4](https://github.com/404Simon/mukke/commit/cee61f435e56c6327ffce68ceda1efb9e25f509f))
* **web:** make auth pages scrollable and enlarge guest keypad ([d36a134](https://github.com/404Simon/mukke/commit/d36a13499ba10ba05467ee2b665fb13fd04b3a84))
* **web:** media session refreshPosition with 1s interval while playing ([9575619](https://github.com/404Simon/mukke/commit/9575619bb36e42baf1694f0e5bf294ea1be90fcf))
* **web:** mount shell by layout mode with rail and tab bar ([789e1c2](https://github.com/404Simon/mukke/commit/789e1c20d65a8b3b8497fca220997bc71c198681))
* **web:** one adaptive player bar with shared transport parts ([585b463](https://github.com/404Simon/mukke/commit/585b463d676a84523fa06686be34163b8b7251b3))
* **web:** overhaul motion across the app ([eec3a3f](https://github.com/404Simon/mukke/commit/eec3a3fa3e4ffeb8c00c384cd1289d148a91dc93))
* **web:** plan mobile pass with shared size tokens and layout modes ([ab7190f](https://github.com/404Simon/mukke/commit/ab7190f4db163e84bf172bcd63ea879975e6e3a0))
* **web:** plan mobile pass with shared size tokens and layout modes ([0d2ce7b](https://github.com/404Simon/mukke/commit/0d2ce7b03c9ef515bd7c973c6677b2455fdfef2d))
* **web:** preload routes on intent and add route skeleton ([3b95809](https://github.com/404Simon/mukke/commit/3b958095184018897feb27c6c370ee964b81889b))
* **web:** queue reorder by pointer drag, tap row to play ([3da7f1b](https://github.com/404Simon/mukke/commit/3da7f1b30850be1dbc9d88cf2e7f351e4efc8e9e))
* **web:** redesign every page around the artwork ([276c147](https://github.com/404Simon/mukke/commit/276c147bb2b11d95cd7922a7223c3547b12d2c48))
* **web:** redesign phone player and full-screen queue ([de28ede](https://github.com/404Simon/mukke/commit/de28ede3dedecac9c997a90ce3f934e6a725ae79))
* **web:** redesign phone player and lighten queue ([8b9c350](https://github.com/404Simon/mukke/commit/8b9c35030d23a170665862903563e087c304ac94))
* **web:** remove local size overrides in admin, settings and ingest ([4bc9174](https://github.com/404Simon/mukke/commit/4bc9174b1c0417c7371389e4cd56b69c057957ad))
* **web:** reorder by holding a song ([61f25ff](https://github.com/404Simon/mukke/commit/61f25ff21f233be9b8266b342dd212772856325d))
* **web:** seek bar hit height, drag bubble, measured seek, paused paint-once ([719fc85](https://github.com/404Simon/mukke/commit/719fc8540669df6a3576cdebaa3cdf6017548c1d))
* **web:** set now-playing tint via CSS variable instead of state ([d5a220e](https://github.com/404Simon/mukke/commit/d5a220e496f6b639fca89bc01f7c7b582e73c63a))
* **web:** sheet bottom variant, safe-area edges and swipe dismissal ([278cbb4](https://github.com/404Simon/mukke/commit/278cbb497ec5c4b9e71c0b4cca97badabc61d188))
* **web:** show scan errors and last-admin reason without title attributes ([29b5804](https://github.com/404Simon/mukke/commit/29b58040c9fb1bdab56aa7d3c4895dba606abe0c))
* **web:** show spinner in transport while buffering ([3978b51](https://github.com/404Simon/mukke/commit/3978b511aa3a13d7a87b331f8c99578e0aecc9e7))
* **web:** size ui primitives from control tokens ([0bc4174](https://github.com/404Simon/mukke/commit/0bc4174fc93db6d54d8ad6dbe7e2456fa55e6a9e))
* **web:** skip view transitions under reduced motion and cache player selectors ([6460b4a](https://github.com/404Simon/mukke/commit/6460b4aacf858a519203f85ebe485ac7ca7451af))
* **web:** stack admin rows on small screens with taller row heights ([ce4d66d](https://github.com/404Simon/mukke/commit/ce4d66d52a6d3cb11aa72204a4b2532f4aaa68d8))
* **web:** store hooks for tracks and artists, anchored album grid ([8a93d8b](https://github.com/404Simon/mukke/commit/8a93d8b4923ab182d7c5c7b588a362a10b58645f))
* **web:** swipe music into the queue ([e872d29](https://github.com/404Simon/mukke/commit/e872d29c19c7fb681ebf544b9928cd6962495809))
* **web:** virtualized playlists grid and playlist summaries ([f54bc3b](https://github.com/404Simon/mukke/commit/f54bc3b1c786ec5be71fc50983bc97a29e482900))
* **web:** W1 shell, auth, data layer ([8c5c90c](https://github.com/404Simon/mukke/commit/8c5c90cedef03a6d8e56bb9733a3822a630bcb53))
* **web:** W2 audio engine and eternal mode ([a6e8251](https://github.com/404Simon/mukke/commit/a6e825180802702c793bea0bbdd0c620086968c2))
* **web:** W3 library and search UI ([c3ad016](https://github.com/404Simon/mukke/commit/c3ad0166797fb1fc209da108995b62352ecd7f0a))
* **web:** W4 player UI, queue, lyrics, eternal view ([455e1d5](https://github.com/404Simon/mukke/commit/455e1d5b40e08612d50ff1f53ca65aa41eca8dd1))
* **web:** W5 playlists, likes, history ([2e55042](https://github.com/404Simon/mukke/commit/2e55042ee48cde1ad201586a6c47060c12e259fd))
* **web:** W6 downloads UI and album preview ([e2a5d3f](https://github.com/404Simon/mukke/commit/e2a5d3ff9dc4141cbcde8c1a7978300846a1665b))
* **web:** W7 Connect client and device picker ([e2b995e](https://github.com/404Simon/mukke/commit/e2b995e05bc38e854d7a11b1c070adc5f6381584))
* **web:** W8 settings and admin ([df9d76d](https://github.com/404Simon/mukke/commit/df9d76d3362a40aadcdc581263c0f32c028a6076))
* WP0 foundation and contract ([2e5987a](https://github.com/404Simon/mukke/commit/2e5987aa3288fd75173de70a02f64e77c33a63fc))


### Bug Fixes

* **analyser:** release GPU memory after each run ([9d93b9d](https://github.com/404Simon/mukke/commit/9d93b9d96f80a39c1cdd4af3f785f675ec45c187))
* **analyser:** release GPU memory after each run ([a8cd187](https://github.com/404Simon/mukke/commit/a8cd1871c0e8093ffb04714e97313e568eea1eb2))
* **android:** report failed handoffs ([7815cd9](https://github.com/404Simon/mukke/commit/7815cd963de17a779f5fdf06fdd07e7f06da3150))
* **android:** settle and clip PlayerSheet ([b2aa715](https://github.com/404Simon/mukke/commit/b2aa7158c5bf9e3fcb4865c02d234c356153c5bf))
* **android:** settle and clip the player sheet ([4a74a86](https://github.com/404Simon/mukke/commit/4a74a86301553065d7eeee03f0f7ab81e8dcae5f))
* **api:** camelCase fields in tagged enum variants, test that the schema has no snake_case properties ([935318f](https://github.com/404Simon/mukke/commit/935318f0f2e5bbbe62f1e8ac0c7b35e7340198f9))
* **connect:** hand playback back when a transfer fails ([a273158](https://github.com/404Simon/mukke/commit/a273158a0fc572e97df09ae272dd0dc0f2e344f5))
* **docker:** repair and slim the server image ([a84eec2](https://github.com/404Simon/mukke/commit/a84eec294ec0ea676b2abd875dfbb35ca9a88854))
* mock only fills 501s, WebSocket messages in OpenAPI, no dangling schema refs, W1 owns its e2e spec ([9f54b9e](https://github.com/404Simon/mukke/commit/9f54b9e563a42c7f4b4ed22a3f7beb88f8a974a4))
* **server:** absolute paths, drop placeholder tests, W8 audio ownership ([f1565b0](https://github.com/404Simon/mukke/commit/f1565b0b0f370e2826d2c9f81a76e27a593b7e99))
* **server:** allow artwork and font CSP sources ([1499244](https://github.com/404Simon/mukke/commit/1499244658666994922580bf49c6b76e99ae0cdb))
* **server:** external tools start without LD_LIBRARY_PATH ([b536c69](https://github.com/404Simon/mukke/commit/b536c69ef40a10e40946a9b8c2a6a54b5bab2cc6))
* **server:** fetch 1200px cover art and allow large tags ([4a8c001](https://github.com/404Simon/mukke/commit/4a8c0013ee4018f71a71bb36dbff6e0210cf14fa))
* **server:** fetch 1200px cover art and allow large tags ([9c5527a](https://github.com/404Simon/mukke/commit/9c5527a3ce43ee4252b2ad8687d3c66ce05788a3))
* **server:** flush transcode writes before readers see them ([8bb7999](https://github.com/404Simon/mukke/commit/8bb7999cb5311957e6eb7e4405df91b930a63544))
* **server:** hand playback back when it fails ([82c3597](https://github.com/404Simon/mukke/commit/82c35974a86b9b2345632d8cecd150d7202c72aa))
* **server:** never compress audio; just sqlx-prepare with a throwaway database ([0fa57d1](https://github.com/404Simon/mukke/commit/0fa57d1008d07567a75f9ac0d26f1c1e8b441016))
* **server:** skip previews the analyser rejects ([63c5199](https://github.com/404Simon/mukke/commit/63c51994410b3ff3e06e7ba0c57188d9b023ceb3))
* **server:** use one musicbrainz release per album ([bc90702](https://github.com/404Simon/mukke/commit/bc90702f4a5ee8c5f8dd04a007e253e52c4b2586))
* **server:** use one musicbrainz release per album ([93967f8](https://github.com/404Simon/mukke/commit/93967f84f0fef8d2dc0f5cc828a841097c2d61bd))
* **web:** add hit area to theme radio items ([a079b5c](https://github.com/404Simon/mukke/commit/a079b5c4f52e7317c7dc3c79ea426416350f8ff6))
* **web:** big picture controls switch its own panel ([788e2d5](https://github.com/404Simon/mukke/commit/788e2d5fe021222e222eb4f579d4894a79904cc0))
* **web:** constrain list scrollers under the shared context menu trigger ([b1c9a22](https://github.com/404Simon/mukke/commit/b1c9a2267066ab460e32f3370dbb5cd129533614))
* **web:** enforce 56px guest keypad buttons over primitive coarse height ([3a8a25b](https://github.com/404Simon/mukke/commit/3a8a25ba7c9006dc4ef845da17489ead32bd1251))
* **web:** feed media session position refresh, drop the unused miniPlayer slot ([8462bd1](https://github.com/404Simon/mukke/commit/8462bd176579b8cfbcc03294597ec0610e01ae0b))
* **web:** full-width seek bar with controls below ([fb5cdce](https://github.com/404Simon/mukke/commit/fb5cdce5f369df1b50e74b49eeb5ed41a9ad4182))
* **web:** integration fixes for the mobile pass ([87fcd62](https://github.com/404Simon/mukke/commit/87fcd627a4955b40d8afd933c282ad7d109a0cd3))
* **web:** keep Connect mode changes until the server confirms them ([1eb09a5](https://github.com/404Simon/mukke/commit/1eb09a534ed267ebeaf97ebbe009524ee03d1ee1))
* **web:** keep mode changes made before the socket opens ([e052ba3](https://github.com/404Simon/mukke/commit/e052ba3007e5713c6d5f5344bea548cbaa2e086c))
* **web:** keep palette titles visible next to long subtitles ([34d6e9e](https://github.com/404Simon/mukke/commit/34d6e9e554e1eb15b8903435f8e12ced7b6dc177))
* **web:** keep pending mode changes over older session echoes ([06846bf](https://github.com/404Simon/mukke/commit/06846bf7acc6641d23a982f89fd936be1b40f90f))
* **web:** keep playing across reconnects ([d6c8eec](https://github.com/404Simon/mukke/commit/d6c8eec1a0e302fa47af0313862bdc0d064b1a8b))
* **web:** light theme contrast and slider labels ([8594b1d](https://github.com/404Simon/mukke/commit/8594b1d3025b33c2bae3aa8dec6302b5576d857a))
* **web:** lighten queue and separate eternal view toggle ([b55342c](https://github.com/404Simon/mukke/commit/b55342c81216c5ec4b32b3328ecec9ec0b286db8))
* **web:** name the password toggle so it does not match the Password label ([9763610](https://github.com/404Simon/mukke/commit/976361056d3e6e1fff9598a4729394b4621a7c53))
* **web:** navigate from drawer and palette after their history entry is gone ([6871021](https://github.com/404Simon/mukke/commit/6871021f2fd18ca4daa130007824e5abf975ff9e))
* **web:** no account requests after logout ([5bd2bc9](https://github.com/404Simon/mukke/commit/5bd2bc959b659243412bf91ba3babc1487d55263))
* **web:** no duplicate nav items after hot reload ([02698ef](https://github.com/404Simon/mukke/commit/02698efb8d3428322f6e3f50c0ef1329d10fba31))
* **web:** re-observe player bar width after compact switch; fix mobile e2e navigation ([47fc397](https://github.com/404Simon/mukke/commit/47fc39751b299b46d57c450e7dfcddfe1b887abf))
* **web:** release overlay history entry on unmount, keep caller icon sizes ([e496445](https://github.com/404Simon/mukke/commit/e496445defe075c5b54aced8ab30f4f12f0fc5be))
* **web:** remove autofocus from dialog inputs ([324f4aa](https://github.com/404Simon/mukke/commit/324f4aa8e0ca295fd1ca2078a41628ace1373dca))
* **web:** remove hover lag and extra compositing ([39063a2](https://github.com/404Simon/mukke/commit/39063a2cc57917fc502fe927999b62f87a2e2786))
* **web:** replay navigation issued while an overlay's back is in flight ([0948a20](https://github.com/404Simon/mukke/commit/0948a2078e2facfded242101b94dd74d52c2b78c))
* **web:** replay player actions after reconnect ([55e97c2](https://github.com/404Simon/mukke/commit/55e97c281b4493c1f405f10c51a9d5ea06627ec7))
* **web:** restore scroll for lists that mount after data ([9c6c202](https://github.com/404Simon/mukke/commit/9c6c202ca080034ed1f3ea4b8778875ba7011a11))
* **web:** resume audio context after interruptions ([2d7a22d](https://github.com/404Simon/mukke/commit/2d7a22da9d13081ff69b1b0f6f22b656f199365e))
* **web:** schedule the next track sample-accurately after element playback ([90c3f52](https://github.com/404Simon/mukke/commit/90c3f524aee071a8da1e241ba66ee620e6837a7f))
* **web:** slide the full player over the page ([48805df](https://github.com/404Simon/mukke/commit/48805dfbff9f24a189fd89cded85b4f348953f34))
* **web:** slider focus ring ([880c3a6](https://github.com/404Simon/mukke/commit/880c3a68a3594ab9aca1b7b09741a349089605dd))
* **web:** smooth download feedback and stable job order ([faa37a0](https://github.com/404Simon/mukke/commit/faa37a0520a598e521850fb93d88b9bad3426c98))
* **web:** time out only GET requests, 30 s for ingest ([c6bfef9](https://github.com/404Simon/mukke/commit/c6bfef92f75c3f49c0011667cafbedd714542d4d))
* **web:** use UI login in phone viewport test instead of API request ([4ca3efe](https://github.com/404Simon/mukke/commit/4ca3efe0cd7a213d6dc731ac5b20e1624fb17d4f))


### Performance Improvements

* **android:** start eternal mode right away ([491e2f5](https://github.com/404Simon/mukke/commit/491e2f5f0146f16ae8cfc2ad7f7afabc87168669))
* **eternal:** analyse the library ahead of time ([7edb2f9](https://github.com/404Simon/mukke/commit/7edb2f9fba9a08329123cb5b8b510270600dfb4b))
* **server:** analyse eternal tracks in advance ([74088bb](https://github.com/404Simon/mukke/commit/74088bb298178ab874f40c6c03c3e2bc6c3ecca6))
* **web:** abort superseded track decodes ([9b862cc](https://github.com/404Simon/mukke/commit/9b862ccaa1b16db4f0a104e38f31c881995db216))
* **web:** add fetch timeouts to the API client ([0feb268](https://github.com/404Simon/mukke/commit/0feb2685468513e6411e7735b0e4e2f7f49686f0))
* **web:** add pong deadline and wake handling to the websocket ([4b41e41](https://github.com/404Simon/mukke/commit/4b41e41c648f819909c31a966c352e6276f4aa43))
* **web:** add scoped store subscriptions by entity kind ([27b3adf](https://github.com/404Simon/mukke/commit/27b3adf35d7f457b6956cbf18d63073acab5a8f8))
* **web:** batch and throttle upload progress updates ([1c926da](https://github.com/404Simon/mukke/commit/1c926da545b51c5be704b3a08c48e904cf4d991d))
* **web:** batch persistence with bulkPut and bulkDelete ([8dc5dc5](https://github.com/404Simon/mukke/commit/8dc5dc5f7cd93071160f228ed22efaba9788ef6b))
* **web:** boot from cached session without waiting on the network ([4d3e558](https://github.com/404Simon/mukke/commit/4d3e5589e197b7556fb8fe65fede232a17ca0413))
* **web:** cache sorted tracks, artist counts and playlist summaries ([8a9576b](https://github.com/404Simon/mukke/commit/8a9576bb8d5b495fdb0ca68bb79ca747d9b141d7))
* **web:** cap decoded buffers under a byte budget ([e14dde6](https://github.com/404Simon/mukke/commit/e14dde69573d39693368be00b2b2fbb85504ec5a))
* **web:** cut track list re-renders and layout reads ([36a77c1](https://github.com/404Simon/mukke/commit/36a77c15e08c80e21e1109a187fd3084c7f22c07))
* **web:** decode current track only when needed ([043fad7](https://github.com/404Simon/mukke/commit/043fad7eff307badb5bb60c626acbb50296fa9de))
* **web:** emit once per hydration ([64e983d](https://github.com/404Simon/mukke/commit/64e983dc85238367c86cfffba2ca0187483e29c6))
* **web:** hydrate per chunk again so the warm start does not wait for the library ([ef56ca1](https://github.com/404Simon/mukke/commit/ef56ca13c9a66e3fd9e2056f602ec8e1ffdeb9b5))
* **web:** interleave eternal audio inside the worker ([3197f1a](https://github.com/404Simon/mukke/commit/3197f1a5ee563c164638d381a9b5936c8e9411b0))
* **web:** keep cache writes off the worker response path ([ae1eca3](https://github.com/404Simon/mukke/commit/ae1eca3d6eaa3f53868afe3138f82c6941ce3410))
* **web:** load the player bar lazily to stay under the initial JS budget ([c093044](https://github.com/404Simon/mukke/commit/c0930448ae19f065b1c91b45cb45bdcb141eaad1))
* **web:** M4 audio engine for mobile ([f43a148](https://github.com/404Simon/mukke/commit/f43a1481e2c037f0ab3f9cf92193e60453874abd))
* **web:** M6 data layer ([81b5505](https://github.com/404Simon/mukke/commit/81b5505d6a12f8519d52152debc58f6b6406a152))
* **web:** P1 warm start under 300 ms ([8275706](https://github.com/404Simon/mukke/commit/8275706100d52178ae290651de542c1d62d3ab9d))
* **web:** persist library as per-kind snapshots ([1c6efda](https://github.com/404Simon/mukke/commit/1c6efdad5a3addf9cad97ef95248c814cf0890b7))
* **web:** resolve track metadata from the local store ([f965c43](https://github.com/404Simon/mukke/commit/f965c432dee9a183a854aba0234a54a1cbb51362))
* **web:** run engine tick only while playing ([ab6be8b](https://github.com/404Simon/mukke/commit/ab6be8b9d2a79334dcfc51bf165c30c9dbe2d940))
* **web:** sample cover tone only on now playing ([43eab83](https://github.com/404Simon/mukke/commit/43eab832bcd15ca412e57a24e6cdfc92253420e2))
* **web:** scope store hooks to the kinds they read ([cb5793d](https://github.com/404Simon/mukke/commit/cb5793db0f850f680cdb336844febb5089f4cdb5))
* **web:** show eternal mode before decoding ([325c33a](https://github.com/404Simon/mukke/commit/325c33afbb06235ac3f14b64960f45e1c04bb767))
* **web:** slice search updates and swap rebuilds atomically ([98950bb](https://github.com/404Simon/mukke/commit/98950bb2fc7edeb13a55763bd716e354513b7c08))
* **web:** use indexes for artist and playlist fan-out ([8b883df](https://github.com/404Simon/mukke/commit/8b883dfbf28a0b3bd1551debb8a9b9194f3a4551))
* **web:** use router code splitting with preload ([ffcd8d6](https://github.com/404Simon/mukke/commit/ffcd8d68ec4c649ac5ebbc00b725fcc6cc07d770))
* **web:** use router scroll restoration for lists ([408c92c](https://github.com/404Simon/mukke/commit/408c92c17b9937cfb3d324cc7332263ad37896a6))
* **web:** wait for engine track via subscription ([a05b3ec](https://github.com/404Simon/mukke/commit/a05b3ec7c73c421c8fa1dd8aec31aad538bd281a))
