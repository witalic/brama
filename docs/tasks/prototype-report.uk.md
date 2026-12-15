# Brama — звіт про прототип першого етапу

Доповнюється після кожного кроку з `prototype.uk.md`. Гілка `prototype-1`.

## 1. Зроблено

| Крок | Коміт | Що є |
|---|---|---|
| 1 | `4928a05` | Робочий простір, розбір `brama.toml` і `exceptions.toml` з номером рядка помилки, семантика шаблонів файлів, пошук кореня, `brama init`, коди виходу, B009 і B012, несправжній лінтер, тимчасові репозиторії для тестів |
| 2 | `ca74f1f` | Запуск команд без оболонки, SARIF, власний формат, `exit`, перетворювачі, `builtin:cargo`, зведення шляхів, `fail_on`, B001, B002, B006, B007, B012, B102, текстовий вивід і `--json`, час, `--only`, `--skip-corpus`. Заголовки MPL 2.0 у всіх файлах Rust. Початок `testbed/`: ESLint |

**Зупинка після кроку 2**: чекає на двох рецензентів.

Порівняння з таблицею (B001, B002) належить до кроку 3, але зроблено вже тут: без нього вердикт зі знахідками був
би зелений. Чого ще немає, брама каже сама: корпус, облік `rerun` і `markers` та `--strict` роблять вердикт
неповним (`complete: false`) із причиною `this build does not …`. Повідомлення B101 ще не друкується.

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

| Сценарій | Тест | Windows | Linux |
|---|---|---|---|
| 1 | `step_2::scenario_01_green` (несправжній лінтер) | пройдено | пройдено |
| 10 | `step_2::scenario_10_a_failed_check_without_findings`; зі справжнім `cargo test` — `real_tools::cargo_findings_failed_builds_and_failed_tests` | пройдено | пройдено |
| 16 | `step_1::scenario_16_broken_configuration` | пройдено | пройдено |
| 30 | `step_1::scenario_30_nothing_to_run` | пройдено | пройдено |
| 31 | `step_2::scenario_31_a_partial_run_says_so` | пройдено | пройдено |
| 38 | `real_tools::scenario_38_eslint_through_npx` (справжній ESLint) | пройдено | пройдено |
| решта | — | ще не написано | ще не написано |

Сценарій 1 на справжніх інструментах разом належить до кроку 7: тестовий репозиторій ще не зібрано.

Пропущених тестів у цих прогонах немає. Тест без свого інструмента `cargo test` показує як `ok`, тому він друкує рядок
`SKIPPED <тест>: <причина>`; рахувати треба за цими рядками.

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

## 5. Нові записи в нотатках

Крок 1: відповіді власника В-1 – В-5, залежності, прогалини 1–13, позначки й прапорці несправжнього лінтера.

Крок 2: прогалини 14–34, три питання до власника (розділ 5 нотаток), чого бракує в документах (розділ 6).

## 6. Не зроблено і чому

- Кроки 3–7: робота зупинена після кроку 2, як велить завдання.
- CI: `.github/workflows/ci.yml` належить до кроку 7.
