# Numerical Toolkit 0.3 — Solver Connect

NTK помогает найти значение параметра, при котором расчёт достигает заданной цели. Например, можно подобрать мощность нагревателя для температуры 500 °C. Программа предлагает точки методом бисекции или Brent–Dekker, сохраняет результаты и показывает, по какому критерию завершился поиск.

## Запуск из портативной сборки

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

В workspace семь crates. `ntk-core` определяет контракт внешнего решателя, `ntk-roots` вычисляет следующие точки, `ntk-runtime` управляет экспериментом, `ntk-adapters` реализует нагреватель и пакетные подключения. `ntk-cli` и `ntk-gui` используют общие алгоритмы. `ntk-storage` отвечает за SQLite. Бисекция и Brent–Dekker работают со всеми адаптерами через общий контракт. [Архитектура](docs/ARCHITECTURE.md) · [Численные методы](docs/NUMERICAL_METHODS.md) · [План развития](docs/ROADMAP.md)

Проверенные сборки, размеры файлов, результаты тестов и ограничения платформ приведены в [STATUS.md](STATUS.md). В исходном репозитории находится файл MIT `LICENSE`. Лицензионный статус для распространения определяет владелец проекта.
