# Design brief: Liquid Glass

Platí pro landing page (`ui/landing/`) i studio (`ui/index.html`). Společné tokeny a skleněné prvky jsou v `ui/glass.css`, pohyb v `ui/glass.js`.

1. **Jazyk rozhraní:** angličtina, včetně hlášek, popisků a textů pro čtečky. Komentáře v kódu a dokumentace zůstávají česky. Chyby enginu překládá UI podle `error.code` z kontraktu.
2. **Cíl landing page:** návštěvník pochopí, co studio dělá, a otevře ho (Open studio). Nic se nesbírá, žádný formulář. Bez referencí, log a ceníku, protože je nemáme.
3. **Hlavní motiv: ateliér.** Tmavá skleněná místnost a v ní plocha s reflektorem, na které leží oblečení jako na neviditelné figuríně. Náhled je vždy největší prvek na obrazovce.
4. **Barvy:** černá `#050506`, uhel `#0b0c0f`, grafit `#121419`, tmavě šedá `#1b1e24` a `#272b33`. Text `#ededf0`, `#b0b3bb`, `#999ca5`. Světlé plochy nepoužíváme, světlé je jen oblečení a obrázky.
5. **Akcent:** ledová modř `#8b9dff` pro výběr a fokus. Duhový okraj (tyrkysová, modrá, lila) má jen hlavní akce a průběh práce. Oranžová `#ff5a36` je jen ukázkový potisk z kontraktu.
6. **Písmo:** Geist (Google Fonts), náhradní Inter, Segoe UI nebo systémové. Nadpisy 600 s těsným prostrkáním, text 400, popisky 500 až 550. Čísla s pevnou šířkou.
7. **Mezery a zaoblení:** mřížka 4 px. Zaoblení podle velikosti prvku: 8, 12, 16, 22, 28 px, tlačítka kulatá.
8. **Sklo:** rozostření 24 px, výplň bílá 2 až 10 %, okraj chytá světlo shora a odlesk sleduje kurzor. Bez podpory `backdrop-filter` se použije plná tmavá plocha.
9. **Pohyb:** indikátor přepínače doklouže pod vybranou volbu, barva oblečení se přelije, při vykreslování je vidět silueta nastaveného oblečení a okraj hlavního tlačítka se otáčí. Mezi stránkami je plynulý přechod, světla v pozadí pomalu plují. Při `prefers-reduced-motion` se animace vypnou a obsah je hned vidět.
10. **Landing page** má vlastní podobu, fotoateliér u okna (`ui/landing/style.css` přebíjí tokeny z `glass.css` jen pro sebe):
    - **Barvy:** neutrální grafit `#121211` až `#484644`, text `#f3f1ec`. Jediný akcent je písková `#d8b583` (vybraná volba, posuvník, fokus). Žádná modrá, fialová ani záře.
    - **Světlo:** má jeden zdroj, okno vlevo nahoře. Řídí se jím pruhy na stěně, stín oblečení, světlo na látce (`addDaylight` ve `workspace.js`) i fotografie v dalších sekcích. Kresba, barvy a textury oblečení se nemění.
    - **Kompozice:** text vlevo, oblečení ve světle vpravo, pod nimi jeden ovládací pult. Nic neplave samostatně.
    - **Optické pozadí** (`optics.js`, shader v `optics.glsl.js`): stěna je pokrytá skleněnými vlákny ve třech hloubkách. Vlákna pomalu plynou, u kurzoru se stočí a rozsvítí, po kliknutí nebo dotyku jimi projde vlna a pak se vrátí do klidu. Jen stupně šedi s náznakem modrošedé. Za textem a navigací jsou tišší: kontrast textu nad pohyblivým pozadím musí zůstat aspoň 4,5 : 1.
    - **Sklo:** kouřové, počítá ho stejný shader, takže vlákna a světlo pod panelem opravdu láme. Broušená hrana, jemný barevný rozklad na okraji, odlesk okna a kurzoru, stín a prosvětlená spodní hrana. Nejsilnější má pult, pak závěr, fotografie a ukázky. Nový skleněný prvek se přidá do seznamu `GLASS` v `optics.js`. Navigace po odrolování má čiřejší sklo z CSS.
    - **Úspora:** v klidu 30 snímků za sekundu, při pohybu 60, v kartě na pozadí nic. Když počítač nestíhá, sníží se rozlišení plátna. Při `prefers-reduced-motion` je pozadí nehybné. Bez WebGL2 zůstane jednodušší stěna a sklo z CSS, proto se pravidla ve `workspace.css` nesmí mazat.
    - **Detaily:** zaoblení 10 px pult, 7 px tlačítka, 4 px fotografie. Volby jsou text s linkou pod vybranou, barvy jsou vzorník látek.
    - **Pohyb:** při načtení vyjde světlo a v něm oblečení. Pak se pomalu hýbou vlákna a stín větve, oblečení se nepatrně natočí za kurzorem a světlo na stěně ujede opačně.
    - **Vlastní potisk:** obrázek zůstává v kartě prohlížeče, nikam se neodesílá. Vysoké obrázky mají menší největší šířku, aby se vešly mezi límec a lem.
    - **Dlaždice:** každá ukazuje to, o čem mluví, skutečnou kresbou, ne ikonou.
    - **Mobil:** všechno, co mění náhled, se s ním vejde na jednu obrazovku.
11. **3D modely** (`ui/models/`, obrazovka aplikace Apparel Studio) mají barvy landing page, ale klid nástroje:
    - **Hlavní prvek** je model na tiskové podložce 220 × 220 mm s kótami. Mřížka po 10 mm ukazuje skutečnou velikost, panely leží po stranách.
    - **Písková** značí vybranou volbu, průběh a fokus. Plné světlé tlačítko má v panelu jen hlavní akce.
    - **Výkon:** náhled se kreslí jen při změně a pozadí se nehýbe, aby výpočtu zbyl celý počítač.
    - **Dlouhá práce** je vidět vždy: na scéně fáze a čas, na ostatních obrazovkách v horní liště.
    - **Písmo** Geist je v `ui/fonts/`, aplikace nic nenačítá z internetu.
    - **Do 1000 px** je scéna nahoře a panely pod ní.
12. **Rozložení studia:** od 1280 px tři sloupce (nastavení, náhled, souhrn a export), pod tím dva. Do 860 px jeden sloupec: náhled zůstává přichycený nahoře a tlačítko Create mockup dole.
13. **Přístupnost:** kontrast textu aspoň AA i na skle nad světly v pozadí, viditelný fokus, ovládání klávesnicí včetně záložek šipkami, popisky pro čtečky.
