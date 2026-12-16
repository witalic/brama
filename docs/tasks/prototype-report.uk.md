# Brama — звіт про прототип першого етапу

Доповнюється після кожного кроку з `prototype.uk.md`. Гілка `prototype-1`.

## 1. Зроблено

| Крок | Коміт | Що є |
|---|---|---|
| 1 | `4928a05` | Робочий простір, розбір `brama.toml` і `exceptions.toml` з номером рядка помилки, семантика шаблонів файлів, пошук кореня, `brama init`, коди виходу, B009 і B012, несправжній лінтер, тимчасові репозиторії для тестів |
| 2 | `ca74f1f` | Запуск команд без оболонки, SARIF, власний формат, `exit`, перетворювачі, `builtin:cargo`, зведення шляхів, `fail_on`, B001, B002, B006, B007, B012, B102, текстовий вивід і `--json`, час, `--only`, `--skip-corpus`. Заголовки MPL 2.0 у всіх файлах Rust. Початок `testbed/`: ESLint |
| до 0.5 | `453acda` | Сортування повідомлень один раз; порожній `runs` — B007; `kind` і бази шляхів у SARIF; `report` мусить ігноруватись git; тести ESLint не потребують посилання на теку. Сценарії 42, 43, 45, 47 |
| 3 | `4f70513` | Облік `rerun` і `markers`, B011, B101 і `--strict`, `accept`, `--raise`, `--only`, `failure_rules`, записи таблиці, яких не може бути |
| 4 | `Step 4: the corpus` | Опис прикладів, тимчасове дерево, оточення, під'єднані теки, пара, ізольований запуск, режим `full`, корпус для cargo; B003, B004, B005, B008, B010. Досліди В-Е1, В-Е6, В-Е8 |

**Зупинка після кроку 4**: чекає на двох рецензентів. Вердикт `brama check` тепер повний; неповним його роблять лише
`--only` і `--skip-corpus`.

Репозиторій git створено за дорученням власника: документи — перший коміт у `main`, далі гілка
`prototype-1`. Віддаленого репозиторію не налаштовано.

Ліцензія (Р40, розділ 4 завдання): документи рецензента закомічено окремо, `75a9a00`. Повідомлення з додатка A і
рядок SPDX стоять на початку всіх 24 файлів Rust, звірено з текстом завдання побайтово; `license = "MPL-2.0"` — у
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
| 1 | `step_2::scenario_01_green`, `step_4::scenario_01_the_corpus_is_part_of_a_complete_verdict` (несправжній лінтер) |
| 2, 3 | `step_3::scenario_02_…`, `scenario_03_…` |
| 4, 5 | `step_3::scenario_04_…`, `scenario_05_…`; `real_tools::scenarios_04_and_05_with_ruff`, `…_with_eslint` |
| 6 | `step_3::scenario_06_…`; `real_tools::scenario_06_with_clippy`. Попередження у `brama status` — крок 5 |
| 7, 8 | `step_4::scenario_07_…`, `scenario_08_…` |
| 9 | `step_4::scenario_09_…`; `real_tools::scenarios_09_and_36_with_ruff` |
| 10 | `step_2::scenario_10_…`; `real_tools::cargo_findings_failed_builds_and_failed_tests` |
| 11–13 | `step_3::scenario_11_…` – `scenario_13_…` |
| 14 | `step_3::scenario_14_…`. Частина про `brama diff` — крок 6 |
| 16, 30 | `step_1::scenario_16_…`, `scenario_30_…` |
| 18 | `step_4::scenario_18_…` (три тести); `real_tools::scenario_18_with_eslint`; відмова системи — `tree::tests::a_refused_link_names_the_path_and_the_reason` |
| 19–22 | `step_3::scenario_19_…` – `scenario_22_…` |
| 23 | `step_4::scenario_23_…`; `real_tools::scenarios_23_and_36_with_eslint` |
| 24 | `step_4::scenario_24_…` |
| 31, 43, 45 | `step_2::scenario_31_…`, `scenario_43_…`, `scenario_45_…` |
| 32, 33 | `step_3::scenario_32_…`, `scenario_33_…` |
| 36 | `step_4::scenario_36_…`; ruff, ESLint і cargo — у `real_tools` |
| 37 | `step_3::scenario_37_…`. Частина про `brama diff` — крок 6 |
| 38, 47 | `real_tools::scenario_38_…`, `scenario_47_…` |
| 39 | `step_3::scenario_39_…`. Частина про `brama status` — крок 5 |
| 40 | `step_3::scenario_40_…`, `markers::tests`, `glob::tests` |
| 42 | `step_2::scenario_42_…` |
| 44 | `step_3::scenario_44_…`; `real_tools::scenario_44_with_ruff` |

Ще не написано: 15, 17, 25–29, 34, 35, 41, 46 — кроки 6 і 7.

Пропущених тестів у цих прогонах немає. Тест без свого інструмента `cargo test` показує як `ok`, тому він друкує рядок
`SKIPPED <тест>: <причина>`; рахувати треба за цими рядками. Посилання на теку потрібне лише тестам сценарію 18: якщо
система його забороняє, вони перевіряють B008 і пропускаються з причиною. Решта тестів ESLint запускає його через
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

## 5. Нові записи в нотатках

Крок 1: відповіді власника В-1 – В-5, залежності, прогалини 1–13, позначки й прапорці несправжнього лінтера.

Крок 2: прогалини 14–34, три питання до власника (розділ 5 нотаток), чого бракує в документах (розділ 6).

Узгодження з версією 0.5: змінено записи 22 і 26. Крок 3: записи 35–45, пропозиція щодо В-Е9. Крок 4: записи 46–59,
пакет `junction`, дві пропозиції до розділу 6 специфікації.

## 6. Не зроблено і чому

- Кроки 5–7: робота зупинена після кроку 4, як велить завдання.
- CI: `.github/workflows/ci.yml` належить до кроку 7.
- Сценарій 1 на всіх справжніх інструментах разом: шаблон `testbed/` збирається на кроці 7.
