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
10. **Ukázka na landing page:** jeden ateliér přes celou plochu (stěna, reflektor, podlaha, stín a odraz), ovládání nad ním plave jako skleněný panel. Světlo za oblečením přebírá odstín jeho barvy. Kóta na potisku ukazuje, co posuvník mění. Oblečení se mezi předkem a zády otočí a lehce sleduje kurzor. Na mobilu zůstává náhled při nastavování nahoře.
11. **Rozložení studia:** od 1280 px tři sloupce (nastavení, náhled, souhrn a export), pod tím dva. Do 860 px jeden sloupec: náhled zůstává přichycený nahoře a tlačítko Create mockup dole.
12. **Přístupnost:** kontrast textu aspoň AA i na skle nad světly v pozadí, viditelný fokus, ovládání klávesnicí včetně záložek šipkami, popisky pro čtečky.
