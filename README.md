# Anon bottg

Отдельный Rust-проект для анонимного общения через Telegram-бота. Пользователи могут общаться через внутреннего ника/тега, сохранять друг друга во внутренней адресной книге и публиковать анонимные посты в собственных группах и каналах.

С простой инструкцией для запуска начинайте с [`START_HERE.md`](START_HERE.md). Реальные контакты не обмениваются: собеседники видят только внутренний ник, тег и public UUID. Реальный `telegram_id` используется только для приватного маршрута бота и не попадает в callback data, deep links, публичные карточки или логи обработчиков.

## Архитектура

- `src/main.rs` — `tokio`, `tracing`, пул `sqlx::AnyPool`, `teloxide::Dispatcher` и `dptree`, включая `my_chat_member`.
- `src/config.rs` — токен, `DATABASE_URL`, необязательный общий `TARGET_GROUP_ID`, администраторы и лимиты.
- `src/db/` — репозитории и миграции. SQLite — по умолчанию; для Postgres есть отдельная миграция.
- `src/handlers/` — команды, профиль, saved peers, диалоги, managed groups/channels, catalog, групповые посты, DM-ссылки, callbacks и administrator.
- `src/services/` — matchmaking, rate-limit, валидация ников, deep links и маршрутизация сообщений.
- `src/ui/` — inline-клавиатуры с public ID/tokens вместо реальных ID.

### Идентичность и сохранение

`users.id` — внутренний числовой ID, `users.public_id` — UUID для общения с другими пользователями. `telegram_id` используется только для обращения к Telegram. Ник и тег уникальны без учёта регистра; есть зарезервированные системные метки и cooldown на смену. Локальное имя собеседника хранится в `saved_peers.local_alias` и не меняет его глобальный ник.

Сохранение работает как два directed row: `pending` -> взаимный `mutual` в транзакции. После mutual можно открыть диалог, изменить локальный alias, удалить связь или заблокировать пользователя.

### Маршрутизация

`/search` помещает пользователя в `matchmaking_queue`; при нахождении пары создаётся `dialog_sessions` с нормализованной парой `user_a_id < user_b_id`. Частичный unique index не допускает два active dialog для одной пары.

Текст, фото, видео, голосовые и стикеры копируются через `copy_message` с `protect_content`. `anon_messages` хранит обе пары `(chat_id, message_id)`: исходную и скопированную. При reply бот находит запись по chat/message ID получателя и использует противоположный message ID как цель reply. Запись также проверяется по `dialog_id` и участнику.

Групповой пост проходит preview -> confirm. Режим `nick` добавляет `👤 Автор: ник [@тег]`, режим `anon` показывает `🥷 Аноним`. Для медиа исходное сообщение копируется с caption и inline-клавиатурой. `group_posts.target_chat_id` и `group_message_id` позволяют сопоставить callback с постом; callback data содержит только public ID.

DM-приглашение — одноразовый `dm_links.token` и deep link `https://t.me/<bot>?start=to_<token>`. Получатель видит alias отправителя и кнопки «Ответить», «Сохранить», «Заблокировать», «Репорт».

### Собственные группы и каналы

При добавлении бота в группу, супергруппу или канал `my_chat_member` регистрирует чат в `managed_chats`, назначает пользователя, который добавил бота, владельцем и записывает роль `owner` в `chat_members_access`. Если бота удалили или заблокировали, чат деактивируется. Переход группы в супергруппу обновляет `chat_id` без потери настроек.

`/groups` показывает активные чаты пользователя и отмечает текущий ✅. Владелец может выбрать режим подписи, включить/выключить кнопку ЛС, задать тему форума, создать одноразовую ссылку для соавтора и отвязать чат. Соавтор получает роль `poster` и может публиковать через `/post`.

`/group` и `/post` поддерживают выбор чата, preview, переключатели подписи, кнопки ЛС и видимости профиля автора. Под постом добавляется URL `https://t.me/<bot>?start=p_<post_public_id>`; он содержит только публичный UUID поста. При `show_alias = false` deep-link показывает «Анонимный автор поста» без ника. Ответы идут через существующий анонимный приватный диалог с сохранением, блокировкой и репортом.

Старый каталог групп сохранён: `/catalog`, `/joingroup`, `/grouprequests`, `/cgroup` и `/registergroup`.

## Запуск

```bash
cp .env.example .env
# заполните BOT_TOKEN и ADMIN_IDS; TARGET_GROUP_ID необязателен
cargo run
```

SQLite создаёт `anon_bot.db`, включает `WAL`, `foreign_keys` и `busy_timeout = 10000` для каждого connection. Для Postgres:

```bash
DATABASE_URL=postgres://user:password@host:5432/anon_bot cargo run
```

Миграции выбираются по схеме URL: `migrations/sqlite` или `migrations/postgres`. В SQLite флаги хранятся как `INTEGER` из-за ограничения SQLx `Any`; в Postgres используются `BOOLEAN`. Чтение выполняется через `CAST(... AS INTEGER)`.

**BotFather:** включите **Bot Settings → Allow Groups → Turn groups on**, иначе кнопки подключения групп могут не работать. Для канала боту нужно право `post_messages`; для группы — право отправки сообщений.

## Команды

`/start` и `/menu` открывают простой экран; ники, группы и заявки доступны через «Дополнительно».

- `/start`, `/menu`, `/help`, `/tutorial`, `/profile`
- `/nick <ник>`, `/tag <тег>`, `/bio <текст>`
- `/search`, `/next`, `/stop`, `/save`
- `/saved`, `/open <public_id>`, `/alias <public_id> <имя>`, `/unsave <public_id>`
- `/block [public_id]`, `/unblock <public_id>`
- `/groups` — мои подключенные группы и каналы
- `/post [nick|anon] [thread:ID] текст` (алиас `/group`) — пост в выбранный чат
- `/catalog [поиск]`, `/joingroup <public_id>`, `/grouprequests` — старый каталог и заявки
- `/registergroup <chat_id> | <title> | <description> | <invite_link>` — регистрация catalog-группы (только бот-админ)
- `/cgroup <public_id> [nick|anon] текст` — пост в одобренную catalog-группу
- `/dm <public_id>` — анонимное приглашение в ЛС
- `/ban <public_id>`, `/unban <public_id>`, `/stats`, `/broadcast <текст>` — только для `ADMIN_IDS`

## Проверки

```bash
cargo fmt --all
cargo check
cargo test
```

Тесты покрывают валидацию ников, разбор group options, двусторонний reply mapping, SQLite-миграции, managed-chat roles/invites/settings, миграцию `chat_id`, public deep links и форматирование подписи без реального username.

## Нюансы teloxide и SQLx

- В teloxide 0.12 `MessageId` — это `i32`, уникальный внутри chat. `copy_message(target, source, message_id)` возвращает новый `MessageId`; его нужно сохранить вместе с target chat ID. Для reply в этой версии используется setter `reply_to_message_id`.
- `message_thread_id` в этой версии имеет тип `i32`. Он передаётся и в `copy_message`, и в `send_message` для forum topic. В БД ID хранится как `BIGINT`, перед приведением выполняется checked conversion.
- Flood control приходит как `RequestError::RetryAfter(Duration)`. `send_text_with_retry` спит указанное время и повторяет ограниченное число попыток. `RequestError::MigrateToChatId` обновляет managed-chat binding и повторяет публикацию один раз.
- SQL в репозиториях использует нативные `$1`, `$2`, …: Postgres понимает их напрямую, SQLite поддерживает числовые `$NNN`-параметры. Не смешивайте `?` и `$N` в одних запросах.
- SQLite PRAGMA выполняются в `after_connect`, поэтому `busy_timeout` действует на каждом connection. `sqlite::memory:` использует один connection.

## Production checklist

Это working scaffold, а не готовый к эксплуатации сервис. Перед production нужно:

1. Вынести rate-limit и matchmaking queue из in-memory в Redis или transactional DB store; добавить distributed locking для двух одновременных `/search`.
2. Добавить persistent outbox для сообщений, recovery pending group posts и idempotency keys.
3. Для webhooks развернуть HTTPS на сервере; long polling не требует публичного ingress из песочницы.
4. Хранить токен в secrets manager, ограничить права бота в целевой группе и настроить audit log без реальных ID и текста сообщений.
5. Добавить интеграционные тесты с Telegram sandbox, обработку `BotBlocked`, миграции Postgres в CI и политику хранения данных/согласия пользователей.
