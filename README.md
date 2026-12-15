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

**Design stage. There is no code yet.** The documents are written first and reviewed by an independent
reviewer; the code will follow them.

Implementation is planned in two stages:

1. running the project's checks, the corpus of bad examples, the exceptions table and a report of how well
   each rule is protected;
2. signing the state of protected files.

Without the second stage the gate protects only against an agent that does not touch the gate's own files.
The foundation says so plainly, and so does this page.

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
| Independent reviews | — | [docs/reviews](docs/reviews) |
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

**Етап проєктування. Коду ще немає.** Спершу пишуться документи, їх перевіряє незалежний рецензент, а код
іде за ними.

Реалізація запланована у два етапи:

1. запуск перевірок проєкту, корпус поганих прикладів, таблиця винятків і звіт про те, наскільки захищене
   кожне правило;
2. підпис стану захищених файлів.

Без другого етапу брама захищає лише від агента, який не чіпає її власних файлів. Фундамент каже це прямо,
і ця сторінка теж.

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
