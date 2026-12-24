# Ручная сборка установщика DreamList для macOS

Шаги повторяют релизный скрипт. Для автоматической сборки из корня проекта выполните `sh scripts/release-macos.sh`.

Текущий установщик — `DreamList-1.2.10-macos-arm64.pkg`. Повторная сборка той же версии обновляет файл в `dist/`. Релизный бинарник с аргументом `--demo` открывает временную библиотеку с вымышленными записями. [Скриншоты приложения](../README.md#dreamlist)

## Проверка плавности перед выпуском

Запустите `sh scripts/check.sh`. Проверки интерфейса сохраняют снимки в `target/p12-visual/`. Среди них меню и закладки приоритета, шаги обмена, открытие хранилища, результат проверки кинотеки и уведомление о ходе оптимизации. В `stats-ring-0` и `stats-ring-1` тест сравнивает пиксели точки и кольца после завершения входа окна. Для ручной проверки используйте сборку release с демонстрационной библиотекой.

```sh
cargo run --release --locked -- --demo --no-auto-optimize
```

- Медленно прокрутите сетку заметок от последней строки вверх и обратно. Повторите в кинотеке. Уже видимые ряды должны оставаться на месте относительно соседних карточек и не мигать. Тест `scrolling_across_row_boundaries_does_not_restart_visible_animations` проверяет высоту сетки и запросы перерисовки на каждом шаге.
- Сравните `cover-project-closed.png` с `cover-project-open.png`, затем `cover-title-closed.png` с `cover-title-open.png`. Значок раскрывается вправо под закладкой приоритета. Его левый край совпадает с краем счётчика серий. Проверьте также карточку с оценкой и без неё, раскрытие избранного и режим «Уменьшить анимации».
- Сравните `view-status-full-900x640.png` и `view-status-short-900x640.png`. У оценки отступы сверху и слева по 5 пикселей. Между оценкой и значком анонса без закладки приоритета остаётся 6 пикселей. В меню статусов проверьте значки и отсутствие текущего статуса. При закрытом меню проверьте смену статуса через ⌘ и колесо мыши.
- Наведите указатель по очереди на лупу и счётчик серий. Подсветка должна совпадать, без зелёной рамки. Раскройте серии и нажмите Esc, чтобы свернуть только шкалу. Раскройте её снова и нажмите на фон за пределами карточки. Оба слоя должны закрыться одновременно.
- Запустите `cargo run --locked --example rich_text_check` в графическом сеансе macOS. Проверьте в описании и дополнительной заметке вставку таблицы, добавление и удаление строк и столбцов, отмену и переходы между ячейками. В окне заметки панель должна помещаться без сдвига редактора.
- В полностью просмотренном сезоне включите «Пересматриваю» через статус, отметьте серию и выключите режим на шкале. Снова включите его и проверьте, что отметка сохранилась. Сравните вид отметок в обеих темах.
- Переключите «Главная → Заметки → Кинотека» несколько раз подряд. После остановки указателя и завершения загрузки проверьте нагрузку в «Мониторинге системы». Сравнивайте сборки с одинаковым размером окна и профилем компиляции.
- Откройте карточку, перейдите в «Свойства», затем в «Описание». Правые углы блоков должны оставаться видны. Проверьте движение текста в просмотре и при редактировании непосредственно на Mac. Автоматические снимки показывают рамку без нативного текста.
- Сразу после раскрытия меню выберите пункт. Выбор должен примениться один раз. Закройте вложенное окно и карточку, затем повторите с включённым параметром «Уменьшить анимации».
- Наведите указатель на строку и прокрутите список до её исчезновения. Проверьте остановку анимации командой `cargo test --locked --lib motion_redraw_requests_stop_after_settling`.
- Сравните `card-properties-entering` и `card-properties-settled` в `target/p12-visual/`. Разметка полей остаётся одинаковой на обоих кадрах.

[Параметры переходов и эффекты элементов](../docs/MOTION.md)

## Проверка фоновой оптимизации

На временной библиотеке с крупными фотографиями запустите приложение без `--no-auto-optimize`. Во время проверки сверните уведомление в круг и разверните его. В окне результата сравните исходный размер и прогноз. В настройках выберите файл с длинным именем и откройте его кнопкой «Просмотр». Проверьте, что после возврата выделение и выбранный режим сохранились. Повторите с файлом, который только добавили в редактор.

Проверьте «Сжатие» и «Печать» на обоих этапах, затем повторите с уменьшением анимаций. При отмене не должна появляться галочка успеха. Убедитесь, что после завершения не осталось непрерывной перерисовки. Визуальные тесты сохраняют снимки `optimization-*` и `quality-*` в `target/p12-visual/`.

```sh
cargo test --locked --lib optimization
cargo test --locked --lib media_quality
cargo test --locked --lib -- --ignored --test-threads=1 render_optimization_progress render_media_quality_flow
```

## Проверка компактной копии перед упаковкой

Выполните из корня проекта. Тесты создают временные библиотеки и не требуют пользовательских файлов.

```sh
cargo test --locked --lib storage::compact
cargo test --locked --lib storage_manager::compact -- --include-ignored --test-threads=1
cargo test --locked --lib wizard_rows
cargo test --locked --lib motion_redraw
```

В `target/p12-visual/` сравните снимки `compact-*` при 1280 × 850 и 900 × 640. Проверьте, что кнопки внизу окна доступны, длинные подписи не перекрывают соседние элементы, а в инспекторе видны ручные исключения и защищённые файлы.

Для ручной проверки откройте временную библиотеку с фотографиями и обложками. Запуск с аргументом `--no-auto-optimize` отключает фоновую оптимизацию при старте. Команды, запущенные пользователем, остаются доступны.

- Отметьте «Сохранить оригинал», переключитесь на «Как сейчас» и верните прежнее качество. После проверки снимите и верните отметку в исключениях. Если сжатие увеличивает файл, проверьте оба размера и причину сохранения оригинала.
- При открытии профиля и подготовке проверки дождитесь «Каскада», «Сканирования» или «Сборки». Во время проверки пульсирует соединитель между первыми двумя шагами.
- До появления строки мастера нажатие в её будущей позиции не должно срабатывать. Во время появления проверяйте нажатия по видимой части кнопки. После завершения движения при неподвижном указателе новые кадры не нужны.
- После ожидания пять групп появляются попеременно справа и слева. Интервал составляет 24 мс, общая длительность — 400 мс. Смена фото, перемещение ползунка и ввод имени папки не должны повторно запускать переход. С уменьшенным движением содержимое появляется сразу.
- Выберите «Свой…» и введите 92,50 МБ. Убедитесь, что качество сохраняется, а при пустом значении или нуле проверка недоступна. Закройте исключения и мастер по очереди с помощью Escape. Фокус должен вернуться к соответствующей кнопке.
- Проверьте отмену, занятое имя, выбор вложенной папки и нехватку места. На временных данных откройте готовую копию и проверьте заметки, обложки и сохранённые оригиналы.

## Проверка заметок и переноса библиотеки

Перед упаковкой выполните `sh scripts/check.sh`. Для отдельной проверки карточек и диалога переноса используйте тестовые данные.

```sh
cargo test --locked --lib rapid_sections
cargo test --locked --lib returning_to_description
cargo test --locked --lib motion_redraw
cargo test --locked --lib media_is_inline
cargo test --locked --lib thumbnail_strip
cargo test --locked --lib migration_choices
cargo test --locked --lib render_migration_confirmation -- --ignored
cargo test --locked --lib render_visual_fixtures -- --ignored
```

В `target/p12-visual/` проверьте светлую и тёмную темы. В `migration-confirmation` два шага идут перед тремя действиями, предупреждение находится под ними. В `migration-new` и `migration-other` появляется пояснение к выбору. Для проверки диалога не требуется переносить рабочую библиотеку.

В `card-edit-20-media` проверьте рамку форматирования и счётчик вложений. В `card-edit-details` дата и коллекция разделены. В `note-attachments-edit-list` и `note-attachments-edit-grid` видна боковая панель карточки. В деморежиме проверьте быстрые переключения вкладок, возврат к описанию, просмотр фото и выход по Esc.

## Проверка кинотеки перед упаковкой

На временной библиотеке запустите проверки кликов и анимации, затем создайте снимки демонстрационных карточек.

```sh
cargo test --locked --lib journal_
cargo test --locked --lib extras_
cargo test --locked --lib stats_scroll
cargo test --locked --lib symmetric_fade
cargo test --locked --lib cinema_episode_panel
cargo test --locked --lib rail_hover
cargo test --locked --test cinema unknown_total
cargo test --locked --lib cinema_filters_overlap_year
cargo test --locked --lib status_modes_keep_independent
cargo test --locked --lib keyboard_filter_targets
cargo test --locked --lib cinema_search_combines_chronology_name
cargo test --locked --lib date_tiles_cross_weeks
cargo test --locked --lib cascade_hit_test
cargo test --locked --lib -- --ignored --test-threads=1 render_cinema_status_exclusions render_notes_sort_menu render_priority
cargo test --locked --lib note_sections
cargo test --locked --lib render_cinema_fixtures -- --ignored
env -u DREAMLIST_EPISODE_PREVIEW cargo test --locked --lib render_episode_preview -- --ignored
```

Снимки появятся в `target/p12-visual/`. Сверьте следующие состояния.

- В `episodes-counter` счётчик находится внизу обложки. В `episodes-view` шкала перекрывает часть карточки, размеры окна и положение текста сохраняются. В строке «Далее» виден спецвыпуск 10.2, под шкалой — пояснение и счётчик 1/3.
- В `episodes-long-view` видны стрелки прокрутки. В `episodes-hidden` скрыта правая панель связей, доступны переходы по хронологии. В `episodes-wide` раскрытая шкала закрывает кнопки переходов целиком.
- Сравните `episodes-hidden` и `episodes-hover`. Значок остаётся на месте, надпись «Показать связи» раскрывается вправо. При уходе указателя надпись исчезает. Проверьте и обратное действие «Скрыть связи».
- Сравните `cinema-filter-two-columns` и `cinema-filter-show`. У исключённых статусов справа виден минус, у выбранного для показа — галочка. У неактивной кнопки «Показать» или «Исключить» без фокуса нет рамки. В каждом режиме нажмите двойную галочку, выберите два статуса и нажмите одинарную галочку. Справа появится «Один статус», в выборке останется последний выбранный статус.
- Пройдите вкладки и переключатели статусов через Tab и Shift+Tab. Активируйте кнопки пробелом и Enter. В разделе «Оценка и отметки» после вкладок фокус проходит три варианта обложки, знаки сравнения и поле рейтинга.
- В `cinema-filter-two-columns` проверьте подсветку «Весь сериал». На тестовой библиотеке свяжите просмотренный и запланированный сезоны одного произведения. Добавьте к хронологии отдельный просмотренный фильм. Исключите «Смотрю» и «Запланировано». Без флага видны фильм и первый сезон. С флагом остаётся фильм. Если второй сезон перенести в корзину, первый появится снова.
- В `cinema-rating` проверьте подсветку «Без обложки». Переключите на «С обложкой», затем на «Авто». При смене режима остальные условия сохраняются. Снимите «Весь сериал» через × при закрытой панели и убедитесь, что фокус остался на видимом элементе.
- В `cinema-rating` проверьте, что пять знаков сравнения и поле ввода помещаются при ширине окна 900. Введите 8,5. Оценка 8,5 должна проходить при `≤`, `=` и `≥`, исчезать при `<` и `>`. Тайтлы без оценки не проходят ни одно сравнение. Очистка числа сохраняет «Скачано» и «Избранное».
- В `cinema-announcements` проверьте два независимых набора плиток и выбор премьеры. Под заголовками «Премьера анонса» и «Рейтинг» нет горизонтальной линии. В `cinema-rating-invalid` поле и сообщение об ошибке должны полностью помещаться в панели.
- В `notes-dates` выделены обе границы периода, в `filters-scroll` полоса прокрутки не перекрывает теги. В `notes-media` у «Фото» видна картинка, у «Без медиа» — лист. Часть иконок выбирается при запуске и сохраняется до закрытия приложения.
- В `quick-sort` и `notes-sort-menu` проверьте обе стрелки направления. В режиме «Показать» выберите только «Запланировано», включите сортировку по приоритету и добавьте второй статус. Сортировка должна вернуться к дате изменения.
- В `episodes-edit` шкала остаётся в редакторе. В `episodes-folded` виден счётчик связей, в `episodes-list` — отдельные связи.

Проверьте обновлённые элементы кинотеки в окне 1100 × 740 и при меньшей ширине.

- После правки тайтла между часами и плюсом появляется стрелка отмены. Все три кнопки имеют размер 40 × 40 пикселей, значки — 20 × 20, промежутки — 4 пикселя.
- Прокрутите историю и годовую статистику дальше двенадцатой записи. Откройте карточку из середины ленты и закройте её. Позиция должна сохраниться. Смена периода возвращает ленту в начало.
- Проверьте режимы «Месяц», «Год» и «За всё время». На границах истории соответствующая стрелка тусклая, без фона и не реагирует на нажатие. В общей ленте у дат есть год, стрелки скрыты.
- Раскройте группу из 26 серий в обеих лентах. В статистике у вложенных строк есть отступ, карандашей нет. В истории исправьте отдельную серию и проверьте сохранность соседних записей. В редакторе всей записи прокрутите шкалу до последней серии.
- Сравните строки фильма, короткой серии и группы. Полосы должны совпадать по горизонтали. При движении от первого просмотра к повтору след зелёный, при обратном движении фиолетовый. Проверьте крайние видимые строки и быстрое изменение направления.
- Переключите вкладки редактора. Оценка и анонс остаются на месте. Ввод текста в поиск не запускает сдвиг сетки. Повторите с сокращением движения и проверьте отсутствие переходов.
- На вкладке «Дополнительно» прокрутите длинную шкалу до конца. Выбор серии меняется при щелчке или вводе номера. Стрелки сдвигают шкалу, сохраняя выбор.
- В завершённом сезоне обе сменяющиеся надписи серые, без значка. При наведении появляется фиолетовая кнопка повтора. После включения режима она остаётся выделенной.

На вкладке «Дополнительно» задайте обычную длительность 23,5 минуты, для первой серии укажите 81 минуту. Отметьте первые три серии просмотренными. В истории и статистике за текущий месяц на них должно приходиться 2 ч 8 мин. Проверьте смену месяца и года, возврат из карточки в статистику и пересчёт после сброса длительности первой серии.

В демонстрационном сериале задайте 10 просмотренных серий и оставьте общее число пустым. После нажатия на 11 счётчик должен показать `11 / ?`, а шкала — добавить серию 12.

В приложении проверьте закрытие шкалы крестиком, щелчком за её пределами и клавишей Esc. Первый Esc должен оставить карточку открытой. При сокращении движения переход происходит сразу.

Для проверки сохранения настройки после перезапуска выполните `cargo test --locked --lib cinema_rail_preference_survives_restart`. Тест использует временные папки. Команда `cargo test --locked --test cinema manual_season_numbers` проверяет сохранение и сброс ручной нумерации.

## 1. Подготовьте окружение

На Mac с Apple silicon понадобятся инструменты командной строки Xcode, Rust через rustup, CMake и Python 3. Если инструменты Xcode ещё не установлены, запустите `xcode-select --install`. Версию Rust закрепляет `rust-toolchain.toml`. Откройте Terminal, перейдите в корень проекта и запустите `sh`. Выполняйте блоки по порядку в этой же оболочке, чтобы сохранить переменные между шагами.

```sh
set -eu
test "$(uname -s)" = Darwin
test "$(uname -m)" = arm64
xcode-select -p
rustc --version
cmake --version
python3 --version
rustup target add aarch64-apple-darwin
```

## 2. Проверьте версию и соберите бинарник

Для нового номера выпуска обновите версию пакета `dreamlist` в `Cargo.toml` и соответствующую запись в `Cargo.lock`. Команды ниже берут номер из Cargo. Минимальная версия системы для сборки — macOS 14.

```sh
app_id=local.dreamlist
minimum_macos=14.0
target=aarch64-apple-darwin
version=$(cargo metadata --locked --no-deps --format-version 1 | python3 -c '
import json, sys
packages = json.load(sys.stdin)["packages"]
print(next(package["version"] for package in packages if package["name"] == "dreamlist"))
')

MACOSX_DEPLOYMENT_TARGET="$minimum_macos" cargo build --locked --release \
    --target "$target" --target-dir target --bin dreamlist
printf "Версия DreamList %s\n" "$version"
```

## 3. Подготовьте DreamList.app

Создайте временную папку под `dist`. Оболочка удалит её при выходе.

```sh
output="$(pwd)/dist"
mkdir -p "$output"
work=$(mktemp -d "$output/.dreamlist.XXXXXX")
trap 'rm -rf "$work"' EXIT
trap 'exit 1' HUP INT TERM

payload="$work/payload"
app="$payload/DreamList.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
install -m 755 "target/$target/release/dreamlist" "$app/Contents/MacOS/dreamlist"
install -m 644 assets/icons/lucide/LICENSE "$app/Contents/Resources/Lucide-LICENSE.txt"
install -m 644 assets/fonts/OFL.txt "$app/Contents/Resources/NotoSans-OFL.txt"
jpeg_source=$(cargo metadata --locked --offline --format-version 1 --filter-platform "$target" | python3 -c '
import json, pathlib, sys
packages = json.load(sys.stdin)["packages"]
manifest = next(package["manifest_path"] for package in packages if package["name"] == "turbojpeg-sys")
print(pathlib.Path(manifest).parent / "libjpeg-turbo")
')
install -m 644 "$jpeg_source/LICENSE.md" "$app/Contents/Resources/libjpeg-turbo-LICENSE.md"
install -m 644 "$jpeg_source/README.ijg" "$app/Contents/Resources/libjpeg-turbo-README.ijg"
```

## 4. Соберите иконку

Создайте набор размеров для обычных экранов и Retina, затем соберите `DreamList.icns`.

```sh
icon_source=assets/icons/open-book.png
iconset="$work/DreamList.iconset"
mkdir -p "$iconset"
for size in 16 32 128 256 512; do
    doubled=$((size * 2))
    stem="icon_${size}x${size}"
    sips -z "$size" "$size" "$icon_source" --out "$iconset/$stem.png" >/dev/null
    sips -z "$doubled" "$doubled" "$icon_source" --out "$iconset/$stem@2x.png" >/dev/null
done
iconutil --convert icns --output "$app/Contents/Resources/DreamList.icns" "$iconset"
```

## 5. Запишите метаданные приложения

Первый plist задаёт идентификатор, версию и точку входа. Второй описывает обновление `DreamList.app` в `/Applications`.

```sh
python3 - "$app" "$work/components.plist" "$app_id" "$version" "$minimum_macos" <<'PY'
import pathlib
import plistlib
import sys

app, components, identifier, version, minimum_macos = sys.argv[1:]
with pathlib.Path(app, "Contents", "Info.plist").open("wb") as info:
    plistlib.dump({
        "CFBundleIdentifier": identifier,
        "CFBundleName": "DreamList",
        "CFBundleDisplayName": "DreamList",
        "CFBundleExecutable": "dreamlist",
        "CFBundleIconFile": "DreamList.icns",
        "CFBundlePackageType": "APPL",
        "CFBundleShortVersionString": version,
        "CFBundleVersion": version,
        "LSMinimumSystemVersion": minimum_macos,
        "LSArchitecturePriority": ["arm64"],
        "NSHighResolutionCapable": True,
    }, info)
with pathlib.Path(components).open("wb") as info:
    plistlib.dump([{
        "RootRelativeBundlePath": "DreamList.app",
        "BundleIsRelocatable": False,
        "BundleIsVersionChecked": False,
        "BundleHasStrictIdentifier": True,
        "BundleOverwriteAction": "upgrade",
    }], info)
PY
```

## 6. Подпишите приложение и соберите PKG

Команды используют локальную подпись приложения. Проверка подписи и списка файлов выполняется до переноса установщика в `dist`.

```sh
codesign --force --sign - "$app"
codesign --verify --strict "$app"

package="DreamList-$version-macos-arm64.pkg"
pkgbuild --root "$payload" --component-plist "$work/components.plist" \
    --identifier "$app_id" --version "$version" --install-location /Applications \
    "$work/$package"
pkgutil --payload-files "$work/$package"
mv -f "$work/$package" "$output/$package"
echo "$output/$package"
```

## 7. Проверьте результат

Путь к готовому установщику выведен на предыдущем шаге. Проверьте состав пакета, локальную подпись приложения внутри него и SHA-256. Сам PKG собирается без подписи установщика. После проверки выполните `exit`.

```sh
pkgutil --payload-files "$output/$package"
pkgutil --expand-full "$output/$package" "$work/expanded"
codesign --verify --deep --strict "$work/expanded/Payload/DreamList.app"
shasum -a 256 "$output/$package"
exit
```
