# Brama — звіт про прототип першого етапу

Доповнюється після кожного кроку з `prototype.uk.md`. Гілка `prototype-1`.

## Підсумок

Прототип першого етапу готовий: `init`, `check`, `accept`, `status`, `diff`. Умови з розділу 9 завдання:

| Умова | Стан |
|---|---|
| Кожен із 84 сценаріїв пройдено або пропущено з прийнятою причиною | Пройдено всі 84, на Windows і на Linux. На машині власника не виконується одна частина сценарію 66: Windows не дає там створити символьне посилання на файл. У CI вона проходить |
| `brama check` у самому репозиторії брами зелений | Так, із `--strict`, на обох системах. У таблиці винятків два записи, обидва — позначки пропуску на тестах (нижче) |
| CI зелений на Windows і Linux | Крок 8 — так: [52160678159](https://github.com/witalic/brama/actions/runs/52160678159), Ubuntu 233 тести, Windows 231, пропущених немає. Крок 9, перший прогін ([52164806320](https://github.com/witalic/brama/actions/runs/52164806320)): тести зелені на обох системах, але власна брама на Ubuntu червона через нестійкий тест; причина і виправлення — в кінці розділу 8. Результат наступного прогону розробник називає власникові окремо |
| Звіт і нотатки заповнені | Так. Відкритих питань до власника немає; помічене на кроці 9 — розділ 8 нотаток |

**Послаблення власної брами** (розділ 3 завдання): один `accept --raise` на кроці 9, дозволений розділом 5.2. Він
прийняв позначки пропуску, які стояли на тестах і раніше, але досі не рахувались:

| Запис | Чому пропущено |
|---|---|
| `crates/brama/tests/measure.rs`, правило `*`, `suppressed = 2` | Заміри сценаріїв 17, 28 і 42: лише на вимогу і в release |
| `crates/brama-testkit/tests/skipping.rs`, правило `*`, `suppressed = 1` | Тест, який завжди пропускається: на ньому CI перевіряє власний пошук пропусків |

Правил і прикладів не прибирали.

**Втрата `.git` 27 грудня.** Історію комітів видалив мій сценарій; причини, наслідки й відновлення — у
`docs/incidents/2026-12-27-git-loss.uk.md`. Робочі файли не постраждали: контрольні суми всіх 108 до й після
відновлення збіглись. Відтоді прогін на Linux працює лише в новій власній теці, зупиняється на першій помилці й
порожній змінній і нічого не видаляє.

## 1. Зроблено

Ідентифікатори до кроку 6 — назви станів: самих цих комітів після відновлення немає. Відповідність відновленим комітам —
у розділі 3 опису інциденту.

| Крок | Коміт | Що є |
|---|---|---|
| 1 | `4928a05` | Робочий простір, розбір `brama.toml` і `exceptions.toml` з номером рядка помилки, семантика шаблонів файлів, пошук кореня, `brama init`, коди виходу, B009 і B012, несправжній лінтер, тимчасові репозиторії для тестів |
| 2 | `ca74f1f` | Запуск команд без оболонки, SARIF, власний формат, `exit`, перетворювачі, `builtin:cargo`, зведення шляхів, `fail_on`, B001, B002, B006, B007, B012, B102, текстовий вивід і `--json`, час, `--only`, `--skip-corpus`. Заголовки MPL 2.0 у всіх файлах Rust. Початок `testbed/`: ESLint |
| до 0.5 | `453acda` | Сортування повідомлень один раз; порожній `runs` — B007; `kind` і бази шляхів у SARIF; `report` мусить ігноруватись git; тести ESLint не потребують посилання на теку. Сценарії 42, 43, 45, 47 |
| 3 | `4f70513` | Облік `rerun` і `markers`, B011, B101 і `--strict`, `accept`, `--raise`, `--only`, `failure_rules`, записи таблиці, яких не може бути |
| 4 | `c09e329` | Опис прикладів, тимчасове дерево, оточення, під'єднані теки, пара, ізольований запуск, режим `full`, корпус для cargo; B003, B004, B005, B008, B010. Досліди В-Е1, В-Е6, В-Е8 |
| до 0.6 | `e3cef41` | Корпус без придушень, `accept` без перевірок формату `exit`, звірка оточення з диском, перевірка таблиці перед записом, замок таблиці. Сценарії 48–53 |
| 5 | `d22f075` | Звіт про рівень захисту, `--repeat`, `--json`. Перевірки звіту в сценаріях 6 і 39 |
| 6 | `d10164d` | Порівняння двох станів: 17 видів змін у трьох класах, база — спільний предок або сам коміт, `--json`, коди виходу 0, 1, 2 |
| до 0.7 | `ee6d541` | Корінь репозиторію від місця запуску, B013, поле `watch`, точніший `status`, порада B004. Сценарії 54–62 |
| 7 | `73d40b2` | Шаблон `testbed/` і вісім тестів на ньому, еталон сценарію 15, заміри 17 і 28, власна `.brama`, CI |
| 8 | `f93f8b5` | Виправлення за зведенням рецензії перед пілотом: рішення Е44–Е50, сценарії 63–75, пункти поза специфікацією. Розділ 7 |
| 8 | `4f832f3` | PD-7 і PD-8: приклад не йде крізь посилання, процес не чіпає чужого замка |
| 8 | `9058e6c` | Збій, коли інструмент упав, а у звіті лише пройдені правила |
| 9 | `426e7f5` | Рішення Е52–Е56, нові зразки для ESLint і тестів, сценарії 76–84. Розділ 8 |
| 9 | `779ee26` | Тестові репозиторії без фонового обслуговування git |

**Зупинка після кроку 7** з підсумковим звітом. Репозиторій опубліковано за дорученням власника:
<https://github.com/witalic/brama>, основна гілка — `prototype-1`.

Ліцензія (Р40, розділ 4 завдання): документи рецензента закомічено окремо. Повідомлення з додатка A і
рядок SPDX стоять на початку всіх файлів Rust у `crates/`, звірено з текстом завдання побайтово; `license = "MPL-2.0"` — у
`Cargo.toml` обох пакетів. Файли, які створює `brama init`, і `testbed/` заголовка не мають.

## 2. Середовище

| Інструмент | Версія | Звідки |
|---|---|---|
| Rust | 1.100.1, `x86_64-pc-windows-msvc`; clippy 0.1.100 | rustup 1.29.3 через winget |
| ruff | 0.16.9 | `uv tool install` |
| Node.js | 24.19.0 | уже був |
| git | 2.55.0.windows.5 | уже був |
| ESLint | 10.16.0 і форматувальник 3.1.0 | `npm` у `testbed/` |

Linux — Ubuntu 24.04 у WSL: Rust 1.100.1, clippy 0.1.100, Node.js 24.19.0, ruff 0.16.9, git 2.43.0. Компонувальник —
`zig cc`, бо gcc там не встановлено. Усе лежить в одній теці `~/brama-linux`, системних пакетів не додано.

## 3. Сценарії

Кожен рядок пройдено і на Windows, і на Linux.

| Сценарій | Тест |
|---|---|
| 1 | `step_2::scenario_01_green`, `step_4::scenario_01_…`; на всіх справжніх інструментах — `testbed::scenario_15_…` (перший стан) і `testbed::scenario_18_the_template_as_it_is` |
| 2, 3 | `step_3::scenario_02_…`, `scenario_03_…` |
| 4, 5 | `step_3::scenario_04_…`, `scenario_05_…`; `real_tools::scenarios_04_and_05_with_ruff`, `…_with_eslint` |
| 6 | `step_3::scenario_06_…`; `real_tools::scenario_06_with_clippy`. Попередження у звіті — `step_5::scenario_06_…` |
| 7, 8 | `step_4::scenario_07_…`, `scenario_08_…` |
| 9 | `step_4::scenario_09_…`; `real_tools::scenarios_09_36_and_48_with_ruff` |
| 10 | `step_2::scenario_10_…`; `real_tools::cargo_findings_failed_builds_and_failed_tests`; `testbed::scenario_10_…` |
| 11–13 | `step_3::scenario_11_…` – `scenario_13_…` |
| 14 | `step_3::scenario_14_…`, `step_6::scenario_14_…` |
| 16, 30 | `step_1::scenario_16_…`, `scenario_30_…` |
| 18 | `step_4::scenario_18_…` (три тести); `real_tools::scenario_18_with_eslint`; відмова системи — `tree::tests::a_refused_link_names_the_path_and_the_reason` |
| 19–22 | `step_3::scenario_19_…` – `scenario_22_…` |
| 23 | `step_4::scenario_23_…`; `real_tools::scenarios_23_and_36_with_eslint` |
| 24 | `step_4::scenario_24_…` |
| 31, 43, 45 | `step_2::scenario_31_…`, `scenario_43_…`, `scenario_45_…` |
| 32, 33 | `step_3::scenario_32_…`, `scenario_33_…` |
| 36 | `step_4::scenario_36_…`; ruff, ESLint і cargo — у `real_tools` |
| 37 | `step_3::scenario_37_…`, `step_6::scenario_37_…` |
| 38, 47 | `real_tools::scenario_38_…`, `scenario_47_…` |
| 39 | `step_3::scenario_39_…`, `step_5::scenario_39_…` |
| 40 | `step_3::scenario_40_…`, `markers::tests`, `glob::tests` |
| 42 | `step_2::scenario_42_…` |
| 44 | `step_3::scenario_44_…`; `real_tools::scenario_44_with_ruff` |
| 15 | `testbed::scenario_15_the_same_output_on_every_system` |
| 17, 28 | `measure::scenarios_17_and_28_…`, на вимогу; числа — розділ 4.5 |
| 46 | `testbed::scenario_46_…` |
| 54 | `step_1::scenario_54_…` |
| 55 | `step_3::scenario_55_…` |
| 56 | `step_5::scenario_56_…` |
| 57–59, 61, 62 | `step_6::scenario_57_…` – `scenario_62_…` |
| 60 | `step_4::scenario_60_…` |
| 48 | `step_4::scenario_48_…`; `real_tools::scenarios_09_36_and_48_with_ruff` |
| 49, 50 | `step_4::scenario_49_…`, `scenario_50_…` |
| 51–53 | `step_3::scenario_51_…`, `scenario_52_…` (два тести), `scenario_53_…` |
| 25–27, 29, 34, 35, 41 | `step_6::scenario_25_…` – `scenario_41_…` |
| 63–69, 73–75 | `step_8::scenario_63_…` – `scenario_75_…` |
| 70 | `testbed::scenario_70_…`, справжній clippy |
| 71, 72 | `testbed::scenarios_71_and_72_…`, справжній ruff; `step_6::scenario_72_…` |
| 76 | `step_8::scenario_76_…` |
| 77 | `step_8::scenario_77_…`, Linux; `tree::tests::links_go_…`, обидві системи: на Windows у копії проєкту таких посилань немає |
| 78 | `step_8::scenario_78_…`, `lock::tests::scenario_78_…` |
| 79 | `testbed::scenario_79_…`, справжній `cargo test`; `step_9::scenario_79_…` (два) |
| 80, 83, 84 | `step_9::scenario_80_…`, `scenario_83_…`, `scenario_84_…` |
| 81 | `testbed::scenario_81_…`, справжній ESLint |
| 82 | `step_9::scenario_82_…` (два; на Linux ще третій, про сигнал) |

На шаблоні `testbed/` зі справжніми інструментами разом: 1–6, 9–13, 15, 18, 23 і 46 (`testbed::…`). Це покриває обов'язковий
перелік із `testbed.uk.md`, крім 38: його проходить `real_tools`.

Пропущених тестів у цих прогонах немає. Тест без свого інструмента `cargo test` показує як `ok`, тому він друкує рядок
`SKIPPED <тест>: <причина>`; рахувати треба за цими рядками. Посилання на теку потрібне лише двом тестам
сценарію 18; якщо система його забороняє, вони пропускаються з причиною. Частина про відсутню теку посилання не
створює і виконується всюди. Решта тестів ESLint запускає його через
`npx --prefix`, без посилання й без копії залежностей.

## 4. Перевірки

Рядки з нулем тестів пропущено. `cargo fmt --check` щоразу завершився без виводу з кодом 0.

Крок 1, Windows:

```
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.30s
test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.44s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s
```

Крок 2, Windows. Перший рядок — `cargo clippy --all-targets -- -D warnings`, далі `cargo test`: модульні тести,
`real_tools`, `step_1`, `step_2`, `brama-testkit`, `linter`:

```
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.67s
test result: ok. 37 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.07s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.34s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.25s
test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.03s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s
```

Крок 2, Linux, ті самі команди в тому самому порядку:

```
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.45s
test result: ok. 37 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.78s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.72s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
```

Крок 4 разом із кроком 3 й узгодженням із версією 0.5, Windows. Порядок: `cargo clippy`, модульні тести,
`real_tools`, `step_1`, `step_2`, `step_3`, `step_4`, `brama-testkit`, `linter`:

```
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.55s
test result: ok. 54 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.09s
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 13.68s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.28s
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.46s
test result: ok. 24 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.48s
test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.84s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s
```

Те саме на Linux:

```
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.46s
test result: ok. 54 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.78s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.00s
test result: ok. 24 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.48s
test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.31s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
```

Сценарій 42, 20 000 порушень, власні витрати брами, три прогони на Windows: release — 145, 153, 151 мс; debug — 608,
639, 554 мс. До виправлення рецензент намірив 31 с у release. Тест у звичайному прогоні допускає 5 с, бо збірка там
без оптимізації.

Кроки 5 і 6 разом з узгодженням із версією 0.6, Windows. Порядок: `cargo clippy`, модульні тести, `real_tools`,
`step_1` – `step_6`, `brama-testkit`, `linter`. Разом 186:

```
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.20s
test result: ok. 62 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 13.15s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.35s
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.34s
test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 6.62s
test result: ok. 24 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.12s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.32s
test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 7.74s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.05s
```

Linux, разом 187: один модульний тест перевіряє символьні посилання й існує лише там.

```
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.09s
test result: ok. 63 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.27s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.68s
test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 5.06s
test result: ok. 24 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.28s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.15s
test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.64s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
```

Тести паралельного `brama accept` (сценарій 52, вісім процесів одночасно, зайнятий замок) додатково запущено 40
разів поспіль на Windows: 40 успішних.

`brama diff` на репозиторії з 50 000 відстежуваних файлів, release, Windows: 403, 314, 315 мс, коли оточенням
оголошено один файл; 4,1 с, коли під `corpus_context` підпадають усі 50 000.

Крок 7 разом з узгодженням із версією 0.7, Windows. Порядок: `cargo clippy`, модульні тести, `brama-testkit`, `linter`,
`step_1`, `step_2`, `step_5`, `step_3`, `step_4`, `step_6`, `real_tools`, `testbed`, `measure`. Разом 205 пройдено, один
замір не входить у звичайний прогін:

```
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.04s
test result: ok. 64 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.22s
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.86s
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.72s
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.89s
test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 7.55s
test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.45s
test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 6.82s
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 21.28s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 19.54s
test result: ok. 0 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

Linux, разом 206. Порядок: `cargo clippy`, модульні тести, `measure`, `real_tools`, `step_1` – `step_6`, `testbed`,
`brama-testkit`, `linter`:

```
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.63s
test result: ok. 65 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s
test result: ok. 0 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.75s
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.87s
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.34s
test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 5.08s
test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.28s
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.15s
test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.63s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 5.26s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
```

Власна брама, `brama check --strict`:

```
Windows: summary: 0 problems, 0 notes; total 62.4 s: checks 57.8 s, rerun 0.0 s, corpus 4.6 s, gate 0.1 s
Linux:   summary: 0 problems, 0 notes; total 19.0 s: checks 16.4 s, rerun 0.0 s, corpus 2.6 s, gate 0.0 s
```

Майже весь цей час — `cargo test` самого репозиторію.

### 4.1 Файл, якого інструмент не розібрав

Доручення власника до кроку 7. Зроблено раніше, бо від відповіді залежав читач SARIF. Версії — з розділу 2.

| Інструмент | Що у звіті | Код виходу | Що каже брама |
|---|---|---|---|
| ruff | Звичайна знахідка з правилом `invalid-syntax`, рівень `error`, файл і рядок | 1 | B001 |
| ESLint | Серед `results` нічого. Помилка — в `toolConfigurationNotifications`, і стоїть `executionSuccessful: false` | 1 | B006 з текстом помилки (нотатки, запис 14) |
| clippy | Повідомлення рівня `error` з кодом `E…` або без коду, `build-finished` із `success: false` | 101 | B006 з текстом помилки (В-1) |

Для ESLint перевірено й протилежне: без окремого правила репозиторій із нерозібраним файлом і однією дозволеною
придушеною знахідкою отримував `brama: GREEN`. Попередження ESLint про зайву директиву теж лежить у
`toolConfigurationNotifications`, але з `executionSuccessful: true`, і збоєм не вважається.

### 4.2 В-Е1: приклад для Rust

Пакет з одним файлом, правило `clippy::len_zero`, п'ять запусків за тим самим шляхом `src/lib.rs`: поганий, чистий,
поганий, чистий, поганий. Очікувано: спрацювало, мовчить, спрацювало, мовчить, спрацювало.

| Дерево | Тека збирання | Послідовність | Windows, с на запуск | Linux, с на запуск |
|---|---|---|---|---|
| Нове щоразу | Свіжа | збіглась | 0,25–0,27 | 0,08–0,09; перший 0,47 |
| Нове щоразу | Спільна | збіглась | перший 0,25, далі 0,16–0,18 | перший 0,09, далі 0,05 |
| Те саме | Свіжа | збіглась | 0,22–0,34 | 0,08–0,09 |
| Те саме | Спільна | збіглась | перший 0,22, далі 0,13 | перший 0,08, далі 0,05 |

Спільна тека від запуску до запуску не росла: 41–46 КБ на Windows, 46–51 КБ на Linux.

**Коли спільна тека бреше.** Якщо `Cargo.toml` і приклад обидва мають старий час файла (тексти в досліді були
однакової довжини), другий запуск віддає результат першого: `спрацювало, спрацювало, спрацювало`. Так і за тим самим шляхом, і в новому
дереві, на обох системах. Брама цього уникає, бо пише кожен приклад зі свіжим часом. Це тримає тест
`real_tools::experiment_e1_rust_examples_at_the_same_path`: коли я навмисно залишив прикладам старий час, він упав.

**Чи потрапляє приклад у збирання.** `src/lib.rs` і `src/bin/<назва>.rs` — так. `.brama-corpus/clippy/…` (типове місце)
і `src/unused.rs` без `mod` — ні: правило мовчить. Вердикт через це не зеленішає, бо поганий приклад тоді не спрацьовує.

### 4.3 В-Е6: під'єднання тек на Windows

На цій машині junction створюється (`real_tools::scenario_18_with_eslint` і `step_4::scenario_18_…` пройдено, файли у
справжній теці не змінились). Символьне посилання система забороняє: помилка 1314, `A required privilege is not held by
the client`. У середовищі другого рецензента заборонено й junction; причини я встановити не можу.

### 4.4 В-Е8: чистий приклад, якого інструмент не читав

Несправжній лінтер читає лише файли з назвою `bad.txt`, а «чистий» приклад насправді має порушення. Поруч із парою
брама цього не помічає: вердикт зелений. На місці пари (`corpus_isolated`) помічає: B005. Ціна — окремий запуск
інструмента на кожен приклад. Тест: `step_4::experiment_e8_…`.

### 4.5 Сценарії 17 і 28: 50 000 файлів

Release, медіана семи прогонів, мілісекунди. Перевірка — несправжній лінтер, тож числа показують ціну самої брами.

| Стан | Windows: перевірка / корпус / власні витрати | Linux: те саме | Дерево корпусу |
|---|---|---|---|
| Малий репозиторій | 6 / 8 / 50 | 0 / 1 / 3 | 2 файли, 14 байтів |
| Сценарій 17: ще 50 000 відстежуваних файлів, яких ніхто не читає | 6 / 8 / 130 | 0 / 1 / 48 | 2 файли, 14 байтів |
| Сценарій 28: ті самі файли під `markers_in` | 6 / 9 / 3240 | 0 / 2 / 318 | 2 файли, 14 байтів |

Час корпусу й обсяг скопійованого не змінились. Сторонні файли додають лише час, за який git складає їх перелік. Пошук
позначок росте з кількістю файлів і видно його саме у власних витратах, як вимагає розділ 1.1.

**Заміри не входять у CI.** Сценарії 17 і 28 і поріг сценарію 42 у release міряються лише на вимогу:
`cargo test --release -p brama --test measure -- --ignored --nocapture`. CI не помітить, якщо брама сповільниться.
Сценарій 42 у звичайному прогоні має поріг 5 с, бо збірка там без оптимізації.

## 5. Нові записи в нотатках

Крок 1: відповіді власника В-1 – В-5, залежності, прогалини 1–13, позначки й прапорці несправжнього лінтера.

Крок 2: прогалини 14–34, три питання до власника (розділ 5 нотаток), чого бракує в документах (розділ 6).

Узгодження з версією 0.5: змінено записи 22 і 26. Крок 3: записи 35–45, пропозиція щодо В-Е9. Крок 4: записи 46–59,
пакет `junction`, дві пропозиції до розділу 6 специфікації.

Узгодження з версією 0.6: записи 60–66. Крок 5: записи 67–76. Крок 6: записи 77–89, одне відкрите питання й одне
рішення власника (розділ 6 нотаток).

Узгодження з версією 0.7: записи 90–96. Крок 7: записи 97–106 і три питання до власника (розділ 7 нотаток).

Крок 8: записи 107–128.

Крок 9: записи 129–139 і чотири помічені, але не виправлені пункти (розділ 8 нотаток).

## 6. Не зроблено і чому

- **Р41** (попередження, коли копії історії поза машиною не видно): фундамент відкладає реалізацію на час після прототипу.
- **Заміри вартості щоденної роботи** (розділ 11.1 специфікації) виконують власник і рецензенти. Потрібні для них числа
  вердикт показує.
- **В-Е6**: на машині власника і на Windows у GitHub Actions junction працює, у середовищі другого рецензента колись був заборонений; причини я не
  встановив.

## 7. Крок 8: виправлення перед пілотом

### Що змінилось

| Рішення | У коді | Тест |
|---|---|---|
| Е44 | Поле `report` дає B009 з порадою про `{report}`. Кожен запуск команди пише звіт у новий файл у власній тимчасовій теці. Код, що видаляв файл за шляхом із конфігурації, прибрано | `step_2::scenario_45_…` (`.env`, сама таблиця, файл за під'єднаною текою), `step_8::scenario_63_…` (два), `scenario_64_…` |
| Е45 | Корінь — `git rev-parse --show-toplevel`. Посилання на місці `.brama`, таблиці, замка, теки корпусу чи прикладу — B009 до запуску перевірок | `step_8::scenario_65_…`, `scenario_66_…` (три) |
| Е46 | Одне невдале збирання серед кількох — збій | `step_8::scenario_67_…`, `cargo::tests::one_failed_build_of_several_…` |
| Е47 | `kind`, відмінний від `fail`, правила не доводить. `proven, BELOW fail_on` | `step_8::scenario_68_…`, `scenario_69_…`, `examples::tests::a_result_of_another_kind_…` |
| Е48 | `testbed/.brama/brama.toml` — зразок до байта | `testbed::the_configuration_is_the_sample_…` звіряє його з обома мовами специфікації; `scenario_70_…`, `scenarios_71_and_72_…` |
| Е49 | Вид `limit-lowered-unchanged` | `step_6::scenario_35_…`, `scenario_72_…`, `changes::tests::a_lower_limit_and_its_file` |
| Е50 | Кожне посилання знімається окремо, незняте — B103. `status` називає теки `brama-*`, `init` друкує рядок для `.gitignore` | `step_8::scenario_73_…`, `scenario_74_…`, `scenario_75_…`, `tree::tests::links_go_…` |

**Чи ловлять тести старі вади.** Нові тести запущено на коді до кроку 8: усі 14 тестів `step_8`, що були на той час, а також
сценарії 35, 45 і 72 там падають. Запуск із під'єднаної теки, шлях крізь неї і зайняте посилання перевірено саме на
Windows, зі справжніми junction.

### Поза специфікацією

| № | Що зроблено |
|---|---|
| 1 | Тимчасові теки тестів створює один тип, `brama_testkit::TempFolder`: лише нові, з іншою назвою при збігу, прибирає тільки власну. Є тест, що чужа тека з такою назвою лишається. Програми в тестах мають власну теку тимчасових файлів |
| 2 | CI шукає `SKIPPED` будь-де в рядку. Перед прогоном той самий пошук перевіряється на тесті, який завжди пропускається, в один потік і у два. Старий пошук в один потік його не знаходив |
| 3 | `changes::tests::the_ways_to_count_have_their_strength`: усі пари способів, в обох напрямках |
| 4 | `table::tests::a_table_with_an_entry_for_a_failure_is_not_written` |
| 5 | `measure::scenario_42_…`, release, поріг 1000 мс. Медіана семи прогонів — 186 мс |
| 6 | Сказано наприкінці розділу 4.5 |
| 7 | Обидві гіпотези підтверджено й виправлено, нижче. Текст узято зі звіту Opus з дозволу власника |

### PD-7 і PD-8

Обидва досліди — на Linux, зібраною програмою, коміт `f93f8b5`.

| Гіпотеза | Дослід | До виправлення | Після |
|---|---|---|---|
| PD-7: приклад записується поза деревом крізь відстежуване посилання | `corpus = "full"`, у git посилання `out` на теку поза репозиторієм, `place = "out/new.txt"` і `"out/deep/new.txt"` | **Підтверджено.** Обидва файли з'явились у зовнішній теці, разом із новою підтекою, і лишились там. Наявного файла брама не перезаписала | B008, у зовнішній теці нічого нового |
| PD-8: процес знімає чужий замок | Два `accept` зупинено сигналом у мить, коли кожен тримав замок; замок першого перед тим прибрано вручну. Потім першого відпущено | **Підтверджено, і гірше за гіпотезу.** Перший поставив порожній замок другого на місце таблиці. Таблиця стала нульовою, `accept` сказав «updated» і завершився з кодом 0. Другий дав B009 | Перший відмовляє з B013 і нічого не пише. Замок другого на місці, другий записав правильно |

Умова PD-8 рідкісна: замок живого процесу треба прибрати вручну, а наступний `accept` має взяти його за мілісекунди.
Дослід тримає її штучно. Виправлено, бо обидві вади суперечать тексту версії 0.8: крізь посилання брама не пише, чужих
файлів не видаляє, таблиця після `accept` завжди читається.

Тести: `step_8::scenario_77_an_example_behind_a_tracked_link` (Linux; на Windows таких посилань у копії немає),
`tree::tests::links_go_…` (обидві системи), `lock::tests::scenario_78_the_lock_of_another_process_stays`. Тести `accept` повторено 20
разів, тести замка — 100, усі успішні.

### Перевірки

`cargo fmt --check` і `cargo clippy --all-targets -- -D warnings` чисті на обох системах. Числа — після всіх
виправлень кроку 8.

| | Windows | Linux |
|---|---|---|
| Тести | 231 пройдено, 0 впало | 233 пройдено, 0 впало |
| Рядки `SKIPPED` | 1: символьне посилання на файл таблиці, помилка 1314 | немає |
| `brama check --strict` у власному репозиторії | зелений | зелений |

Рядок `SKIPPED` на Windows — частина сценарію 66. Сусідня частина з junction на місці таблиці там виконується. Якщо на
Windows у GitHub Actions посилання теж заборонене, CI через цей рядок впаде.

Заміри 17 і 28 повторено на Windows на старому й новому коді поспіль: власні витрати 156 і 162 мс для сторонніх файлів,
4474 і 4475 мс під `markers_in`. Крок 8 їх не змінив; від таблиці в розділі 4.5 числа відрізняються станом машини. На Linux
ці заміри після кроку 8 не повторювались.

### Знайдено дорогою і виправлено

**Зелений вердикт, коли інструмент упав і назвав лише пройдені правила.** Код виходу 3, у звіті SARIF один результат
`pass`: `brama check` був зелений, бо такий результат рахувався знахідкою рівня `note`. Версія 0.8 виправила це лише для
корпусу. За рішенням власника тепер це B006, а `accept` записів перевірки не чіпає. Тест —
`step_8::scenario_76_a_failed_tool_that_names_only_passed_rules`. Результати з власним рівнем `warning` чи `error`
рахуються, як і раніше (нотатки, запис 128).

## 8. Крок 9: шість рішень після кроку 8

| Рішення | У коді | Тест |
|---|---|---|
| Е52 | Перевірка формату `exit` приймає `suppressed = "markers"`; її запис у таблиці має лише `suppressed`; `accept` рахує позначки, не запускаючи тестів | сценарії 79 і 80; `table::tests::a_table_with_an_entry_for_a_failure_…` |
| Е53 | `rerun` сильніший за `reported` | `changes::tests::the_ways_to_count_have_their_strength`, усі пари в обох напрямках |
| Е54 | Поле `exit_codes`, типово `[0, 1]`, для всіх трьох команд | сценарій 82 |
| Е55 | B006 перевірки формату `exit` має останні рядки обох потоків | сценарій 83; `report::tests::the_end_of_an_output` |
| Е56 | Придушення зі статусом `rejected` чи `underReview` нічого не придушує | сценарій 84; `sarif::tests::only_an_accepted_suppression_counts` |

Зразок у `testbed/` — до байта з розділу 3 версії 0.10. Вирази для тестів перевірено на справжньому `cargo test`:
`#[ignore]`, `#[ignore = "…"]` і `#[cfg_attr(…, ignore)]` дають B002, а запуск тестів із ними зелений. Коментар-налаштування
ESLint дає B002 (сценарій 81).

Усі сім тестів `step_9`, що працюють на Windows, на коді до кроку 9 падають.

### Ще три речі із завдання

1. **Власна брама** рахує позначки пропуску. Два записи — на початку звіту.
2. **Тест сценарію 73** під адміністратором Unix пропускається чисто. Перевірено на Linux через `unshare -r`: рядок
   `SKIPPED`, тест завершився без помилки. До виправлення він падав у `Drop`.
3. **Коди виходу.** На код поза 0 і 1 разом зі знахідками спирався один тест,
   `step_2::b006_means_no_finding_before_any_filter`: інструмент давав придушену знахідку і знахідку нижче `fail_on` та
   завершувався з кодом 3, і вердикт був **зелений**. За Е54 це тепер B006. У тесті код змінено на 1, а новий випадок
   перевіряє сценарій 82. Решта тестів із кодами 2, 3 і 101 знахідок не має, і їхні повідомлення не змінились.

### Перевірки

| | Windows | Linux |
|---|---|---|
| Тести | 243 пройдено, 0 впало | 246 пройдено, 0 впало |
| Рядки `SKIPPED` | 1: символьне посилання на файл таблиці, помилка 1314 | немає |
| `brama check --strict` у власному репозиторії | зелений | зелений |

`cargo fmt --check` і `cargo clippy --all-targets -- -D warnings` чисті на обох системах. Тест сценарію 78 залежить від
того, чи встигне він прибрати замок працюючого процесу, тому його повторено по 25 разів на кожній системі: усі успішні.
Заміри 17, 28 і 42 після кроку 9 не повторювались.

### Нестійкий тест, знайдений у CI

У першому прогоні CI на Ubuntu всі 246 тестів пройшли, а власна брама за хвилину запустила їх удруге, і сценарій 65 упав:
знімок чужого репозиторію до і після не збігся. Брама туди не писала. `git commit` у версії 2.56 лишає фоновий процес, і
той на мить тримає `.git/objects/maintenance.lock`; знімок ловив цей файл. Локальний git 2.43 так не робить, тому раніше
це не проявлялось.

| Дослід на Linux, git 2.56.1, під навантаженням | Результат |
|---|---|
| Замок видно одразу після коміту | 471 із 960 комітів; з `maintenance.auto=false` — 0 із 960 |
| Сценарії 60–69 із `step_8`, 90 повторів, до виправлення | 63 повтори впали |
| Те саме після виправлення | 0 |

Виправлено лише допоміжний код тестів. Повний прогін на Linux повторено з тим самим git, що в CI: 246 пройдено, власна
брама зелена. Нестійкий тест робив би CI випадково червоним і для рецензентів раунду 2, тому його виправлено, а не лише
записано.
