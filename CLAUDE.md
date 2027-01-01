# Pravidla pro Claude v tomto repozitáři

Na projektu pracují dva lidé, každý se svým Claudem. Než něco změníš, zjisti, pro koho pracuješ (`gh api user --jq .login`, nebo se zeptej).

## Kdo co vlastní

| Složka | Vlastník |
|---|---|
| `.claude/skills/`, `engine/` | marcokrystyn |
| `ui/` | pavelkubinec007-cpu |
| `contract/`, `CLAUDE.md`, `README.md` | společné |

- Měň jen soubory ve složkách člověka, pro kterého pracuješ, a ve společných.
- Potřebuješ změnu v cizí složce? Neupravuj ji. Navrhni svému uživateli issue pro druhého.

## Větve a pull requesty

1. Každý úkol má vlastní větev z aktuálního `main`: `engine/nazev`, `ui/nazev` nebo `contract/nazev`.
2. Do `main` se nepushuje přímo, jen přes pull request.
3. Pull request jen ve vlastní složce si slučuje jeho autor sám.
4. Pull request, který mění společné soubory, musí před sloučením schválit i druhý člověk.
5. Jeden pull request řeší jednu věc. Změnu kontraktu posílej samostatně, před kódem, který ji používá.
6. Úkoly jsou v GitHub Issues se štítky `engine`, `ui` a `contract`.

## Kontrakt

- UI a engine spolu komunikují jen podle `contract/`. UI neimportuje kód z `engine/` a naopak.
- Když se změní schéma, uprav ve stejném pull requestu i ukázky v `contract/examples/`.

## Bezpečnost

Repozitář je veřejný. Nikdy do něj nedávej hesla, API klíče, soubory `.env`, osobní údaje ani podklady, které nemají být veřejné.
