# Design brief: Liquid Glass

Platí pro landing page (`ui/landing/`) i studio (`ui/index.html`). Společné tokeny a skleněné prvky jsou v `ui/glass.css`, pohyb v `ui/glass.js`.

1. **Cíl landing page:** návštěvník pochopí, co studio dělá, a otevře ho (tlačítko Otevřít studio). Nic se nesbírá, žádný formulář.
2. **Cílovka:** lidé, kteří chtějí vidět potisk na oblečení dřív, než ho nechají vyrobit: malé značky, tvůrci merche, e-shopy. Tykáme, stejně jako studio.
3. **Hierarchie:** nadpis s tím, co člověk získá, pak živá ukázka (tričko nebo mikina v barvě, kterou si klikne), fakta z kontraktu, co studio umí, postup ve 4 krocích, ilustrace, otázky, výzva. Bez referencí, log a ceníku, protože je nemáme.
4. **Hlavní motiv: studiové pozadí.** Tmavá skleněná místnost a v ní jedna plocha s reflektorem, jako při focení oblečení. Oblečení je na ní kreslené jako na neviditelné figuríně: střih, žebrování, švy, prošití, světlo zleva shora, záhyby a jemná textura úpletu. Stíny se kreslí až přes potisk, takže potisk leží v látce.
5. **Paleta (HEX):** studiová černá `#07080b` (pozadí), grafit `#14161c`, tlumená světla ocel `#26375a`, švestka `#35204a` a hlubina `#0f3440`, softbox `#c7d2ff`, ledový akcent `#a9b8ff` (fokus, výběr, průběh), text `#f2f3f7`. Hlavní tlačítka jsou bílé sklo s tmavým textem `#0a0b10`. Oranžová `#ff5a36` zůstává jen jako ilustrační potisk z ukázek kontraktu.
6. **Typografie:** jedna rodina Archivo (Google Fonts, s českou diakritikou), rozlišená šířkou: nadpisy rozšířené (`font-stretch: 125%`) a tučné, text v normální šířce. Náhradní písmo Bahnschrift nebo systémové. Škála 1,25: 13 / 16 / 20 / 25 / 31 / 39 / 49 / 61 / 76 px. Řádky textu do 65 znaků.
7. **Mezery:** mřížka 4/8 px: 4, 8, 12, 16, 24, 32, 48, 64, 96, 128 px.
8. **Sklo:** `backdrop-filter: blur(28px) saturate(180%)`, výplň bílá 6–18 %, 1px přechodový okraj, vnitřní světlo nahoře, lom světla kuželovým přechodem a odlesk, který sleduje kurzor. Tmavé pozadí s tlumenými barevnými světly dává sklu co lámat. Zaoblení: panely 32 px, karty 24 px, pole 14 px, tlačítka úplně kulatá. Bez podpory `backdrop-filter` se použije plná poloprůhledná barva.
9. **Pohyb:** pružina `cubic-bezier(0.34, 1.56, 0.64, 1)` jen u reakcí na člověka (najetí, stisk, přepnutí). Jeden orchestrovaný vstup hero sekce (nadpis, text, tlačítka, studiové pozadí po 100 ms), odhalení sekcí při posunu, jemná paralaxa světel v pozadí. Barva oblečení v ukázce se přelévá, protože ukazuje, co se změnilo. Při `prefers-reduced-motion` se paralaxa, rozostření a vstupní animace vypnou.
10. **Přístupnost:** kontrast textu minimálně AA, viditelný fokus, ovládání klávesnicí, `aria-label` u tlačítek s ikonou, alt texty.
