# Brama

*Brama* («брама») is Ukrainian for "a gate".

Brama is a gate between coding agents and the main branch of a repository. It is not a linter and not a rule
engine: the project brings its own checks. Brama answers two questions those tools do not ask:

- **what proves that a rule catches anything** — every declared rule has a bad example that must fail on it;
- **who may change a rule** — exceptions are counted against a recorded table, and, in the second stage,
  rules and their configuration change only with the owner's signature.

It is meant for engineers who work with coding agents deliberately: the project already has architectural
decisions and checks that enforce them, and the problem is that agents erode them faster than a person
notices.

## Status

**A prototype of the first stage. Nothing is released yet, and the behaviour may still change.**

The documents were written first and reviewed independently. The prototype was then written from them by a
coding agent and reviewed step by step; it lives in the branch `prototype-1`. Its purpose is to test the
description on real code. It has not been tried on a real project yet: that is the next step.

Implementation is planned in two stages:

1. running the project's checks, the corpus of bad examples, the exceptions table and a report of how well
   each rule is protected — **the prototype covers this stage**;
2. signing the state of protected files — **designed, not written**.

Without the second stage the gate protects only against an agent that does not touch the gate's own files.
The foundation says so plainly, and so does this page. Until then `brama diff` shows the owner what changed
in those files.

## What the first stage does not see

The gate counts and compares; it does not understand code. Know these limits before relying on a green
verdict.

- **One violation replaced by another.** Exceptions are counted per rule and per file. Remove one violation
  of a rule and add another one in the same file: the count is the same, and the verdict is green.
- **A form of suppression that the marker expression does not describe.** Where suppressions are counted by
  markers, the gate sees only what the expression matches.
- **A rule switched off by settings.** A settings file in a subdirectory, or a line in a manifest, can switch
  a rule off for a part of the code. The gate shows such a change only when the file is named in `watch`.
- **A rule is proven only where its example lies.** A bad example shows that the rule fires in that place
  with those settings, not everywhere.
- **A deleted or emptied test.** A skip marker on a test is counted; a test that is gone is not.
- **Changes to the gate's own files.** `brama diff` shows them to the owner, and nothing stops them until
  the second stage.
- **What the project's tools do not detect.** The gate brings no checks of its own.

Each limit is described in the [first-stage description](docs/stage-1.md).

## Trying the prototype

You need Rust (stable) and git. The checks themselves are your project's own tools.

```
cargo build --release
target/release/brama --help
```

| Command | What it does |
|---|---|
| `brama init` | creates `.brama` with an example configuration |
| `brama check` | runs every check and the corpus, prints the verdict |
| `brama accept` | brings the exceptions table to the actual state |
| `brama status` | reports how well each rule is protected |
| `brama diff --against <commit>` | shows what changed in the files of the gate |

Two working configurations are in this repository: its own gate in [.brama](.brama) and the test repository
in [testbed](testbed), which uses ruff, ESLint, clippy and `cargo test`. The full behaviour is in the
[first-stage description](docs/stage-1.md).

## What is in the repository

| Path | What it is |
|---|---|
| `crates/brama` | the `brama` command |
| `crates/brama-testkit` | a fake linter and helpers for the tests |
| `testbed` | a template of a test repository with real tools |
| `.brama` | the gate of this repository |
| `docs` | the documents below |

## How it is built

Brama is built the way it expects to be used. A coding agent writes the code from a written description, two
independent reviewers check each step, and the owner makes every decision. The task, the developer's notes
and report, and the reviews are in the repository, as is the record of an incident in which an agent deleted
the local git history.

## Documents

The Ukrainian texts (`*.uk.md`) are the working originals. The English texts are their translations and are
updated together with them.

| Document | English | Українською |
|---|---|---|
| Foundation: what the gate is, what it is not, principles, decisions | [foundation.md](docs/foundation.md) | [foundation.uk.md](docs/foundation.uk.md) |
| First stage: behaviour (files, commands, verdict) | [stage-1.md](docs/stage-1.md) | [stage-1.uk.md](docs/stage-1.uk.md) |
| Trust model (second stage) | [trust-model.md](docs/trust-model.md) | [trust-model.uk.md](docs/trust-model.uk.md) |
| Deferred to the second stage | — | [stage-2-backlog.uk.md](docs/stage-2-backlog.uk.md) |
| Research notes | — | [docs/research](docs/research) |
| Independent reviews of the documents and of the prototype | — | [docs/reviews](docs/reviews) |
| Task for the developer agent, its notes and report | — | [docs/tasks](docs/tasks) |
| Incidents | — | [docs/incidents](docs/incidents) |
| Design issues and proposals | — | [Вади та пропозиції](docs/issues-and-proposals.uk.md) |

## Licence

Brama is distributed under the [Mozilla Public License 2.0](LICENSE). It covers the code and the
documentation. In short: you may use Brama anywhere, including in closed and commercial projects; if you
distribute a modified Brama, the files of Brama that you changed stay under the same licence and their source
must be available to the recipients.

The templates created by `brama init` and the configuration examples in the documentation are additionally
available under [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/): copy them into any project
without conditions. Running Brama on a repository does not change the licence of that repository.

Contributions are accepted under the same licence, without a separate agreement.

---

# Brama (українською)

Brama — це брама між агентами-розробниками і головною гілкою репозиторію. Це не лінтер і не рушій правил:
перевірки приносить сам проєкт. Brama відповідає на два питання, яких ці інструменти не ставлять:

- **чим доведено, що правило щось ловить** — кожне оголошене правило має поганий приклад, який мусить на
  ньому впасти;
- **хто має право змінити правило** — винятки рахуються проти записаної таблиці, а з другого етапу правила
  та їхня конфігурація змінюються лише з підписом власника.

Вона призначена для інженерів, які працюють з агентами усвідомлено: проєкт уже має архітектурні рішення і
перевірки, що їх тримають, а проблема в тому, що агенти розмивають їх швидше, ніж людина встигає помітити.

## Стан

**Прототип першого етапу. Випусків ще немає, поведінка може змінюватись.**

Спершу були написані документи, їх перевірили незалежні рецензенти. Потім за ними агент-розробник написав
прототип, який перевірявся крок за кроком; він лежить у гілці `prototype-1`. Мета прототипу — перевірити опис
на справжньому коді. На справжньому проєкті його ще не пробували: це наступний крок.

Реалізація запланована у два етапи:

1. запуск перевірок проєкту, корпус поганих прикладів, таблиця винятків і звіт про те, наскільки захищене
   кожне правило — **цей етап охоплює прототип**;
2. підпис стану захищених файлів — **спроєктовано, не написано**.

Без другого етапу брама захищає лише від агента, який не чіпає її власних файлів. Фундамент каже це прямо,
і ця сторінка теж. До того `brama diff` показує власникові, що змінилось у цих файлах.

## Чого перший етап не бачить

Брама рахує й порівнює; коду вона не розуміє. Ці межі варто знати до того, як покладатись на зелений
вердикт.

- **Заміну одного порушення іншим.** Винятки рахуються за правилом і файлом. Прибрати одне порушення правила
  й додати інше в тому самому файлі: кількість та сама, вердикт зелений.
- **Форму придушення, якої не описує вираз позначок.** Там, де придушені рахуються за позначками, брама
  бачить лише те, під що підходить вираз.
- **Правило, вимкнене налаштуваннями.** Файл налаштувань у підтеці чи рядок у маніфесті може вимкнути
  правило для частини коду. Брама покаже таку зміну лише тоді, коли файл названо у `watch`.
- **Правило доведене лише там, де лежить приклад.** Поганий приклад показує, що правило спрацьовує в цьому
  місці з цими налаштуваннями, а не всюди.
- **Видалений чи спорожнений тест.** Позначку пропуску на тесті брама рахує; тест, якого вже немає, — ні.
- **Зміни у власних файлах брами.** `brama diff` показує їх власникові, але до другого етапу ніщо їх не
  зупиняє.
- **Те, чого не ловлять інструменти проєкту.** Власних перевірок брама не приносить.

Кожну межу описано в [описі першого етапу](docs/stage-1.uk.md).

## Як спробувати прототип

Потрібні Rust (стабільний) і git. Самі перевірки — це інструменти вашого проєкту.

```
cargo build --release
target/release/brama --help
```

| Команда | Що робить |
|---|---|
| `brama init` | створює `.brama` із прикладом конфігурації |
| `brama check` | запускає всі перевірки й корпус, друкує вердикт |
| `brama accept` | приводить таблицю винятків до фактичного стану |
| `brama status` | показує, наскільки захищене кожне правило |
| `brama diff --against <коміт>` | показує, що змінилось у файлах брами |

У репозиторії є дві робочі конфігурації: власна брама в [.brama](.brama) і тестовий репозиторій у
[testbed](testbed) з ruff, ESLint, clippy і `cargo test`. Повна поведінка — в
[описі першого етапу](docs/stage-1.uk.md).

## Що лежить у репозиторії

| Шлях | Що це |
|---|---|
| `crates/brama` | команда `brama` |
| `crates/brama-testkit` | несправжній лінтер і допоміжний код для тестів |
| `testbed` | шаблон тестового репозиторію зі справжніми інструментами |
| `.brama` | брама цього репозиторію |
| `docs` | документи: таблиця в англійській частині вище |

## Як це будується

Brama будується так, як сама передбачає роботу. Агент-розробник пише код за письмовим описом, два незалежні
рецензенти перевіряють кожен крок, а всі рішення приймає власник. Завдання, нотатки і звіт розробника та
рецензії лежать у репозиторії, як і запис про інцидент, коли агент видалив локальну історію git.

## Обговорення

[Вади та пропозиції](docs/issues-and-proposals.uk.md) — відкриті питання першого етапу, розподіл роботи
між агентом і власником та сценарії перевірки на прототипі.

## Ліцензія

Brama поширюється під [Mozilla Public License 2.0](LICENSE). Вона охоплює код і документацію. Коротко:
користуватись Brama можна будь-де, зокрема в закритих і комерційних проєктах; якщо ви поширюєте змінену
Brama, змінені вами файли Brama лишаються під тією самою ліцензією, а їхній вихідний код має бути доступний
отримувачам.

Шаблони, які створює `brama init`, і приклади конфігурації з документації додатково доступні під
[CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/): копіюйте їх у будь-який проєкт без умов.
Запуск Brama на репозиторії не змінює ліцензії цього репозиторію.

Внески приймаються під тією самою ліцензією, без окремої угоди.
