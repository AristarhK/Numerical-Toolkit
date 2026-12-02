# Numerical Toolkit 1.0 — Universal Engineering SDK

NTK 1.0 выполняет одни и те же численные исследования из графического приложения, командной строки и стороннего процесса через SDK. В архив входят C ABI для x64, модуль Python для ctypes, заголовок и примеры. Для первого вызова из Python выполните `python sdk/examples/root.py` из распакованного архива. [Руководство SDK](docs/SDK.md)


В версии 0.5 в разделе **Численные исследования** доступны гауссовские процессы и кригинг, байесовская оптимизация, расчёт с двумя уровнями точности, чувствительность Морриса и индексы Соболя. Для табличного интегрирования добавлены правила трапеций и Симпсона. [Руководство и задания 0.5](docs/ADVANCED_TOOLKIT.md)

NTK подбирает параметры инженерных моделей, выполняет свипы и оценивает сходимость по сетке или шагу времени. Например, программа может найти мощность нагревателя для заданной температуры или подобрать сопротивления двух нагрузок по максимуму мощности. Вычисления выполняет подключённый решатель, аналитический пример или пользователь в режиме ручного поиска корня.

## Численные исследования

Для оптимизации, свипов, интерполяции и анализа сходимости откройте **Численные исследования** в GUI или выполните `./ntk-cli study --job examples/studies/convergence.json` в распакованной сборке. Комплектный пример многомерной оптимизации подбирает сопротивления двух нагрузок. [Методы и примеры версии 0.4](docs/NUMERICAL_ACCELERATION.md)

## Запуск из портативной сборки

Готовые приложения версии **1.0.0** (Rust и Python для запуска не нужны):

| Платформа | Скачать | SHA-256 |
|---|---|---|
| Windows x64 | [ntk-1.0.0-windows-x64.zip](https://github.com/AristarhK/Numerical-Toolkit/releases/download/v1.0.0/ntk-1.0.0-windows-x64.zip) | [Контрольная сумма](https://github.com/AristarhK/Numerical-Toolkit/releases/download/v1.0.0/ntk-1.0.0-windows-x64.zip.sha256) |
| Linux x86_64 | [ntk-1.0.0-linux-x86_64.tar.gz](https://github.com/AristarhK/Numerical-Toolkit/releases/download/v1.0.0/ntk-1.0.0-linux-x86_64.tar.gz) | [Контрольная сумма](https://github.com/AristarhK/Numerical-Toolkit/releases/download/v1.0.0/ntk-1.0.0-linux-x86_64.tar.gz.sha256) |

Скачайте архив, распакуйте **весь каталог** и запустите `ntk.exe` в Windows
или `./ntk` в Linux. Windows требует x64 и рабочего драйвера OpenGL;
Linux — glibc и графического сеанса (подробности ниже).
Python нужен только для необязательных примеров Python SDK.
[Все версии и файлы релизов](https://github.com/AristarhK/Numerical-Toolkit/releases).
[Протокол проверки версии 1.0.0](docs/RELEASE_1.0.0_VERIFICATION.md).


Распакуйте архив своей платформы в доступный для записи каталог. В Windows запустите `ntk.exe`, в Linux — `./ntk` в графическом сеансе. Для отдельной рабочей области укажите каталог данных при запуске. Пример для Linux и Windows PowerShell соответственно:

```sh
./ntk --workspace "Мои расчёты"
```

```powershell
.\ntk.exe --workspace "Мои расчёты"
```

Выберите **Синтетическая модель** и нажмите **Рассчитать и сохранить**. Встроенный аналитический нагреватель даст результат около 47,53049 кВт при исходных параметрах. В режиме **Ручной ввод** значения для предложенных точек берутся из вашей инженерной программы. Оба режима сохраняют историю в SQLite и экспортируют CSV и JSON. Для запуска готового приложения достаточно системных библиотек выбранной платформы и графического окружения. [Руководство](docs/USER_GUIDE_RU.md) · [Состав поставки и требования платформ](docs/PORTABLE_BUILD.md)

В разделе **Подключение решателя** нажмите **Запустить новый расчёт** для проверки пакетного режима на комплектном профиле. Укажите свой JSON-профиль для подключения установленной инженерной программы. Generic Solver проверен с ngspice 44.2. Для COMSOL Batch и MAPDL Batch доступны профили и проверка протокола. Испытание на лицензированных установках остаётся открытым. [Подключение решателей](docs/SOLVER_CONNECT.md)

## Командная строка

`ntk-cli` входит в тот же дистрибутив. Команды для Linux из каталога сборки:

```sh
./ntk-cli solver run --profile adapters/generic/profile.json --state experiments/batch.json --lower 1 --upper 100 --target 500
./ntk-cli root --method brent --function quadratic --lower 0 --upper 2
./ntk-cli demo --output results/heater
./ntk-cli manual start --state experiments/heater.json --method brent --lower 1 --upper 100 --target 500
./ntk-cli manual ask --state experiments/heater.json
```

В Windows используйте `.\ntk-cli.exe`. `demo` сравнивает равномерный свип, бисекцию и Brent–Dekker на одной синтетической модели и строит Markdown-отчёт с графиками. Через `manual tell` в CLI можно продолжать эксперименты с JSON-состоянием формата 0.1. Для переноса полного файла состояния в desktop выполните `./ntk --workspace "Мои расчёты" --import experiments/heater.json`. Desktop сохранит самостоятельную копию в `experiments/ntk.sqlite3` внутри рабочей области.

## Разработка

```sh
cargo build --release --locked --workspace
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

В рабочей области 16 пакетов Rust. `ntk-core` определяет контракт внешнего решателя, `ntk-roots` вычисляет следующие точки, `ntk-runtime` управляет экспериментом, `ntk-adapters` реализует нагреватель и пакетные подключения. `ntk-cli` и `ntk-gui` используют общие алгоритмы. `ntk-storage` отвечает за SQLite. Бисекция и Brent–Dekker работают со всеми адаптерами через общий контракт. [Архитектура](docs/ARCHITECTURE.md) · [Численные методы](docs/NUMERICAL_METHODS.md) · [План развития](docs/ROADMAP.md)

Проверенные сборки, размеры файлов, результаты тестов и ограничения платформ приведены в [STATUS.md](STATUS.md). В исходном репозитории находится файл MIT `LICENSE`. Лицензионный статус для распространения определяет владелец проекта.
